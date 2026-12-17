use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use tokio::process::Command;

const CREATE_NO_WINDOW: u32 = 0x08000000;

fn find_filee_cli_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        let mut candidates: Vec<PathBuf> = vec![
            PathBuf::from(r"C:\Program Files\Filee\cli"),
            PathBuf::from(r"C:\Program Files (x86)\Filee\cli"),
        ];
        if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
            let base = PathBuf::from(local_app_data);
            candidates.push(base.join("Programs").join("Filee").join("cli"));
            candidates.push(base.join("Filee").join("cli"));
        }
        if let Ok(user_profile) = std::env::var("USERPROFILE") {
            candidates.push(PathBuf::from(user_profile).join(".local").join("bin"));
        }
        for dir in candidates {
            if dir.join("filee.cmd").is_file() || dir.join("filee.exe").is_file() {
                return Some(dir);
            }
        }
    }
    None
}

fn build_filee_command() -> Command {
    #[cfg(target_os = "windows")]
    {
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", "filee"]);
        cmd.creation_flags(CREATE_NO_WINDOW);
        if let Some(dir) = find_filee_cli_dir() {
            let existing = std::env::var("PATH").unwrap_or_default();
            let combined = if existing.is_empty() {
                dir.display().to_string()
            } else {
                format!("{};{}", dir.display(), existing)
            };
            cmd.env("PATH", combined);
        }
        cmd
    }
    #[cfg(not(target_os = "windows"))]
    {
        Command::new("filee")
    }
}

/// Checks whether `filee` CLI is installed and returns its version string.
pub async fn check_filee_version() -> Option<String> {
    let mut cmd = build_filee_command();
    cmd.arg("version")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let output = cmd.output().await.ok()?;
    if !output.status.success() {
        return None;
    }
    let line = String::from_utf8_lossy(&output.stdout)
        .lines()
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    if line.is_empty() {
        None
    } else {
        Some(line)
    }
}

/// Parses the output of `filee formats <ext>`, extracting built-in target formats
/// while excluding lines starting with `With optional engines:`.
pub fn parse_formats_output(stdout: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut in_builtin_section = false;

    for raw_line in stdout.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if line.to_ascii_lowercase().starts_with("with optional engines:") {
            break;
        }
        if let Some(idx) = line.find("converts to:") {
            in_builtin_section = true;
            let rest = &line[idx + "converts to:".len()..];
            collect_tokens(rest, &mut seen, &mut out);
            continue;
        }
        if in_builtin_section {
            collect_tokens(line, &mut seen, &mut out);
        }
    }

    out
}

fn collect_tokens(segment: &str, seen: &mut HashSet<String>, out: &mut Vec<String>) {
    for part in segment.split(',') {
        let clean = part.trim().to_ascii_lowercase();
        if !clean.is_empty()
            && clean.chars().all(|c| c.is_ascii_alphanumeric())
            && seen.insert(clean.clone())
        {
            out.push(clean);
        }
    }
}

/// Queries `filee formats <ext>` for supported conversion targets of `ext`.
pub async fn get_filee_formats(ext: &str) -> Result<Vec<String>, String> {
    let clean_ext = ext.trim().trim_start_matches('.').to_ascii_lowercase();
    if clean_ext.is_empty() || !clean_ext.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err("Invalid source file extension".to_string());
    }

    let mut cmd = build_filee_command();
    cmd.args(["formats", &clean_ext])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let output = cmd.output().await.map_err(|e| e.to_string())?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("filee formats failed for .{clean_ext}")
        } else {
            stderr
        });
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(parse_formats_output(&stdout))
}

/// Converts `input_path` to `target_format` via `filee convert`, returning the output path.
pub async fn convert_with_filee(
    input_path: &str,
    target_format: &str,
    quality: Option<u8>,
) -> Result<String, String> {
    let input = Path::new(input_path);
    if !input.is_file() {
        return Err(format!("Input file not found: {input_path}"));
    }

    let clean_fmt = target_format
        .trim()
        .trim_start_matches('.')
        .to_ascii_lowercase();
    if clean_fmt.is_empty() || !clean_fmt.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err("Invalid target format".to_string());
    }

    let mut cmd = build_filee_command();
    cmd.arg("convert")
        .arg(input)
        .arg("--to")
        .arg(&clean_fmt);

    if let Some(q) = quality {
        cmd.arg("--quality").arg(q.clamp(1, 100).to_string());
    }

    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());

    let output = cmd.output().await.map_err(|e| e.to_string())?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        return Err(if !stderr.is_empty() { stderr } else { stdout });
    }

    let expected_out = input.with_extension(&clean_fmt);
    Ok(expected_out.to_string_lossy().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_formats_output() {
        let sample = "\
MP4 (mp4, mpg4) converts to:
  png, jpg, webp, gif, pdf, mp3, m4a, wav, mkv
With optional engines: svg (libreoffice), eps (ghostscript)
";
        let formats = parse_formats_output(sample);
        assert_eq!(
            formats,
            vec!["png", "jpg", "webp", "gif", "pdf", "mp3", "m4a", "wav", "mkv"]
        );
    }
}
