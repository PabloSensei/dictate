//! Where the model download script is, and the system curl helper shared by updates
//! and model downloads.

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

#[cfg(windows)]
pub fn script_path() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|d| d.join("download-models.cmd")))
        .filter(|p| p.exists())
        .map(|p| format!("\"{}\"", p.display()))
        .unwrap_or_else(|| "download-models.cmd".into())
}

#[cfg(target_os = "macos")]
pub fn script_path() -> String {
    "\"/Applications/Dictate.app/Contents/Resources/download-models.sh\"".into()
}

#[cfg(all(unix, not(target_os = "macos")))]
pub fn script_path() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|d| d.join("download-models.sh")))
        .filter(|p| p.exists())
        .map(|p| format!("\"{}\"", p.display()))
        .unwrap_or_else(|| "./download-models.sh".into())
}

pub(crate) fn curl() -> Command {
    let mut c = Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
    c.stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

/// Content-Length of a URL, if the server gives one (for download progress).
pub fn content_length(url: &str) -> Option<u64> {
    let out = curl().args(["-fsSIL", "--max-time", "20"]).arg(url).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines()
        .filter_map(|l| {
            let (k, v) = l.split_once(':')?;
            k.trim().eq_ignore_ascii_case("content-length").then(|| v.trim().parse::<u64>().ok())?
        })
        .next_back()
}

/// Downloads `url` to `dest` with curl, reporting 0..=100.
pub fn fetch(
    url: &str,
    dest: &Path,
    total: Option<u64>,
    max_time: Option<&str>,
    progress: &dyn Fn(u32),
) -> Result<(), String> {
    let mut c = curl();
    c.args(["-fsSL", "--retry", "3", "--connect-timeout", "20"]);
    if let Some(m) = max_time {
        c.args(["--max-time", m]);
    }
    let mut child = c
        .arg("-o")
        .arg(dest)
        .arg(url)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("can't run curl: {e}"))?;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() {
                    let mut err = String::new();
                    if let Some(mut s) = child.stderr.take() {
                        let _ = std::io::Read::read_to_string(&mut s, &mut err);
                    }
                    return Err(format!("download failed: {}", err.trim()));
                }
                break;
            }
            Ok(None) => {
                if let Some(t) = total.filter(|&t| t > 0) {
                    let got = std::fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
                    progress(((got * 100) / t).min(99) as u32);
                }
                std::thread::sleep(Duration::from_millis(400));
            }
            Err(e) => return Err(e.to_string()),
        }
    }
    progress(100);
    Ok(())
}
