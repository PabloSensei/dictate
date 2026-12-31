//! whisper.cpp support behind the `whisper` feature: model loading, VAD crop, run and
//! the hallucination filter.

use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState, WhisperVadContext,
    WhisperVadContextParams, WhisperVadParams,
};

use crate::audio::SAMPLE_RATE;
use crate::config::Config;
use crate::engine::{check_file, normalize_and_pad, usable_threads};

const SR: usize = SAMPLE_RATE as usize;
/// Whisper sees audio in 30 s windows; staying inside one avoids a junk tail window.
const WINDOW: usize = 30 * SR;

pub(crate) struct Whisper {
    // Held so the context outlives the state.
    _ctx: WhisperContext,
    state: WhisperState,
    vad: Option<WhisperVadContext>,
    language: String,
    threads: i32,
}

impl Whisper {
    pub fn load(cfg: &Config) -> Result<Self, String> {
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
        Ok(Self { _ctx: ctx, state, vad, language: cfg.language.clone(), threads: usable_threads(cfg.threads) })
    }

    pub fn prepare(&mut self, pcm: &[f32]) -> Result<Option<Vec<f32>>, String> {
        let mut pcm = pcm;
        let cropped;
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
            cropped = pcm[a..b].to_vec();
            pcm = &cropped;
        }
        Ok(normalize_and_pad(pcm))
    }

    pub fn run(&mut self, pcm: &[f32], beam_size: i32, fallback: bool, prompt: &str) -> Result<String, String> {
        let strategy = if beam_size > 1 {
            SamplingStrategy::BeamSearch { beam_size, patience: -1.0 }
        } else {
            SamplingStrategy::Greedy { best_of: 1 }
        };
        let language = self.language.clone();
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
            fp.set_initial_prompt(prompt);
        }
        self.state.full(fp, pcm).map_err(|e| format!("recognition: {e}"))?;
        let mut out = String::new();
        for seg in self.state.as_iter() {
            if let Ok(s) = seg.to_str_lossy() {
                out.push_str(&s);
            }
        }
        Ok(out)
    }

    pub fn run_debug(&mut self, pcm: &[f32], beam_size: i32, prompt: &str) -> Result<Vec<(String, f32)>, String> {
        self.run(pcm, beam_size, true, prompt)?;
        Ok(self
            .state
            .as_iter()
            .map(|s| (s.to_str_lossy().map(|c| c.into_owned()).unwrap_or_default(), s.no_speech_probability()))
            .collect())
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hallucinations() {
        assert!(is_hallucination("Продолжение следует..."));
        assert!(is_hallucination(" Субтитры сделал DimaTorzok"));
        assert!(!is_hallucination("Продолжение следует завтра утром"));
    }
}
