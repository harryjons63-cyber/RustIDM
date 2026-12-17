use std::time::Duration;

use tokio::sync::Mutex;
use tokio::time::Instant;

/// Shared async token-bucket bandwidth limiter across parallel download segments.
pub struct SpeedLimiter {
    rate_bps: Option<u64>,
    state: Mutex<BucketState>,
}

struct BucketState {
    tokens: f64,
    last_refill: Instant,
}

impl SpeedLimiter {
    /// Creates a new limiter. `None` or `Some(0)` disables throttling.
    pub fn new(rate_bps: Option<u64>) -> Self {
        let normalized = rate_bps.filter(|&r| r > 0);
        let initial_tokens = normalized.map(|r| r as f64).unwrap_or(0.0);
        Self {
            rate_bps: normalized,
            state: Mutex::new(BucketState {
                tokens: initial_tokens,
                last_refill: Instant::now(),
            }),
        }
    }

    /// Waits if necessary until `bytes` worth of bandwidth tokens are available.
    pub async fn acquire(&self, bytes: u64) {
        let Some(rate) = self.rate_bps else {
            return;
        };
        if bytes == 0 {
            return;
        }

        let rate_f = rate as f64;
        // Allow up to 1 second burst, or enough to satisfy a single chunk up to 256 KiB.
        let max_burst = rate_f.max(256.0 * 1024.0);
        let mut remaining = bytes as f64;

        loop {
            let sleep_dur = {
                let mut state = self.state.lock().await;
                let now = Instant::now();
                let elapsed = now.duration_since(state.last_refill).as_secs_f64();
                state.tokens = (state.tokens + elapsed * rate_f).min(max_burst);
                state.last_refill = now;

                if state.tokens >= remaining {
                    state.tokens -= remaining;
                    return;
                }

                if state.tokens > 0.0 {
                    remaining -= state.tokens;
                    state.tokens = 0.0;
                }

                let wait_secs = (remaining / rate_f).min(0.25);
                Duration::from_secs_f64(wait_secs.max(0.005))
            };

            tokio::time::sleep(sleep_dur).await;
        }
    }
}
