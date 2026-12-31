//! Where the model download script is, as a command-friendly quoted path.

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
