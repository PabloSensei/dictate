//! Embedded TinyASR pack list: file names, download checksums and language choice.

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

#[cfg(windows)]
pub fn download_hint(language: &str) -> String {
    format!("{} -TinyAsr {language}", crate::download::script_path())
}

#[cfg(not(windows))]
pub fn download_hint(language: &str) -> String {
    format!("{} --tinyasr {language}", crate::download::script_path())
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
            Self::MissingPack { lang, path } => format!(
                "{}\n{}\n{}",
                i18n::fill(t(T::TinyAsrPackMissing), &[("lang", lang), ("path", &path.display().to_string())]),
                t(T::DownloadCommand),
                download_hint(lang)
            ),
        }
    }
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message())
    }
}

/// Checks that the selected recognizer can start: TinyASR needs a fixed language
/// and its pack in `tinyasr_dir`. Whisper always passes.
pub fn validate(backend: Backend, language: &str, tinyasr_dir: &Path) -> Result<(), Problem> {
    if backend != Backend::TinyAsr {
        return Ok(());
    }
    let lang = language.trim();
    if lang.is_empty() || lang.eq_ignore_ascii_case("auto") {
        return Err(Problem::AutoLanguage);
    }
    let cands = candidates(lang);
    if cands.is_empty() {
        return Err(Problem::Unsupported { lang: lang.to_string() });
    }
    if !cands.iter().any(|p| tinyasr_dir.join(p.name).is_file()) {
        return Err(Problem::MissingPack { lang: lang.to_string(), path: tinyasr_dir.join(cands[0].name) });
    }
    let vad = file("silero_vad.onnx").map_or("silero_vad.onnx", |p| p.name);
    let vad_path = tinyasr_dir.join(vad);
    if !vad_path.is_file() {
        return Err(Problem::MissingPack { lang: lang.to_string(), path: vad_path });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(lines > 30 && file("silero_vad.onnx").is_some());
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
    fn validation() {
        let empty = std::env::temp_dir().join(format!("dictate-packs-test-empty-{}", std::process::id()));
        assert_eq!(validate(Backend::TinyAsr, "auto", &empty), Err(Problem::AutoLanguage));
        assert_eq!(validate(Backend::TinyAsr, "xx", &empty), Err(Problem::Unsupported { lang: "xx".into() }));
        assert_eq!(
            validate(Backend::TinyAsr, "ru", &empty),
            Err(Problem::MissingPack { lang: "ru".into(), path: empty.join("en-ru-uk.tzf") })
        );
        assert!(validate(Backend::Whisper, "auto", &empty).is_ok());

        let dir = std::env::temp_dir().join(format!("dictate-packs-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("en-ru-uk.tzf"), b"x").unwrap();
        let vad_missing = Problem::MissingPack { lang: "ru-RU".into(), path: dir.join("silero_vad.onnx") };
        assert_eq!(validate(Backend::TinyAsr, "ru-RU", &dir), Err(vad_missing));
        std::fs::write(dir.join("silero_vad.onnx"), b"x").unwrap();
        assert!(validate(Backend::TinyAsr, "ru-RU", &dir).is_ok());
        assert!(validate(Backend::TinyAsr, "en", &dir).is_ok());
        // Another installed pack covers bn when the preferred bn.tzf is absent.
        std::fs::write(dir.join("gu-bn-pa-si-or-as.tzf"), b"x").unwrap();
        assert!(validate(Backend::TinyAsr, "bn", &dir).is_ok());
        assert!(validate(Backend::TinyAsr, "fr", &dir).is_err());
        let msg = Problem::MissingPack { lang: "ru".into(), path: dir.join("en-ru-uk.tzf") }.message();
        assert!(msg.contains("ru") && msg.contains(t(T::DownloadCommand)) && msg.contains(&download_hint("ru")));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
