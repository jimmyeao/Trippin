//! Lyrics by ear, in-process: what's sung in a song file, for
//! `whisper::heard` (which caches it) and so `lyrics::with_ear`.
//!
//! The same steps as the old Python helper (`tools/lyrics_whisper.py`):
//! Demucs separates the vocals (`separate.rs`, on rten), the vocal's level
//! is kept every 0.1 s (when something is sung, even where no words can be
//! made out), and Whisper large-v3-turbo (whisper.cpp through whisper-rs)
//! transcribes the vocal in English with word times from its alignment
//! heads (DTW), as openai-whisper's `word_timestamps` does.
//!
//! Models are downloaded on first use to `<data dir>/models` (SHA-checked,
//! `ensure_models`);
//! `TRIPPIN_DEMUCS` / `TRIPPIN_WHISPER_MODEL` point at local copies.

use crate::separate::{self, Separator};
use crate::whisper::{Ear, Heard};
use anyhow::{anyhow, Context, Result};
use std::path::{Path, PathBuf};

/// The vocal level's hop, seconds.
const HOP_S: f64 = 0.1;
/// Separation is the first 40% of a listen's progress, as in the helper.
const SEP_SHARE: f32 = 0.4;

pub const WHISPER_FILE: &str = "ggml-large-v3-turbo-q8_0.bin";
const WHISPER_URL: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q8_0.bin";
const WHISPER_SHA: &str = "317eb69c11673c9de1e1f0d459b253999804ec71ac4c23c17ecf5fbe24e259a1";
/// `tools/demucs_onnx.py`'s export, on a release of its own (not marked
/// latest: the website and update check follow the latest release).
const DEMUCS_URL: &str = "https://github.com/jimmyeao/Trippin/releases/download/ear-models-v1/htdemucs_vocals.onnx";
const DEMUCS_SHA: &str = "bf48871c8dfaac08480d613adffe06765159b1b35734ce0a22a9d448f07a63d7";

/// Both models on disk, downloading what's missing (~1 GB the first time;
/// blocking). `progress` gets the download's 0..1.
pub fn ensure_models(progress: impl Fn(f32)) -> Result<(PathBuf, PathBuf)> {
    let demucs = match separate::model_path() {
        Some(p) => p,
        None => download(DEMUCS_URL, separate::MODEL_FILE, DEMUCS_SHA, |f| progress(0.17 * f))?,
    };
    let whisper = match whisper_path() {
        Some(p) => p,
        None => download(WHISPER_URL, WHISPER_FILE, WHISPER_SHA, |f| progress(0.17 + 0.83 * f))?,
    };
    Ok((demucs, whisper))
}

/// Download `url` to `<data dir>/models/<file>`, checked against `sha`.
fn download(url: &str, file: &str, sha: &str, progress: impl Fn(f32)) -> Result<PathBuf> {
    use sha2::{Digest, Sha256};
    use std::io::{Read, Write};
    let dir = crate::config::data_dir().join("models");
    std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    let dest = dir.join(file);
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(3600)))
        .tls_config(crate::config::tls())
        .build()
        .new_agent();
    eprintln!("ear: downloading {file}");
    let resp = agent.get(url).call().with_context(|| format!("downloading {file}"))?;
    let total = resp.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok());
    let mut reader = resp.into_body().into_reader();
    let tmp = dest.with_extension("part");
    let mut out = std::fs::File::create(&tmp)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    let mut got = 0u64;
    loop {
        let n = reader.read(&mut buf).with_context(|| format!("reading {file}"))?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n])?;
        hasher.update(&buf[..n]);
        got += n as u64;
        if let Some(t) = total {
            progress((got as f64 / t.max(1) as f64) as f32);
        }
    }
    drop(out);
    if crate::config::hex(&hasher.finalize()) != sha {
        let _ = std::fs::remove_file(&tmp);
        return Err(anyhow!("{file}: checksum mismatch"));
    }
    std::fs::rename(&tmp, &dest)?;
    Ok(dest)
}

/// Whisper's model on disk: `TRIPPIN_WHISPER_MODEL`, else
/// `<data dir>/models`, else `models` next to the executable.
pub fn whisper_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("TRIPPIN_WHISPER_MODEL") {
        let p = PathBuf::from(p);
        return p.is_file().then_some(p);
    }
    let mut c = vec![crate::config::data_dir().join("models")];
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.to_path_buf())) {
        c.push(dir.join("models"));
    }
    c.into_iter().map(|d| d.join(WHISPER_FILE)).find(|p| p.is_file())
}

/// Listen to the song at `path`. `progress` gets 0..1 as it goes.
/// Blocking; takes a minute or two on the CPU.
pub fn listen(path: &Path, demucs: &Path, whisper_model: &Path, progress: impl Fn(f32) + Clone + Send + 'static) -> Result<Ear> {
    if !gpu_ready() {
        return Err(anyhow!("lyrics by ear needs a Vulkan graphics driver (vulkan-1.dll wasn't found)"));
    }
    progress(0.0);
    let t = std::time::Instant::now();
    let vocal = match std::env::var_os("TRIPPIN_EAR_VOCAL") {
        // Dev: a vocal saved by `--ear-vocals`, to try Whisper settings
        // without separating again.
        Some(f) => std::fs::read(f)?.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect(),
        None => separate_vocal(path, demucs, progress.clone())?,
    };
    let t_sep = t.elapsed();

    let hop = (separate::SR as f64 * HOP_S) as usize;
    let level: Vec<f32> = vocal
        .chunks(hop)
        .map(|c| {
            let r = (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt();
            (r * 1e4).round() / 1e4
        })
        .collect();

    progress(SEP_SHARE);
    let v16 = resample(&vocal, separate::SR, 16_000);
    drop(vocal);
    // Whisper hears only the sung stretches, packed end to end: on the CPU
    // its cost is per 30 s window, and a club track is mostly instrumental.
    let spans = sung_spans(&level, HOP_S);
    let (packed, map) = pack(&v16, 16_000, &spans);
    eprintln!("ear: {:.0} s sung of {:.0} s, in {} stretches", packed.len() as f64 / 16000.0, v16.len() as f64 / 16000.0, spans.len());
    if std::env::var_os("TRIPPIN_EAR_TOKENS").is_some() {
        for p in &map {
            eprintln!("PIECE {:.4} {:.4} {:.4}", p.at, p.from, p.len);
        }
    }
    let mut words = if packed.is_empty() { Vec::new() } else { transcribe(whisper_model, &packed, progress.clone())? };
    for w in &mut words {
        w.t0 = unpack(&map, w.t0);
        w.t1 = unpack(&map, w.t1).max(w.t0 + 0.05);
    }
    eprintln!(
        "ear: {} separated in {:.1} s, {} words heard in {:.1} s",
        path.display(),
        t_sep.as_secs_f64(),
        words.len(),
        (t.elapsed() - t_sep).as_secs_f64()
    );
    progress(1.0);
    Ok(Ear { words, vocal: level, hop: HOP_S })
}

/// The song's vocal, mono at `separate::SR`.
fn separate_vocal(path: &Path, demucs: &Path, progress: impl Fn(f32) + Send + 'static) -> Result<Vec<f32>> {
    let (x, sr) = crate::song::decode_stereo(path)?;
    let x = [resample(&x[0], sr, separate::SR), resample(&x[1], sr, separate::SR)];

    // Demucs, on the track normalised by its mono mean and deviation (as
    // demucs' own `separate` does).
    let n = x[0].len();
    let mono: Vec<f32> = (0..n).map(|i| 0.5 * (x[0][i] + x[1][i])).collect();
    let mu = mono.iter().map(|v| *v as f64).sum::<f64>() / n.max(1) as f64;
    let var = mono.iter().map(|v| (*v as f64 - mu).powi(2)).sum::<f64>() / (n.max(2) - 1) as f64;
    let sd = var.sqrt() + 1e-8;
    let (mu32, sd32) = (mu as f32, sd as f32);
    let xn = [
        x[0].iter().map(|v| (v - mu32) / sd32).collect::<Vec<_>>(),
        x[1].iter().map(|v| (v - mu32) / sd32).collect::<Vec<_>>(),
    ];
    drop(x);
    let sep = Separator::load(demucs)?;
    let v = sep.vocals(&xn, move |f| progress(f * SEP_SHARE))?;
    drop((sep, xn));
    let vocal: Vec<f32> = (0..n).map(|i| 0.5 * (v[0][i] + v[1][i]) * sd32 + mu32).collect();
    drop(v);
    Ok(vocal)
}

/// Can Whisper run here? On Windows it's built with the Vulkan backend and
/// vulkan-1.dll is delay-loaded (build.rs): without a Vulkan driver the
/// first call into it would crash, so check the DLL loads first.
pub fn gpu_ready() -> bool {
    #[cfg(windows)]
    {
        // SAFETY: loading the system Vulkan loader runs only its DllMain.
        unsafe { libloading::Library::new("vulkan-1.dll").is_ok() }
    }
    #[cfg(not(windows))]
    {
        true
    }
}

/// Whisper on 16 kHz mono: the words, with DTW times.
fn transcribe(model: &Path, pcm: &[f32], progress: impl Fn(f32) + Send + 'static) -> Result<Vec<Heard>> {
    if !gpu_ready() {
        return Err(anyhow!("lyrics by ear needs a Vulkan graphics driver (vulkan-1.dll wasn't found)"));
    }
    use whisper_rs::{DtwMode, DtwModelPreset, DtwParameters, FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};
    // TRIPPIN_EAR_DEBUG=1 leaves whisper.cpp's own log on (and its timings);
    // TRIPPIN_EAR_TOKENS=<file> dumps every token's times as JSON.
    let debug = std::env::var_os("TRIPPIN_EAR_DEBUG").is_some();
    if !debug {
        whisper_rs::install_logging_hooks();
    } else {
        eprintln!("ear: {}", whisper_rs::print_system_info());
    }
    let mut cp = WhisperContextParameters::default();
    if std::env::var_os("TRIPPIN_EAR_NODTW").is_none() {
        cp.dtw_parameters(DtwParameters {
            mode: DtwMode::ModelPreset { model_preset: DtwModelPreset::LargeV3Turbo },
            ..Default::default()
        });
    }
    let ctx = WhisperContext::new_with_params(model.to_str().context("model path isn't UTF-8")?, cp)
        .map_err(|e| anyhow!("loading Whisper: {e}"))?;
    let eot = ctx.token_eot();
    let mut state = ctx.create_state().map_err(|e| anyhow!("Whisper state: {e}"))?;
    let mut fp = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(16) as i32;
    let threads = std::env::var("TRIPPIN_EAR_THREADS").ok().and_then(|v| v.parse().ok()).unwrap_or(threads);
    fp.set_n_threads(threads);
    fp.set_language(Some("en"));
    fp.set_translate(false);
    // condition_on_previous_text=False: a hallucinated line can't feed the
    // next window.
    fp.set_no_context(true);
    fp.set_token_timestamps(true);
    fp.set_no_speech_thold(0.5);
    // whisper.cpp's stand-in for openai's compression-ratio check (the
    // helper used 2.2): a decode whose tokens are this repetitive is
    // retried hotter. 2.4 (the default) let a 48-times loop through.
    fp.set_entropy_thold(2.8);
    fp.set_temperature(0.0);
    fp.set_temperature_inc(if std::env::var_os("TRIPPIN_EAR_NOFALLBACK").is_some() { 0.0 } else { 0.2 });
    fp.set_print_progress(false);
    fp.set_print_realtime(false);
    fp.set_print_special(false);
    fp.set_print_timestamps(false);
    fp.set_progress_callback_safe(move |pct: i32| progress(SEP_SHARE + (1.0 - SEP_SHARE) * (pct as f32 / 100.0).clamp(0.0, 1.0)));
    let limit = std::env::var("TRIPPIN_EAR_LIMIT_S").ok().and_then(|v| v.parse::<f64>().ok()).map_or(pcm.len(), |l| ((l * 16000.0) as usize).min(pcm.len()));
    let t_full = std::time::Instant::now();
    state.full(fp, &pcm[..limit]).map_err(|e| anyhow!("Whisper: {e}"))?;
    if debug {
        eprintln!("ear: whisper full() {:.1} s for {:.0} s of audio", t_full.elapsed().as_secs_f64(), limit as f64 / 16000.0);
    }
    let mut dump: Vec<serde_json::Value> = Vec::new();

    // Tokens to words: a token starting with a space starts a word; others
    // (", n't, the rest of a long word) join the one before.
    //
    // whisper.cpp's `t_dtw` is where a token *ends* (the alignment's jump
    // to the next one): taken as the start, words came ~0.3 s after the
    // vocal rose, and ~0.5 s after openai-whisper's. So a token starts at
    // the previous token's `t_dtw` (its segment's first at its own `t0`);
    // measured on a song, that put starts 0.0 s from openai-whisper's
    // (median) and 0.08 s from the vocal's rise.
    struct Tok {
        text: String,
        p: f32,
        start: f64,
        end: f64,
    }
    let mut words: Vec<Vec<Tok>> = Vec::new();
    for s in 0..state.full_n_segments() {
        let Some(seg) = state.get_segment(s) else { continue };
        let seg_end = seg.end_timestamp() as f64 / 100.0;
        let mut prev_end: Option<f64> = None;
        for k in 0..seg.n_tokens() {
            let Some(tok) = seg.get_token(k) else { continue };
            let d = tok.token_data();
            if d.id >= eot {
                continue; // special and timestamp tokens
            }
            let Ok(text) = tok.to_str() else { continue };
            if std::env::var_os("TRIPPIN_EAR_TOKENS").is_some() {
                dump.push(serde_json::json!({"seg": s, "text": text, "p": d.p, "dtw": d.t_dtw, "t0": d.t0, "t1": d.t1,
                    "s0": seg.start_timestamp(), "s1": seg.end_timestamp()}));
            }
            let end = (d.t_dtw as f64 / 100.0).min(seg_end);
            // A segment's first token has no token before it: its own t0
            // can be the start of a long stretch (a line came 85 s early),
            // so it starts at most 0.6 s before its end.
            let start = prev_end.unwrap_or((d.t0 as f64 / 100.0).max(end - 0.6)).min(end);
            prev_end = Some(end);
            let tk = Tok { text: text.to_string(), p: d.p, start, end };
            if text.starts_with(' ') || words.is_empty() {
                words.push(vec![tk]);
            } else if let Some(w) = words.last_mut() {
                w.push(tk);
            }
        }
    }
    if let Some(f) = std::env::var_os("TRIPPIN_EAR_TOKENS") {
        let _ = std::fs::write(f, serde_json::to_vec(&dump).unwrap_or_default());
    }
    let r3 = |v: f64| (v * 1000.0).round() / 1000.0;
    let mut out = Vec::new();
    for w in &words {
        let text: String = w.iter().map(|t| t.text.as_str()).collect::<String>().trim().to_string();
        if text.is_empty() {
            continue;
        }
        let start = w[0].start.max(0.0);
        let end = w.last().map_or(start, |t| t.end).max(start + 0.05);
        let p = w.iter().map(|t| t.p).sum::<f32>() / w.len() as f32;
        out.push(Heard { t0: r3(start), t1: r3(end), text, p: (p * 1000.0).round() / 1000.0 });
    }
    Ok(drop_loops(out))
}

/// Whisper's failure on music: a phrase decoded over and over, its words
/// crammed together. Drops the repeats of any 2-10 word phrase past its
/// fourth in a row, and any run of words faster than singing (over 7 a
/// second across 10 words).
fn drop_loops(words: Vec<Heard>) -> Vec<Heard> {
    let norm = |w: &Heard| w.text.to_lowercase().chars().filter(|c| c.is_alphanumeric() || *c == '\'').collect::<String>();
    let keys: Vec<String> = words.iter().map(norm).collect();
    let mut drop = vec![false; words.len()];
    let mut i = 0;
    while i < words.len() {
        let mut skipped = false;
        for n in 2..=10 {
            let mut reps = 1;
            while i + (reps + 1) * n <= words.len() && keys[i + reps * n..i + (reps + 1) * n] == keys[i..i + n] {
                reps += 1;
            }
            if reps > 4 {
                for d in &mut drop[i + 4 * n..i + reps * n] {
                    *d = true;
                }
                i += reps * n;
                skipped = true;
                break;
            }
        }
        if !skipped {
            i += 1;
        }
    }
    for k in 0..words.len().saturating_sub(10) {
        if words[k + 10].t0 - words[k].t0 < 10.0 / 7.0 {
            for d in &mut drop[k..=k + 10] {
                *d = true;
            }
        }
    }
    words.into_iter().zip(drop).filter(|(_, d)| !d).map(|(w, _)| w).collect()
}

/// Where the separated vocal is sung, as (start, end) seconds: frames over a
/// tenth of the loud vocal's level (its 95th percentile), widened by a
/// second each side so word onsets and tails stay in, and joined across
/// gaps under 3 s.
fn sung_spans(level: &[f32], hop: f64) -> Vec<(f64, f64)> {
    let mut sorted: Vec<f32> = level.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let p95 = sorted.get(sorted.len() * 95 / 100).copied().unwrap_or(0.0);
    let thr = (0.1 * p95).max(1e-4);
    let total = level.len() as f64 * hop;
    let mut spans: Vec<(f64, f64)> = Vec::new();
    for (i, v) in level.iter().enumerate() {
        if *v < thr {
            continue;
        }
        let (a, b) = ((i as f64 * hop - 1.0).max(0.0), ((i + 1) as f64 * hop + 1.0).min(total));
        match spans.last_mut() {
            Some(last) if a - last.1 < 3.0 => last.1 = last.1.max(b),
            _ => spans.push((a, b)),
        }
    }
    spans
}

/// One stretch of the packed audio: where it starts there, where it came
/// from, how long it is (seconds).
#[derive(Clone, Copy, Debug)]
struct Piece {
    at: f64,
    from: f64,
    len: f64,
}

/// The spans of `x` end to end, a short silence between each (so a word
/// can't run across the join), and the map back to the file's time.
fn pack(x: &[f32], sr: u32, spans: &[(f64, f64)]) -> (Vec<f32>, Vec<Piece>) {
    const GAP_S: f64 = 0.5;
    let mut out = Vec::new();
    let mut map = Vec::new();
    for &(a, b) in spans {
        let (i0, i1) = (((a * sr as f64) as usize).min(x.len()), ((b * sr as f64) as usize).min(x.len()));
        if i1 <= i0 {
            continue;
        }
        if !out.is_empty() {
            out.resize(out.len() + (GAP_S * sr as f64) as usize, 0.0);
        }
        map.push(Piece { at: out.len() as f64 / sr as f64, from: i0 as f64 / sr as f64, len: (i1 - i0) as f64 / sr as f64 });
        out.extend_from_slice(&x[i0..i1]);
    }
    (out, map)
}

/// A time in the packed audio back to the file's (a time in a gap goes to
/// the end of the piece before it).
fn unpack(map: &[Piece], t: f64) -> f64 {
    let Some(p) = map.iter().rev().find(|p| p.at <= t).or(map.first()) else { return t };
    p.from + (t - p.at).clamp(0.0, p.len)
}

/// Band-limited resampling (windowed sinc, 16 zero crossings).
pub fn resample(x: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || x.is_empty() {
        return x.to_vec();
    }
    let ratio = to as f64 / from as f64;
    let fc = ratio.min(1.0) * 0.97; // cutoff, in input-rate Nyquist units
    let zc = 16.0;
    let half = zc / fc; // kernel half-width in input samples
    let n_out = ((x.len() as f64) * ratio).floor() as usize;
    let mut y = Vec::with_capacity(n_out);
    for n in 0..n_out {
        let t = n as f64 / ratio;
        let lo = (t - half).ceil().max(0.0) as usize;
        let hi = ((t + half).floor() as usize).min(x.len() - 1);
        let mut acc = 0.0f64;
        let mut wsum = 0.0f64;
        for k in lo..=hi {
            let d = k as f64 - t;
            let a = std::f64::consts::PI * fc * d;
            let s = if a.abs() < 1e-9 { 1.0 } else { a.sin() / a };
            // Blackman window over the kernel.
            let u = (d / half + 1.0) * 0.5;
            let w = 0.42 - 0.5 * (std::f64::consts::TAU * u).cos() + 0.08 * (2.0 * std::f64::consts::TAU * u).cos();
            let h = s * w;
            acc += x[k] as f64 * h;
            wsum += h;
        }
        y.push(if wsum.abs() > 1e-12 { (acc / wsum) as f32 } else { 0.0 });
    }
    y
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resample_keeps_a_tone() {
        let sr = 44100;
        let x: Vec<f32> = (0..sr).map(|i| (std::f32::consts::TAU * 440.0 * i as f32 / sr as f32).sin()).collect();
        let y = resample(&x, sr, 16000);
        assert_eq!(y.len(), 16000);
        // Away from the edges it's the same 440 Hz sine at 16 kHz.
        let err = (2000..14000)
            .map(|i| (y[i] - (std::f32::consts::TAU * 440.0 * i as f32 / 16000.0).sin()).abs())
            .fold(0.0f32, f32::max);
        assert!(err < 2e-3, "max error {err}");
    }

    #[test]
    fn loops_are_dropped() {
        let w = |t: f64, s: &str| Heard { t0: t, t1: t + 0.3, text: s.into(), p: 0.9 };
        let mut v = vec![w(0.0, "Take"), w(0.4, "me"), w(0.8, "away.")];
        for k in 0..3 {
            v.extend([w(2.0 + k as f64 * 1.2, "Take"), w(2.4 + k as f64 * 1.2, "me"), w(2.8 + k as f64 * 1.2, "away.")]);
        }
        // A hook sung four times stays; a fifth time in a row goes.
        assert_eq!(drop_loops(v.clone()).len(), 12);
        v.extend([w(20.0, "Take"), w(20.4, "me"), w(20.8, "away.")]);
        assert_eq!(drop_loops(v).len(), 12, "fifth repeat dropped");
        // Crammed words go.
        let fast: Vec<Heard> = (0..20).map(|k| w(30.0 + k as f64 * 0.05, &format!("w{k}"))).collect();
        assert!(drop_loops(fast).is_empty());
    }

    #[test]
    fn packing_maps_times_back() {
        // Sung at 10-12 s and 40-41 s of a 60 s track (0.1 s levels).
        let mut level = vec![0.0f32; 600];
        for v in &mut level[100..120] {
            *v = 0.2;
        }
        for v in &mut level[400..410] {
            *v = 0.2;
        }
        let spans = sung_spans(&level, 0.1);
        assert_eq!(spans.len(), 2);
        assert!((spans[0].0 - 9.0).abs() < 1e-6 && (spans[0].1 - 13.0).abs() < 1e-6, "{spans:?}");
        let x = vec![0.0f32; 60 * 16000];
        let (packed, map) = pack(&x, 16000, &spans);
        // 4 s + 0.5 s gap + 3 s.
        assert_eq!(packed.len(), (7.5 * 16000.0) as usize);
        assert!((unpack(&map, 1.0) - 10.0).abs() < 1e-6);
        assert!((unpack(&map, 4.5 + 1.5) - 40.5).abs() < 1e-6);
        // In the gap: the end of the first piece.
        assert!((unpack(&map, 4.2) - 13.0).abs() < 1e-6);
    }
}
