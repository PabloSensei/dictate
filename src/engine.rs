//! Recognizer wrapper: TinyASR (always) and whisper.cpp (with the `whisper` feature),
//! with model integrity checks and transcription.

use std::io::Read;
use std::path::Path;
use std::time::Instant;

use sha2::{Digest, Sha256};

use crate::audio::SAMPLE_RATE;
use crate::config::{Backend, Config};
use crate::replace::{self, Rule};
use crate::tinyasr_packs;

const SR: usize = SAMPLE_RATE as usize;
/// Whisper sees audio in 30 s windows; staying inside one avoids a junk tail window.
const WINDOW: usize = 30 * SR;

enum Recognizer {
    #[cfg(feature = "whisper")]
    Whisper(Box<crate::whisper::Whisper>),
    TinyAsr(Box<TinyAsr>),
}

pub struct Engine {
    recognizer: Recognizer,
    prompt: String,
    replace: Vec<Rule>,
    beam_size: i32,
}

pub struct Transcript {
    pub text: String,
    pub audio_s: f32,
    pub infer_ms: u128,
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut f = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf).map_err(|e| format!("{}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

pub(crate) fn check_file(path: &Path, sha: Option<&String>, what: &str) -> Result<String, String> {
    if !path.is_file() {
        return Err(format!("{what} not found: {}\nRun download-models.cmd or fix the path in dictate.ini.", path.display()));
    }
    if let Some(expected) = sha {
        let got = sha256_file(path)?;
        if &got != expected {
            return Err(format!("{what} checksum mismatch: {}\nexpected {expected}\ngot      {got}", path.display()));
        }
    }
    path.to_str().map(str::to_owned).ok_or_else(|| format!("path is not valid UTF-8: {}", path.display()))
}

/// Finds the pack language matching `lang` by the part before `-` or `_`.
fn match_tinyasr_lang<'a>(langs: &'a [String], lang: &str) -> Option<&'a str> {
    let want = lang.trim().split(['-', '_']).next().unwrap_or("");
    if want.is_empty() {
        return None;
    }
    langs
        .iter()
        .map(String::as_str)
        .find(|c| c.split(['-', '_']).next().is_some_and(|b| b.eq_ignore_ascii_case(want)))
}

struct LoadedPack {
    models: Box<tinyasr::Models>,
    langs: Vec<String>,
}

struct TinyAsr {
    packs: Vec<LoadedPack>,
    lid: Option<tinyasr::lid::Model>,
    candidates: Vec<String>,
    fixed: Option<(usize, String)>,
    preview_choice: Option<(usize, String)>,
}

fn load_pack(path: &str, vad: &str, cfg: &Config) -> Result<LoadedPack, String> {
    let mut models = tinyasr::Models::load_file(path, vad).map_err(|e| format!("loading the TinyASR model: {e}"))?;
    models.set_threads(usable_threads(cfg.threads) as usize);
    let langs = models.langs().iter().map(|s| s.to_string()).collect();
    Ok(LoadedPack { models: Box::new(models), langs })
}

fn load_lid(path: &Path, vad_path: &Path, threads: i32) -> Result<tinyasr::lid::Model, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let vad = std::fs::read(vad_path).map_err(|e| format!("{}: {e}", vad_path.display()))?;
    let mut lid = tinyasr::lid::Model::from_bytes(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    lid.set_vad(&vad).map_err(|e| format!("{}: {e}", path.display()))?;
    lid.set_threads(threads as usize);
    Ok(lid)
}

fn auto_candidates(packs: &[LoadedPack], wanted: &[String]) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for lang in wanted {
        for p in packs {
            if let Some(found) = match_tinyasr_lang(&p.langs, lang) {
                if !v.iter().any(|c| c.eq_ignore_ascii_case(found)) {
                    v.push(found.to_string());
                }
                break;
            }
        }
    }
    v
}

impl TinyAsr {
    fn load(cfg: &Config) -> Result<Self, String> {
        let lang = cfg.language.trim();
        let auto = lang.is_empty() || lang.eq_ignore_ascii_case("auto");
        if !auto {
            tinyasr_packs::validate(Backend::TinyAsr, lang, &cfg.tinyasr_dir).map_err(|p| p.message())?;
        }
        if let Some(file) = &cfg.tinyasr_file {
            let model = check_file(file, None, "TinyASR model")?;
            let vad_path = file.with_file_name("silero_vad.onnx");
            let vad = check_file(&vad_path, None, "TinyASR VAD model")?;
            let pack = load_pack(&model, &vad, cfg)?;
            if auto {
                let in_dir = cfg.tinyasr_dir.join("tinylid.bin");
                let lid_path = if in_dir.is_file() { in_dir } else { file.with_file_name("tinylid.bin") };
                let lid = load_lid(&lid_path, Path::new(&vad), usable_threads(cfg.threads))?;
                let kb = crate::i18n::keyboard_codes();
                let kb_refs: Vec<&str> = kb.iter().map(String::as_str).collect();
                let wanted = tinyasr_packs::auto_languages(&crate::i18n::system_code(), crate::i18n::get().code(), &kb_refs);
                let candidates = auto_candidates(std::slice::from_ref(&pack), &wanted);
                return Ok(Self {
                    packs: vec![pack],
                    lid: Some(lid),
                    candidates,
                    fixed: None,
                    preview_choice: None,
                });
            }
            let Some(code) = match_tinyasr_lang(&pack.langs, lang) else {
                return Err(format!(
                    "TinyASR: the pack has no language for `language = {lang}`; it has: {}. Set `language` in Settings > Recognition or dictate.ini to one of them.",
                    pack.langs.join(", ")
                ));
            };
            let code = code.to_string();
            return Ok(Self { packs: vec![pack], lid: None, candidates: Vec::new(), fixed: Some((0, code)), preview_choice: None });
        }

        let dir = &cfg.tinyasr_dir;
        let vad_pack = tinyasr_packs::file("silero_vad.onnx").ok_or_else(|| "tinyasr-packs.txt has no silero_vad.onnx".to_string())?;
        let vad_sha = vad_pack.sha.to_string();
        let vad = check_file(&dir.join(vad_pack.name), Some(&vad_sha), "TinyASR VAD model")?;

        if auto {
            let system = crate::i18n::system_code();
            let ui = crate::i18n::get().code();
            let kb = crate::i18n::keyboard_codes();
            let kb_refs: Vec<&str> = kb.iter().map(String::as_str).collect();
            let mut packs = Vec::new();
            for name in tinyasr_packs::needed_for("auto", &system, ui, &kb_refs) {
                if !name.ends_with(".tzf") || !dir.join(name).is_file() {
                    continue;
                }
                let Some(entry) = tinyasr_packs::file(name) else {
                    return Err(format!("{name}: not in tinyasr-packs.txt"));
                };
                let sha = entry.sha.to_string();
                let path = check_file(&dir.join(name), Some(&sha), "TinyASR model")?;
                packs.push(load_pack(&path, &vad, cfg)?);
            }
            if packs.is_empty() {
                let name = tinyasr_packs::pack_for("en").unwrap_or("en-ru-uk.tzf");
                return Err(tinyasr_packs::Problem::MissingPack { lang: "en".into(), path: dir.join(name) }.message());
            }
            let lid_pack = tinyasr_packs::file("tinylid.bin").ok_or_else(|| "tinyasr-packs.txt has no tinylid.bin".to_string())?;
            let lid_sha = lid_pack.sha.to_string();
            let lid_path = check_file(&dir.join(lid_pack.name), Some(&lid_sha), "TinyASR language model")?;
            let lid = load_lid(Path::new(&lid_path), Path::new(&vad), usable_threads(cfg.threads))?;
            let wanted = tinyasr_packs::auto_languages(&system, ui, &kb_refs);
            let candidates = auto_candidates(&packs, &wanted);
            return Ok(Self { packs, lid: Some(lid), candidates, fixed: None, preview_choice: None });
        }

        let cands = tinyasr_packs::candidates(lang);
        let Some(pack) = cands.iter().copied().find(|p| dir.join(p.name).is_file()) else {
            let path = cands.first().map_or_else(|| dir.join("en-ru-uk.tzf"), |p| dir.join(p.name));
            return Err(tinyasr_packs::Problem::MissingPack { lang: lang.to_string(), path }.message());
        };
        let model_sha = pack.sha.to_string();
        let model = check_file(&dir.join(pack.name), Some(&model_sha), "TinyASR model")?;
        let packed = load_pack(&model, &vad, cfg)?;
        let Some(code) = match_tinyasr_lang(&packed.langs, lang) else {
            return Err(format!(
                "TinyASR: the pack has no language for `language = {lang}`; it has: {}. Set `language` in Settings > Recognition or dictate.ini to one of them.",
                packed.langs.join(", ")
            ));
        };
        let code = code.to_string();
        Ok(Self { packs: vec![packed], lid: None, candidates: Vec::new(), fixed: Some((0, code)), preview_choice: None })
    }

    fn end_utterance(&mut self) {
        self.preview_choice = None;
    }

    fn find_lang(&self, code: &str) -> Option<(usize, String)> {
        for (i, p) in self.packs.iter().enumerate() {
            if let Some(found) = match_tinyasr_lang(&p.langs, code) {
                return Some((i, found.to_string()));
            }
        }
        None
    }

    fn first_lang(&self) -> (usize, String) {
        for (i, p) in self.packs.iter().enumerate() {
            if let Some(l) = p.langs.first() {
                return (i, l.clone());
            }
        }
        (0, String::new())
    }

    fn detect_lid(&self, pcm: &[f32]) -> Option<(usize, String)> {
        if let Some(fixed) = &self.fixed {
            return Some(fixed.clone());
        }
        if self.candidates.is_empty() {
            return None;
        }
        if let Some(lid) = &self.lid {
            let cands: Vec<&str> = self.candidates.iter().map(String::as_str).collect();
            if let Some((code, _p)) = lid.detect(pcm, &cands) {
                return self.find_lang(&code);
            }
        }
        None
    }

    fn detect(&self, pcm: &[f32]) -> (usize, String) {
        self.detect_lid(pcm).unwrap_or_else(|| self.first_lang())
    }

    fn run_choice(&self, choice: &(usize, String), pcm: &[f32], beam: usize, context: Option<&str>) -> Result<String, String> {
        let Some(pack) = self.packs.get(choice.0) else {
            return Err("TinyASR pack not loaded".into());
        };
        let mut tr = tinyasr::Transcription::new(pack.models.as_ref(), &choice.1, beam)
            .map_err(|e| format!("recognition: {e}"))?;
        if let Some(prompt) = context
            && !prompt.is_empty()
            && std::env::var_os("DICTATE_TINYASR_NO_CONTEXT").is_none()
        {
            tr.set_context(&[(prompt, 1.0)], 0.0);
        }
        tr.push(pcm);
        tr.finish();
        let mut out = String::new();
        for words in tr {
            for w in words {
                if w.text == "\n" || w.text == "\n\n" {
                    continue;
                }
                if !w.join && !out.is_empty() {
                    out.push(' ');
                }
                out.push_str(&w.text);
            }
        }
        Ok(out)
    }

    fn transcribe(&mut self, pcm: &[f32], beam: usize, context: Option<&str>) -> Result<String, String> {
        let choice = self.detect(pcm);
        self.preview_choice = None;
        self.run_choice(&choice, pcm, beam, context)
    }

    fn preview(&mut self, pcm: &[f32]) -> Result<String, String> {
        if self.preview_choice.is_none()
            && let Some(choice) = self.detect_lid(pcm)
        {
            self.preview_choice = Some(choice);
        }
        let choice = self.preview_choice.clone().unwrap_or_else(|| self.detect(pcm));
        self.run_choice(&choice, pcm, 1, None)
    }
}

impl Engine {
    pub fn load(cfg: &Config) -> Result<Self, String> {
        #[cfg(feature = "whisper")]
        let recognizer = match cfg.backend {
            Backend::Whisper => Recognizer::Whisper(Box::new(crate::whisper::Whisper::load(cfg)?)),
            Backend::TinyAsr => Recognizer::TinyAsr(Box::new(TinyAsr::load(cfg)?)),
        };
        #[cfg(not(feature = "whisper"))]
        let recognizer = {
            let _ = cfg.backend;
            Recognizer::TinyAsr(Box::new(TinyAsr::load(cfg)?))
        };
        let engine = Self {
            recognizer,
            prompt: cfg.prompt.clone(),
            replace: cfg.replace.clone(),
            beam_size: cfg.beam_size,
        };
        // Warm-up so the first real Whisper phrase doesn't pay for CUDA kernel/graph setup.
        #[cfg(feature = "whisper")]
        let engine = {
            let mut engine = engine;
            if matches!(engine.recognizer, Recognizer::Whisper(_)) {
                let _ = engine.run(&vec![0.0f32; SR]);
            }
            engine
        };
        Ok(engine)
    }

    pub fn backend_label(&self) -> &'static str {
        #[cfg(feature = "whisper")]
        if matches!(self.recognizer, Recognizer::Whisper(_)) {
            return "whisper";
        }
        "tinyasr"
    }

    #[cfg(feature = "whisper")]
    fn end_utterance(&mut self) {
        if let Recognizer::TinyAsr(t) = &mut self.recognizer {
            t.end_utterance();
        }
    }

    #[cfg(not(feature = "whisper"))]
    fn end_utterance(&mut self) {
        let Recognizer::TinyAsr(t) = &mut self.recognizer;
        t.end_utterance();
    }

    /// Returns None when there is no speech (silence, noise, a too-short tap).
    pub fn transcribe(&mut self, pcm: &[f32]) -> Result<Option<Transcript>, String> {
        let audio_s = pcm.len() as f32 / SAMPLE_RATE as f32;
        let t0 = Instant::now();
        self.end_utterance();
        let Some(prepared) = self.prepare(pcm)? else {
            return Ok(None);
        };
        let raw = self.run(&prepared)?;
        let infer_ms = t0.elapsed().as_millis();
        let text = clean_text(&raw);
        if text.is_empty() {
            return Ok(None);
        }
        #[cfg(feature = "whisper")]
        if matches!(self.recognizer, Recognizer::Whisper(_)) && crate::whisper::is_hallucination(&text) {
            return Ok(None);
        }
        let text = replace::apply(&text, &self.replace);
        Ok(Some(Transcript { text, audio_s, infer_ms }))
    }

    /// Speech-only crop (Whisper VAD) + level normalization + short silent margins.
    pub fn prepare(&mut self, pcm: &[f32]) -> Result<Option<Vec<f32>>, String> {
        if pcm.len() < SR * 3 / 10 {
            return Ok(None);
        }
        match &mut self.recognizer {
            #[cfg(feature = "whisper")]
            Recognizer::Whisper(w) => w.prepare(pcm),
            Recognizer::TinyAsr(_) => Ok(normalize_and_pad(pcm)),
        }
    }

    /// Raw pass returning (text, no-speech probability), for the bench tool.
    pub fn run_debug(&mut self, pcm: &[f32]) -> Result<Vec<(String, f32)>, String> {
        let prompt = self.prompt.clone();
        match &mut self.recognizer {
            #[cfg(feature = "whisper")]
            Recognizer::Whisper(w) => w.run_debug(pcm, self.beam_size, &prompt),
            Recognizer::TinyAsr(t) => {
                let text = t.transcribe(pcm, self.beam_size.max(1) as usize, Some(&prompt))?;
                Ok(vec![(text, 0.0)])
            }
        }
    }

    /// Quick draft of what has been said so far, for the live preview.
    pub fn preview(&mut self, pcm: &[f32]) -> Result<Option<String>, String> {
        let Some(prepared) = self.prepare(pcm)? else {
            return Ok(None);
        };
        let raw = match &mut self.recognizer {
            #[cfg(feature = "whisper")]
            Recognizer::Whisper(w) => {
                let prompt = self.prompt.clone();
                w.run(&prepared, 1, false, &prompt)?
            }
            Recognizer::TinyAsr(t) => t.preview(&prepared)?,
        };
        let text = clean_text(&raw);
        if text.is_empty() {
            return Ok(None);
        }
        #[cfg(feature = "whisper")]
        if matches!(self.recognizer, Recognizer::Whisper(_)) && crate::whisper::is_hallucination(&text) {
            return Ok(None);
        }
        Ok(Some(replace::apply(&text, &self.replace)))
    }

    fn run(&mut self, pcm: &[f32]) -> Result<String, String> {
        let prompt = self.prompt.clone();
        match &mut self.recognizer {
            #[cfg(feature = "whisper")]
            Recognizer::Whisper(w) => w.run(pcm, self.beam_size, true, &prompt),
            Recognizer::TinyAsr(t) => t.transcribe(pcm, self.beam_size.max(1) as usize, Some(&prompt)),
        }
    }
}

/// Rejects near-silence, normalizes level, adds short silent margins
/// (but never pushes the clip over a 30 s window boundary).
pub fn normalize_and_pad(pcm: &[f32]) -> Option<Vec<f32>> {
    if pcm.len() < SR * 3 / 10 {
        return None;
    }
    let peak = pcm.iter().fold(0.0f32, |m, &s| m.max(s.abs()));
    let rms = (pcm.iter().map(|&s| s * s).sum::<f32>() / pcm.len() as f32).sqrt();
    if peak < 0.02 || rms < 0.002 {
        return None;
    }
    let gain = (0.7 / peak).clamp(1.0, 8.0);
    let (head, tail) = (SR / 10, SR * 3 / 10);
    let room = WINDOW.saturating_sub(pcm.len() % WINDOW);
    let (head, tail) = if pcm.len() > WINDOW || head + tail > room { (0, 0) } else { (head, tail) };
    let mut v = Vec::with_capacity(pcm.len() + head + tail);
    v.extend(std::iter::repeat_n(0.0, head));
    v.extend(pcm.iter().map(|&s| (s * gain).clamp(-1.0, 1.0)));
    v.extend(std::iter::repeat_n(0.0, tail));
    Some(v)
}

pub fn clean_text(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The configured thread count, but never more than the CPUs this process may use:
/// thread pools spin while they wait, so oversubscribing a small machine or VM makes
/// recognition many times slower instead of a little.
pub fn usable_threads(configured: i32) -> i32 {
    let cpus = std::thread::available_parallelism().map(|n| n.get() as i32).unwrap_or(4);
    configured.clamp(1, cpus.max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_rejected() {
        assert!(normalize_and_pad(&vec![0.0; SR]).is_none());
        assert!(normalize_and_pad(&vec![0.5; 1000]).is_none());
        let tone: Vec<f32> = (0..SR).map(|i| (i as f32 * 0.05).sin() * 0.1).collect();
        assert!(normalize_and_pad(&tone).unwrap().len() > tone.len());
    }

    #[test]
    fn padding_stays_inside_window() {
        let near: Vec<f32> = (0..WINDOW - 100).map(|i| (i as f32 * 0.05).sin() * 0.1).collect();
        assert_eq!(normalize_and_pad(&near).unwrap().len(), near.len());
    }
}
