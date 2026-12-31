//! Embedded TinyASR pack list: file names, download checksums, language choice and
//! native names.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::config::Backend;
use crate::i18n::{self, T, t};

const PACKS_TEXT: &str = include_str!("../tinyasr-packs.txt");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pack {
    pub name: &'static str,
    pub gz_sha: &'static str,
    pub sha: &'static str,
}

impl Pack {
    fn codes(&self) -> impl Iterator<Item = &'_ str> + '_ {
        self.name.strip_suffix(".tzf").unwrap_or(self.name).split('-')
    }
}

fn parse() -> Result<Vec<Pack>, String> {
    let mut out = Vec::new();
    for (i, raw) in PACKS_TEXT.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut p = line.split_whitespace();
        let (Some(name), Some(gz_sha), Some(sha), None) = (p.next(), p.next(), p.next(), p.next()) else {
            return Err(format!("tinyasr-packs.txt line {}: expected name, gz sha, sha", i + 1));
        };
        out.push(Pack { name, gz_sha, sha });
    }
    Ok(out)
}

fn packs() -> &'static [Pack] {
    static PACKS: OnceLock<Vec<Pack>> = OnceLock::new();
    PACKS.get_or_init(|| parse().expect("embedded tinyasr-packs.txt parses"))
}

pub fn file(name: &str) -> Option<&'static Pack> {
    packs().iter().find(|p| p.name == name)
}

/// The pinned URL base from the comment at the top of tinyasr-packs.txt (ending in `/models/`).
fn parse_base_url(text: &str) -> Option<&str> {
    text.lines().find_map(|line| {
        let line = line.trim().strip_prefix('#')?.trim();
        let url = line.split_whitespace().find(|w| w.starts_with("http"))?;
        url.strip_suffix("<name>.gz")
    })
}

fn base_url() -> &'static str {
    static URL: OnceLock<&'static str> = OnceLock::new();
    URL.get_or_init(|| parse_base_url(PACKS_TEXT).expect("tinyasr-packs.txt has the URL"))
}

pub fn download_url(name: &str) -> String {
    format!("{}{name}.gz", base_url())
}

fn norm_language(language: &str) -> Option<String> {
    let base = language.trim().split(['-', '_']).next().unwrap_or("").to_ascii_lowercase();
    if base.is_empty() || base == "auto" {
        return None;
    }
    Some(if matches!(base.as_str(), "nb" | "nn") { "no".to_string() } else { base })
}

/// Packs that cover `language`, preferred first (English prefers en-ru-uk).
pub fn candidates(language: &str) -> Vec<&'static Pack> {
    let Some(want) = norm_language(language) else {
        return Vec::new();
    };
    let mut v: Vec<&Pack> = packs().iter().filter(|p| p.codes().any(|c| c.eq_ignore_ascii_case(&want))).collect();
    if want == "en"
        && let Some(i) = v.iter().position(|p| p.name == "en-ru-uk.tzf")
    {
        let p = v.remove(i);
        v.insert(0, p);
    }
    v
}

pub fn pack_for(language: &str) -> Option<&'static str> {
    candidates(language).first().map(|p| p.name)
}

/// Languages auto may detect: en, ru, the system and interface languages, and the
/// keyboard layouts — normalized, deduplicated and only those with a pack.
pub fn auto_languages(system: &str, ui: &str, keyboards: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |raw: &str| {
        if let Some(norm) = norm_language(raw)
            && pack_for(&norm).is_some()
            && !out.contains(&norm)
        {
            out.push(norm);
        }
    };
    add("en");
    add("ru");
    add(system);
    add(ui);
    for k in keyboards {
        add(k);
    }
    out
}

/// Files a language needs: always the VAD; a fixed language gets its pack; auto gets
/// tinylid plus the packs of `auto_languages` (at most 4, en-ru-uk first).
pub fn needed_for(language: &str, system_language: &str, ui_language: &str, keyboards: &[&str]) -> Vec<&'static str> {
    let mut v = vec!["silero_vad.onnx"];
    let lang = language.trim();
    if lang.is_empty() || lang.eq_ignore_ascii_case("auto") {
        v.push("tinylid.bin");
        let mut packs: Vec<&'static str> = Vec::new();
        for l in auto_languages(system_language, ui_language, keyboards) {
            if let Some(p) = pack_for(&l)
                && !packs.contains(&p)
            {
                packs.push(p);
            }
        }
        if let Some(i) = packs.iter().position(|p| *p == "en-ru-uk.tzf") {
            let p = packs.remove(i);
            packs.insert(0, p);
        }
        packs.truncate(4);
        v.extend(packs);
    } else if let Some(p) = pack_for(lang) {
        v.push(p);
    }
    v
}

/// Backwards-compatible two-argument form (no UI language or keyboard layouts).
pub fn needed(language: &str, system_language: &str) -> Vec<&'static str> {
    needed_for(language, system_language, "auto", &[])
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    AutoLanguage,
    Unsupported { lang: String },
    MissingPack { lang: String, path: PathBuf },
}

impl Problem {
    pub fn message(&self) -> String {
        match self {
            Self::AutoLanguage => t(T::TinyAsrAutoLang).to_string(),
            Self::Unsupported { lang } => i18n::fill(t(T::TinyAsrNoPack), &[("lang", lang)]),
            Self::MissingPack { lang, path } => i18n::fill(
                t(T::TinyAsrPackMissing),
                &[("lang", lang), ("path", &path.display().to_string())],
            ),
        }
    }
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message())
    }
}

/// Checks that a fixed speech language is covered by a pack. Auto and missing files
/// are fine: the app downloads what it needs.
pub fn validate(backend: Backend, language: &str, _tinyasr_dir: &Path) -> Result<(), Problem> {
    #[cfg(feature = "whisper")]
    if backend != Backend::TinyAsr {
        return Ok(());
    }
    #[cfg(not(feature = "whisper"))]
    let _ = backend;
    let lang = language.trim();
    if lang.is_empty() || lang.eq_ignore_ascii_case("auto") {
        return Ok(());
    }
    if candidates(lang).is_empty() {
        return Err(Problem::Unsupported { lang: lang.to_string() });
    }
    Ok(())
}

fn part_path(dest: &Path) -> PathBuf {
    let mut os = dest.as_os_str().to_os_string();
    os.push(".part");
    PathBuf::from(os)
}

/// Verifies the .gz checksum, unpacks next to `dest`, verifies the unpacked checksum
/// and moves it into place. On any failure no destination file is left behind.
pub fn install_gz(gz_path: &Path, dest: &Path, expected_gz: &str, expected_sha: &str) -> Result<(), String> {
    let got = crate::engine::sha256_file(gz_path)?;
    if got != expected_gz {
        return Err(format!("{}: .gz checksum mismatch (got {got}, expected {expected_gz})", gz_path.display()));
    }
    let part = part_path(dest);
    let res = (|| -> Result<(), String> {
        let mut input = std::fs::File::open(gz_path).map_err(|e| format!("{}: {e}", gz_path.display()))?;
        let mut decoder = flate2::read::GzDecoder::new(&mut input);
        let mut out = std::fs::File::create(&part).map_err(|e| format!("{}: {e}", part.display()))?;
        std::io::copy(&mut decoder, &mut out).map_err(|e| format!("{}: cannot unpack: {e}", gz_path.display()))?;
        drop(out);
        let got = crate::engine::sha256_file(&part)?;
        if got != expected_sha {
            return Err(format!("{}: checksum mismatch (got {got}, expected {expected_sha})", dest.display()));
        }
        std::fs::rename(&part, dest).map_err(|e| format!("{}: {e}", dest.display()))
    })();
    if res.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    res
}

fn bundled_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        #[cfg(target_os = "macos")]
        if let Some(contents) = dir.parent() {
            dirs.push(contents.join("Resources/models/tinyasr"));
        }
        dirs.push(dir.join("models/tinyasr"));
    }
    dirs
}

/// Copies a bundled file if its unpacked sha matches; via .part + rename.
pub fn copy_verified_file(src: &Path, dest: &Path, expected_sha: &str) -> Result<bool, String> {
    if !src.is_file() {
        return Ok(false);
    }
    let got = crate::engine::sha256_file(src)?;
    if got != expected_sha {
        return Ok(false);
    }
    let part = part_path(dest);
    if let Err(e) = std::fs::copy(src, &part) {
        let _ = std::fs::remove_file(&part);
        return Err(format!("{}: {e}", src.display()));
    }
    if let Err(e) = std::fs::rename(&part, dest) {
        let _ = std::fs::remove_file(&part);
        return Err(format!("{}: {e}", dest.display()));
    }
    Ok(true)
}

fn ensure_file(dir: &Path, name: &str, progress: &dyn Fn(u32)) -> Result<(), String> {
    let pack = file(name).ok_or_else(|| format!("{name}: not in tinyasr-packs.txt"))?;
    let dest = dir.join(name);
    if dest.is_file() {
        if crate::engine::sha256_file(&dest).is_ok_and(|s| s == pack.sha) {
            return Ok(());
        }
        let _ = std::fs::remove_file(&dest);
    }
    for bundled in bundled_dirs() {
        if copy_verified_file(&bundled.join(name), &dest, pack.sha)? {
            return Ok(());
        }
    }
    let gz = dir.join(format!("{name}.gz.part"));
    let _ = std::fs::remove_file(&gz);
    progress(0);
    let url = download_url(name);
    let total = crate::download::content_length(&url);
    if let Err(e) = crate::download::fetch(&url, &gz, total, Some("600"), progress) {
        let _ = std::fs::remove_file(&gz);
        return Err(format!("{name}: {e}"));
    }
    let res = install_gz(&gz, &dest, pack.gz_sha, pack.sha).map_err(|e| format!("{name}: {e}"));
    let _ = std::fs::remove_file(&gz);
    res?;
    progress(100);
    Ok(())
}

/// Downloads missing files for `language` into `dir`, creating it if absent.
/// For auto, packs other than en-ru-uk are optional when their download fails.
pub fn ensure(
    dir: &Path,
    language: &str,
    system_language: &str,
    ui_language: &str,
    keyboards: &[&str],
    progress: &dyn Fn(u32),
) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let lang = language.trim();
    let auto = lang.is_empty() || lang.eq_ignore_ascii_case("auto");
    let names = needed_for(language, system_language, ui_language, keyboards);
    for name in &names {
        if auto && name.ends_with(".tzf") && *name != "en-ru-uk.tzf" {
            continue;
        }
        ensure_file(dir, name, progress)?;
    }
    if auto {
        for name in &names {
            if name.ends_with(".tzf") && *name != "en-ru-uk.tzf" {
                let _ = ensure_file(dir, name, progress);
            }
        }
    }
    Ok(())
}

const NAMES: &[(&str, &str)] = &[
    ("af", "Afrikaans"),
    ("am", "አማርኛ"),
    ("ar", "العربية"),
    ("as", "অসমীয়া"),
    ("az", "Azərbaycan"),
    ("ba", "Башҡортса"),
    ("be", "Беларуская"),
    ("bg", "Български"),
    ("bn", "বাংলা"),
    ("bs", "Bosanski"),
    ("cs", "Čeština"),
    ("da", "Dansk"),
    ("de", "Deutsch"),
    ("el", "Ελληνικά"),
    ("en", "English"),
    ("es", "Español"),
    ("et", "Eesti"),
    ("fa", "فارسی"),
    ("fi", "Suomi"),
    ("fr", "Français"),
    ("gu", "ગુજરાતી"),
    ("he", "עברית"),
    ("hi", "हिन्दी"),
    ("hr", "Hrvatski"),
    ("hu", "Magyar"),
    ("hy", "Հայերեն"),
    ("id", "Bahasa Indonesia"),
    ("is", "Íslenska"),
    ("it", "Italiano"),
    ("ja", "日本語"),
    ("ka", "ქართული"),
    ("kk", "Қазақша"),
    ("km", "ខ្មែរ"),
    ("kn", "ಕನ್ನಡ"),
    ("ko", "한국어"),
    ("ku", "کوردی"),
    ("ky", "Кыргызча"),
    ("lo", "ລາວ"),
    ("lt", "Lietuvių"),
    ("lv", "Latviešu"),
    ("mk", "Македонски"),
    ("ml", "മലയാളം"),
    ("mn", "Монгол"),
    ("mr", "मराठी"),
    ("ms", "Bahasa Melayu"),
    ("my", "မြန်မာ"),
    ("nl", "Nederlands"),
    ("no", "Norsk"),
    ("or", "ଓଡ଼ିଆ"),
    ("pa", "ਪੰਜਾਬੀ"),
    ("pl", "Polski"),
    ("pt", "Português"),
    ("ro", "Română"),
    ("ru", "Русский"),
    ("si", "සිංහල"),
    ("sk", "Slovenčina"),
    ("sl", "Slovenščina"),
    ("sq", "Shqip"),
    ("sr", "Српски"),
    ("sv", "Svenska"),
    ("ta", "தமிழ்"),
    ("te", "తెలుగు"),
    ("tg", "Тоҷикӣ"),
    ("th", "ไทย"),
    ("tk", "Türkmençe"),
    ("tr", "Türkçe"),
    ("tt", "Татарча"),
    ("uk", "Українська"),
    ("ur", "اردو"),
    ("uz", "Oʻzbekcha"),
    ("vi", "Tiếng Việt"),
    ("yue", "粵語"),
    ("zh", "中文"),
];

pub fn native_name(code: &str) -> Option<&'static str> {
    NAMES.iter().find(|(c, _)| c.eq_ignore_ascii_case(code)).map(|(_, name)| *name)
}

pub fn languages() -> Vec<(&'static str, &'static str)> {
    let mut v = NAMES.to_vec();
    v.sort_by_key(|(_, name)| name.to_lowercase());
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::Compression;
    use flate2::write::GzEncoder;
    use sha2::{Digest, Sha256};
    use std::io::Write;

    fn hex(data: &[u8]) -> String {
        Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn every_line_parses_with_hex_sums() {
        let mut lines = 0;
        for (i, raw) in PACKS_TEXT.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            lines += 1;
            let p: Vec<&str> = line.split_whitespace().collect();
            assert_eq!(p.len(), 3, "line {}", i + 1);
            for sum in &p[1..] {
                assert!(sum.len() == 64 && sum.bytes().all(|b| b.is_ascii_hexdigit()), "line {}: {sum}", i + 1);
            }
        }
        assert_eq!(parse().unwrap().len(), lines);
        assert!(lines > 30 && file("silero_vad.onnx").is_some() && file("tinylid.bin").is_some());
    }

    #[test]
    fn url_from_header() {
        let base = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models/";
        assert_eq!(parse_base_url(PACKS_TEXT), Some(base));
        assert_eq!(download_url("ru.tzf"), format!("{base}ru.tzf.gz"));
    }

    #[test]
    fn pack_choices() {
        assert_eq!(pack_for("ru"), Some("en-ru-uk.tzf"));
        assert_eq!(pack_for("ru-RU"), Some("en-ru-uk.tzf"));
        assert_eq!(pack_for("UK"), Some("en-ru-uk.tzf"));
        assert_eq!(pack_for("en"), Some("en-ru-uk.tzf"));
        assert_eq!(pack_for("pl"), Some("pl-cs-sk.tzf"));
        assert_eq!(pack_for("be"), Some("be.tzf"));
        assert_eq!(pack_for("nb"), Some("nl-sv-no-da-is-af.tzf"));
        assert_eq!(pack_for("nn"), Some("nl-sv-no-da-is-af.tzf"));
        assert_eq!(pack_for("auto"), None);
        assert_eq!(pack_for("xx"), None);
    }

    #[test]
    fn needed_files() {
        assert_eq!(needed("ru", "fr"), vec!["silero_vad.onnx", "en-ru-uk.tzf"]);
        assert_eq!(needed("auto", "en"), vec!["silero_vad.onnx", "tinylid.bin", "en-ru-uk.tzf"]);
        assert_eq!(needed("auto", "ru-RU"), vec!["silero_vad.onnx", "tinylid.bin", "en-ru-uk.tzf"]);
        assert_eq!(needed("auto", "fr"), vec!["silero_vad.onnx", "tinylid.bin", "en-ru-uk.tzf", "fr-de.tzf"]);
        assert_eq!(
            needed("auto", "nb"),
            vec!["silero_vad.onnx", "tinylid.bin", "en-ru-uk.tzf", "nl-sv-no-da-is-af.tzf"]
        );
        assert_eq!(needed("xx", "en"), vec!["silero_vad.onnx"]);
        let many = ["fr", "de", "pl", "cs", "nl", "no", "it"];
        let n = needed_for("auto", "fr", "pl", &many);
        assert_eq!(n[0..3], ["silero_vad.onnx", "tinylid.bin", "en-ru-uk.tzf"]);
        assert!(n.len() - 3 <= 4);
    }

    #[test]
    fn auto_language_choices() {
        assert_eq!(auto_languages("ru-RU", "en", &["uk", "de-DE", "xx"]), vec!["en", "ru", "uk", "de"]);
        assert_eq!(auto_languages("fr", "pl", &["nb"]), vec!["en", "ru", "fr", "pl", "no"]);
        assert_eq!(auto_languages("xx", "auto", &[]), vec!["en", "ru"]);
    }

    #[test]
    fn validation() {
        let empty = std::env::temp_dir().join(format!("dictate-packs-test-empty-{}", std::process::id()));
        assert!(validate(Backend::TinyAsr, "auto", &empty).is_ok());
        assert!(validate(Backend::TinyAsr, "ru", &empty).is_ok());
        assert_eq!(validate(Backend::TinyAsr, "xx", &empty), Err(Problem::Unsupported { lang: "xx".into() }));
        assert!(validate(Backend::Whisper, "auto", &empty).is_ok());
        let msg = Problem::MissingPack { lang: "ru".into(), path: empty.join("en-ru-uk.tzf") }.message();
        assert!(msg.contains("ru") && msg.contains("en-ru-uk.tzf"));
    }

    #[test]
    fn bundled_copy_checks_and_renames() {
        let dir = std::env::temp_dir().join(format!("dictate-packs-bundle-{}", std::process::id()));
        let bundled = dir.join("bundled");
        let target = dir.join("target");
        std::fs::create_dir_all(&bundled).unwrap();
        std::fs::create_dir_all(&target).unwrap();
        let data = b"bundled tinyasr";
        std::fs::write(bundled.join("x.tzf"), data).unwrap();
        let dest = target.join("x.tzf");
        assert!(copy_verified_file(&bundled.join("x.tzf"), &dest, &hex(data)).unwrap());
        assert_eq!(std::fs::read(&dest).unwrap(), data.as_slice());
        assert!(!target.join("x.tzf.part").exists());

        let bad = target.join("bad.tzf");
        let wrong = "0".repeat(64);
        assert!(!copy_verified_file(&bundled.join("x.tzf"), &bad, &wrong).unwrap());
        assert!(!bad.exists() && !target.join("bad.tzf.part").exists());
        assert!(!copy_verified_file(&bundled.join("missing.tzf"), &bad, &hex(data)).unwrap());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn unpack_and_checksums() {
        let data = b"hello tinyasr\n";
        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        enc.write_all(data).unwrap();
        let gz = enc.finish().unwrap();
        let dir = std::env::temp_dir().join(format!("dictate-packs-gz-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let gzpath = dir.join("x.bin.gz.part");
        std::fs::write(&gzpath, &gz).unwrap();
        let dest = dir.join("x.bin");
        install_gz(&gzpath, &dest, &hex(&gz), &hex(data)).unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), data.as_slice());

        let wrong = "0".repeat(64);
        let bad_sha_dest = dir.join("bad-sha.bin");
        assert!(install_gz(&gzpath, &bad_sha_dest, &hex(&gz), &wrong).is_err());
        assert!(!bad_sha_dest.exists() && !dir.join("bad-sha.bin.part").exists());

        let bad_gz_dest = dir.join("bad-gz.bin");
        assert!(install_gz(&gzpath, &bad_gz_dest, &wrong, &hex(data)).is_err());
        assert!(!bad_gz_dest.exists() && !dir.join("bad-gz.bin.part").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn language_names() {
        for p in packs().iter().filter(|p| p.name.ends_with(".tzf")) {
            for code in p.codes() {
                assert!(native_name(code).is_some(), "no native name for {code}");
            }
        }
        let v = languages();
        assert!(v.len() >= 70);
        for w in v.windows(2) {
            assert!(w[0].1.to_lowercase() <= w[1].1.to_lowercase(), "{} before {}", w[0].1, w[1].1);
        }
    }
}
