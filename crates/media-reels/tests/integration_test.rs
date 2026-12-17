use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use media_reels::{
    DownloadCategory, DownloadStatus, MediaDownloadRequest, MediaDownloader, MediaStage,
    MediaToolConfig, QualityPreset, Storage,
};
use tempfile::TempDir;
use tokio_util::sync::CancellationToken;

fn compile_mock_ytdlp(dir: &Path) -> PathBuf {
    let src_path = dir.join("mock_ytdlp.rs");
    let exe_path = dir.join(if cfg!(windows) {
        "mock_ytdlp.exe"
    } else {
        "mock_ytdlp"
    });

    let src = r##"
use std::io::Write;
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().collect();

    if args.iter().any(|a| a == "--dump-single-json") {
        println!("{}", r#"{
            "id": "reel_99",
            "title": "Amazing Science Reel",
            "uploader": "ScienceLab",
            "duration": 24.0,
            "thumbnail": "https://cdn.example/reel_99.jpg",
            "webpage_url": "https://example.com/reel/99",
            "extractor": "Instagram",
            "formats": [
                {"format_id": "720p", "ext": "mp4", "height": 720, "filesize": 1000000, "vcodec": "avc1", "acodec": "mp4a"},
                {"format_id": "1080p", "ext": "mp4", "height": 1080, "filesize": 2500000, "vcodec": "avc1", "acodec": "none"}
            ]
        }"#);
        return;
    }

    if args.iter().any(|a| a.contains("slow")) {
        println!("RUSTIDM_PROG|250|1000|1000|100.0|7|25.0%");
        let _ = std::io::stdout().flush();
        std::thread::sleep(std::time::Duration::from_secs(10));
        return;
    }

    let out_template = args
        .windows(2)
        .find(|w| w[0] == "-o")
        .map(|w| PathBuf::from(&w[1]))
        .expect("missing -o");
    let out_dir = out_template.parent().expect("missing parent dir");
    std::fs::create_dir_all(out_dir).unwrap();
    let final_file = out_dir.join("reel_99.mp4");
    std::fs::write(&final_file, b"fake-mp4-data").unwrap();

    println!("RUSTIDM_PROG|500|1000|1000|250.0|2|50.0%");
    println!("RUSTIDM_PROG|1000|1000|1000|500.0|0|100.0%");
    println!("RUSTIDM_POST|started");
    println!("RUSTIDM_FINAL_PATH|{}", final_file.display());
}
"##;

    std::fs::write(&src_path, src).unwrap();
    let output = std::process::Command::new("rustc")
        .arg(&src_path)
        .arg("-o")
        .arg(&exe_path)
        .output()
        .expect("failed to invoke rustc for mock_ytdlp");
    assert!(
        output.status.success(),
        "rustc failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    exe_path
}

#[tokio::test]
async fn test_probe_and_download_with_mock_ytdlp() {
    let tmp = TempDir::new().unwrap();
    let out_dir = tmp.path().join("reels");
    let mock_exe = compile_mock_ytdlp(tmp.path());

    let storage = Arc::new(Storage::open_in_memory().unwrap());
    let downloader = MediaDownloader::with_config(
        Arc::clone(&storage),
        MediaToolConfig {
            ytdlp_path: mock_exe,
            ffmpeg_path: None,
        },
    );

    let info = downloader
        .probe("https://example.com/reel/99")
        .await
        .unwrap();
    assert_eq!(info.title, "Amazing Science Reel");
    assert_eq!(info.formats.len(), 2);
    assert_eq!(info.formats[0].format_id, "1080p");

    let mut rx = downloader.subscribe();
    let req = MediaDownloadRequest::new_reel(
        "https://example.com/reel/99",
        &out_dir,
        QualityPreset::BestMp4,
    );

    let record = downloader
        .download(req, CancellationToken::new())
        .await
        .unwrap();

    let expected_file = out_dir.join("reel_99.mp4");
    assert_eq!(record.status, DownloadStatus::Completed);
    assert_eq!(record.category, DownloadCategory::Reel);
    assert_eq!(record.filename, "reel_99.mp4");
    assert_eq!(record.save_path, expected_file.to_string_lossy());
    assert_eq!(record.downloaded_bytes, b"fake-mp4-data".len() as u64);

    let saved = storage.get_download(&record.id).unwrap().unwrap();
    assert_eq!(saved.status, DownloadStatus::Completed);

    let mut saw_downloading = false;
    let mut saw_postprocess = false;
    let mut saw_completed = false;
    while let Ok(ev) = rx.try_recv() {
        if ev.download_id == record.id {
            match ev.stage {
                MediaStage::Downloading => saw_downloading = true,
                MediaStage::PostProcessing => saw_postprocess = true,
                MediaStage::Completed => saw_completed = true,
                _ => {}
            }
        }
    }
    assert!(saw_downloading);
    assert!(saw_postprocess);
    assert!(saw_completed);
}

#[tokio::test]
async fn test_cancel_download_marks_paused() {
    let tmp = TempDir::new().unwrap();
    let out_dir = tmp.path().join("reels");
    let mock_exe = compile_mock_ytdlp(tmp.path());

    let storage = Arc::new(Storage::open_in_memory().unwrap());
    let downloader = Arc::new(MediaDownloader::with_config(
        Arc::clone(&storage),
        MediaToolConfig {
            ytdlp_path: mock_exe,
            ffmpeg_path: None,
        },
    ));

    let mut rx = downloader.subscribe();
    let cancel = CancellationToken::new();
    let cancel_clone = cancel.clone();
    let dl_clone = Arc::clone(&downloader);

    let req = MediaDownloadRequest::new_reel(
        "https://example.com/reel/slow",
        &out_dir,
        QualityPreset::Height720,
    );

    let handle = tokio::spawn(async move { dl_clone.download(req, cancel_clone).await });

    let timeout = tokio::time::sleep(Duration::from_secs(10));
    tokio::pin!(timeout);
    loop {
        tokio::select! {
            _ = &mut timeout => panic!("timed out waiting for mock media progress"),
            ev = rx.recv() => {
                if let Ok(progress) = ev {
                    if progress.stage == MediaStage::Downloading && progress.downloaded_bytes > 0 {
                        cancel.cancel();
                        break;
                    }
                }
            }
        }
    }

    let record = handle.await.unwrap().unwrap();
    assert_eq!(record.status, DownloadStatus::Paused);
    assert_eq!(record.downloaded_bytes, 250);

    let saved = storage.get_download(&record.id).unwrap().unwrap();
    assert_eq!(saved.status, DownloadStatus::Paused);
}

#[tokio::test]
async fn test_real_tools_version_check() {
    let storage = Arc::new(Storage::open_in_memory().unwrap());
    let downloader = MediaDownloader::new(storage);
    let (ytdlp_ver, ffmpeg_ver) = downloader.check_tools().await.unwrap();
    assert!(!ytdlp_ver.is_empty());
    assert!(ffmpeg_ver.to_ascii_lowercase().contains("ffmpeg"));
}
