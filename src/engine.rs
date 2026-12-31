//! Recognizer wrapper: whisper.cpp or TinyASR, with model integrity checks, VAD, transcription.

use std::io::Read;
use std::path::Path;
use std::time::Instant;

use sha2::{Digest, Sha256};
use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState, WhisperVadContext,
    WhisperVadContextParams, WhisperVadParams,
};

use crate::audio::SAMPLE_RATE;
use crate::config::{Backend, Config};
use crate::replace::{self, Rule};
use crate::tinyasr_packs;

const SR: usize = SAMPLE_RATE as usize;
/// Whisper sees audio in 30 s windows; staying inside one avoids a junk tail window.
const WINDOW: usize = 30 * SR;

enum Recognizer {
    Whisper {
        // Held so the context outlives the state.
        #[allow(dead_code)]
        ctx: WhisperContext,
        state: WhisperState,
    },
    TinyAsr(Box<tinyasr::Models>),
}

pub struct Engine {
    recognizer: Recognizer,
    vad: Option<WhisperVadContext>,
    language: String,
    prompt: String,
    replace: Vec<Rule>,
    beam_size: i32,
    threads: i32,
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

fn check_file(path: &Path, sha: Option<&String>, what: &str) -> Result<String, String> {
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
fn match_tinyasr_lang<'a>(langs: &[&'a str], lang: &str) -> Option<&'a str> {
    let want = lang.trim().split(['-', '_']).next().unwrap_or("");
    if want.is_empty() {
        return None;
    }
    langs.iter().copied().find(|c| c.split(['-', '_']).next().is_some_and(|b| b.eq_ignore_ascii_case(want)))
}

fn load_tinyasr(cfg: &Config) -> Result<(Recognizer, String), String> {
    let lang_arg = cfg.language.trim();
    if cfg.tinyasr_file.is_none() {
        tinyasr_packs::validate(Backend::TinyAsr, &cfg.language, &cfg.tinyasr_dir).map_err(|p| p.message())?;
    }
    if lang_arg.is_empty() || lang_arg.eq_ignore_ascii_case("auto") {
        return Err(tinyasr_packs::Problem::AutoLanguage.message());
    }
    let (model, vad) = if let Some(file) = &cfg.tinyasr_file {
        // dictate-bench: an explicit pack may be custom and has no entry in the list.
        let model = check_file(file, None, "TinyASR model")?;
        let vad_path = file.with_file_name("silero_vad.onnx");
        let vad = check_file(&vad_path, None, "TinyASR VAD model")?;
        (model, vad)
    } else {
        let cands = tinyasr_packs::candidates(lang_arg);
        if cands.is_empty() {
            return Err(tinyasr_packs::Problem::Unsupported { lang: lang_arg.to_string() }.message());
        }
        let dir = &cfg.tinyasr_dir;
        let Some(pack) = cands.iter().copied().find(|p| dir.join(p.name).is_file()) else {
            let path = dir.join(cands[0].name);
            return Err(tinyasr_packs::Problem::MissingPack { lang: lang_arg.to_string(), path }.message());
        };
        let model_sha = pack.sha.to_string();
        let model = check_file(&dir.join(pack.name), Some(&model_sha), "TinyASR model")?;
        let vad_pack = tinyasr_packs::file("silero_vad.onnx").ok_or_else(|| "tinyasr-packs.txt has no silero_vad.onnx".to_string())?;
        let vad_sha = vad_pack.sha.to_string();
        let vad = check_file(&dir.join(vad_pack.name), Some(&vad_sha), "TinyASR VAD model")?;
        (model, vad)
    };
    let mut models = tinyasr::Models::load_file(&model, &vad).map_err(|e| format!("loading the TinyASR model: {e}"))?;
    models.set_threads(usable_threads(cfg.threads) as usize);
    let langs = models.langs();
    let Some(found) = match_tinyasr_lang(&langs, lang_arg) else {
        return Err(format!(
            "TinyASR: the pack has no language for `language = {lang_arg}`; it has: {}. Set `language` in Settings > Recognition or dictate.ini to one of them.",
            langs.join(", ")
        ));
    };
    let language = found.to_string();
    drop(langs);
    Ok((Recognizer::TinyAsr(Box::new(models)), language))
}

impl Engine {
    pub fn load(cfg: &Config) -> Result<Self, String> {
        let (recognizer, vad, language) = match cfg.backend {
            Backend::Whisper => load_whisper(cfg)?,
            Backend::TinyAsr => {
                let (recognizer, language) = load_tinyasr(cfg)?;
                (recognizer, None, language)
            }
        };
        let mut engine = Self {
            recognizer,
            vad,
            language,
            prompt: cfg.prompt.clone(),
            replace: cfg.replace.clone(),
            beam_size: cfg.beam_size,
            threads: usable_threads(cfg.threads),
        };
        // Warm-up so the first real phrase doesn't pay for CUDA kernel/graph setup.
        if !engine.is_tinyasr() {
            let _ = engine.run(&vec![0.0f32; SR]);
        }
        Ok(engine)
    }

    fn is_tinyasr(&self) -> bool {
        matches!(self.recognizer, Recognizer::TinyAsr(_))
    }

    pub fn backend_label(&self) -> &'static str {
        match self.recognizer {
            Recognizer::Whisper { .. } => "whisper",
            Recognizer::TinyAsr(_) => "tinyasr",
        }
    }

    /// Returns None when there is no speech (silence, noise, a too-short tap).
    pub fn transcribe(&mut self, pcm: &[f32]) -> Result<Option<Transcript>, String> {
        let audio_s = pcm.len() as f32 / SAMPLE_RATE as f32;
        let t0 = Instant::now();
        let Some(prepared) = self.prepare(pcm)? else {
            return Ok(None);
        };
        let raw = self.run(&prepared)?;
        let infer_ms = t0.elapsed().as_millis();
        let text = clean_text(&raw);
        // is_hallucination is a Whisper problem; TinyASR must keep a real short "you".
        if text.is_empty() || (!self.is_tinyasr() && is_hallucination(&text)) {
            return Ok(None);
        }
        let text = replace::apply(&text, &self.replace);
        Ok(Some(Transcript { text, audio_s, infer_ms }))
    }

    /// Speech-only crop (VAD) + level normalization + short silent margins.
    pub fn prepare(&mut self, pcm: &[f32]) -> Result<Option<Vec<f32>>, String> {
        if pcm.len() < SR * 3 / 10 {
            return Ok(None);
        }
        let mut pcm = pcm;
        if let Some(vad) = self.vad.as_mut() {
            let mut vp = WhisperVadParams::new();
            vp.set_threshold(0.5);
            vp.set_min_speech_duration(150);
            vp.set_speech_pad(100);
            let segs = vad.segments_from_samples(vp, pcm).map_err(|e| format!("VAD: {e}"))?;
            let spans: Vec<(f32, f32)> = segs.map(|s| (s.start, s.end)).collect();
            let (Some(first), Some(last)) = (spans.first(), spans.last()) else {
                return Ok(None);
            };
            // centiseconds -> samples, with a little extra margin
            let a = ((first.0 / 100.0 - 0.15).max(0.0) * SAMPLE_RATE as f32) as usize;
            let b = (((last.1 / 100.0 + 0.25) * SAMPLE_RATE as f32) as usize).min(pcm.len());
            if b <= a {
                return Ok(None);
            }
            pcm = &pcm[a..b];
        }
        Ok(normalize_and_pad(pcm))
    }

    /// Raw pass returning (text, no-speech probability), for the bench tool.
    pub fn run_debug(&mut self, pcm: &[f32]) -> Result<Vec<(String, f32)>, String> {
        if self.is_tinyasr() {
            let text = self.run(pcm)?;
            return Ok(vec![(text, 0.0)]);
        }
        self.run_whisper(pcm, self.beam_size, true)?;
        let Recognizer::Whisper { state, .. } = &self.recognizer else {
            return Ok(Vec::new());
        };
        Ok(state
            .as_iter()
            .map(|s| (s.to_str_lossy().map(|c| c.into_owned()).unwrap_or_default(), s.no_speech_probability()))
            .collect())
    }

    /// Quick draft of what has been said so far, for the live preview: greedy decoding,
    /// no temperature fallback. Roughly 100–200 ms on the GPU for a short phrase.
    pub fn preview(&mut self, pcm: &[f32]) -> Result<Option<String>, String> {
        let Some(prepared) = self.prepare(pcm)? else {
            return Ok(None);
        };
        let raw = if self.is_tinyasr() {
            self.run_tinyasr(&prepared, 1, false)?
        } else {
            self.run_whisper(&prepared, 1, false)?
        };
        let text = clean_text(&raw);
        if text.is_empty() || (!self.is_tinyasr() && is_hallucination(&text)) {
            return Ok(None);
        }
        Ok(Some(replace::apply(&text, &self.replace)))
    }

    fn run(&mut self, pcm: &[f32]) -> Result<String, String> {
        if self.is_tinyasr() {
            self.run_tinyasr(pcm, self.beam_size.max(1) as usize, true)
        } else {
            self.run_whisper(pcm, self.beam_size, true)
        }
    }

    fn run_whisper(&mut self, pcm: &[f32], beam_size: i32, fallback: bool) -> Result<String, String> {
        let strategy = if beam_size > 1 {
            SamplingStrategy::BeamSearch { beam_size, patience: -1.0 }
        } else {
            SamplingStrategy::Greedy { best_of: 1 }
        };
        let language = self.language.clone();
        let prompt = self.prompt.clone();
        let mut fp = FullParams::new(strategy);
        fp.set_n_threads(self.threads);
        fp.set_language(Some(&language));
        fp.set_translate(false);
        fp.set_no_context(true);
        // Timestamps let whisper seek properly across 30 s windows; not needed below that.
        fp.set_no_timestamps(pcm.len() <= WINDOW);
        fp.set_print_special(false);
        fp.set_print_progress(false);
        fp.set_print_realtime(false);
        fp.set_print_timestamps(false);
        fp.set_suppress_blank(true);
        fp.set_suppress_nst(true);
        fp.set_temperature(0.0);
        fp.set_temperature_inc(if fallback { 0.2 } else { 0.0 });
        if !prompt.is_empty() {
            fp.set_initial_prompt(&prompt);
        }
        let Recognizer::Whisper { state, .. } = &mut self.recognizer else {
            return Err("Whisper is not loaded".into());
        };
        state.full(fp, pcm).map_err(|e| format!("recognition: {e}"))?;
        let mut out = String::new();
        for seg in state.as_iter() {
            if let Ok(s) = seg.to_str_lossy() {
                out.push_str(&s);
            }
        }
        Ok(out)
    }

    fn run_tinyasr(&self, pcm: &[f32], beam: usize, context: bool) -> Result<String, String> {
        let Recognizer::TinyAsr(models) = &self.recognizer else {
            return Err("TinyASR is not loaded".into());
        };
        let mut tr = tinyasr::Transcription::new(models, &self.language, beam).map_err(|e| format!("recognition: {e}"))?;
        if context && !self.prompt.is_empty() && std::env::var_os("DICTATE_TINYASR_NO_CONTEXT").is_none() {
            tr.set_context(&[(&self.prompt, 1.0)], 0.0);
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
}

fn load_whisper(cfg: &Config) -> Result<(Recognizer, Option<WhisperVadContext>, String), String> {
    let model = check_file(&cfg.model, cfg.model_sha256.as_ref(), "model")?;
    // Route whisper.cpp / ggml logging into the (disabled) Rust logger: no console spam.
    whisper_rs::install_logging_hooks();

    let vad = match &cfg.vad_model {
        Some(p) => {
            let path = check_file(p, cfg.vad_model_sha256.as_ref(), "VAD model")?;
            let mut vp = WhisperVadContextParams::new();
            vp.set_use_gpu(false); // tiny model; keep the GPU for whisper
            vp.set_n_threads(usable_threads(cfg.threads));
            Some(WhisperVadContext::new(&path, vp).map_err(|e| format!("VAD: {e}"))?)
        }
        None => None,
    };

    let p = WhisperContextParameters { use_gpu: cfg.use_gpu, flash_attn: cfg.use_gpu, ..Default::default() };
    let ctx = WhisperContext::new_with_params(&model, p).map_err(|e| format!("loading the model: {e}"))?;
    let state = ctx.create_state().map_err(|e| format!("whisper state: {e}"))?;
    Ok((Recognizer::Whisper { ctx, state }, vad, cfg.language.clone()))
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

/// Whole-output matches against phrases Whisper invents on silence/noise
/// (learned from subtitle credits in its training data).
pub fn is_hallucination(text: &str) -> bool {
    let n: String = text
        .to_lowercase()
        .replace('ё', "е")
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .collect();
    let n = n.split_whitespace().collect::<Vec<_>>().join(" ");
    const BAD: &[&str] = &[
        "продолжение следует",
        "спасибо за просмотр",
        "спасибо за внимание",
        "подписывайтесь на канал",
        "thank you for watching",
        "thanks for watching",
        "please subscribe",
        "you",
    ];
    BAD.contains(&n.as_str()) || ["субтитры", "редактор субтитров", "subtitles by"].iter().any(|p| n.starts_with(p))
}

/// The configured thread count, but never more than the CPUs this process may use:
/// ggml's threads spin while they wait, so oversubscribing a small machine or VM makes
/// recognition many times slower instead of a little.
pub fn usable_threads(configured: i32) -> i32 {
    let cpus = std::thread::available_parallelism().map(|n| n.get() as i32).unwrap_or(4);
    configured.clamp(1, cpus.max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hallucinations() {
        assert!(is_hallucination("Продолжение следует..."));
        assert!(is_hallucination(" Субтитры сделал DimaTorzok"));
        assert!(!is_hallucination("Продолжение следует завтра утром"));
    }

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
