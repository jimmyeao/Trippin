//! AI show builder — "analyse this track and write the cue list for me".
//!
//! The provider never hears audio: a local analysis pass computes per-bar
//! energy / onset / vocal / air features plus structural markers (sections,
//! builds, drops), that summary goes to the model, and the model returns
//! cues in a small JSON dialect mapped onto `CueKind`. BYOAI: Anthropic,
//! OpenAI, Gemini, and any OpenAI-compatible endpoint (Groq, Mistral,
//! Ollama…) — keys live in `trippin.json` (gitignored) or the provider's
//! usual env var.

pub mod choices;

use std::time::Duration;

use anyhow::{Context, Result, anyhow};
use rustfft::FftPlanner;
use rustfft::num_complex::Complex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::audio::{FFT_SIZE, HOP};
use crate::config::{Fx, Mode, Tristate};
use crate::text::{TextPos, TextStyle};
use crate::timeline::{Clip, Cue, CueKind};

// ---------------------------------------------------------------------------
// Provider configuration
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiProvider {
    #[default]
    Anthropic,
    OpenAi,
    Gemini,
    /// Any OpenAI-compatible `/v1/chat/completions` endpoint — Groq, Mistral,
    /// Ollama, LM Studio…
    Compatible,
}

impl AiProvider {
    pub const ALL: [AiProvider; 4] = [
        Self::Anthropic,
        Self::OpenAi,
        Self::Gemini,
        Self::Compatible,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Anthropic => "Anthropic (Claude)",
            Self::OpenAi => "OpenAI",
            Self::Gemini => "Google Gemini",
            Self::Compatible => "OpenAI-compatible",
        }
    }

    pub fn default_endpoint(self) -> &'static str {
        match self {
            Self::Anthropic => "https://api.anthropic.com/v1/messages",
            Self::OpenAi => "https://api.openai.com/v1/chat/completions",
            Self::Gemini => "https://generativelanguage.googleapis.com/v1beta",
            Self::Compatible => "http://localhost:11434/v1/chat/completions",
        }
    }

    pub fn default_model(self) -> &'static str {
        match self {
            Self::Anthropic => "claude-sonnet-5-5",
            Self::OpenAi => "gpt-4o",
            Self::Gemini => "gemini-3.8-flash",
            Self::Compatible => "",
        }
    }

    /// Env vars tried when the settings key field is blank.
    pub fn env_keys(self) -> &'static [&'static str] {
        match self {
            Self::Anthropic => &["TRIPPIN_AI_KEY", "ANTHROPIC_API_KEY"],
            Self::OpenAi => &["TRIPPIN_AI_KEY", "OPENAI_API_KEY"],
            Self::Gemini => &["TRIPPIN_AI_KEY", "GEMINI_API_KEY", "GOOGLE_API_KEY"],
            Self::Compatible => &["TRIPPIN_AI_KEY", "OPENAI_API_KEY"],
        }
    }
}

/// Switch provider, clearing endpoint/model fields that still hold another
/// provider's defaults (a custom value is kept).
pub fn set_provider(s: &mut crate::config::Settings, p: AiProvider) {
    if AiProvider::ALL
        .iter()
        .any(|o| s.ai_endpoint == o.default_endpoint())
    {
        s.ai_endpoint.clear();
    }
    if AiProvider::ALL
        .iter()
        .any(|o| !o.default_model().is_empty() && s.ai_model == o.default_model())
    {
        s.ai_model.clear();
    }
    s.ai_provider = p;
}

/// A snapshot of the provider fields — taken on the UI thread, used by the
/// worker so no lock is held across the network call.
#[derive(Clone)]
pub struct AiConf {
    pub provider: AiProvider,
    pub endpoint: String,
    pub model: String,
    pub key: String,
    /// Offer the provider's web search (Anthropic only for now).
    pub web_search: bool,
    /// Look lyrics up on LRCLIB when a file's tags have none (lyrics.rs).
    pub lyrics_online: bool,
    /// A camera is set up: the camera_* scenes can be planned.
    pub camera: bool,
    /// Dancers in the show (Timeline::dancers); off plans none.
    pub dancers: bool,
    pub choices: choices::Choices,
}

impl AiConf {
    pub fn from_settings(s: &crate::config::Settings) -> Self {
        let p = s.ai_provider;
        // Paste-proofing: strip quotes, whitespace and a stray "Bearer ".
        let clean = |v: String| {
            let v = v.trim().trim_matches('"').trim_matches('\'').trim();
            v.strip_prefix("Bearer ").unwrap_or(v).trim().to_string()
        };
        let key = if s.ai_key.trim().is_empty() {
            p.env_keys()
                .iter()
                .find_map(|k| std::env::var(k).ok())
                .map(clean)
                .filter(|v| !v.is_empty())
                .unwrap_or_default()
        } else {
            clean(s.ai_key.clone())
        };
        Self {
            provider: p,
            endpoint: if s.ai_endpoint.trim().is_empty() {
                p.default_endpoint().into()
            } else {
                s.ai_endpoint.trim().into()
            },
            model: if s.ai_model.trim().is_empty() {
                p.default_model().into()
            } else {
                s.ai_model.trim().into()
            },
            key,
            web_search: s.ai_web_search,
            lyrics_online: s.lyrics_online,
            camera: !s.camera.trim().is_empty(),
            dancers: true,
            choices: s.ai_choices.clone(),
        }
    }
}

// ---------------------------------------------------------------------------
// Local analysis — energy / onsets / vocal / air per bar, plus structure.
// ---------------------------------------------------------------------------

/// Per-bar features and detected structure for one clip.
pub struct ClipAnalysis {
    pub clip: usize,
    pub name: String,
    pub bpm: f64,
    pub bars: usize,
    pub beats: f64,
    /// Mean RMS per bar, normalised 0..1.
    pub energy: Vec<f32>,
    /// Onset density per bar (fraction of hops above an adaptive floor), 0..1.
    pub onsets: Vec<f32>,
    /// Vocal likelihood 0..1 (tonal, sustained mid-band energy).
    pub vocal: Vec<f32>,
    /// >5 kHz energy share per bar — risers and bright sections lift this.
    pub air: Vec<f32>,
    /// Labelled spans: (kind, from_bar, to_bar inclusive).
    pub sections: Vec<(String, usize, usize)>,
    /// The same labels unmerged, one per ~4-bar phrase block. This is the
    /// granularity the model plans at.
    pub blocks: Vec<(String, usize, usize)>,
    /// Bar indices where a drop lands.
    pub drops: Vec<usize>,
    /// (from_bar, to_bar) build-ups preceding drops.
    pub builds: Vec<(usize, usize)>,
    /// (from_bar, to_bar) vocal-heavy spans.
    pub vocals: Vec<(usize, usize)>,
    /// Drum-fill bars (onset spikes) — phrase ends, strobe/stutter material.
    pub fills: Vec<usize>,
    /// Confirmed short drum or bass runs (bar, closing eighths to chop).
    pub rolls: Vec<(usize, usize)>,
    /// Onset density per beat, 0..1 — where a fill's hits actually are
    /// (rolls start mid-bar and cross the bar line).
    pub beat_onsets: Vec<f32>,
    /// Seconds into the file of beat 0 (the grid the bars count on).
    pub first_beat: f64,
    /// The beat map when the tempo moves (`Clip::beat_times`).
    pub beat_times: Vec<f64>,
    /// Sung words placed on this file (beat from the clip's beat 0, word),
    /// from its lyrics when they line up: text cues with "seq":"sung".
    pub words: Vec<(f64, String)>,
    /// The lyric lines those words make, in order: sung text goes up a whole
    /// line at a time (owner: words went missing off the end of a line).
    pub lines: Vec<SungLine>,
    /// Every lyric word (normalised), placed or not: a phrase from the
    /// lyrics that isn't where a placed line is sung has no place to go.
    pub lyric_words: Vec<String>,
    /// Stutters (`stutter_spans`): (first beat, beats, slices per beat).
    pub stutters: Vec<(f64, f64, u32)>,
    /// The phrase grid the sections were cut on: the bar each run of 4-bar
    /// phrases starts on (`Clip::phrases`, in bars).
    pub phrase_marks: Vec<usize>,
}

impl ClipAnalysis {
    /// Compare the two halves of this phrase. A busy drum return can
    /// move a level mastered track even when its loudness barely changes.
    fn phrase_lift(&self, i: usize) -> f32 {
        let (_, s, e) = self.blocks[i];
        let mid = s + (e + 1 - s) / 2;
        if mid == s {
            return 0.0;
        }
        let change = |v: &[f32]| mean(&v[mid..=e]) - mean(&v[s..mid]);
        change(&self.energy) + change(&self.onsets) * 0.5
    }

    fn block_delta(&self, i: usize, values: &[f32]) -> i32 {
        if i == 0 { return 0; }
        let level = |j: usize| {
            let (_, s, e) = self.blocks[j];
            mean(&values[s..=e])
        };
        ((level(i) - level(i - 1)) * 100.0).round() as i32
    }

    /// Give a drumless passage space. On a sustained peak let every
    /// second full phrase carry one evolving subject, then answer again.
    fn wide_phrase(&self, i: usize) -> bool {
        let (kind, s, e) = &self.blocks[i];
        let drums = mean(&self.onsets[*s..=*e]);
        match kind.as_str() {
            "groove" => self.phrase_lift(i) < -0.1
                || (drums < 0.30 && mean(&self.energy[*s..=*e]) < 0.5),
            "build" => drums < 0.08,
            "peak" => {
                let preceding = self.blocks[..i].iter().rev()
                    .take_while(|(k, _, _)| k == "peak").count();
                preceding % 2 == 1 && self.phrase_lift(i) < 0.12
            }
            _ => false,
        }
    }

    /// Optional scene changes within a phrase, in beats from its downbeat.
    /// Fills and stutters have their own timing from the recording.
    fn cut_offsets(&self, i: usize) -> Vec<usize> {
        let (kind, start, end) = &self.blocks[i];
        let span = (end + 1 - start) * 4;
        let into_drop = self.blocks.get(i + 1).is_some_and(|(k, _, _)| k == "drop");
        if self.wide_phrase(i) {
            return Vec::new();
        }
        match kind.as_str() {
            "build" if into_drop && span >= 8 => [8, 4, 2, 1]
                .into_iter()
                .filter(|&remaining| remaining < span)
                .map(|remaining| span - remaining)
                .collect(),
            "groove" | "drop" | "peak" | "build" if span >= 16 => vec![8],
            _ => Vec::new(),
        }
    }
}

/// One placed lyric line in beats: from its first word to where the singing
/// of it ends, and its words' run in `ClipAnalysis::words`.
#[derive(Clone, Debug, Default)]
pub struct SungLine {
    pub b0: f64,
    pub b1: f64,
    pub text: String,
    pub first: usize,
    pub n: usize,
}

/// The song's vocal likelihood (0..1-ish, tonal sustained mid-band energy)
/// and how many values a second: what `lyrics::align` slides the lyrics on.
pub fn vocal_curve(song: &crate::song::Song) -> (Vec<f32>, f64) {
    let (rms, mid_share, _air, mid_flat, _low) = band_frames(&song.mono, song.sr);
    (vocal_envelope(&rms, &mid_share, &mid_flat), song.sr as f64 / HOP as f64)
}

/// Full analysis from decoded audio (`Song::load` result), measured on the
/// grid `bpm` / `first_beat` — pass the timeline clip's grid, not the
/// song's, so a grid nudged in the editor still lines the bars up with the
/// beats the cues are placed on.
pub fn analyze_song(
    clip: usize,
    song: &crate::song::Song,
    bpm: f64,
    first_beat: f64,
    times: &[f64],
    phrases: &[f64],
) -> ClipAnalysis {
    let (rms, mid_share, air_share, mid_flat, low) = band_frames(&song.mono, song.sr);
    let vocal = vocal_envelope(&rms, &mid_share, &mid_flat);
    let beats = crate::timeline::grid_beat(bpm, first_beat, times, song.duration).max(0.0);
    let bars = (beats / 4.0).ceil() as usize;
    let time_of = |b: f64| crate::timeline::grid_time(bpm, first_beat, times, b);
    let hop_at_beat = |b: f64| (time_of(b) * song.sr as f64 / HOP as f64).max(0.0) as usize;

    let mut energy = vec![0.0f32; bars];
    let mut onsets = vec![0.0f32; bars];
    let mut voc = vec![0.0f32; bars];
    let mut air = vec![0.0f32; bars];
    let mut mids = vec![0.0f32; bars];
    let on_floor = onset_floor(&song.onsets);
    for bar in 0..bars {
        let h0 = hop_at_beat(bar as f64 * 4.0);
        let h1 = hop_at_beat(bar as f64 * 4.0 + 4.0).min(rms.len());
        if h1 <= h0 {
            break;
        }
        energy[bar] = mean(&rms[h0..h1]);
        onsets[bar] = rms[h0..h1]
            .iter()
            .enumerate()
            .filter(|(i, _)| song.onsets.get(h0 + i).is_some_and(|&v| v > on_floor))
            .count() as f32
            / (h1 - h0) as f32;
        voc[bar] = mean(&vocal[h0.min(vocal.len() - 1)..h1.min(vocal.len())]);
        air[bar] = mean(&air_share[h0.min(air_share.len() - 1)..h1.min(air_share.len())]);
        mids[bar] = mean(&mid_share[h0.min(mid_share.len() - 1)..h1.min(mid_share.len())]);
    }
    norm_inplace(&mut energy);
    norm_inplace(&mut onsets);
    norm_inplace(&mut voc);
    let anchors = drop_anchors(&rms, &mid_share, &air_share, &low, song.sr as f64 / HOP as f64, &time_of, beats);
    let marks = phrase_bars(phrases);
    let mut a = finish_analysis(clip, &song.name, bpm, beats, energy, onsets, voc, air, mids, &anchors, &marks);
    // Add performance accents only after fixing the musical grid. A roll
    // must never create a new phrase or chop the start of a sustained drop.
    a.rolls = roll_fills(&song.onsets, &low, song.sr as f64 / HOP as f64, &time_of, bars);
    a.rolls.retain(|&(f, _)| {
        (((f + 1) * 4) as f64) < beats && a.energy[f] > 0.35
            && !a.drops.iter().any(|&d| f == d || f == d + 1)
    });
    a.fills.extend(a.rolls.iter().map(|&(f, _)| f));
    a.fills.sort_unstable();
    a.fills.dedup();
    a.beat_onsets = beat_density(&song.onsets, on_floor, song.sr as f64 / HOP as f64, &time_of, beats);
    a.stutters = stutter_spans(&stutter_curve(song, &time_of, beats));
    a.first_beat = first_beat;
    a.beat_times = times.to_vec();
    a
}

/// Analysis from a clip's cached strip data (used when the audio file is
/// missing): energy from the ~1600-point overview, onsets from the stored
/// envelope. Vocal/air can't be recovered — reported as silence.
pub fn analyze_cached(clip: usize, c: &Clip) -> ClipAnalysis {
    let beats = c.beat_at(c.duration_s).max(0.0);
    let bars = (beats / 4.0).ceil() as usize;
    let mut energy = vec![0.0f32; bars];
    let mut onsets = vec![0.0f32; bars];
    let on_floor = onset_floor(&c.onsets);
    for bar in 0..bars {
        // Overview is a fixed-res strip, not beat-aligned — map by position.
        let f0 = (bar as f64 / bars as f64 * c.overview.len() as f64) as usize;
        let f1 = (((bar + 1) as f64 / bars as f64) * c.overview.len() as f64) as usize;
        if f1 > f0 {
            energy[bar] = mean(&c.overview[f0..f1.min(c.overview.len())]);
        }
        let h0 = c.time_at(bar as f64 * 4.0) * c.onset_fps;
        let h1 = c.time_at((bar as f64 + 1.0) * 4.0) * c.onset_fps;
        let (h0, h1) = (h0.max(0.0) as usize, (h1.max(0.0) as usize).min(c.onsets.len()));
        if h1 > h0 {
            onsets[bar] = c.onsets[h0..h1].iter().filter(|&&v| v > on_floor).count() as f32
                / (h1 - h0) as f32;
        }
    }
    norm_inplace(&mut energy);
    norm_inplace(&mut onsets);
    let mut a = finish_analysis(
        clip,
        &c.name,
        c.bpm,
        beats,
        energy,
        onsets,
        vec![0.0; bars],
        vec![0.0; bars],
        vec![0.0; bars],
        &[],
        &phrase_bars(&c.phrases),
    );
    a.first_beat = c.first_beat;
    a.beat_times = c.beat_times.clone();
    a
}

/// `Clip::phrases` (beats) as bars.
fn phrase_bars(phrases: &[f64]) -> Vec<usize> {
    let mut v: Vec<usize> = phrases.iter().map(|&b| (b / 4.0).round().max(0.0) as usize).collect();
    v.dedup();
    v
}

/// A drop that may re-anchor the phrase grid (`drop_anchors`).
#[derive(Clone, Copy, Debug)]
struct Anchor {
    /// The grid moves for bars after this one.
    from: usize,
    drop: usize,
    /// How much the music changes, after the drop, on each bar mod 4.
    by_phase: [f32; 4],
}

/// Drops that re-anchor the phrase grid: (the bar the kick-less stretch
/// began on, the bar the kick lands back on). A drop is the kick back at
/// full level on a downbeat and staying (7 of the next 8 beats) after six
/// bars mostly without it. Only drops on a bar line count: one a beat off
/// says nothing about the bar.
fn drop_anchors(
    rms: &[f32],
    mid_share: &[f32],
    air_share: &[f32],
    low: &[f32],
    hops_per_s: f64,
    time_of: &dyn Fn(f64) -> f64,
    beats: f64,
) -> Vec<Anchor> {
    let n = beats.floor().max(0.0) as usize;
    let win = (0.12 * hops_per_s).ceil().max(1.0) as usize;
    // The low band over the first 120 ms of each beat, in dB.
    let kick: Vec<f32> = (0..n)
        .map(|i| {
            let h0 = (time_of(i as f64) * hops_per_s).max(0.0) as usize;
            let h1 = (h0 + win).min(low.len());
            let e = if h1 > h0 {
                (h0..h1).map(|h| low[h]).sum::<f32>() / (h1 - h0) as f32
            } else {
                0.0
            };
            20.0 * (e + 1e-6).log10()
        })
        .collect();
    if n < 64 {
        return Vec::new();
    }
    // A drop: the kick jumps on a downbeat (4 dB over the 6 bars before,
    // which sat 8 dB under the track's full level) and stays there for the
    // next two bars. A breakdown is rarely silent (Silence keeps its pads
    // and a soft pulse), so the jump, not an empty low end, marks it.
    let full = quantile(&kick, 0.75);
    let med = |a: usize, b: usize| quantile(&kick[a..b.min(n)], 0.5);
    let mut drops = Vec::new();
    let mut i = 24;
    while i + 8 < n {
        let (before, bar1, bar2) = (med(i - 24, i), med(i, i + 4), med(i + 4, i + 8));
        // Both bars: a kick pickup on the bar before the drop is not it.
        if kick[i] >= before + 4.0
            && bar1.min(bar2) >= before + 4.0
            && bar1.min(bar2) >= full - 8.0
            && before <= full - 8.0
        {
            if i % 4 == 0 {
                drops.push(i / 4);
            }
            i += 32;
        } else {
            i += 1;
        }
    }
    // Where the changes after each drop fall, by bar mod 4: two bars of
    // four bands (low, mid, air, overall, in dB) against the two before,
    // at every bar line. A drop only moves the grid when the music after it
    // agrees (The Reflex's kick comes in on bar 11, three bars into its
    // phrase, and its sections stay on the bar-0 grid).
    let lvl = |v: f32| 20.0 * (v + 1e-6).log10();
    let feats: Vec<[f32; 4]> = (0..n)
        .map(|i| {
            let h0 = (time_of(i as f64) * hops_per_s).max(0.0) as usize;
            let h1 = ((time_of(i as f64 + 1.0) * hops_per_s).max(0.0) as usize)
                .min(rms.len())
                .min(low.len())
                .min(mid_share.len())
                .min(air_share.len());
            if h1 <= h0 {
                return [-120.0; 4];
            }
            let k = (h1 - h0) as f32;
            let r = rms[h0..h1].iter().sum::<f32>() / k;
            let m = (h0..h1).map(|h| rms[h] * mid_share[h]).sum::<f32>() / k;
            let a = (h0..h1).map(|h| rms[h] * air_share[h]).sum::<f32>() / k;
            let l = low[h0..h1].iter().sum::<f32>() / k;
            [lvl(l), lvl(m), lvl(a), lvl(r)]
        })
        .collect();
    let bars = n / 4;
    let line = |b: usize| -> f32 {
        if b < 2 || b + 2 > bars {
            return 0.0;
        }
        let avg = |a: usize, z: usize, j: usize| feats[a..z].iter().map(|f| f[j]).sum::<f32>() / (z - a) as f32;
        (0..4)
            .map(|j| {
                let d = avg(b * 4, b * 4 + 8, j) - avg(b * 4 - 8, b * 4, j);
                d * d
            })
            .sum::<f32>()
            .sqrt()
    };
    let lines: Vec<f32> = (0..bars).map(line).collect();
    let cap = quantile(&lines, 0.95);
    let out: Vec<Anchor> = drops
        .iter()
        .enumerate()
        .map(|(k, &d)| {
            let end = drops.get(k + 1).copied().unwrap_or(bars).min(d + 32).min(bars);
            let mut by_phase = [0.0f32; 4];
            for b in d..end {
                by_phase[b % 4] += lines[b].min(cap);
            }
            // The grid re-anchors over the 8 bars before the drop: a build
            // counts down to its drop, and the breakdown before it was
            // heard on the old grid (Silence: 101 on the old grid, owner:
            // "now it cuts a bar too soon" at 100; then 104, 108).
            Anchor { from: d.saturating_sub(8), drop: d, by_phase }
        })
        .collect();
    if std::env::var("TRIPPIN_AI_DEBUG").is_ok() {
        for a in &out {
            eprintln!("drop at bar {} (from {}), changes after it by phase {:?} (kick full {full:.1} dB)", a.drop, a.from, a.by_phase);
        }
    }
    out
}

/// One FFT pass per HOP: RMS plus band shares and mid-band spectral flatness
/// (the vocal heuristic's raw material).
fn band_frames(mono: &[f32], sr: u32) -> (Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>) {
    // (rms, mid share, air share, mid flatness, low-band level under 150 Hz)
    let fft = FftPlanner::new().plan_fft_forward(FFT_SIZE);
    let window: Vec<f32> = (0..FFT_SIZE)
        .map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / FFT_SIZE as f32).cos())
        .collect();
    let hz = sr as f32 / FFT_SIZE as f32;
    let mid = |i: usize| (300.0..3400.0).contains(&(i as f32 * hz));
    let bass = |i: usize| i as f32 * hz < 150.0;
    let air = |i: usize| i as f32 * hz > 5000.0;
    let n = mono.len() / HOP;
    let (mut rms, mut mid_s, mut air_s, mut flat, mut bass_s) = (
        Vec::with_capacity(n),
        Vec::with_capacity(n),
        Vec::with_capacity(n),
        Vec::with_capacity(n),
        Vec::with_capacity(n),
    );
    let mut spec = vec![Complex::new(0.0f32, 0.0); FFT_SIZE];
    for h in 0..n {
        let frame = &mono[h * HOP..(h * HOP + FFT_SIZE).min(mono.len())];
        let mut e = 0.0f32;
        for (i, (&s, &w)) in frame.iter().zip(&window).enumerate() {
            e += s * s;
            spec[i] = Complex::new(s * w, 0.0);
        }
        for c in &mut spec[frame.len()..] {
            *c = Complex::new(0.0, 0.0);
        }
        rms.push((e / FFT_SIZE as f32).sqrt());
        fft.process(&mut spec);
        let (mut lo, mut mi, mut ai, mut mid_g, mut mid_a, mut mid_n) =
            (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0usize);
        let mut lo2 = 0.0f32;
        for (i, c) in spec[..FFT_SIZE / 2].iter().enumerate() {
            let m = c.norm();
            if bass(i) {
                lo += m;
                lo2 += m * m;
            } else if mid(i) {
                mi += m;
                mid_g += (m + 1e-6).ln();
                mid_a += m;
                mid_n += 1;
            } else if air(i) {
                ai += m;
            }
        }
        let total = lo + mi + ai + 1e-9;
        // Shares are meaningless in silence (noise floor dominates) — gate
        // them by the frame's own loudness.
        let gate = ((e / FFT_SIZE as f32).sqrt() * 25.0).min(1.0);
        mid_s.push(mi / total * gate);
        bass_s.push(lo2.sqrt() / FFT_SIZE as f32);
        air_s.push(ai / total * gate);
        flat.push(if mid_n > 0 {
            ((mid_g / mid_n as f32).exp()) / (mid_a / mid_n as f32 + 1e-9)
        } else {
            1.0
        });
    }
    (rms, mid_s, air_s, flat, bass_s)
}

/// Sustained *tonal* mid-band energy = vocals (and sustained synth leads —
/// close enough for arrangement purposes). Smoothed over ~1 s.
fn vocal_envelope(rms: &[f32], mid_share: &[f32], flat: &[f32]) -> Vec<f32> {
    let n = rms.len();
    let mut out = vec![0.0f32; n];
    let mut ema = 0.0f32;
    let alpha = 0.08f32; // ~1 s at 86 hops/sec
    for i in 0..n {
        let raw = mid_share[i] * (1.0 - flat[i]).max(0.0) * (rms[i] * 8.0).min(1.0);
        ema += alpha * (raw - ema);
        out[i] = ema;
    }
    out
}

/// Onset threshold: median + spread so quiet sections still register.
fn onset_floor(env: &[f32]) -> f32 {
    if env.is_empty() {
        return f32::MAX;
    }
    let mut v: Vec<f32> = env.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let med = v[v.len() / 2];
    med + (v[(v.len() as f32 * 0.9) as usize] - med) * 0.3
}

/// Fraction of onset-envelope hops above `floor` in each beat.
fn beat_density(env: &[f32], floor: f32, fps: f64, time_of: &dyn Fn(f64) -> f64, beats: f64) -> Vec<f32> {
    let n = beats.ceil().max(0.0) as usize;
    (0..n)
        .map(|b| {
            let h0 = (time_of(b as f64) * fps).max(0.0) as usize;
            let h1 = ((time_of((b + 1) as f64) * fps).max(0.0) as usize).min(env.len());
            if h1 <= h0 {
                return 0.0;
            }
            env[h0..h1].iter().filter(|&&v| v > floor).count() as f32 / (h1 - h0) as f32
        })
        .collect()
}

/// Look for a run of eighth-note attacks in the last two beats of a bar.
/// A sub-bass pickup can disappear in broadband flux, so measure its rise
/// independently. Use the file's beat map, including tempo changes.
fn roll_fills(
    flux: &[f32], low: &[f32], fps: f64, time_of: &dyn Fn(f64) -> f64, bars: usize,
) -> Vec<(usize, usize)> {
    let mut drums = Vec::new();
    let mut bass = Vec::new();
    let lag = (0.035 * fps).round().max(1.0) as usize;
    for i in 0..bars * 8 {
        let beat = i as f64 * 0.5;
        // Each FFT frame starts before the transient it measures. Keep
        // neighbouring windows disjoint even at fast tempos.
        let t = time_of(beat);
        let window = ((time_of(beat + 0.5) - t) * 0.42).clamp(0.0, 0.072);
        let centre = t * fps - FFT_SIZE as f64 / (2 * HOP) as f64;
        let lo = (centre - window * fps).ceil().max(0.0) as usize;
        let hi = (centre + window * fps).ceil().max(0.0) as usize;
        drums.push((lo..hi.min(flux.len())).map(|h| flux[h]).fold(0.0, f32::max));
        bass.push((lo.max(lag)..hi.min(low.len())).map(|h| low[h] - low[h - lag]).fold(0.0, f32::max));
    }
    let mut fills = roll_bars(&drums);
    fills.extend(roll_bars(&bass));
    fills.sort_unstable_by_key(|&(f, len)| (f, std::cmp::Reverse(len)));
    fills.dedup_by_key(|r| r.0);
    fills
}

/// Three successive strong attacks, unusually busy compared with nearby
/// bars. The weakest hit sets the score so a lone kick can't carry a roll.
/// Return the bar and the number of eighths to chop, ending on the one.
fn roll_bars(hits: &[f32]) -> Vec<(usize, usize)> {
    let floor = (0.66 * quantile(hits, 0.9)).max(1e-5);
    let run = |h: &[f32]| h[0].min(h[1]).min(h[2]);
    let density: Vec<_> = hits.chunks_exact(8)
        .map(|bar| bar.windows(3).map(run).fold(0.0, f32::max))
        .collect();
    let mut out = Vec::new();
    for (i, bar) in hits.chunks_exact(8).enumerate().skip(3) {
        let around: Vec<_> = (i - 3..(i + 4).min(density.len()))
            .filter(|&j| j != i).map(|j| density[j]).collect();
        let threshold = floor.max(1.30 * quantile(&around, 0.5));
        if run(&bar[4..]) >= threshold {
            out.push((i, 4));
        } else if run(&bar[5..]) >= threshold {
            out.push((i, 3));
        }
    }
    out
}

/// The beats a fill's hits actually cover, around fill bar `f`: the dense
/// run (onset density well above the surrounding bars) that ends in or at
/// the fill bar, reaching back into the bar before if the roll starts
/// there. Falls back to the bar's last two beats.
fn fill_span(a: &ClipAnalysis, f: usize) -> (f64, f64) {
    if let Some(&(_, eighths)) = a.rolls.iter().find(|r| r.0 == f) {
        let end = ((f + 1) * 4) as f64;
        return (end - eighths as f64 * 0.5, end);
    }
    let fb = f * 4;
    let fallback = ((fb + 2) as f64, (fb + 4) as f64);
    let d = &a.beat_onsets;
    if d.len() < fb + 4 {
        return fallback;
    }
    let ctx: Vec<f32> = (fb.saturating_sub(16)..fb.saturating_sub(4)).map(|b| d[b]).collect();
    if ctx.len() < 4 {
        return fallback;
    }
    let m = quantile(&ctx, 0.5);
    let dense = |b: usize| d[b] >= (1.35 * m).max(0.15);
    let Some(end) = (fb..fb + 4).rev().find(|&b| dense(b)) else {
        return fallback;
    };
    let mut start = end;
    while start > fb.saturating_sub(4) && dense(start - 1) && end - start < 7 {
        start -= 1;
    }
    (start as f64, (end + 1) as f64)
}

/// Sections, fills and drop/build/vocal markers from the per-bar arrays.
///
/// Structure comes from *change*, not loudness: a lot of house holds one
/// energy level for the whole track, and its arrangement moves by swapping
/// instruments, vocals and hats in and out on phrase lines — usually right
/// after a drum fill. So section boundaries are peaks of a novelty curve
/// over all the per-bar features (z-scored, so each counts equally),
/// boosted where the previous bar is a fill, snapped onto the phrase grid
/// those boundaries vote for, and kept at least 4 bars apart. Section kinds
/// are then relative to the track's own level, so a flat track still has
/// light and shade.
#[allow(clippy::too_many_arguments)]
fn finish_analysis(
    clip: usize,
    name: &str,
    bpm: f64,
    beats: f64,
    energy: Vec<f32>,
    onsets: Vec<f32>,
    vocal: Vec<f32>,
    air: Vec<f32>,
    mid: Vec<f32>,
    anchors: &[Anchor],
    marks: &[usize],
) -> ClipAnalysis {
    let bars = energy.len();
    let fills = find_fills(&energy, &onsets);
    let (bounds, phrase_marks) = find_boundaries(&energy, &onsets, &vocal, &air, &mid, &fills, anchors, marks);

    // Sections between boundaries, labelled against the track's own level.
    let mut spans: Vec<(usize, usize)> = Vec::new();
    for (i, &s) in bounds.iter().enumerate() {
        let e = bounds.get(i + 1).map_or(bars, |&n| n) - 1;
        if e >= s {
            spans.push((s, e));
        }
    }
    let active: Vec<f32> = energy.iter().copied().filter(|&e| e > 0.08).collect();
    let med = quantile(&active, 0.5);
    let p75 = quantile(&active, 0.75);
    let sec_mean: Vec<f32> = spans.iter().map(|&(s, e)| mean(&energy[s..=e])).collect();
    let first_loud = sec_mean.iter().position(|&m| m >= 0.35 && m >= med - 0.12);
    let mut kinds: Vec<&str> = Vec::new();
    let mut drops = Vec::new();
    for (i, &(s, e)) in spans.iter().enumerate() {
        let m = sec_mean[i];
        let calm = m < 0.35 || m < med - 0.12;
        let kind = if m < 0.08 {
            "silent"
        } else if calm {
            if first_loud.is_none_or(|f| i < f) {
                "intro"
            } else if e + 1 == bars || i + 1 == spans.len() {
                "outro"
            } else {
                "breakdown"
            }
        } else {
            // A drop: this section lands well above the one before it.
            let prev = i.checked_sub(1).map(|p| sec_mean[p]);
            // (Not out of a lead-in: Silence's music starting after its
            // silent first bar was a "drop" on bar 1.)
            let lift = prev.is_some_and(|p| m - p >= 0.12 && (p < med || m >= p75)) && i.checked_sub(1).is_some_and(|p| spans[p].1 - spans[p].0 >= 3);
            if lift {
                drops.push(s);
                "drop"
            } else if m >= p75 && m >= med + 0.04 {
                "peak"
            } else {
                "groove"
            }
        };
        kinds.push(kind);
    }
    // A track with no contrast big enough for a drop still gets one climax:
    // the first section start at the loudest level.
    if drops.is_empty() {
        if let Some(i) = (1..spans.len())
            .filter(|&i| kinds[i] == "peak")
            .max_by(|&a, &b| sec_mean[a].total_cmp(&sec_mean[b]))
        {
            kinds[i] = "drop";
            drops.push(spans[i].0);
        }
    }
    // A dense first bar of the chorus is often louder than the four
    // quiet bars behind it. It is a landing, not a roll leading into it.
    // Keep the pre-drop bar and collapse adjacent detections to one hit.
    let fills = playable_fills(&fills, &drops, &onsets);

    // Builds: the last bars before each drop (up to 4, back to the previous
    // boundary) when they rise or hold a fill.
    let mut builds = Vec::new();
    for &d in &drops {
        let s = d.saturating_sub(4).max(bounds.iter().copied().filter(|&b| b < d).max().unwrap_or(0));
        if d - s >= 2 {
            let rising = energy[d - 1] > energy[s] + 0.03 || air[d - 1] > air[s] + 0.03;
            if rising || fills.contains(&(d - 1)) {
                builds.push((s, d - 1));
            }
        }
    }
    // Vocal spans: ≥4-bar runs over the floor.
    let mut vocals = Vec::new();
    let mut run = None;
    for b in 0..bars {
        if vocal[b] > 0.65 {
            run.get_or_insert(b);
        } else if let Some(s) = run.take() {
            if b - s >= 4 {
                vocals.push((s, b - 1));
            }
        }
    }
    if let Some(s) = run.take().filter(|s| bars - s >= 4) {
        vocals.push((s, bars - 1));
    }

    // Follow the editor's phrase lines even through a section with no
    // detectable change. A pickup or an edit can shorten a phrase.
    let mut sections: Vec<(String, usize, usize)> = Vec::new();
    let mut blocks: Vec<(String, usize, usize)> = Vec::new();
    for (i, &(s, e)) in spans.iter().enumerate() {
        let kind = kinds[i];
        sections.push((kind.to_string(), s, e));
        let mut b = s;
        while b <= e {
            let run = phrase_marks.partition_point(|&m| m <= b);
            let origin = if run == 0 { 0 } else { phrase_marks[run - 1] };
            let mut next = b + 4 - (b - origin) % 4;
            if let Some(&mark) = phrase_marks.get(run) {
                next = next.min(mark);
            }
            // Fold a lone pickup into the opening block when there is no
            // silent lead-in. An explicit editor mark always wins.
            if b == 0 && next == 1 && marks.is_empty() && e >= 4 {
                next = phrase_marks.get(1).copied().unwrap_or(5).min(5);
            }
            let mut be = (next - 1).min(e);
            if e == be + 1 && !phrase_marks.contains(&e) {
                be = e;
            }
            let k = if builds.iter().any(|&(bs, bd)| b >= bs && be <= bd) && (kind != "drop" || b != s) {
                "build"
            } else if kind == "drop" && b > s {
                if mean(&energy[b..=be]) >= p75 { "peak" } else { "groove" }
            } else if kind == "groove" && mean(&energy[b..=be]) < 0.36 && mean(&onsets[b..=be]) < 0.15 {
                "breakdown"
            } else {
                kind
            };
            blocks.push((k.to_string(), b, be));
            b = be + 1;
        }
    }
    ClipAnalysis {
        clip,
        name: name.into(),
        bpm,
        bars,
        beats,
        energy,
        onsets,
        vocal,
        air,
        sections,
        blocks,
        drops,
        builds,
        vocals,
        fills,
        rolls: Vec::new(),
        beat_onsets: Vec::new(),
        first_beat: 0.0,
        beat_times: Vec::new(),
        words: Vec::new(),
        lines: Vec::new(),
        lyric_words: Vec::new(),
        stutters: Vec::new(),
        phrase_marks,
    }
}

/// Drum-fill bars: onset density well above the surrounding bars (a roll,
/// a snare build, a tom run) — they end phrases, so the bar after one is
/// where arrangements change.
fn find_fills(energy: &[f32], onsets: &[f32]) -> Vec<usize> {
    let bars = onsets.len();
    (1..bars)
        .filter(|&b| {
            let around: Vec<f32> = (b.saturating_sub(4)..(b + 5).min(bars))
                .filter(|&i| i != b)
                .map(|i| onsets[i])
                .collect();
            let med = quantile(&around, 0.5);
            onsets[b] >= 0.5 && onsets[b] >= 1.3 * med && energy[b] > 0.15
        })
        .collect()
}

fn playable_fills(candidates: &[usize], drops: &[usize], onsets: &[f32]) -> Vec<usize> {
    let mut fills = Vec::new();
    let mut previous = None;
    for &f in candidates {
        if drops.iter().any(|&d| f == d || f == d + 1) {
            continue;
        }
        if previous == f.checked_sub(1) && let Some(last) = fills.last_mut() {
            if onsets[f] >= onsets[*last] { *last = f; }
        } else {
            fills.push(f);
        }
        previous = Some(f);
    }
    fills
}

fn repeated_half_phrase(bounds: &[usize], phase: usize, energy: &[f32], drums: &[f32]) -> Option<usize> {
    let mut run = Vec::new();
    for &b in bounds {
        if b < 2 || b + 2 > energy.len() { continue; }
        let step = |v: &[f32]| mean(&v[b..b + 2]) - mean(&v[b - 2..b]);
        let lift = step(energy);
        if lift.abs() < 0.18 || step(drums) * lift.signum() < 0.18 { continue; }
        if b % 4 != (phase + 2) % 4 {
            run.clear();
            continue;
        }
        if run.last().is_some_and(|&(prev, _)| b - prev > 32) { run.clear(); }
        run.push((b, lift));
        if run.len() >= 3 && run.iter().any(|&(_, x)| x * lift < 0.0) {
            return Some(run[0].0);
        }
    }
    None
}

/// Section starts (always including bar 0), see `finish_analysis`.
fn find_boundaries(
    energy: &[f32],
    onsets: &[f32],
    vocal: &[f32],
    air: &[f32],
    mid: &[f32],
    fills: &[usize],
    anchors: &[Anchor],
    marks: &[usize],
) -> (Vec<usize>, Vec<usize>) {
    let bars = energy.len();
    if bars < 8 {
        return (vec![0], marks.to_vec());
    }
    let z = |v: &[f32]| -> Vec<f32> {
        let m = mean(v);
        let sd = (v.iter().map(|x| (x - m) * (x - m)).sum::<f32>() / v.len() as f32).sqrt();
        if sd < 1e-6 {
            vec![0.0; v.len()]
        } else {
            v.iter().map(|x| (x - m) / sd).collect()
        }
    };
    // A 3-bar median first: a single drop-out bar or fill is an event, not
    // a section change, and would otherwise spike the novelty both sides.
    let med3 = |v: &[f32]| -> Vec<f32> {
        (0..v.len())
            .map(|i| {
                let mut w = [v[i.saturating_sub(1)], v[i], v[(i + 1).min(v.len() - 1)]];
                w.sort_by(|a, b| a.total_cmp(b));
                w[1]
            })
            .collect()
    };
    let feats = [
        z(&med3(energy)),
        z(&med3(onsets)),
        z(&med3(vocal)),
        z(&med3(air)),
        z(&med3(mid)),
    ];
    // Novelty: distance between the 4 bars before and the 4 bars after,
    // plus half the bar-to-bar jump so a change that ramps (a build into a
    // drop) still lands on the bar where it actually hits. An isolated fill
    // on the bar before is the classic phrase-end tell.
    let w = 4usize;
    let mut score = vec![0.0f32; bars];
    for b in 2..bars - 1 {
        let (a, c) = (b.saturating_sub(w), (b + w).min(bars));
        let d2: f32 = feats
            .iter()
            .map(|f| {
                let d = mean(&f[b..c]) - mean(&f[a..b]);
                d * d
            })
            .sum();
        let edge: f32 = feats
            .iter()
            .map(|f| (f[b] - f[b - 1]) * (f[b] - f[b - 1]))
            .sum::<f32>()
            .sqrt();
        let isolated_fill = fills.contains(&(b - 1)) && !fills.contains(&(b - 2)) && !fills.contains(&b);
        score[b] = (d2.sqrt() + 0.5 * edge) * if isolated_fill { 1.3 } else { 1.0 };
    }
    let inner = &score[2..bars - 1];
    let (m, sd) = {
        let m = mean(inner);
        let sd = (inner.iter().map(|x| (x - m) * (x - m)).sum::<f32>() / inner.len() as f32).sqrt();
        (m, sd)
    };
    if std::env::var("TRIPPIN_AI_DEBUG").is_ok() {
        for (b, s) in score.iter().enumerate() {
            eprintln!("nov {b:3} {s:.2} e {:.2} o {:.2} v {:.2}", energy[b], onsets[b], vocal[b]);
        }
        eprintln!("mean {m:.2} sd {sd:.2}");
    }
    let mut cand: Vec<usize> = (2..bars - 1)
        .filter(|&b| {
            let lo = b.saturating_sub(2);
            let hi = (b + 3).min(bars);
            score[b] > m + 0.5 * sd && (lo..hi).all(|i| score[i] <= score[b])
        })
        .collect();
    // Phrase grid: candidates vote for their bar mod 4 (by score), with a
    // prior for phrases counted from bar 0 (the grid starts on the first
    // downbeat). A peak one bar off the grid always moves onto it: that's a
    // vocal coming in a bar late or a fill leading in, not a new phrase
    // (The Reflex's verses start singing a bar into the phrase, and the
    // boundaries at 17, 33, 105 and 117 shifted every later block, and so
    // every cut, a bar off the music; owner: "the phrasing is off"). A
    // two-bar shift (a real phrase change) only stands when it's strong.
    // The phrases count from the bar the music starts on, not grid bar 0:
    // a beat grid runs back to t = 0, so a track with a silent or swelling
    // lead-in (Silence's Tiesto edit: bar 0 empty, the music on bar 1) put
    // every phrase, and so every cut, a bar early (owner: "the phrasing is
    // out").
    let start = music_start(energy);
    // A drop off the grid re-anchors it from the breakdown on, as the live
    // director does: an edit that drops or adds a bar (Silence's Tiesto
    // edit, a bar short in the breakdown before its 108 drop) shifts every
    // phrase after it (owner: "everything after it off phrase by a bar").
    // Only when the changes after the drop fall on its lines clearly more
    // (1.25x) than on the grid's: a kick coming in mid-phrase is not an edit.
    let mut votes = [0.0f32; 4];
    for &b in &cand {
        votes[b % 4] += score[b];
    }
    votes[start % 4] += 0.3 * votes.iter().sum::<f32>();
    // With no evidence all four votes tie. max_by would choose bar 3.
    let mut phase = (0..4).fold(start, |best, b| if votes[b] > votes[best] { b } else { best });
    // (bar after which, new phase) for each drop that moves the grid.
    let mut shifts: Vec<(usize, usize)> = Vec::new();
    if marks.is_empty() {
        for a in anchors {
            let (cur, q) = (shifts.last().map_or(phase, |s| s.1), a.drop % 4);
            if q != cur && a.by_phase[q] >= 1.25 * a.by_phase[cur] {
                shifts.push((a.from, q));
            }
        }
    } else {
        // The phrasing the user set in the editor (or kept from the last
        // build) wins over all of it.
        phase = marks[0] % 4;
        for &m in &marks[1..] {
            shifts.push((m.saturating_sub(1), m % 4));
        }
    }
    let anchor_at = |b: usize| shifts.iter().filter(|&&(from, _)| b > from).last().map(|&(_, q)| q);
    // The drop that moved the grid is a section start of its own (Silence's
    // kick lands on 108, after a riser from 104).
    for a in anchors.iter().filter(|a| marks.is_empty() && shifts.iter().any(|&(from, _)| from == a.from)) {
        if a.drop + 1 < bars && !cand.contains(&a.drop) {
            cand.push(a.drop);
        }
    }
    // A settled grid (its phase at least twice any other's vote) takes even
    // changes half a phrase off onto its next line: drums cutting out two
    // bars ahead of a pre-drop break (Silence, bar 99 before the 105 drop)
    // made 2-bar blocks and every cut after them off the phrase (owner:
    // "it loses its phrasing around 3 mins in"). Unsettled, a strong one
    // stands as heard.
    let settled = !marks.is_empty() || (0..4).filter(|&p| p != phase).all(|p| votes[phase] >= 2.0 * votes[p]);
    // A drop's grid is as settled as a grid gets.
    let phase_at = |b: usize| anchor_at(b).map_or((phase, settled), |p| (p, true));
    let mut on_line = Vec::new();
    for b in cand.iter_mut() {
        let (ph, set) = phase_at(*b);
        let off = (*b + 4 - ph) % 4;
        if off == 1 {
            *b -= 1;
        } else if off == 3 && *b + 1 < bars {
            *b += 1;
        } else if off == 2 && set && *b + 2 < bars {
            *b += 2;
        }
        on_line.push((*b, (*b + 4 - ph) % 4 == 0));
    }
    cand.retain(|&b| on_line.iter().any(|&(c, ok)| c == b && ok) || score[b] > m + 1.0 * sd);
    cand.sort_unstable();
    if std::env::var("TRIPPIN_AI_DEBUG").is_ok() {
        eprintln!("phrase phase {phase} (music from bar {start}) votes {votes:?} settled {settled} shifts {shifts:?} candidates {cand:?}");
    }
    cand.dedup();
    // At least 4 bars apart: keep the stronger of two close boundaries.
    let mut out: Vec<usize> = vec![0];
    for b in cand {
        let last = *out.last().unwrap();
        if b < 4 {
            continue;
        }
        // A phrase cut short by the edit is a block of its own: 3 bars
        // across a shift (Silence: 101, then 104 on the drop's grid).
        let across = anchor_at(b).is_some() && b % 4 != last % 4;
        if b - last >= 4 || (across && b - last == 3) {
            out.push(b);
        } else if last > 0 && score[b] > score[last] {
            *out.last_mut().unwrap() = b;
        }
    }
    // The lead-in is a block of its own, so the music's first phrase starts
    // where it does.
    if marks.is_empty() && (1..4).contains(&start) && out.get(1).is_none_or(|&b| b > start + 1) {
        out.insert(1, start);
    }
    // Long stretches with no change in sound (a lot of classic house) still
    // phrase: the bar after an isolated fill starts a new section when it's
    // well clear of the others.
    for &f in fills {
        // On the phrase grid too: a fill heard on the downbeat (The Reflex's
        // bars 16, 32 and 116) starts its own phrase, not the next bar's.
        let (ph, set) = phase_at(f + 1);
        let b = match (f + 1 + 4 - ph) % 4 {
            0 => f + 1,
            1 => f,
            3 => f + 2,
            // Half a phrase off: onto the next line of a settled grid, else
            // as heard.
            _ if set => f + 3,
            _ => f + 1,
        };
        let isolated = !fills.contains(&(f + 1)) && f.checked_sub(1).is_none_or(|p| !fills.contains(&p));
        if isolated && b + 4 <= bars && out.iter().all(|&o| o.abs_diff(b) >= 6) {
            out.push(b);
        }
    }
    out.sort_unstable();
    if !marks.is_empty() {
        return (out, marks.to_vec());
    }
    // A two-bar bridge can shift a whole run of choruses. Require three
    // independent, sustained changes on that phase, including both a lift
    // and a release. Never re-anchor on one early vocal or over a manual
    // grid or an established bass anchor.
    if shifts.is_empty() && !settled
        && let Some(b) = repeated_half_phrase(&out, phase, energy, onsets)
    {
        shifts.push((b - 1, b % 4));
    }
    // The grid it phrased on, as the bars each run of phrases starts on.
    let used: Vec<usize> = std::iter::once(phase)
        .chain(shifts.iter().map(|&(from, q)| (from + 1..).find(|b| b % 4 == q).unwrap_or(from + 1)))
        .collect();
    (out, used)
}

/// The bar the music starts on after a lead-in (0 without one): up to 3
/// near-silent bars (under 30% of the track's median energy) and then the
/// track at full level (80%). A fade-in (The Reflex: 0.00 0.04 0.22 0.36
/// against 0.70) or a quiet intro is in the phrase and counts from bar 0.
fn music_start(energy: &[f32]) -> usize {
    let med = quantile(energy, 0.5);
    match energy.iter().take(4).position(|&e| e >= 0.3 * med) {
        Some(b) if b > 0 && energy[b] >= 0.8 * med => b,
        _ => 0,
    }
}

fn quantile(v: &[f32], q: f32) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    s[((s.len() - 1) as f32 * q).round() as usize]
}

/// Log energy in 12 bands from 250 Hz to 5 kHz, one row per HOP (the
/// voice and the instruments' body, not the hats).
fn mid_bands(mono: &[f32], sr: u32) -> Vec<[f32; 12]> {
    let fft = FftPlanner::new().plan_fft_forward(FFT_SIZE);
    let window: Vec<f32> = (0..FFT_SIZE)
        .map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / FFT_SIZE as f32).cos())
        .collect();
    let hz = sr as f32 / FFT_SIZE as f32;
    let edges: Vec<usize> = (0..=12)
        .map(|k| ((250.0 * (5000.0f32 / 250.0).powf(k as f32 / 12.0)) / hz).round() as usize)
        .collect();
    let n = mono.len() / HOP;
    let mut out = Vec::with_capacity(n);
    let mut spec = vec![Complex::new(0.0f32, 0.0); FFT_SIZE];
    for h in 0..n {
        let frame = &mono[h * HOP..(h * HOP + FFT_SIZE).min(mono.len())];
        for (i, (&s, &w)) in frame.iter().zip(&window).enumerate() {
            spec[i] = Complex::new(s * w, 0.0);
        }
        for c in &mut spec[frame.len()..] {
            *c = Complex::new(0.0, 0.0);
        }
        fft.process(&mut spec);
        let mut row = [0.0f32; 12];
        for k in 0..12 {
            let e: f32 = spec[edges[k]..edges[k + 1].max(edges[k] + 1)].iter().map(|c| c.norm_sqr()).sum();
            row[k] = (e + 1e-6).ln();
        }
        out.push(row);
    }
    out
}

/// Stutter spans from `stutter_curve`: beats scoring well over the track's
/// own run (a re-trigger stands out from the song's usual sound; The
/// Reflex's gated "re-re-re" intro scored 3.1 against a median of 0.9),
/// joined across one quiet beat. (first beat, beats, slices per beat).
pub fn stutter_spans(curve: &[(f64, f32, u32)]) -> Vec<(f64, f64, u32)> {
    let mut v: Vec<f32> = curve.iter().map(|c| c.1).filter(|&x| x > 0.0).collect();
    if v.len() < 32 {
        return Vec::new();
    }
    v.sort_by(|a, b| a.total_cmp(b));
    let med = v[v.len() / 2];
    let line = (1.5 * med).max(1.35);
    // (first beat, beats, slices, peak score)
    let mut out: Vec<(f64, f64, u32, f32)> = Vec::new();
    for &(b, s, div) in curve {
        if s < line {
            continue;
        }
        match out.last_mut() {
            Some(l) if b <= l.0 + l.1 + 1.0 => {
                l.1 = b + 1.0 - l.0;
                l.3 = l.3.max(s);
            }
            _ => out.push((b, 1.0, div, s)),
        }
    }
    // A lone beat must stand right out (Pure Shores and Creep scattered
    // single beats just over the line).
    out.retain(|l| l.1 >= 2.0 || l.3 >= 2.0 * med);
    out.into_iter().map(|l| (l.0, l.1, l.2)).collect()
}

/// Stutters: a slice of the sound re-triggered several times in a row (a
/// vocal "re-re-re-reflex", a chopped guitar), the sharpest moments to cut
/// or strobe on. Per beat: how much more alike the mid band is one slice
/// apart than half a slice apart (a held note is alike at both; real
/// music changes from slice to slice), and the slice (1/8, 1/16 or 1/32
/// of a beat) that scores most. Returns (beat, score, slices per beat).
pub fn stutter_curve(song: &crate::song::Song, time_of: &dyn Fn(f64) -> f64, beats: f64) -> Vec<(f64, f32, u32)> {
    let f = mid_bands(&song.mono, song.sr);
    let fps = song.sr as f64 / HOP as f64;
    let dist = |a: usize, b: usize| -> f32 { f[a].iter().zip(&f[b]).map(|(x, y)| (x - y).abs()).sum::<f32>() / 12.0 };
    let loud = |a: usize| f[a].iter().sum::<f32>() / 12.0;
    let mut out = Vec::new();
    for b in 0..beats.floor().max(0.0) as usize {
        let s = (time_of(b as f64) * fps).max(0.0) as usize;
        let e = (time_of(b as f64 + 1.0) * fps).max(0.0) as usize;
        let p = e.saturating_sub(s);
        if p < 16 || e + p >= f.len() {
            continue;
        }
        let mut best = (0.0f32, 0u32);
        for div in [2u32, 4, 8] {
            let l = ((p as f64 / div as f64).round() as usize).max(2);
            let h = (l / 2).max(1);
            let (mut dl, mut dh, mut n) = (0.0f32, 0.0f32, 0);
            for i in s..e {
                dl += dist(i, i + l);
                dh += dist(i, i + h);
                n += 1;
            }
            let (dl, dh) = (dl / n as f32, dh / n as f32);
            let r = dh / (dl + 0.05);
            if r > best.0 {
                best = (r, div);
            }
        }
        // Quiet beats can't stutter.
        let lv = (s..e).map(loud).sum::<f32>() / p as f32;
        out.push((b as f64, if lv > -6.0 { best.0 } else { 0.0 }, best.1));
    }
    out
}

fn mean(v: &[f32]) -> f32 {
    if v.is_empty() {
        0.0
    } else {
        v.iter().sum::<f32>() / v.len() as f32
    }
}
/// 2-dp rounded as f64 — serializes "0.03", not "0.0299999993".
fn r2(v: &[f32]) -> Vec<f64> {
    v.iter()
        .map(|x| ((*x as f64) * 100.0).round() / 100.0)
        .collect()
}
fn norm_inplace(v: &mut [f32]) {
    let m = v.iter().cloned().fold(0.0f32, f32::max);
    if m > 1e-9 {
        v.iter_mut().for_each(|x| *x /= m);
    }
}

// ---------------------------------------------------------------------------
// The show request: prompt → provider → cues.
// ---------------------------------------------------------------------------

/// Analyse every clip, ask the provider for a cue list, return the cues
/// plus a human-readable note of what was analysed and any skipped items.
pub fn build_show(
    clips: &[Clip],
    scenes: &[String],
    routines: &[String],
    conf: &AiConf,
) -> Result<ShowBuild> {
    if clips.is_empty() {
        return Err(anyhow!("no clips on the timeline"));
    }
    // Look for downloaded clips now (the render loop scans only at start,
    // and the command-line builder never did), so every downloaded video
    // scene is offered.
    crate::video::rescan();
    // Omit retired player stubs and scenes without their input or local clip.
    let scenes: Vec<String> = scenes
        .iter()
        .filter(|s| choices::available(s, conf.camera) && !conf.choices.disabled_scenes.contains(*s))
        .cloned()
        .collect();
    if !scenes.iter().any(|s| s != "void") {
        return Err(anyhow!("Enable at least one available scene besides Void in the AI show builder."));
    }
    let routines: Vec<String> = if conf.dancers { routines.to_vec() } else { Vec::new() };
    let routines = routines.as_slice();
    let scenes = scenes.as_slice();
    let mut notes = Vec::new();
    let mut analyses = Vec::new();
    let mut grids = Vec::new();
    let mut lyrics: Vec<Option<crate::lyrics::Lyrics>> = Vec::new();
    let mut clips = clips.to_vec();
    for (i, c) in clips.iter_mut().enumerate() {
        match crate::song::load(&c.song) {
            Ok(song) => {
                // A fresher grid than the clip's (Beat This! arrived since it
                // was added): adopt it, so blocks and cues sit on real bars.
                if (song.bpm - c.bpm).abs() > 1e-3
                    || (song.first_beat - c.first_beat).abs() > 1e-3
                    || song.beat_times != c.beat_times
                {
                    grids.push((i, song.bpm, song.first_beat, song.beat_times.clone()));
                    c.bpm = song.bpm;
                    c.first_beat = song.first_beat;
                    c.beat_times = song.beat_times.clone();
                }
                analyses.push(analyze_song(i, &song, c.bpm, c.first_beat, &c.beat_times, &c.phrases));
                let (env, fps) = vocal_curve(&song);
                let found = crate::lyrics::for_song(&c.song, &env, fps, conf.lyrics_online)
                    .map(|l| l.map(|l| crate::lyrics::shifted(l, c.lyrics_shift_s)));
                lyrics.push(match found {
                    Ok(l) => {
                        if let (Some(l), Some(a)) = (&l, analyses.last_mut()) {
                            if l.placed {
                                (a.words, a.lines) = sung_lines(&l.lines, |t| c.beat_at(t));
                            }
                            a.lyric_words = l.plain.split_whitespace().map(norm_word).filter(|w| !w.is_empty()).collect();
                        }
                        if let Some(l) = &l {
                            notes.push(format!(
                                "{}: lyrics from {}{}",
                                c.name,
                                l.source,
                                if l.timed() && !l.placed { " (not lined up with this mix)" } else { "" }
                            ));
                        }
                        l
                    }
                    Err(e) => {
                        notes.push(format!("{}: no lyrics ({e:#})", c.name));
                        None
                    }
                });
            }
            Err(e) => {
                analyses.push(analyze_cached(i, c));
                lyrics.push(None);
                notes.push(format!(
                    "{}: audio unreadable ({e:#}); used cached strip",
                    c.name
                ));
            }
        }
    }
    let energies = routine_energies(routines);
    let mut system = system_prompt(&conf.choices) + &crate::teach::prompt_examples();
    if !conf.choices.disabled_scenes.is_empty() || !conf.choices.auto_allowed() {
        system.push_str("\nUse only scenes in this request and the listed transform fx values, even when earlier examples use other choices.\n");
    }
    if !conf.dancers {
        system.push_str(
            "

DANCERS ARE OFF for this show: leave out \"dancer\", \"look\", \"trails\" and \"canon\" everywhere (the rules about the dancer don't apply). Make the changes with scenes, cuts, fx, palettes and text instead.",
        );
    }
    // What the last songs' shows leaned on (scene_history): the model sees
    // it in the scene list, and the scenes that have led too many rest.
    let mut history = SceneHistory::load();
    let user = user_prompt(&analyses, &lyrics, scenes, routines, &energies, &history);
    // `TRIPPIN_AI_DUMP=<file>`: write the request (system + user) there and
    // stop before sending it — to read what the model would get, at no cost.
    if let Some(p) = std::env::var_os("TRIPPIN_AI_DUMP") {
        std::fs::write(&p, format!("{system}\n\n===== user =====\n{user}"))?;
        return Err(anyhow!("request written to {} (TRIPPIN_AI_DUMP), not sent", p.to_string_lossy()));
    }
    // `TRIPPIN_AI_REPLAY=<file>`: use a saved reply instead of asking
    // (re-expand a plan after changing the rules, at no cost);
    // `TRIPPIN_AI_SAVE=<file>`: keep each reply there.
    let text = match std::env::var_os("TRIPPIN_AI_REPLAY") {
        Some(p) => std::fs::read_to_string(&p).with_context(|| format!("TRIPPIN_AI_REPLAY {}", p.to_string_lossy()))?,
        None => request_json(conf, &system, &user)
            .with_context(|| format!("{} request failed", conf.provider.label()))?,
    };
    if let Some(p) = std::env::var_os("TRIPPIN_AI_SAVE") {
        let _ = std::fs::write(&p, &text);
    }
    // The model's reading of each song (what it's about, and how that set
    // the look), shown with the build's note so the choices can be checked.
    if let Ok(v) = extract_json(&text) {
        for t in v["themes"].as_array().into_iter().flatten() {
            if let Some(th) = t["theme"].as_str().filter(|s| !s.trim().is_empty()) {
                let name = t["clip"].as_u64().and_then(|i| clips.get(i as usize)).map_or("", |c| c.name.as_str());
                notes.insert(0, format!("{name}: {}", th.trim()));
            }
        }
    }
    let (mut cues, mut warnings) =
        parse_response(&text, &clips, &analyses, scenes, routines, &energies)?;
    if !conf.dancers {
        cues.retain(|c| {
            !matches!(
                c.kind,
                CueKind::Dancer(_)
                    | CueKind::Clip(_)
                    | CueKind::NextClip
                    | CueKind::NextLook
                    | CueKind::Look(_)
                    | CueKind::Trails(_)
                    | CueKind::Canon(_)
            )
        });
        for a in &analyses {
            cues.insert(0, Cue { clip: a.clip, beat: 0.0, beats: 4.0, kind: CueKind::Dancer(false) });
        }
    }
    let swapped = spread_scenes(&mut cues, &history, scenes);
    if !swapped.is_empty() {
        notes.push(format!("spread out scenes used too often: {}", swapped.join(", ")));
    }
    conf.choices.enforce(&mut cues, scenes, clips.len());
    history.record(&cues);
    history.save();
    if !grids.is_empty() {
        notes.insert(0, format!("re-detected the beat grid of {} clip(s)", grids.len()));
    }
    notes.append(&mut warnings);
    let note = if notes.is_empty() {
        format!("{} cues", cues.len())
    } else {
        format!("{} cues — {}", cues.len(), notes.join("; "))
    };
    // Phrases the user moved off the bar by a beat or two (an edit that
    // drops a beat): the show is planned on whole bars, then everything
    // from each such phrase on slides by its offset, as the editor's shift
    // does.
    let mut cues = cues;
    for (i, c) in clips.iter().enumerate() {
        let offs: Vec<(f64, f64)> = c.phrases.iter().map(|&m| ((m / 4.0).round() * 4.0, m - (m / 4.0).round() * 4.0)).collect();
        if offs.iter().all(|o| o.1.abs() < 1e-6) {
            continue;
        }
        for q in cues.iter_mut().filter(|q| q.clip == i) {
            if let Some(&(_, o)) = offs.iter().rev().find(|&&(b, _)| q.beat >= b - 1e-6) {
                q.beat = (q.beat + o).max(0.0);
            }
        }
    }
    let phrases = analyses
        .iter()
        .map(|a| {
            let c = &clips[a.clip];
            // Kept as set (beat offsets and all) when the user set them.
            let marks = if c.phrases.is_empty() { a.phrase_marks.iter().map(|&b| b as f64 * 4.0).collect() } else { c.phrases.clone() };
            (a.clip, marks)
        })
        .collect();
    Ok(ShowBuild { cues, grids, phrases, note })
}

/// A finished AI build.
pub struct ShowBuild {
    pub cues: Vec<Cue>,
    /// Clips whose beat grid was re-detected: (clip index, bpm, first beat).
    /// Apply before adding `cues` — they're placed on the new grids.
    /// The beat map rides along (empty: one tempo).
    pub grids: Vec<(usize, f64, f64, Vec<f64>)>,
    /// The phrase grid each clip was cut on (`Clip::phrases`): set it, so the
    /// editor shows it and a shift there moves the show with it.
    pub phrases: Vec<(usize, Vec<f64>)>,
    /// Human-readable summary + warnings.
    pub note: String,
}

fn system_prompt(choices: &choices::Choices) -> String {
    let (fx_names, fx_guidance) = choices.fx_prompt();
    "You are the show director for Trippin, a music-reactive DJ visuals app. For each song \
clip you are given a flow map (one char per bar: `.` silent, `-` low, `+` mid, `*` high, \
`#` peak energy; a `v` on the vocals line marks sung bars), the track's `sections` (where \
the arrangement changes), its drum `fills` (bars with a roll or snare run — they end \
phrases), and a `blocks` table: ~4-bar phrases labelled intro / groove / build / drop / \
peak / breakdown / outro / silent with mean energy and vocal share. `section_start` marks a \
block that opens a new section; `fill_bars` lists fill bars inside it (0 = its first bar). \
You direct the show BLOCK BY BLOCK, and inside blocks when the music calls for it.\n\
\n\
Output ONLY a JSON object {\"themes\":[...],\"plan\":[...]} — no prose, no markdown. \
\"themes\" has one entry per clip: {\"clip\":0,\"theme\":\"one sentence: what the song is \
about and how that sets the look (scenes, colours)\"}. \"plan\" has one entry per block, in \
order, covering EVERY block of every clip:\n\
{\n\
  \"clip\": 0,       // clip index, optional (default 0)\n\
  \"block\": 3,      // the block's \"i\" from the table — required\n\
  \"scene\": \"name\", // REQUIRED: scene at the block start (ONLY names from the scene list)\n\
  \"cuts\": [{\"beat\":8,\"scene\":\"name\"}], // optional: only from this block's cut_offsets, in order\n\
  \"fill\": \"none\"|\"strobe\"|\"stutter\"|\"flash\", // optional: hit on the block's fill bar\n\
  \"stutter\": \"cuts\"|\"strobe\"|\"flash\", // optional: how to hit the block's stutters (see STUTTERS)\n\
  \"dancer\": \"off\" | \"on\" | \"ROUTINE_NAME\",  // optional; routine name implies on\n\
  \"look\": 0|1|2|3|4,   // optional: 0=shadow, 1=neon, 2=strobe, 3=comic (pencil sketch), 4=wire (neon CGI)\n\
  \"trails\": true|false, \"canon\": \"auto\"|\"on\"|\"off\", // optional dancer extras\n\
  \"fx\": __FX_NAMES__, // optional\n\
  \"palette\": \"PALETTE_NAME\", // optional: global colour palette, latches\n\
  \"finish\": \"clean|cinematic|dreamy|club lights|old film|glitch|starburst\", // optional: lens & film finish, latches\n\
  \"transition\": \"cut|dissolve|zoom|whip|flash|iris|hex|chevron\", // optional: how scene changes move from here, latches\n\
  \"echo\": 0.4-1.0, // optional: echo trails across THIS block, building to the amount by its end\n\
  \"drive\": 0.65-1.8, // optional: ease scene speed from 1x to this multiplier over THIS block, then release\n\
  \"accent\": \"ACCENT_NAME\", // optional: a light overlay (from \"accents\") over THIS block\n\
  \"blackout\": true, // optional: 1-beat dip just BEFORE a drop only\n\
  \"text\": {\"text\":\"...\",\"style\":\"neon|fire|wave|glitch|pulse|chrome\",\"pos\":\"top|middle|bottom\",\"anim\":\"fade|rise|drop|slide|zoom|type\",\"fx\":\"punch|shake|strobe|bounce|shatter\",\"size\":0.7-2.0,\"at\":0,\"seq\":\"beat|bar|sung\"}\n\
}\n\
Omit unchanged settings. The last scene (including a cut), dancer, look, trails, fx, \
palette, finish and transition carry forward. Write explicit resets. Drive, echo and accent \
last ONE block. Cuts, fill, stutter, blackout and text are local events.\n\
Show-craft rules:\n\
- EVERY block gets a plan entry, even repeats — no gaps. Scenes latch, so the last \
block's scene plays the song out.\n\
- Plan the arc first. Find the biggest release, the quietest stretch and the hook. Save a \
new visual family and your boldest change of scale or direction for that release. Carry one \
motif from the theme through the song. Let a returning hook recall it briefly, then take \
the picture somewhere new.\n\
- PHRASING comes first. Follow the supplied blocks exactly, including pickups and shortened \
phrases. Count from each block's downbeat. Let two or four phrases tell one story. Land \
the big changes of subject, palette, finish and dancer on section_start or a drop. Reserve \
the opening image of the next section for its first downbeat.\n\
- A scene can carry across a phrase line. For an internal change, choose only a beat from \
that block's cut_offsets. Empty means hold. A repeated cut rhythm can be musical. Vary \
what the audience sees on those counts, keeping the timing locked.\n\
  - Intro, breakdown, outro: hold whole phrases. Leave space around the vocal.\n\
  - Groove: hold when drums thin out. Use a two-bar answer only when listed.\n\
  - Build into a drop: use the listed countdown if present. With no drums or no offsets, hold. \
Use drive to build tension, then release it on the one.\n\
  - Drop and peak: land on the one. Hold the arrival long enough to see the motion. \
Alternate a two-bar answer where permitted with a full phrase of continuous movement. \
Give flights a full phrase. For each later chorus, recognise the same hook with one \
visual callback, then develop it with a different direction, scale and camera path.\n\
- Read the change from the preceding phrase in energy_delta and drums_delta (percentage \
points). A drop after a quiet passage needs a decisive change of depth on its FIRST beat, \
even if the block is short. Put its palette and transition there too. Never put a blackout \
on the next phrase to announce a drop that has already happened. On a sustained peak, \
make a second lift by changing from lateral travel to a push through space or a close \
subject to a vast field, then come back close. Avoid a procession of similar subjects.\n\
- Shape movement inside a hold. Use drive 0.7-0.9 for a deliberate deceleration before \
a release or when the music recedes, 1.2-1.55 for gathering momentum. Let a fast scene \
move on its own. Use short echo trails for an occasional rising abstract phrase. Clear \
layers for the vocal and the first beat after tension. Keep drive off flights and text.\n\
- Read bar_energy (0-100) and beat_drums (one character per beat, quiet to busy . - + * #) \
for intensity. On a rising phrase increase motion with drive. On a pullback clear the \
layers so the next return feels bigger. Keep normal cuts on the phrase grid. Use fill \
and stutter only for detected events. Keep sung words on their own timing.\n\
- motion (1 subtle to 5 sweeping) measures how much the image changes shape and position, \
separate from energy which includes colour and brightness. On a large positive energy_delta \
use motion 4-5 for the opening and make the direction obvious. Vary it within the chorus: \
stillness just before speed, then a second surge. Avoid a row of equally bright, equally \
busy textures. On a vocal return use a recognisable foreground subject moving across the frame.\n\
- Choose scenes that share a tag or colour within a run. Use \"see\" and \"about\" to vary \
scale and motion, from close detail to a wide view, from rotation to forward travel, or \
from a still subject to an expanding shape. Make the music move the picture. Avoid solving \
a lift with brightness or strobing alone.\n\
- Treat related phrases as a sequence. Use a memorable moving subject at the first hook. \
On the next hook bring that subject back for one phrase or answer, surrounded by NEW scenes. \
Reserve the fastest, widest view for the final release. Use transitions to continue a direction, \
vary the entry to each drop, and avoid recurring zooms. Keep at least one drop clean of words.\n\
- Prefer a fresh scene each cut. Avoid A-B-A loops outside stutters. Count cuts as visits \
too. Aim for 25-40 different scenes on a full song if available, fewer on short clips. \
Reserve returns for the hook and never exceed four visits per scene.\n\
- VARIETY ACROSS THE SET: these shows play back to back through a DJ set, and the audience \
remembers the scenes that carried the last songs. Each scene in the list may carry \
\"lately\": how many of the last songs' shows it led (was among their five longest on \
screen). Build this song round scenes with no \"lately\". Skip \"resting\" scenes unless \
the lyric specifically calls for one. Give each clip in a set its own lead scenes.\n\
- transition: how cuts move, latching until the next one. cut (hard, the default for fast \
runs), dissolve (calm sections: intros, breakdowns, outros), zoom (flies through the old scene: \
into a drop or a new section), whip (a fast pan: grooves, a section change mid-energy), flash \
(a white hit: the drop's first beat, big moments), iris / hex / chevron (a neon-edged shape \
wipe, a beat long: use sparingly). Match the transition to the movement. Return to cut \
for fast runs. Avoid recycling the same wipe at every section change.\n\
- accent: choose distinct overlays from \"accents\" for 2-4 lifts in a full track. Leave \
clean space between them. Never in breakdowns, over flights or 3D scenes, or under text.\n\
- Match scene ENERGY (1 calm .. 5 intense, in the scene list) to the block: 1-2 for intro, \
breakdown and outro; 3 for groove; 4-5 for drop and peak; rising through a build. Use the \
\"about\" line for character (mellow, festival, tunnel…).\n\
- MEANING. Each scene lists what's on screen (\"see\"), its \"mood\" and its \"colour\"; each \
palette its \"colours\". First decide what the song is about (from its lyrics when the clip \
has them, else its title and sound) and write it in \"themes\". Then build the show round it:\n\
  - Imagery: when the words point at something a scene shows, use that scene where it's \
sung: \"driving home\" means a night drive or highway scene; rain, the sea, fire, stars, a \
city at night, flying, dancing mean the scenes that show them. Hold the song's key image for \
its hook or chorus, and come back to it when the hook returns.\n\
  - Mood: let the song's feeling pick among scenes of the right energy (longing and \
loneliness: rain, empty roads, the night sea; euphoria and togetherness: stages, crowds, \
sunbursts; love: warm, soft, blooming scenes) and choose palettes whose colours fit it \
(warm for love and summer, cool for loss and night, vivid for euphoria, dark for menace). A \
scene whose \"colour\" doesn't start with \"palette\" keeps its own colours whatever the palette.\n\
  - Energy still sets the pace: never put a calm scene on a drop because of a word, or an \
intense one in a breakdown. Pick the fitting scene among those of the right energy.\n\
  - The words are for meaning: don't make every block literal, and don't hold one scene \
for a whole track.\n\
- STUTTERS: a block's \"stutter_beats\" lists [beat offset, beats] where the record \
re-triggers a slice of itself (a vocal \"re-re-re-\", a chopped guitar or synth) — the \
catchiest, sharpest moments in the song, and what the crowd waits for. Hit EVERY one: \
\"stutter\":\"cuts\" flips between two scenes on each slice (the picture stutters with \
the record), \"strobe\" flashes the picture on each re-trigger, \"flash\" hits only the \
end. Vary them across the song; keep text off them (words take the screen and the hit is \
lost). Tunnel and flight scenes: cuts only.
- FILL CHOPS: roll_bars marks short bass or drum runs within fill_bars. Leave fill \
omitted for automatic half-beat scene chops on those runs and exposed phrase-ending fills. \
Prefer \"fill\":\"stutter\" for other distinct fills. Keep the incoming downbeat intact. \
Use \"fill\":\"none\" for a deliberate hold, especially vocal pickups and quiet releases. \
Use \"strobe\" (hit-gated) or \"flash\" (last half beat) sparingly, never on flights or tunnels. \
Keep text, blackouts and extra cuts clear of the roll.\n\
- \"void\" is a fade to black: ONLY on the final block, and only when it's the song's \
outro or silent tail. In a silent tail hold the previous picture or fade to black.\n\
- Dancer pace — every routine is tagged calm, medium or fast:\n\
  - intro, breakdown, outro: dancer \"off\", or a CALM routine. Never medium or fast.\n\
  - groove: medium. build: medium, going fast at the drop. drop and peak: FAST.\n\
  - Bring her in or out, and change routine, on section starts and drops — routines start \
from the top on the bar they're switched in, so the movement lands on the phrase. Change \
routine every new section while she's on; off for at least half the song, on at most 16 bars at a time.\n\
- Vocals (a block's \"vocal\" share, and v in the vocals map): a sung breakdown is the \
dancer's moment — calm routine with \"look\":1 (neon). An instrumental breakdown or intro: \
dancer off. When vocals come back in a groove, bring her back on.\n\
- Musicians: routines whose \"title\" is an instrument player (drummer, guitarist, keys, \
sax) are a band, not dancers. On songs with live instruments (rock, pop, funk, disco) use them \
when that instrument is featured: the drummer over drum intros, fills and breaks (with a strobe \
on the fill), the guitarist over riffs and solos, keys over keyboard parts, or when the words \
name the instrument (\"play the guitar\"). Their pace label doesn't apply: they follow the \
instrument. On electronic tracks keep to dancers.\n\
- Each drop needs a fresh opening scene and a second visible change. Vary the way it lands. \
One might open wide after a tight build, another snap from a one-beat blackout into a new \
colour world, another bring the dancer back on the downbeat. Give successive drops \
different families and movement within the phrase. Save the most dramatic contrast for the \
strongest return. Never stack a blackout, flash and a drum hit. Return to a hard cut \
right after a one-off flash. On a sustained loud section keep the picture moving even \
under text. Choose an uncluttered moving subject before the words enter. Delay slowing \
down until the last phrase before a real fall in energy.\n\
- On builds vary the treatment. A short echo can stretch motion, a change in scale can \
create tension, or a fill can interrupt a smooth acceleration. Choose one idea and release \
it on the downbeat. Keep echo, flash and strobe off scenes marked \"flight\". Reserve canon \
for occasional drop or peak blocks.\n\
- text is a performance, not a caption. 3-6 text moments per track, each designed:\n\
  - WORDS GET THE SCREEN: while text is up, no fx transform, no strobe or fill, no echo, \
no accent and no scene cut (the app holds them until the words are gone, so planning both \
wastes the moment). Put text where the picture can carry it: a held scene, the first beats \
of a drop before the cuts start, a breakdown. Never stack text on a busy build.\n\
  - Use a title once in an instrumental gap. Prefer a short \"seq\":\"beat\" hit, one word per beat, \
big (\"size\":1.6), \"fx\":\"punch\" or \"shake\", \"anim\":\"zoom\" or \"drop\".\n\
  - vocal hooks: when a clip's lyrics are \"timed\", \"by_block\" lists each line sung in a \
block with \"at\" (its beat offset in the block). Avoid a line crossing into a drop; let the \
picture open there. Choose a later line on the refrain. Pick the lines that hit hardest (the \
hook, the title line, a striking image) and put a few of their sung words in \"text\" with \
\"seq\":\"sung\" and the line's \"at\": the app shows the WHOLE line in neon tube from when \
it's sung to just after, so never shorten or reword it. Most lines stay off screen. Without \
timed lyrics, use the web lookup's hook if you have it.\n\
  - breakdowns: one quiet word or the artist, \"anim\":\"type\", style \"neon\" or \"wave\", \
\"size\":0.8, no fx.\n\
  - peaks: \"fx\":\"shatter\" or \"glitch\" style for chaos.\n\
  - text is drawn in neon tube over whatever scene is on air, so it never needs a scene of \
its own: keep the scene cuts on the phrases. neon_wall_3d is an ordinary scene (a neon \
sign wall that spells the words on itself while it's on).\n\
  Vary style, anim and fx across the track; never generic labels like \"DROP\" or \"BUILD\".\n\
- fx: __FX_GUIDANCE__\n\
- palette: recolours the WHOLE look — mark section shifts (drop, breakdown) with it. 2-4 \
switches per track.\n\
- finish: the camera and film the show is seen through, over every scene. clean = none; \
cinematic = soft glare, lens flare, a film print (story songs, ballads, anything filmic); \
dreamy = glow, light shafts, warm light leaks (love songs, dreamy breakdowns); club lights = \
star glare and light rays off the lights (club drops, stage scenes); old film = a worn, \
grainy print with light leaks (old, nostalgic or retro songs, memories); glitch = digital \
tears and a colour split (electronic, techno, robotic, broken); starburst = big star filters \
and flares (euphoric peaks, the last chorus). Pick one for the song's world in the first \
block and change it at most twice, when the mood shifts.\n\
Before returning JSON, check every block is present and every name comes from the supplied \
lists. Compare consecutive phrases. Check cuts against cut_offsets. If the same scenes or effects \
keep recurring, rewrite the weaker phrase around its own musical detail. Keep deliberate \
holds, lyric callbacks and stutters. Check every fx reset. Return only themes and plan."
        .replace("__FX_NAMES__", &fx_names)
        .replace("__FX_GUIDANCE__", &fx_guidance)
}

/// `--analyze <file>`: decode + analyse one track and print the summary the
/// model would see — the prompt-tuning / sanity-check path.
pub fn analyze_file(path: &std::path::Path) -> Result<String> {
    let song = crate::song::load(path)?;
    let a = analyze_song(0, &song, song.bpm, song.first_beat, &song.beat_times, &[]);
    let payload = serde_json::to_string_pretty(&json!({
        "name": a.name, "bpm": (a.bpm * 10.0).round() / 10.0,
        "bars": a.bars, "beats": a.beats.round() as i64,
        "flow": flow_map(&a.energy),
        "vocals": vocal_map(&a.vocal),
        "sections": a.sections.iter().map(|(k,s,e)| json!({"kind":k,"from":s,"to":e})).collect::<Vec<_>>(),
        "blocks": a.blocks.iter().enumerate().map(|(i,(k,s,e))| json!({"i":i,"kind":k,"bars":[s,e]})).collect::<Vec<_>>(),
        "drops": a.drops,
        "builds": a.builds.iter().map(|(s,e)| json!([s,e])).collect::<Vec<_>>(),
        "vocal_spans": a.vocals.iter().map(|(s,e)| json!([s,e])).collect::<Vec<_>>(),
        "fills": a.fills,
        "stutters": a.stutters.iter().map(|st| json!([st.0, st.1, st.2])).collect::<Vec<_>>(),
        "rolls": a.rolls,
        "fill_spans": a.fills.iter().map(|&f| { let (s, e) = fill_span(&a, f); json!([s, e]) }).collect::<Vec<_>>(),
        "energy": r2(&a.energy), "onsets": r2(&a.onsets),
        "vocal": r2(&a.vocal), "air": r2(&a.air),
    }))?;
    Ok(payload)
}

/// Drum activity per bar or beat relative to the clip's 90th percentile.
fn drums_map(onsets: &[f32]) -> String {
    let mut v: Vec<f32> = onsets.to_vec();
    v.sort_by(f32::total_cmp);
    let top = v.get(v.len() * 9 / 10).copied().unwrap_or(1.0).max(0.05);
    onsets
        .iter()
        .map(|&o| match o / top {
            x if x < 0.1 => '.',
            x if x < 0.4 => '-',
            x if x < 0.7 => '+',
            x if x < 0.95 => '*',
            _ => '#',
        })
        .collect()
}

/// Per-bar energy from silence (.) to peak (#).
fn flow_map(energy: &[f32]) -> String {
    energy
        .iter()
        .map(|&e| {
            if e < 0.08 {
                '.'
            } else if e < 0.3 {
                '-'
            } else if e < 0.55 {
                '+'
            } else if e < 0.8 {
                '*'
            } else {
                '#'
            }
        })
        .collect()
}

/// `v` where the vocal likelihood is high — reads as a second lane under
/// the flow map.
fn vocal_map(vocal: &[f32]) -> String {
    vocal
        .iter()
        .map(|&v| if v > 0.65 { 'v' } else { ' ' })
        .collect()
}

/// Routine energies (0 graceful .. 1 driving) from each routine's
/// `clip.json`, parallel to `routines`; 0.5 when a routine isn't on disk.
pub fn routine_energies(routines: &[String]) -> Vec<f32> {
    let known: Vec<(String, f32)> = crate::dancer::find_dancer_dir()
        .map(|d| {
            crate::dancer::list_clips(&d)
                .into_iter()
                .map(|c| (c.name, c.energy))
                .collect()
        })
        .unwrap_or_default();
    routines
        .iter()
        .map(|r| known.iter().find(|(n, _)| n == r).map_or(0.5, |k| k.1))
        .collect()
}

/// A routine's display title from its clip.json ("Drummer", "Guitarist"…):
/// the band clips are musicians, which a rock or pop track can use.
fn routine_title(r: &str) -> String {
    use std::sync::OnceLock;
    static T: OnceLock<Vec<(String, String)>> = OnceLock::new();
    T.get_or_init(|| {
        crate::dancer::find_dancer_dir()
            .map(|d| crate::dancer::list_clips(&d).into_iter().map(|c| (c.name, c.title)).collect())
            .unwrap_or_default()
    })
    .iter()
    .find(|(n, _)| n == r)
    .map_or_else(|| r.to_string(), |(_, t)| t.clone())
}

/// Routines at or below this energy count as calm (breakdown-safe).
const CALM_MAX: f32 = 0.4;
/// Routines above this energy count as fast (drop material).
const FAST_MIN: f32 = 0.6;

fn pace_label(e: f32) -> &'static str {
    if e <= CALM_MAX {
        "calm"
    } else if e > FAST_MIN {
        "fast"
    } else {
        "medium"
    }
}

/// The routine energy a block of this kind wants.
fn block_target(kind: &str) -> f32 {
    match kind {
        "intro" | "breakdown" | "outro" | "silent" => 0.3,
        "build" => 0.55,
        "drop" | "peak" => 0.75,
        _ => 0.5,
    }
}

fn is_calm(kind: &str) -> bool {
    matches!(kind, "intro" | "breakdown" | "outro" | "silent")
}

/// What the show builder knows about a scene: its one-line description,
/// its visual energy 0..1 (measured by `--snap-energy` into
/// shaders/scene_energy.json, lifted for laser/festival/rave rigs whose thin
/// beams barely register as pixel motion), and whether it's a tunnel or
/// flight scene — no strobes on those, they read as jerky (AGENTS.md).
#[derive(Clone, Debug)]
pub struct SceneMeta {
    pub about: String,
    pub energy: f32,
    /// Coarse structural movement measured on the reference groove, 1 to 5.
    pub motion: Option<u8>,
    /// `energy` was measured (`scene_energy.json`), not the 0.5 default.
    pub rated: bool,
    pub flight: bool,
    /// From scene_catalog.json: what's on screen, its mood, its colours.
    pub see: String,
    pub mood: String,
    pub colour: String,
    /// Its tags (scene_tags.json), comma-separated.
    pub tags: String,
    /// Never distorted by an fx (mirror, kaleido, glass...): footage, and
    /// lasers, beams and stage rigs, whose clean lines are the look.
    pub clean: bool,
}

pub fn scene_meta(name: &str) -> SceneMeta {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<String, SceneMeta>>> = OnceLock::new();
    static ENERGY: OnceLock<HashMap<String, f32>> = OnceLock::new();
    static MOTION: OnceLock<serde_json::Map<String, Value>> = OnceLock::new();
    static CATALOG: OnceLock<serde_json::Map<String, Value>> = OnceLock::new();
    static TAGS: OnceLock<serde_json::Map<String, Value>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(m) = cache.lock().unwrap_or_else(|e| e.into_inner()).get(name) {
        return m.clone();
    }
    let dir = crate::render::find_shader_dir().ok();
    let energy = ENERGY.get_or_init(|| {
        // Built in plus the loaded effects packs' (packs.rs).
        dir.as_ref()
            .map(|d| crate::packs::merged_json(d, "scene_energy.json"))
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(k, v)| Some((k, v.as_f64()? as f32)))
            .collect()
    });
    let about = dir
        .as_ref()
        .and_then(|d| crate::packs::scene_file(d, name))
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|src| scene_blurb(&src))
        .unwrap_or_default();
    let low = format!("{name} {}", about.to_lowercase());
    let rated = energy.contains_key(name);
    let cat = CATALOG.get_or_init(|| {
        dir.as_ref().map(|d| crate::packs::merged_json(d, "scene_catalog.json")).unwrap_or_default()
    });
    // For unmeasured camera scenes use the catalogue rating.
    let cat_energy = cat.get(name).and_then(|c| c["energy"].as_f64()).map(|e| ((e - 1.0) / 4.0) as f32);
    let mut e = energy.get(name).copied().or(cat_energy).unwrap_or(0.5);
    if ["laser", "festival", "rave", "strobe", "club"].iter().any(|k| low.contains(k)) {
        e = e.max(0.6);
    }
    let flight = is_flight(name, &about);
    let tags = TAGS.get_or_init(|| {
        dir.as_ref().map(|d| crate::packs::merged_json(d, "scene_tags.json")).unwrap_or_default()
    });
    let field = |k: &str| cat.get(name).and_then(|c| c[k].as_str()).unwrap_or("").to_string();
    let tag_list = tags
        .get(name)
        .and_then(|t| t.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(","))
        .unwrap_or_default();
    // The `flight` tag counts too: bass_blocks, synthwave and neon_alley
    // travel without saying so in their blurbs, and got fill strobes.
    let flight = flight || tag_list.split(',').any(|t| t == "flight");
    let clean = name.starts_with("video_")
        || name.contains("laser")
        || name.contains("beam")
        || tag_list.split(',').any(|t| t == "stage");
    let motion = MOTION.get_or_init(|| {
        dir.as_ref().map(|d| crate::packs::merged_json(d, "scene_motion.json")).unwrap_or_default()
    });
    let m = SceneMeta {
        about,
        motion: motion.get(name).and_then(Value::as_u64).filter(|x| (1..=5).contains(x)).map(|x| x as u8),
        energy: e,
        rated,
        flight,
        see: field("see"),
        mood: field("mood"),
        colour: field("colour"),
        tags: tag_list,
        clean,
    };
    cache
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(name.to_string(), m.clone());
    m
}

/// Scene energy a block of this kind wants.
fn scene_target(kind: &str) -> f32 {
    match kind {
        "intro" | "breakdown" | "outro" | "silent" => 0.25,
        "build" => 0.6,
        "drop" | "peak" => 0.8,
        _ => 0.55,
    }
}

// Bright scenes can be quite still. Favour visible movement on a big
// arrival without excluding unrated packs or forcing a particular scene.
fn scene_distance(name: &str, target: f32) -> f32 {
    let m = scene_meta(name);
    let motion = match (target, m.motion) {
        (t, Some(1 | 2)) if t >= 0.7 => 0.28,
        (t, Some(5)) if t <= 0.35 => 0.22,
        _ => 0.0,
    };
    (m.energy - target).abs() + motion
}

/// A scene nearest `target` in energy, skipping `avoid` (recent picks and
/// void), rotating through the four nearest by `salt`.
fn pick_scene(scenes: &[String], target: f32, avoid: &[String], salt: usize) -> Option<String> {
    let mut c: Vec<(&String, f32)> = scenes
        .iter()
        .filter(|s| s.as_str() != "void" && !avoid.contains(s))
        .map(|s| (s, scene_distance(s, target)))
        .collect();
    c.sort_by(|a, b| a.1.total_cmp(&b.1));
    c.truncate(4);
    (!c.is_empty()).then(|| c[salt % c.len()].0.clone())
}

fn norm_word(w: &str) -> String {
    w.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()
}

/// `words` (2+ of them) are a run in the lyrics. One word alone (a title
/// like "SILENCE") may be the song's name, not a line.
fn in_lyrics(lyric: &[String], words: &[&str]) -> bool {
    let want: Vec<String> = words.iter().map(|w| norm_word(w)).filter(|w| !w.is_empty()).collect();
    want.len() >= 2 && lyric.windows(want.len()).any(|w| w == want.as_slice())
}

/// The words and lines of placed lyrics, in beats (`beat_at` maps file
/// seconds). A line ends where its singing does: the heard end when it was
/// listened to, else at most 2 s after its last word (an LRC line "ends" at
/// the next line, which held words up through a whole instrumental gap).
fn sung_lines(lines: &[crate::lyrics::Line], beat_at: impl Fn(f64) -> f64) -> (Vec<(f64, String)>, Vec<SungLine>) {
    let mut words = Vec::new();
    let mut out = Vec::new();
    for ln in lines {
        if ln.words.is_empty() {
            continue;
        }
        let first = words.len();
        words.extend(ln.words.iter().map(|w| (beat_at(w.t), w.text.clone())));
        let last_t = ln.words.last().map_or(ln.t0, |w| w.t);
        let end_t = ln.t1.min(last_t + 2.0).max(last_t + 0.3);
        out.push(SungLine {
            b0: beat_at(ln.words[0].t),
            b1: beat_at(end_t),
            text: ln.text.trim().to_string(),
            first,
            n: ln.words.len(),
        });
    }
    (words, out)
}

/// Text cues for a phrase put up where it's sung: the run of lyric words
/// matching `words` nearest `near` (within `reach` beats), shown as the
/// whole line(s) it's in (owner: a word at a time lost words off the end of
/// a line, and "WHITE" lasted a quarter beat), each line from its first
/// word to a beat after its singing ends, never into the next line. Without
/// lines (lyrics without line breaks), the phrase itself from its first word
/// to 1.5 beats after its last. None when the lyrics don't hold the phrase
/// there.
fn sung_hits(base: &Value, words: &[&str], sung: &[(f64, String)], lines: &[SungLine], near: f64, reach: f64, end: f64) -> Option<Vec<Value>> {
    let norm = |w: &str| w.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    let want: Vec<String> = words.iter().map(|w| norm(w)).filter(|w| !w.is_empty()).collect();
    if want.is_empty() || sung.len() < want.len() {
        return None;
    }
    let start = (0..=sung.len() - want.len())
        .filter(|&i| want.iter().enumerate().all(|(k, w)| norm(&sung[i + k].1) == *w))
        .filter(|&i| (sung[i].0 - near).abs() <= reach)
        .min_by(|&x, &y| (sung[x].0 - near).abs().total_cmp(&(sung[y].0 - near).abs()))?;
    let stop = start + want.len() - 1;
    let card = |text: String, at: f64, beats: f64| {
        let mut t = base.clone();
        t["kind"] = json!("text");
        t["text"] = json!(text);
        t["beat"] = json!(at);
        t["beats"] = json!(beats.max(1.0));
        t["lane"] = json!(0);
        // Sung lines go up plainly: no entrance or beat effect to read past.
        t["anim"] = json!("fade");
        if let Some(o) = t.as_object_mut() {
            o.remove("fx");
            o.remove("seq");
        }
        t
    };
    let hit: Vec<usize> = (0..lines.len()).filter(|&i| lines[i].first <= stop && lines[i].first + lines[i].n > start).collect();
    if hit.is_empty() {
        let at = sung[start].0;
        return Some(vec![card(words.join(" ").to_uppercase(), at, (sung[stop].0 + 1.5).min(end.max(sung[stop].0 + 1.0)) - at)]);
    }
    Some(
        hit.into_iter()
            .map(|i| {
                let ln = &lines[i];
                let next = lines.get(i + 1).map_or(f64::MAX, |n| n.b0 - 0.25);
                let until = (ln.b1 + 1.0).min(next).max(ln.b0 + 1.0);
                card(ln.text.to_uppercase(), ln.b0, until - ln.b0)
            })
            .collect(),
    )
}

/// Text cues for a phrase hit one word at a time — `step` beats each,
/// alternating lanes so each word replaces the last, the final word holding
/// to `end`.
fn word_hits(base: &Value, words: &[&str], start: f64, step: f64, end: f64) -> Vec<Value> {
    words
        .iter()
        .enumerate()
        .map(|(i, w)| {
            let at = start + i as f64 * step;
            let len = if i + 1 == words.len() { (end - at).max(step) } else { step };
            let mut t = base.clone();
            t["kind"] = json!("text");
            t["text"] = json!(w);
            t["beat"] = json!(at);
            t["beats"] = json!(len);
            t["lane"] = json!(i % 2);
            t
        })
        .collect()
}


/// A one-line description of each scene, from the comment block at the top
/// of its shader — so the model knows "bokeh_lights" is mellow and
/// "laser_show" is a festival rig, not just two names.
fn scene_catalogue(scenes: &[String], history: &SceneHistory) -> Vec<Value> {
    // A fresh order each build: a model reads a long list's top more
    // closely, so a fixed order favoured the same scenes every time.
    let mut order: Vec<&String> = scenes.iter().collect();
    let mut seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| d.as_nanos() as u64)
        | 1;
    for i in (1..order.len()).rev() {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        order.swap(i, (seed % (i as u64 + 1)) as usize);
    }
    order
        .into_iter()
        .map(|s| {
            let m = scene_meta(s);
            let mut v = json!({
                "name": s,
                "energy": (1.0 + m.energy * 4.0).round() as u32,
                "about": m.about,
            });
            if let Some(motion) = m.motion {
                v["motion"] = json!(motion);
            }
            // What a lyric or a mood can point at (empty fields left out).
            for (k, x) in [("see", &m.see), ("mood", &m.mood), ("colour", &m.colour), ("tags", &m.tags)] {
                if !x.is_empty() {
                    v[k] = json!(x);
                }
            }
            // Use the same restrictions as the renderer, including flight
            // scenes whose names alone don't give them away.
            if m.flight {
                v["flight"] = json!(true);
            }
            if m.clean {
                v["clean"] = json!(true);
            }
            let led = history.led(s);
            if led > 0 {
                v["lately"] = json!(led);
            }
            if history.resting(s) {
                v["resting"] = json!(true);
            }
            v
        })
        .collect()
}

/// Songs the scene history remembers.
const HISTORY_SONGS: usize = 12;
/// A scene that led this many of those songs' shows rests (`spread_scenes`).
const REST_AFTER: usize = 3;
/// How many scene cues a resting scene keeps in one song.
const REST_KEEP: usize = 2;

/// The scenes recent AI shows leaned on, one entry per song (the five
/// longest on screen, longest first), newest last; kept in
/// `<data dir>/ai_scene_history.json`. Each song was planned on its own,
/// so every show reached for the same few headliners (sunburst, laser_show,
/// aurora_veil, stage_rig, cathedral led 5-8 of 17 recent songs).
#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct SceneHistory {
    #[serde(default)]
    pub songs: Vec<Vec<String>>,
}

impl SceneHistory {
    fn path() -> std::path::PathBuf {
        crate::config::data_dir().join("ai_scene_history.json")
    }

    pub fn load() -> Self {
        std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|s| serde_json::from_str(s.trim_start_matches('\u{feff}')).ok())
            .unwrap_or_else(Self::from_saved_shows)
    }

    /// Before the first build that keeps a history: the newest saved shows.
    fn from_saved_shows() -> Self {
        let mut files: Vec<(std::time::SystemTime, std::path::PathBuf)> = std::fs::read_dir(crate::config::timelines_dir())
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
            .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
            .collect();
        files.sort_by(|a, b| a.0.cmp(&b.0));
        let mut h = Self::default();
        for (_, p) in files.iter().rev().take(HISTORY_SONGS).rev() {
            let Ok(t) = std::fs::read_to_string(p) else { continue };
            let Ok(v) = serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')) else { continue };
            let cues: Vec<Cue> = v["cues"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|c| serde_json::from_value::<Cue>(c.clone()).ok())
                .filter(|c| matches!(c.kind, CueKind::Scene(_)))
                .collect();
            h.record(&cues);
        }
        h
    }

    fn save(&self) {
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(Self::path(), s);
        }
    }

    /// How many remembered songs this scene led.
    pub fn led(&self, scene: &str) -> usize {
        self.songs.iter().filter(|l| l.iter().any(|x| x == scene)).count()
    }

    pub fn resting(&self, scene: &str) -> bool {
        self.led(scene) >= REST_AFTER
    }

    /// Remember a build's songs (each clip's lead scenes).
    pub fn record(&mut self, cues: &[Cue]) {
        let mut clips: Vec<usize> = cues.iter().map(|c| c.clip).collect();
        clips.sort_unstable();
        clips.dedup();
        for clip in clips {
            let lead = lead_scenes(cues, clip);
            if !lead.is_empty() {
                self.songs.push(lead);
            }
        }
        let over = self.songs.len().saturating_sub(HISTORY_SONGS);
        self.songs.drain(..over);
    }
}

/// A clip's scene cues in order: (beat, scene, cue index).
/// Does a scene fly, drive or tunnel (no strobes or flashes on it)?
/// Whole words of its blurb: substrings made "direct-drive turntables"
/// (unity_decks) and "spectrum-driven swells" (unity_ocean) driving scenes.
fn is_flight(name: &str, about: &str) -> bool {
    if name.contains("_run") {
        return true;
    }
    let low = format!("{} {}", name.replace('_', " "), about.to_lowercase());
    let words = low.split(|c: char| !(c.is_alphanumeric() || c == '-'));
    let starts = [
        "tunnel", "flight", "flyover", "flythrough", "warp", "corridor", "highway", "road", "racing", "runner",
        "zoom", "coaster",
    ];
    let exact = ["fly", "flies", "flying", "drive", "drives", "driving"];
    words.into_iter().any(|w| {
        !w.is_empty() && (exact.contains(&w) || starts.iter().any(|k| w.starts_with(k)))
    })
}

fn scene_cues(cues: &[Cue], clip: usize) -> Vec<(f64, String, usize)> {
    let mut v: Vec<(f64, String, usize)> = cues
        .iter()
        .enumerate()
        .filter(|(_, c)| c.clip == clip)
        .filter_map(|(i, c)| match &c.kind {
            CueKind::Scene(s) => Some((c.beat, s.clone(), i)),
            _ => None,
        })
        .collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v
}

/// The five scenes longest on screen in a clip's show, longest first
/// (`void` left out).
fn lead_scenes(cues: &[Cue], clip: usize) -> Vec<String> {
    let sc = scene_cues(cues, clip);
    let mut time: Vec<(String, f64)> = Vec::new();
    for (k, (b, s, i)) in sc.iter().enumerate() {
        let end = sc.get(k + 1).map_or(b + cues[*i].beats.max(0.0), |n| n.0);
        match time.iter_mut().find(|t| t.0 == *s) {
            Some(t) => t.1 += end - b,
            None => time.push((s.clone(), end - b)),
        }
    }
    time.retain(|t| t.0 != "void");
    time.sort_by(|a, b| b.1.total_cmp(&a.1));
    time.into_iter().take(5).map(|t| t.0).collect()
}

/// How many times one scene may come on in a song (`spread_scenes`).
const MAX_VISITS: usize = 4;

/// Each scene comes on at most `MAX_VISITS` times in a song (`REST_KEEP`
/// when it's resting: it led too many recent shows). Drops cut back and
/// forth, and every drop went back to the same few scenes, so a song with
/// 30-50 scenes still felt like sunburst (20 cuts to it in one song) or
/// stage_rig (22). A later visit goes to a stand-in: the most shared tags
/// at the nearest energy, the same flight kind (fills were planned for it),
/// one the song doesn't use yet; a scene keeps its stand-in while that has
/// visits left, so a drop's run still reads as one look. Returns the
/// "old>new" swaps made.
fn spread_scenes(cues: &mut [Cue], history: &SceneHistory, scenes: &[String]) -> Vec<String> {
    let mut clips: Vec<usize> = cues.iter().map(|c| c.clip).collect();
    clips.sort_unstable();
    clips.dedup();
    let cap = |s: &str| {
        if history.resting(s) {
            REST_KEEP
        } else {
            MAX_VISITS
        }
    };
    let mut swaps = Vec::new();
    for clip in clips {
        let sc = scene_cues(cues, clip);
        let mut used: Vec<String> = sc.iter().map(|s| s.1.clone()).collect();
        used.sort();
        used.dedup();
        let mut visits: Vec<(String, usize)> = Vec::new();
        let count = |v: &Vec<(String, usize)>, s: &str| v.iter().find(|x| x.0 == s).map_or(0, |x| x.1);
        let mut stand_in: Vec<(String, String)> = Vec::new();
        // The scene on before, and what it was planned as.
        let (mut prev, mut prev_plan) = (String::new(), String::new());
        for (k, (b, s, i)) in sc.iter().enumerate() {
            // Under a beat on screen (a stutter's flips) isn't a visit.
            if sc.get(k + 1).is_some_and(|n| n.0 - b < 1.0) {
                prev = s.clone();
                prev_plan = s.clone();
                continue;
            }
            let mut now = s.clone();
            if s != "void" && count(&visits, s) >= cap(s) {
                let kept = stand_in
                    .iter()
                    .rev()
                    .find(|x| x.0 == *s && count(&visits, &x.1) < cap(&x.1) && (x.1 != prev || prev_plan == *s))
                    .map(|x| x.1.clone());
                let sub = kept.or_else(|| {
                    let m = scene_meta(s);
                    let tags: Vec<&str> = m.tags.split(',').filter(|t| !t.is_empty()).collect();
                    let best = scenes
                        .iter()
                        .filter(|c| c.as_str() != "void" && !history.resting(c) && !used.contains(c))
                        .filter(|c| !c.starts_with("camera_"))
                        .map(|c| {
                            let cm = scene_meta(c);
                            let shared = cm.tags.split(',').filter(|t| tags.contains(t)).count() as f32;
                            let pal = (cm.colour.starts_with("palette") == m.colour.starts_with("palette")) as u8 as f32;
                            (c, cm.flight == m.flight, shared + 0.5 * pal - 3.0 * (cm.energy - m.energy).abs() - 0.3 * history.led(c) as f32)
                        })
                        .filter(|x| x.1)
                        .max_by(|a, b| a.2.total_cmp(&b.2))
                        .map(|x| x.0.clone())?;
                    stand_in.push((s.clone(), best.clone()));
                    used.push(best.clone());
                    swaps.push(format!("{s}>{best}"));
                    Some(best)
                });
                if let Some(b) = sub {
                    cues[*i].kind = CueKind::Scene(b.clone());
                    now = b;
                }
            }
            match visits.iter_mut().find(|x| x.0 == now) {
                Some(x) => x.1 += 1,
                None => visits.push((now.clone(), 1)),
            }
            prev = now;
            prev_plan = s.clone();
        }
    }
    swaps
}

/// First sentence of a shader's leading comment, header tags stripped,
/// capped at ~100 chars on a word boundary.
fn scene_blurb(src: &str) -> String {
    let mut text = String::new();
    for line in src.lines().take(8) {
        let Some(c) = line.trim().strip_prefix("//") else { break };
        // `@title Display Name` takes the rest of its line.
        let c = c.split("@title").next().unwrap_or(c);
        for w in c.split_whitespace() {
            // Header tags and their numeric arguments (`@bloom 0.9`).
            if w.starts_with('@')
                || w.parse::<f32>().is_ok()
                || matches!(w, "—" | "-" | "agx" | "aces")
            {
                continue;
            }
            text.push_str(w);
            text.push(' ');
        }
    }
    // Sentences (and `;` clauses), skipping the perf notes `@heavy` headers
    // open with ("raymarched; only in rotation when the GPU tier allows")
    // and bare taglines ("Synesthesia-style abstract.").
    let mut parts: Vec<String> = Vec::new();
    let mut cur = String::new();
    for w in text.split_whitespace() {
        cur.push_str(w);
        if w.ends_with('.') || w.ends_with(';') {
            parts.push(std::mem::take(&mut cur));
        } else {
            cur.push(' ');
        }
    }
    if !cur.trim().is_empty() {
        parts.push(cur.trim().to_string());
    }
    let parts: Vec<String> = parts
        .into_iter()
        .map(|p| {
            let p = p.trim_end_matches(';').trim();
            let p = p.strip_prefix("raymarched").unwrap_or(p).trim_start_matches([' ', ':', ',']);
            let mut c = p.chars();
            c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
        })
        .filter(|p| !p.contains("GPU") && !p.contains("rotation") && !p.is_empty())
        .collect();
    let first = parts
        .iter()
        .find(|p| p.chars().count() >= 30)
        .or(parts.first())
        .cloned()
        .unwrap_or_default();
    let first = first.as_str();
    if first.chars().count() <= 100 {
        return first.to_string();
    }
    let mut out = String::new();
    for w in first.split_whitespace() {
        if out.chars().count() + w.chars().count() > 96 {
            break;
        }
        out.push_str(w);
        out.push(' ');
    }
    format!("{}…", out.trim_end())
}

/// The track title from an "Artist - Title (Mix)" file name, upper-cased
/// for a text card: brackets and the artist dropped, at most 24 chars.
fn title_of(name: &str) -> String {
    let t = name.rsplit_once(" - ").map_or(name, |(_, t)| t);
    let t = t.split(['(', '[']).next().unwrap_or(t);
    // Leading track numbers ("03 Title", "03. Title").
    let t = t.trim().trim_start_matches(|c: char| c.is_ascii_digit() || c == '.').trim();
    let mut out = String::new();
    for w in t.split_whitespace() {
        if out.chars().count() + w.chars().count() > 24 {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(w);
    }
    out.to_uppercase()
}

/// A block's mean energy (0..1).
pub fn block_energy(a: &ClipAnalysis, s: usize, e: usize) -> f32 {
    if a.energy.is_empty() {
        return 0.0;
    }
    let e = e.min(a.energy.len() - 1);
    mean(&a.energy[s.min(e)..=e])
}

/// Fraction of a block's bars that are sung.
fn block_vocal(a: &ClipAnalysis, s: usize, e: usize) -> f32 {
    let e = e.min(a.vocal.len().saturating_sub(1));
    if a.vocal.is_empty() || s > e {
        return 0.0;
    }
    // Dense choruses mask the mid-band proxy. Prefer known lyric spans
    // when there is placement evidence, retaining the proxy for other bars.
    (s..=e).filter(|&bar| {
        let b = (bar * 4) as f64;
        a.vocal[bar] > 0.65 || a.lines.iter().any(|l| l.b0 < b + 4.0 && l.b1 > b)
    }).count() as f32 / (e - s + 1) as f32
}

/// A clip's lyrics for the model: the words (for meaning), and when they're
/// placed on this file, each sung line by block with its beat offset in the
/// block (for text cues on the words).
fn lyrics_json(a: &ClipAnalysis, l: &crate::lyrics::Lyrics) -> Value {
    let mut text = l.plain.trim().to_string();
    if text.chars().count() > 3000 {
        text = text.chars().take(3000).collect::<String>() + "…";
    }
    let mut v = json!({
        "source": l.source,
        "instrumental": l.instrumental,
        "timed": l.timed() && l.placed,
        "text": text,
    });
    if l.timed() && l.placed {
        let beat_of = |t: f64| crate::timeline::grid_beat(a.bpm, a.first_beat, &a.beat_times, t);
        let mut by_block: Vec<Value> = Vec::new();
        for (i, (_, s, e)) in a.blocks.iter().enumerate() {
            let (b0, b1) = (*s as f64 * 4.0, (*e + 1) as f64 * 4.0);
            let lines: Vec<Value> = l
                .lines
                .iter()
                .filter(|ln| {
                    let b = beat_of(ln.t0);
                    b >= b0 && b < b1
                })
                .map(|ln| json!({"at": ((beat_of(ln.t0) - b0) * 2.0).round() / 2.0, "line": ln.text}))
                .collect();
            if !lines.is_empty() {
                by_block.push(json!({"block": i, "sung": lines}));
            }
        }
        v["by_block"] = json!(by_block);
        // The hooks: lines sung two or more times, and the blocks they're in
        // (the moments to hold the song's key image and put words up).
        let norm = |t: &str| t.chars().filter(|c| c.is_alphanumeric() || *c == ' ').collect::<String>().to_lowercase();
        let mut hooks: Vec<(String, String, Vec<usize>)> = Vec::new();
        for ln in &l.lines {
            let n = norm(&ln.text);
            if n.trim().is_empty() {
                continue;
            }
            let b = beat_of(ln.t0);
            let blk = a.blocks.iter().position(|(_, s, e)| b >= *s as f64 * 4.0 && b < (*e + 1) as f64 * 4.0);
            match hooks.iter_mut().find(|h| h.0 == n) {
                Some(h) => h.2.extend(blk),
                None => hooks.push((n, ln.text.clone(), blk.into_iter().collect())),
            }
        }
        let hooks: Vec<Value> = hooks
            .into_iter()
            .filter(|h| h.2.len() >= 2)
            .map(|(_, t, mut b)| {
                b.dedup();
                json!({"line": t, "blocks": b})
            })
            .collect();
        if !hooks.is_empty() {
            v["hooks"] = json!(hooks);
        }
    }
    v
}

fn user_prompt(
    analyses: &[ClipAnalysis],
    lyrics: &[Option<crate::lyrics::Lyrics>],
    scenes: &[String],
    routines: &[String],
    energies: &[f32],
    history: &SceneHistory,
) -> String {
    let clips: Vec<Value> = analyses
        .iter()
        .map(|a| {
            // Scale once per clip so a quiet phrase stays quiet. Each ASCII
            // character then lines up with a block-relative cut offset.
            let drums = drums_map(&a.beat_onsets);
            let energy: Vec<u8> = a.energy.iter().map(|v| (v * 100.0).round() as u8).collect();
            let mut c = json!({
                "clip": a.clip, "name": a.name, "title": title_of(&a.name),
                "bpm": (a.bpm * 10.0).round() / 10.0,
                "bars": a.bars,
                "beats": a.beats.round() as i64,
                "flow": flow_map(&a.energy),
                "vocals": vocal_map(&(0..a.bars).map(|b| block_vocal(a, b, b)).collect::<Vec<_>>()),
                "drums": drums_map(&a.onsets),
                "blocks": a.blocks.iter().enumerate().map(|(i, (k, s, e))| json!({
                    "i": i, "kind": k, "bars": [s, e],
                    "beats": [s * 4, (e + 1) * 4 - 1],
                    "cut_offsets": a.cut_offsets(i),
                    "beat_drums": drums.get(s * 4..((e + 1) * 4).min(drums.len())).unwrap_or_default(),
                    "bar_energy": &energy[*s..=(*e).min(energy.len() - 1)],
                    "energy": (mean(&a.energy[*s..=(*e).min(a.energy.len() - 1)]) * 100.0).round() / 100.0,
                    "vocal": (block_vocal(a, *s, *e) * 10.0).round() / 10.0,
                    "section_start": a.sections.iter().any(|(_, ss, _)| ss == s),
                    "energy_delta": a.block_delta(i, &a.energy),
                    "drums_delta": a.block_delta(i, &a.onsets),
                    "fill_bars": a.fills.iter().filter(|&&f| f >= *s && f <= *e).map(|f| f - s).collect::<Vec<_>>(),
                    "roll_bars": a.rolls.iter().filter(|&&(f, _)| f >= *s && f <= *e).map(|&(f, _)| f - s).collect::<Vec<_>>(),
                    "stutter_beats": a.stutters.iter()
                        .filter(|st| st.0 >= (*s * 4) as f64 && st.0 < ((*e + 1) * 4) as f64)
                        .map(|st| json!([st.0 - (*s * 4) as f64, st.1]))
                        .collect::<Vec<_>>(),
                })).collect::<Vec<_>>(),
                "sections": a.sections.iter().map(|(k, s, e)| json!({"kind": k, "bars": [s, e]})).collect::<Vec<_>>(),
                "fills": a.fills,
                "drops": a.drops, "builds": a.builds.iter().map(|(s,e)| json!([s,e])).collect::<Vec<_>>(),
                "vocal_spans": a.vocals.iter().map(|(s,e)| json!([s,e])).collect::<Vec<_>>(),
            });
            if let Some(Some(l)) = lyrics.get(a.clip) {
                c["lyrics"] = lyrics_json(a, l);
            }
            c
        })
        .collect();
    serde_json::to_string(&json!({
        "scenes": scene_catalogue(scenes, history),
        "routines": routines.iter().enumerate().map(|(i, r)| json!({
            "name": r,
            "title": routine_title(r),
            "pace": pace_label(energies.get(i).copied().unwrap_or(0.5)),
        })).collect::<Vec<_>>(),
        // No `art`: a timeline show plays a song file, not the now-playing
        // track, so the cover palette would follow the wrong music.
        "palettes": crate::palettes::all_names()
            .filter(|p| *p != crate::palettes::ART)
            .map(|p| if p == crate::palettes::AUTO {
                json!({"name": p, "colours": "follows the music's mood by itself"})
            } else {
                json!({"name": p, "colours": crate::palettes::describe(p)})
            })
            .collect::<Vec<_>>(),
        "accents": crate::accent::catalogue()
            .into_iter()
            .map(|(n, about)| json!({"name": n, "about": about}))
            .collect::<Vec<_>>(),
        "note": "flow/vocals/drums are one char per bar: energy . - + * # ; v for vocals; \
                 drums . - + * # for how busy the drums are against the track's own busiest \
                 bars. blocks are the ~4-bar phrases you plan against — every block needs an \
                 entry; a block's vocal is the share of its bars that are sung (0-1).",
        "clips": clips,
    }))
    .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Provider calls — one function per API shape; all blocking, run off-thread.
// ---------------------------------------------------------------------------

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        // Web-search builds run several turns server-side.
        .timeout_global(Some(Duration::from_secs(300)))
        .tls_config(crate::config::tls())
        .http_status_as_error(false)
        .build()
        .into()
}

/// POST a JSON body; retries 429/5xx and transport errors with backoff —
/// overloaded models answer 503 "high demand" and a couple of retries ride
/// through it (this runs on the worker thread, so sleeping is fine).
/// Anything else (401/404/400…) is fatal immediately.
fn post(url: &str, headers: &[(&str, &str)], body: &Value) -> Result<Value> {
    let mut last = String::new();
    for attempt in 0..3 {
        let mut req = agent().post(url);
        for &(k, v) in headers {
            req = req.header(k, v);
        }
        match req.send_json(body) {
            Ok(mut resp) => {
                let status = resp.status();
                let text = resp.body_mut().read_to_string().unwrap_or_default();
                if status.is_success() {
                    return serde_json::from_str(&text).context("parsing response JSON");
                }
                last = format!("HTTP {status}: {}", &text[..text.len().min(400)]);
                if status.as_u16() != 429 && !status.is_server_error() {
                    return Err(anyhow!(last));
                }
            }
            Err(e) => last = format!("{e}"),
        }
        if attempt < 2 {
            std::thread::sleep(Duration::from_secs(2 << attempt)); // 2 s, 4 s
        }
    }
    Err(anyhow!(last))
}

fn request_json(conf: &AiConf, system: &str, user: &str) -> Result<String> {
    match conf.provider {
        AiProvider::Anthropic => anthropic(conf, system, user),
        AiProvider::Gemini => gemini(conf, system, user),
        AiProvider::OpenAi | AiProvider::Compatible => chat_completions(conf, system, user),
    }
}

fn anthropic(conf: &AiConf, system: &str, user: &str) -> Result<String> {
    if conf.key.is_empty() {
        return Err(anyhow!(
            "no API key — set it in Settings or ANTHROPIC_API_KEY"
        ));
    }
    if conf.model.is_empty() {
        return Err(anyhow!("no model set"));
    }
    // Claude 5-family models think by default (counted in max_tokens), take
    // an effort level, and reject a forced tool_choice — so the tool is
    // offered with `auto` and the system prompt asks for the call.
    let m = conf.model.as_str();
    let claude5 = matches!(
        m,
        "claude-sonnet-5-5"
            | "claude-sonnet-5"
            | "claude-opus-5-5"
            | "claude-opus-5"
            | "claude-fable-5-1"
            | "claude-fable-5"
    );
    let mut system = system.to_string();
    if conf.web_search {
        system.push_str(
            "\n\nBefore planning, use web_search to look each track up by its artist and \
title (at most 4 searches in total): its genre, mood, what the song is about, and its \
chorus or hook. Let that steer the scene, palette and text choices. A text card may quote \
at most four words of a lyric hook — never a full lyric line. If a search finds nothing \
useful, plan from the analysis alone.",
        );
    }
    system.push_str("\n\nReturn the show by calling the emit_plan tool exactly once.");
    let mut body = json!({
        "model": conf.model,
        "max_tokens": 16000,
        "system": system,
        "messages": [{"role": "user", "content": [{"type": "text", "text": user}]}],
        "tools": [{
            "name": "emit_plan",
            "description": "Emit the designed show as the per-block plan",
            "input_schema": {
                "type": "object",
                "properties": {
                    "themes": {"type": "array", "items": {"type": "object"}},
                    "plan": {"type": "array", "items": {"type": "object"}},
                    "cues": {"type": "array", "items": {"type": "object"}}
                },
                "required": ["plan"]
            }
        }],
        "tool_choice": {"type": "auto"}
    });
    if claude5 {
        body["output_config"] = json!({"effort": "medium"});
    }
    if conf.web_search {
        // The dynamic-filtering variant needs a 4.6+/5-family model.
        let current = claude5 || m.contains("-4-6") || m.contains("-4-7") || m.contains("-4-8");
        if let Some(tools) = body["tools"].as_array_mut() {
            tools.push(json!({
                "type": if current { "web_search_20260209" } else { "web_search_20250305" },
                "name": "web_search",
                "max_uses": 4,
            }));
        }
    }
    // A safety-classifier decline is retried server-side on Anthropic's
    // recommended model — Claude API only, so not through a proxy.
    let fallback = conf.endpoint.starts_with("https://api.anthropic.com/")
        && matches!(
            m,
            "claude-sonnet-5-5" | "claude-opus-5-5" | "claude-opus-5" | "claude-fable-5-1"
        );
    let mut headers = vec![
        ("x-api-key", conf.key.as_str()),
        ("anthropic-version", "2023-06-01"),
    ];
    if fallback {
        body["fallbacks"] = json!("default");
        headers.push(("anthropic-beta", "server-side-fallback-2026-07-01"));
    }
    let mut v = post(&conf.endpoint, &headers, &body)?;
    // A long server-tool (web search) turn can pause; resume it by sending
    // the paused content back as the assistant turn, unchanged.
    for _ in 0..4 {
        if v["stop_reason"].as_str() != Some("pause_turn") {
            break;
        }
        if let Some(msgs) = body["messages"].as_array_mut() {
            msgs.push(json!({"role": "assistant", "content": v["content"].clone()}));
        }
        v = post(&conf.endpoint, &headers, &body)?;
    }
    match v["stop_reason"].as_str() {
        Some("refusal") => {
            let why = v["stop_details"]["category"].as_str().unwrap_or("unspecified");
            return Err(anyhow!("the model declined the request ({why})"));
        }
        Some("max_tokens") => {
            return Err(anyhow!("the response was cut off (max_tokens) — try again"));
        }
        _ => {}
    }
    // Preferred: the emit_plan tool_use block; fallback: any text block.
    for c in v["content"].as_array().cloned().unwrap_or_default() {
        if c["type"].as_str() == Some("tool_use") {
            return Ok(c["input"].to_string());
        }
    }
    for c in v["content"].as_array().cloned().unwrap_or_default() {
        if let Some(t) = c["text"].as_str() {
            return Ok(t.to_string());
        }
    }
    Err(anyhow!("empty response"))
}

fn chat_body(provider: AiProvider, model: &str, system: &str, user: &str) -> Value {
    let mut body = json!({
        "model": model,
        "messages": [
            {"role": "system", "content": system},
            {"role": "user", "content": user}
        ]
    });
    if provider == AiProvider::OpenAi {
        // Some OpenAI models reject any non-default temperature.
        body["response_format"] = json!({"type": "json_object"});
    } else {
        // Compatible endpoints vary in their support for JSON mode.
        body["temperature"] = json!(0.6);
    }
    body
}

fn chat_completions(conf: &AiConf, system: &str, user: &str) -> Result<String> {
    if conf.provider == AiProvider::OpenAi && conf.key.is_empty() {
        return Err(anyhow!(
            "no API key — set it in Settings or OPENAI_API_KEY"
        ));
    }
    if conf.model.is_empty() {
        return Err(anyhow!("no model set"));
    }
    let body = chat_body(conf.provider, &conf.model, system, user);
    let auth = format!("Bearer {}", conf.key);
    let headers: &[(&str, &str)] = if conf.key.is_empty() {
        &[]
    } else {
        &[("authorization", auth.as_str())]
    };
    let v = post(&conf.endpoint, headers, &body)?;
    v["choices"][0]["message"]["content"]
        .as_str()
        .map(|s| s.to_string())
        .ok_or_else(|| anyhow!("no choices in response"))
}

fn gemini(conf: &AiConf, system: &str, user: &str) -> Result<String> {
    if conf.key.is_empty() {
        return Err(anyhow!(
            "no API key — set it in Settings or GEMINI_API_KEY"
        ));
    }
    if conf.model.is_empty() {
        return Err(anyhow!("no model set"));
    }
    let url = format!(
        "{}/models/{}:generateContent",
        conf.endpoint.trim_end_matches('/'),
        conf.model
    );
    let body = json!({
        "system_instruction": {"parts": [{"text": system}]},
        "contents": [{"role": "user", "parts": [{"text": user}]}],
        // No temperature override — Gemini 3.x docs warn it can degrade output.
        "generationConfig": {"responseMimeType": "application/json"}
    });
    let v = post(&url, &[("x-goog-api-key", conf.key.as_str())], &body)?;
    let mut out = String::new();
    if let Some(parts) = v["candidates"][0]["content"]["parts"].as_array() {
        for p in parts {
            if let Some(t) = p["text"].as_str() {
                out.push_str(t);
            }
        }
    }
    if out.is_empty() {
        return Err(anyhow!("empty response"));
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Response → cues. Tolerant: markdown fences, stringly bools, fuzzy names.
// ---------------------------------------------------------------------------

/// Full response parse: prefers the per-block `plan`, merges any extra
/// free-form `cues` (models sometimes emit both), and applies the shared
/// post-pass rules. `analyses` carries the block tables the plan indexes.
pub fn parse_response(
    text: &str,
    clips: &[Clip],
    analyses: &[ClipAnalysis],
    scenes: &[String],
    routines: &[String],
    energies: &[f32],
) -> Result<(Vec<Cue>, Vec<String>)> {
    let v = extract_json(text)?;
    let mut cues = Vec::new();
    let mut warnings = Vec::new();

    let mut got_plan = false;
    if let Some(plan) = v["plan"].as_array() {
        got_plan = !plan.is_empty();
        expand_plan(plan, analyses, scenes, routines, energies, &mut cues, &mut warnings);
    }
    if let Some(arr) = v["cues"].as_array() {
        for (i, item) in arr.iter().enumerate() {
            match raw_to_cue(item, clips, scenes, routines) {
                Ok(c) => cues.push(c),
                Err(e) => warnings.push(format!("cue {i}: {e}")),
            }
        }
    } else if !got_plan {
        return Err(anyhow!("response has no \"plan\" or \"cues\" array"));
    }

    cues.sort_by(|a, b| a.clip.cmp(&b.clip).then_with(|| a.beat.total_cmp(&b.beat)));
    enforce_void(&mut cues, clips, &mut warnings);
    if cues.is_empty() {
        return Err(anyhow!("no usable cues in response"));
    }
    Ok((cues, warnings))
}

/// Legacy/raw cue-array parse (tests; `parse_response` covers production).
#[cfg(test)]
pub fn parse_cues(
    text: &str,
    clips: &[Clip],
    scenes: &[String],
    routines: &[String],
) -> Result<(Vec<Cue>, Vec<String>)> {
    let v = extract_json(text)?;
    let arr = v["cues"]
        .as_array()
        .ok_or_else(|| anyhow!("response has no \"cues\" array"))?;
    let mut cues = Vec::new();
    let mut warnings = Vec::new();
    for (i, item) in arr.iter().enumerate() {
        match raw_to_cue(item, clips, scenes, routines) {
            Ok(c) => cues.push(c),
            Err(e) => warnings.push(format!("cue {i}: {e}")),
        }
    }
    cues.sort_by(|a, b| a.clip.cmp(&b.clip).then_with(|| a.beat.total_cmp(&b.beat)));
    enforce_void(&mut cues, clips, &mut warnings);
    if cues.is_empty() {
        return Err(anyhow!("no usable cues in response"));
    }
    Ok((cues, warnings))
}

fn extract_json(text: &str) -> Result<Value> {
    let s = text
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```");
    let s = s.trim_end_matches("```").trim();
    let start = s
        .find('{')
        .ok_or_else(|| anyhow!("no JSON object in response"))?;
    let end = s.rfind('}').ok_or_else(|| anyhow!("unterminated JSON"))?;
    serde_json::from_str(&s[start..=end]).context("response is not valid JSON")
}

/// Void discipline: scene cues LATCH, so a "void" cue blacks out everything
/// after it until the next scene. Void is only legal as a clip's FINAL
/// scene cue, starting in its last ~8 beats (the end fade). Anything else
/// leaves the song unlit — drop it.
fn enforce_void(cues: &mut Vec<Cue>, clips: &[Clip], warnings: &mut Vec<String>) {
    for (ci, clip) in clips.iter().enumerate() {
        let total = clip.beat_at(clip.duration_s);
        let last_scene = cues
            .iter()
            .rposition(|c| c.clip == ci && matches!(c.kind, CueKind::Scene(_)));
        let voids: Vec<usize> = cues
            .iter()
            .enumerate()
            .filter(|(_, c)| c.clip == ci && matches!(&c.kind, CueKind::Scene(n) if n == "void"))
            .map(|(i, _)| i)
            .collect();
        // Remove back-to-front so earlier indices stay valid.
        for pos in voids.into_iter().rev() {
            // The final scene cue inside the last ~8 bars is the end fade:
            // slide it into the last 2 bars rather than dropping it (block
            // edges rarely line up with the exact song end).
            if Some(pos) == last_scene && cues[pos].beat >= total - 32.0 {
                let c = &mut cues[pos];
                if c.beat < total - 8.0 {
                    c.beat = (total - 8.0).max(0.0);
                    c.beats = 8.0;
                }
                continue;
            }
            let c = &cues[pos];
            {
                warnings.push(format!(
                    "dropped void at clip {ci} beat {:.0} — void only plays a song out",
                    c.beat
                ));
                cues.remove(pos);
            }
        }
    }
}

/// Expand the model's per-block plan into cues. The plan says what SHOULD
/// be true at each phrase block; we emit cues only when the latched state
/// actually changes, and hard-cap how long one scene may run.
fn expand_plan(
    plan: &[Value],
    analyses: &[ClipAnalysis],
    scenes: &[String],
    routines: &[String],
    energies: &[f32],
    cues: &mut Vec<Cue>,
    warnings: &mut Vec<String>,
) {
    // Blocks of identical scene before a forced change: ~8 bars (12 read
    // as a static show; the owner holds 4-8 even in breakdowns).
    let max_scene_run = |_kind: &str| 2usize;
    /// Dancer-on blocks between routine rotations (~16 bars) — sooner when
    /// a new section starts.
    const ROUTINE_STALE: usize = 4;

    let energy_of = |name: &str| {
        routines
            .iter()
            .position(|r| r == name)
            .and_then(|i| energies.get(i).copied())
            .unwrap_or(0.5)
    };
    // The routine nearest `target` in energy — never the current one or its
    // mirror, calm targets only from calm routines — rotating through the
    // three nearest by `salt` so repeats vary.
    // Pace classes never mix: calm targets take only calm routines, fast
    // targets never a calm one. Rotation only among near-equal matches —
    // with few routines, "the three nearest" can reach far off the target.
    let fits = |target: f32, e: f32| {
        if target <= CALM_MAX {
            e <= CALM_MAX
        } else if target >= FAST_MIN {
            e > CALM_MAX
        } else {
            true
        }
    };
    let pick = |target: f32, avoid: &str, salt: usize| -> Option<String> {
        let base = |n: &str| n.trim_end_matches("_mir").to_string();
        let dist = |i: usize| (energy_of(&routines[i]) - target).abs();
        let mut idx: Vec<usize> = (0..routines.len())
            .filter(|&i| avoid.is_empty() || base(&routines[i]) != base(avoid))
            .filter(|&i| fits(target, energy_of(&routines[i])))
            .collect();
        idx.sort_by(|&x, &y| dist(x).total_cmp(&dist(y)));
        let best = idx.first().map(|&i| dist(i))?;
        idx.retain(|&i| dist(i) <= best + 0.15);
        idx.truncate(3);
        Some(routines[idx[salt % idx.len()]].clone())
    };
    let null = Value::Null;

    for a in analyses {
        // Index this clip's plan entries by block number.
        let mut by_block: Vec<Option<&Value>> = vec![None; a.blocks.len()];
        for item in plan {
            let clip = item["clip"].as_u64().unwrap_or(0) as usize;
            if clip != a.clip {
                continue;
            }
            let bi = item["block"]
                .as_u64()
                .map(|b| b as usize)
                .or_else(|| item["b"].as_u64().map(|b| b as usize));
            match bi {
                Some(b) if b < a.blocks.len() => by_block[b] = Some(item),
                _ => warnings.push(format!("plan: unknown block index {:?}", item["block"])),
            }
        }

        // Latched state — emit a cue only on change.
        let mut scene = String::new();
        let mut run = 0usize;
        let mut chosen: Vec<String> = Vec::new(); // scenes the model picked, for forced cuts
        let mut palette = 0usize; // deterministic fallback rotation
        let mut dancer = false;
        let mut routine = String::new();
        let mut routine_age = 0usize;
        let mut look: Option<Option<usize>> = None;
        let mut trails: Option<bool> = None;
        let mut canon: Option<Tristate> = None;
        let mut fx = Fx::Off;
        let mut fx_auto = false;
        let mut used_fx = false;
        let mut pal = String::new(); // current palette — empty until first cue
        let mut finish: Option<crate::config::Finish> = None;
        let mut transition = crate::timeline::Transition::Cut;
        let mut paced = 0usize; // routine picks corrected for the block's pace
        let mut burst_until: Option<usize> = None; // auto-fx added on a drop
        let mut recent: Vec<String> = Vec::new(); // last few scenes shown
        let mut swapped = 0usize; // scene picks moved for energy
        let mut n_cuts = 0usize;
        let mut n_stutters = 0usize;
        let sec_start: Vec<bool> = a
            .blocks
            .iter()
            .map(|(_, s, _)| a.sections.iter().any(|(_, ss, _)| ss == s))
            .collect();

        let last = a.blocks.len().saturating_sub(1);
        for (bi, (kind, from_bar, to_bar)) in a.blocks.iter().enumerate() {
            let kind = kind.as_str();
            let beat = (*from_bar * 4) as f64;
            let span = ((to_bar - from_bar + 1) * 4) as f64;
            let item = by_block[bi];
            let n0 = cues.len();
            let is_drop = kind == "drop";

            // --- scene: required per block; missing field = keep current
            let want = item.and_then(|it| it["scene"].as_str()).and_then(|n| {
                if n.eq_ignore_ascii_case("void") && bi != last {
                    warnings.push(format!(
                        "plan: void ignored at block {bi} — only the final block fades out"
                    ));
                    return None;
                }
                Some(find_name(n, scenes).unwrap_or_else(|| {
                    warnings.push(format!("plan: unknown scene {n:?} at block {bi}"));
                    scene.clone()
                }))
            });
            // The music has ended. Don't invent a return to a bright
            // scene just because the previous shot hit its run limit.
            let silent_tail = bi == last && kind == "silent" && !scene.is_empty();
            let effective = if silent_tail && want.as_deref() != Some("void") {
                scene.clone()
            } else {
                want.unwrap_or_else(|| scene.clone())
            };
            if effective == scene {
                run += 1;
            } else {
                run = 1;
            }
            let mut emit = effective.clone();
            // A drop that keeps the old scene reads as nothing happening.
            let flat_drop = is_drop && effective == scene && bi > 0;
            if !silent_tail && (run > max_scene_run(kind) || flat_drop) && !effective.is_empty() {
                // Force a cut: prefer the model's least-recent other pick,
                // else rotate the palette away from the current scene.
                let mut avoid = recent.clone();
                avoid.push(effective.clone());
                emit = chosen
                    .iter()
                    .rev()
                    .find(|s| !avoid.contains(s))
                    .cloned()
                    .or_else(|| pick_scene(scenes, scene_target(kind), &avoid, bi))
                    .unwrap_or_else(|| {
                        let mut s = effective.clone();
                        for _ in 0..scenes.len().max(1) {
                            palette = (palette + 1) % scenes.len().max(1);
                            if scenes[palette] != effective && scenes[palette] != "void" {
                                s = scenes[palette].clone();
                                break;
                            }
                        }
                        s
                    });
                warnings.push(if flat_drop {
                    format!("plan: drop at block {bi} kept '{effective}' — cut to '{emit}'")
                } else {
                    format!("plan: '{effective}' ran {run} blocks — cut to '{emit}' at block {bi}")
                });
                run = 1;
            }
            // Energy match: a frantic scene in a breakdown, or a near-static
            // one on a drop, fights the music — swap it for one that fits.
            if !emit.is_empty() && emit != "void" && emit != scene {
                let e = scene_meta(&emit).energy;
                let off = (is_calm(kind) && e > 0.8)
                    || (matches!(kind, "drop" | "peak") && e < 0.2);
                if off {
                    let mut avoid = recent.clone();
                    avoid.push(scene.clone());
                    if let Some(s) = pick_scene(scenes, scene_target(kind), &avoid, bi) {
                        emit = s;
                        swapped += 1;
                    }
                }
            }
            if !emit.is_empty() && emit != scene {
                // A void on the final block is the end fade — place it in
                // the last couple of bars so enforce_void keeps it.
                let at = if emit == "void" && bi + 1 == a.blocks.len() {
                    (a.beats - 8.0).max(beat)
                } else {
                    beat
                };
                cues.push(Cue {
                    clip: a.clip,
                    beat: at,
                    beats: a.beats - at,
                    kind: CueKind::Scene(emit.clone()),
                });
                scene = emit.clone();
                recent.push(emit.clone());
                if recent.len() > 6 {
                    recent.remove(0);
                }
                if emit != "void" && !chosen.contains(&emit) {
                    chosen.push(emit);
                }
            }

            let it = item.unwrap_or(&null);

            // Visit allowed offsets in musical order, even if the model
            // returned unsorted, duplicate or off-phrase cuts.
            if let Some(arr) = it["cuts"].as_array() {
                for offset in a.cut_offsets(bi) {
                    let off = offset as f64;
                    let Some(c) = arr.iter().find(|c| {
                        c["beat"].as_f64().or_else(|| c["at"].as_f64()) == Some(off)
                    }) else { continue };
                    let name = c["scene"].as_str().and_then(|n| find_name(n, scenes));
                    let Some(name) = name.filter(|n| n != "void" && *n != scene) else {
                        continue;
                    };
                    cues.push(Cue {
                        clip: a.clip,
                        beat: beat + off,
                        beats: a.beats - (beat + off),
                        kind: CueKind::Scene(name.clone()),
                    });
                    scene = name.clone();
                    recent.push(name.clone());
                    if recent.len() > 6 {
                        recent.remove(0);
                    }
                    if !chosen.contains(&name) {
                        chosen.push(name);
                    }
                    run = 1;
                    n_cuts += 1;
                }
            }

            // --- stutters: every one gets a hit (the plan's kind, else
            // cuts and strobes in turn); cuts flip to another scene and
            // back on each slice (at most every half beat).
            // The first block also takes stutters before it (the intro's
            // chopped vocal at beat 9 of The Reflex fell before any block)
            // and the last those after it.
            let b0 = if bi == 0 { f64::MIN } else { (*from_bar * 4) as f64 };
            let b1 = if bi + 1 == a.blocks.len() { f64::MAX } else { ((*to_bar + 1) * 4) as f64 };
            for &(s0, len, div) in a.stutters.iter().filter(|st| st.0 >= b0 && st.0 < b1) {
                // The scene on air at the stutter: an in-block cut may have
                // replaced the block's own by then.
                let scene = cues
                    .iter()
                    .filter(|c| c.clip == a.clip && c.beat <= s0 + 1e-6)
                    .filter_map(|c| match &c.kind {
                        CueKind::Scene(n) => Some((c.beat, n)),
                        _ => None,
                    })
                    .fold(None::<(f64, &String)>, |m, x| if m.is_none_or(|m| x.0 >= m.0) { Some(x) } else { m })
                    .map_or_else(|| scene.clone(), |x| x.1.clone());
                let flight = scene_meta(&scene).flight;
                let mut hit = match it["stutter"].as_str() {
                    Some(k @ ("cuts" | "strobe" | "flash")) => k,
                    _ => {
                        if n_stutters % 2 == 0 { "cuts" } else { "strobe" }
                    }
                };
                if flight {
                    hit = "cuts";
                }
                let s1 = s0 + len;
                if std::env::var_os("TRIPPIN_AI_DEBUG").is_some() {
                    eprintln!("stutter beat {s0} +{len} /{div}: {hit} on {scene} (block {bi})");
                }
                match hit {
                    "strobe" => cues.push(Cue { clip: a.clip, beat: s0, beats: len, kind: CueKind::Strobe(true) }),
                    "flash" => cues.push(Cue { clip: a.clip, beat: s1 - 0.5, beats: 0.5, kind: CueKind::Strobe(true) }),
                    _ => {
                        let mut avoid = recent.clone();
                        avoid.push(scene.clone());
                        let other = chosen
                            .iter()
                            .rev()
                            .find(|c| {
                                **c != scene
                                    && c.as_str() != "void"
                                    && scene_meta(c).flight == flight
                            })
                            .cloned()
                            .or_else(|| {
                                pick_scene(scenes, scene_target(kind).max(0.6), &avoid, bi)
                            });
                        if let Some(other) = other {
                            let step = (1.0 / div.max(1) as f64).max(0.5);
                            let flips = ((len / step) as usize).clamp(2, 16);
                            for k in 0..flips {
                                let s = if k % 2 == 0 { &other } else { &scene };
                                cues.push(Cue {
                                    clip: a.clip,
                                    beat: s0 + k as f64 * step,
                                    beats: step,
                                    kind: CueKind::Scene(s.clone()),
                                });
                            }
                            // Back on the block's scene after it.
                            if flips % 2 == 1 {
                                cues.push(Cue { clip: a.clip, beat: s0 + flips as f64 * step, beats: 1.0, kind: CueKind::Scene(scene.clone()) });
                            }
                        }
                    }
                }
                n_stutters += 1;
            }

            // A drop-time auto-fx burst ends after two blocks unless the
            // plan takes the fx lane over itself.
            if let Some(u) = burst_until {
                if it.get("fx").is_some_and(|v| !v.is_null()) {
                    burst_until = None;
                } else if bi >= u {
                    burst_until = None;
                    fx_auto = false;
                    cues.push(Cue { clip: a.clip, beat, beats: 4.0, kind: CueKind::FxAuto(false) });
                    cues.push(Cue { clip: a.clip, beat, beats: 4.0, kind: CueKind::Fx(Fx::Off) });
                }
            }

            // --- dancer: "off" | "on" | routine name
            let mut named: Option<String> = None;
            match it["dancer"].as_str() {
                Some("off") => {
                    if dancer {
                        dancer = false;
                        cues.push(Cue {
                            clip: a.clip,
                            beat,
                            beats: 4.0,
                            kind: CueKind::Dancer(false),
                        });
                    }
                }
                Some("on") => {
                    if !dancer {
                        dancer = true;
                        cues.push(Cue {
                            clip: a.clip,
                            beat,
                            beats: 4.0,
                            kind: CueKind::Dancer(true),
                        });
                    }
                }
                Some(name) => {
                    if !dancer {
                        dancer = true;
                        cues.push(Cue {
                            clip: a.clip,
                            beat,
                            beats: 4.0,
                            kind: CueKind::Dancer(true),
                        });
                    }
                    named = match find_name(name, routines) {
                        Some(r) => Some(r),
                        None => {
                            warnings.push(format!(
                                "plan: unknown routine {name:?} at block {bi} — picked by pace"
                            ));
                            pick(block_target(kind), &routine, bi)
                        }
                    };
                }
                None => {
                    if it["dancer"].as_bool() == Some(true) && !dancer {
                        dancer = true;
                        cues.push(Cue {
                            clip: a.clip,
                            beat,
                            beats: 4.0,
                            kind: CueKind::Dancer(true),
                        });
                    } else if it["dancer"].as_bool() == Some(false) && dancer {
                        dancer = false;
                        cues.push(Cue {
                            clip: a.clip,
                            beat,
                            beats: 4.0,
                            kind: CueKind::Dancer(false),
                        });
                    }
                }
            }
            // --- routine pace: calm blocks never run a medium/fast routine,
            // drops and peaks never sit on a calm one, and a routine that's
            // been on for a while rotates — picked by energy, not left to
            // the engine (which could swap in a fast one mid-breakdown).
            if dancer && !routines.is_empty() {
                let e = named.as_deref().or((!routine.is_empty()).then_some(routine.as_str()));
                let wrong = e.map(energy_of).is_none_or(|e| {
                    (is_calm(kind) && e > CALM_MAX)
                        || (matches!(kind, "drop" | "peak") && e <= CALM_MAX)
                });
                let mut next = named.clone();
                if wrong {
                    // Nothing else of the right pace: keep the current
                    // routine if it fits (the only calm one is already on).
                    let keep = (!routine.is_empty()
                        && fits(block_target(kind), energy_of(&routine)))
                    .then(|| routine.clone());
                    if let Some(p) = pick(block_target(kind), &routine, bi).or(keep) {
                        if e.is_some() {
                            paced += 1;
                        }
                        next = Some(p);
                    }
                } else if next.is_none()
                    && (routine_age >= ROUTINE_STALE || (sec_start[bi] && routine_age >= 2))
                {
                    next = pick(block_target(kind), &routine, bi);
                }
                if let Some(n) = next.filter(|n| *n != routine) {
                    routine = n.clone();
                    routine_age = 0;
                    cues.push(Cue { clip: a.clip, beat, beats: 4.0, kind: CueKind::Clip(n) });
                }
                routine_age += 1;
            } else {
                routine_age = 0;
            }

            // --- latched extras, emit on change only
            if let Some(l) = it.get("look").filter(|v| !v.is_null()) {
                let want = l
                    .as_u64()
                    .map(|n| Some((n as usize).min(crate::dancer::STYLES.len() - 1)));
                if want != look {
                    look = want;
                    cues.push(Cue {
                        clip: a.clip,
                        beat,
                        beats: 4.0,
                        kind: CueKind::Look(want.flatten()),
                    });
                }
            }
            if let Some(t) = it["trails"].as_bool() {
                if Some(t) != trails {
                    trails = Some(t);
                    cues.push(Cue {
                        clip: a.clip,
                        beat,
                        beats: 4.0,
                        kind: CueKind::Trails(t),
                    });
                }
            }
            if let Some(c) = it["canon"].as_str() {
                let want = match c {
                    "on" => Tristate::On,
                    "off" => Tristate::Off,
                    _ => Tristate::Auto,
                };
                if Some(want) != canon {
                    canon = Some(want);
                    cues.push(Cue {
                        clip: a.clip,
                        beat,
                        beats: 4.0,
                        kind: CueKind::Canon(want),
                    });
                }
            }
            if let Some(f) = it["fx"].as_str() {
                match f {
                    "auto" => {
                        used_fx = true;
                        if !fx_auto {
                            fx_auto = true;
                            cues.push(Cue {
                                clip: a.clip,
                                beat,
                                beats: 4.0,
                                kind: CueKind::FxAuto(true),
                            });
                        }
                    }
                    name => {
                        let want = Fx::from_name(name).unwrap_or(Fx::Off);
                        if fx_auto {
                            fx_auto = false;
                            cues.push(Cue {
                                clip: a.clip,
                                beat,
                                beats: 4.0,
                                kind: CueKind::FxAuto(false),
                            });
                        }
                        if want != fx {
                            fx = want;
                            if want != Fx::Off {
                                used_fx = true;
                            }
                            cues.push(Cue {
                                clip: a.clip,
                                beat,
                                beats: 4.0,
                                kind: CueKind::Fx(want),
                            });
                        }
                    }
                }
            }

            // --- a sung quiet block is the dancer's moment: neon look
            if dancer && is_calm(kind) && block_vocal(a, *from_bar, *to_bar) >= 0.5 {
                if look != Some(Some(1)) {
                    look = Some(Some(1));
                    cues.push(Cue { clip: a.clip, beat, beats: 4.0, kind: CueKind::Look(Some(1)) });
                }
            }

            // --- palette: latches like scene — emit only on change
            if let Some(n) = it["palette"].as_str() {
                match crate::palettes::all_names().filter(|p| *p != crate::palettes::ART).find(|p| p.eq_ignore_ascii_case(n)) {
                    Some(p) if p != pal => {
                        pal = p.to_string();
                        cues.push(Cue {
                            clip: a.clip,
                            beat,
                            beats: 4.0,
                            kind: CueKind::Palette(p.to_string()),
                        });
                    }
                    None => warnings.push(format!("plan: unknown palette {n:?} at block {bi}")),
                    _ => {}
                }
            }

            // --- finish: latches — emit only on change
            if let Some(f) = it.get("finish").and_then(finish_of) {
                if Some(f) != finish {
                    finish = Some(f);
                    cues.push(Cue { clip: a.clip, beat, beats: 4.0, kind: CueKind::Finish(f) });
                }
            } else if let Some(n) = it["finish"].as_str() {
                warnings.push(format!("plan: unknown finish {n:?} at block {bi}"));
            }

            // --- transition: how scene changes move from here; latches
            if let Some(n) = it["transition"].as_str() {
                match crate::timeline::Transition::from_name(n) {
                    Some(t) if t != transition => {
                        transition = t;
                        cues.push(Cue { clip: a.clip, beat, beats: 4.0, kind: CueKind::Transition(t) });
                    }
                    None => warnings.push(format!("plan: unknown transition {n:?} at block {bi}")),
                    _ => {}
                }
            }
            // --- echo / drive / accent: blocks over this block's span
            let echo_amt = match &it["echo"] {
                Value::Bool(true) => Some(0.7),
                v => v.as_f64().map(|x| x as f32),
            };
            if let Some(e) = echo_amt.filter(|e| *e > 0.05) {
                cues.push(Cue { clip: a.clip, beat, beats: span, kind: CueKind::Echo(e.clamp(0.1, 1.0)) });
            }
            if let Some(x) = it["drive"].as_f64().filter(|x| *x >= 0.65 && (*x - 1.0).abs() > 0.02) {
                cues.push(Cue { clip: a.clip, beat, beats: span, kind: CueKind::Drive((x as f32).clamp(0.65, 1.8)) });
            }
            if let Some(n) = it["accent"].as_str() {
                let n = n.trim().to_ascii_lowercase();
                if crate::accent::catalogue().iter().any(|(a, _)| *a == n) {
                    cues.push(Cue { clip: a.clip, beat, beats: span, kind: CueKind::Accent(n) });
                } else {
                    warnings.push(format!("plan: unknown accent {n:?} at block {bi}"));
                }
            }

            // --- one-shots
            if is_drop && bi > 0 && it["blackout"].as_bool() == Some(true)
                && transition != crate::timeline::Transition::Flash
            {
                cues.push(Cue {
                    clip: a.clip,
                    beat: (beat - 1.0).max(0.0),
                    beats: 1.0,
                    kind: CueKind::Blackout(true),
                });
            }
            if let Some(t) = it.get("text").filter(|v| v.is_object()) {
                // "at": beat offset into the block (land a word on a vocal
                // hook); "seq": "beat"/"bar" hits the phrase a word at a time.
                let at = t["at"].as_f64().unwrap_or(0.0).round().clamp(0.0, span - 1.0);
                let words: Vec<&str> = t["text"].as_str().unwrap_or("").split_whitespace().collect();
                let step = match t["seq"].as_str() {
                    Some("beat") | Some("sung") => Some(1.0),
                    Some("bar") => Some(4.0),
                    _ => None,
                };
                // Words that are sung land where they're sung, whatever the
                // plan asked: in this block first, else within 16 bars (the
                // model put "RED LIGHTS" 25 s before the singer got there).
                // Text that isn't in the lyrics (a title, the DJ's name)
                // stays put.
                let sung = (words.len() <= 8)
                    .then(|| {
                        let block_mid = beat + span / 2.0;
                        sung_hits(t, &words, &a.words, &a.lines, beat + at, 8.0, beat + span)
                            .or_else(|| sung_hits(t, &words, &a.words, &a.lines, block_mid, span / 2.0 + 2.0, beat + span))
                            .or_else(|| sung_hits(t, &words, &a.words, &a.lines, beat + at, 64.0, f64::MAX))
                    })
                    .flatten();
                // Sung somewhere else in the song but not near here, or a lyric
                // whose singing wasn't placed (not heard): no card, it would
                // go up where nobody sings it (owner: only what we're sure of).
                // (The song's title is a title card, not a lyric.)
                let title_words: Vec<String> = a.name.split(|c: char| !c.is_alphanumeric() && c != '\'').map(norm_word).filter(|w| !w.is_empty()).collect();
                let is_title = !words.is_empty() && words.iter().all(|w| title_words.contains(&norm_word(w)));
                let sung_elsewhere = sung.is_none()
                    && !is_title
                    && words.len() <= 8
                    && (sung_hits(t, &words, &a.words, &a.lines, 0.0, f64::MAX, f64::MAX).is_some() || in_lyrics(&a.lyric_words, &words));
                if sung_elsewhere {
                    warnings.push(format!("plan: {:?} isn't sung near block {bi}: left out", t["text"].as_str().unwrap_or("")));
                }
                let items: Vec<Value> = match step {
                    _ if sung_elsewhere => Vec::new(),
                    _ if sung.is_some() => sung.unwrap_or_default(),
                    // Sung words the lyrics don't place: one card, held about
                    // as long as it takes to read, never a word at a time.
                    _ if t["seq"].as_str() == Some("sung") => {
                        let mut t = t.clone();
                        t["kind"] = json!("text");
                        t["beat"] = json!(beat + at);
                        t["beats"] = json!((words.len() as f64 + 2.0).clamp(4.0, 8.0).min(span - at));
                        t["anim"] = json!("fade");
                        if let Some(o) = t.as_object_mut() {
                            o.remove("seq");
                            o.remove("fx");
                        }
                        vec![t]
                    }
                    Some(st) if words.len() > 1 && words.len() <= 8 => {
                        word_hits(t, &words, beat + at, st, beat + span)
                    }
                    _ => {
                        let mut t = t.clone();
                        t["kind"] = json!("text");
                        t["beat"] = json!(beat + at);
                        // A title punch held for a whole phrase hid the
                        // planned answer on the drop. Sung lines above
                        // retain their own durations.
                        t["beats"] = json!(if is_title { (span - at).min(4.0) } else { span - at });
                        vec![t]
                    }
                };
                for t in items {
                    match raw_to_cue(&t, &[], scenes, routines) {
                        Ok(mut c) => {
                            c.clip = a.clip;
                            // Two picks in one line give the same card once.
                            let dup = |o: &Cue| match (&o.kind, &c.kind) {
                                (CueKind::Text(x), CueKind::Text(y)) => o.clip == c.clip && (o.beat - c.beat).abs() < 0.01 && x.text == y.text,
                                _ => false,
                            };
                            if cues.iter().any(dup) {
                                continue;
                            }
                            cues.push(c);
                        }
                        Err(e) => warnings.push(format!("plan: {e}")),
                    }
                }
            }

            // --- drops must land: the scene change plus at least one more
            // visible change, else add a blackout dip and an fx burst.
            if is_drop {
                let impact = |cues: &[Cue]| {
                    cues[n0..]
                        .iter()
                        .filter(|c| {
                            matches!(
                                c.kind,
                                CueKind::Scene(_)
                                    | CueKind::Blackout(true)
                                    | CueKind::Fx(_)
                                    | CueKind::FxAuto(true)
                                    | CueKind::Transition(_)
                                    | CueKind::Finish(_)
                                    | CueKind::Palette(_)
                                    | CueKind::Text(_)
                                    | CueKind::Look(_)
                                    | CueKind::Clip(_)
                            )
                        })
                        .count()
                };
                let mut added = Vec::new();
                if impact(cues) < 2 && bi > 0 && transition != crate::timeline::Transition::Flash {
                    cues.push(Cue {
                        clip: a.clip,
                        beat: (beat - 1.0).max(0.0),
                        beats: 1.0,
                        kind: CueKind::Blackout(true),
                    });
                    added.push("blackout");
                }
                if impact(cues) < 3 && !fx_auto && fx == Fx::Off {
                    fx_auto = true;
                    used_fx = true;
                    burst_until = Some(bi + 2);
                    cues.push(Cue { clip: a.clip, beat, beats: 4.0, kind: CueKind::FxAuto(true) });
                    added.push("fx");
                }
                if !added.is_empty() {
                    warnings.push(format!("drop at block {bi}: added {}", added.join(" + ")));
                }
            }
        }
        if paced > 0 {
            warnings.push(format!(
                "clip {}: {paced} routine pick(s) swapped to suit the block's pace",
                a.clip
            ));
        }
        if swapped > 0 {
            warnings.push(format!(
                "clip {}: {swapped} scene pick(s) swapped to match the energy",
                a.clip
            ));
        }

        // No text at all: put the title on the first drop (or the loudest
        // block) — one impact card beats a show with no words.
        let has_text = cues
            .iter()
            .any(|c| c.clip == a.clip && matches!(c.kind, CueKind::Text(_)));
        let title = title_of(&a.name);
        if !has_text && !title.is_empty() && a.blocks.len() >= 4 {
            let at = a
                .blocks
                .iter()
                .position(|(k, _, _)| k == "drop")
                .or_else(|| a.blocks.iter().position(|(k, _, _)| k == "peak"));
            if let Some(bi) = at {
                let (_, s, e) = &a.blocks[bi];
                let (s, end) = ((*s * 4) as f64, ((*e + 1) * 4) as f64);
                let words: Vec<&str> = title.split_whitespace().collect();
                let base = json!({"style": "chrome", "pos": "middle", "anim": "zoom", "fx": "punch", "size": 1.5});
                let items = if (2..=4).contains(&words.len()) {
                    word_hits(&base, &words, s, 1.0, end.min(s + 8.0))
                } else {
                    let mut b = base.clone();
                    b["kind"] = json!("text");
                    b["text"] = json!(title);
                    b["beat"] = json!(s);
                    b["beats"] = json!((end - s).min(4.0));
                    vec![b]
                };
                for t in items {
                    if let Ok(mut c) = raw_to_cue(&t, &[], scenes, routines) {
                        c.clip = a.clip;
                        cues.push(c);
                    }
                }
                warnings.push(format!("clip {}: no text in plan — title card on the drop", a.clip));
            }
        }

        // If the plan never touched the fx lane, light it up over the
        // first high-energy stretch — an unused lane reads as a flat show.
        if !used_fx && a.blocks.len() >= 4 {
            let hot = |k: &String| matches!(k.as_str(), "build" | "drop" | "peak");
            let start = a
                .blocks
                .iter()
                .position(|(k, _, _)| hot(k))
                .unwrap_or_else(|| {
                    a.blocks
                        .iter()
                        .enumerate()
                        .max_by(|(_, (_, s1, e1)), (_, (_, s2, e2))| {
                            let e = |s: usize, t: usize| {
                                mean(&a.energy[s..=t.min(a.energy.len().saturating_sub(1))])
                            };
                            e(*s1, *e1).total_cmp(&e(*s2, *e2))
                        })
                        .map(|(i, _)| i)
                        .unwrap_or(0)
                });
            cues.push(Cue {
                clip: a.clip,
                beat: (a.blocks[start].1 * 4) as f64,
                beats: 4.0,
                kind: CueKind::FxAuto(true),
            });
            // Release at the first quiet block after it, else ~4 blocks on.
            let quiet =
                |k: &String| matches!(k.as_str(), "intro" | "breakdown" | "outro" | "silent");
            let end = if start + 1 < a.blocks.len() {
                a.blocks[start + 1..]
                    .iter()
                    .position(|(k, _, _)| quiet(k))
                    .map(|p| start + 1 + p)
                    .unwrap_or((start + 4).min(a.blocks.len() - 1))
            } else {
                start
            };
            let off_beat = if end > start {
                (a.blocks[end].1 * 4) as f64
            } else {
                (a.beats - 4.0).max(0.0)
            };
            cues.push(Cue {
                clip: a.clip,
                beat: off_beat,
                beats: 4.0,
                kind: CueKind::FxAuto(false),
            });
            cues.push(Cue {
                clip: a.clip,
                beat: off_beat,
                beats: 4.0,
                kind: CueKind::Fx(Fx::Off),
            });
            warnings.push(format!(
                "clip {}: plan used no fx — auto-fx over the loud stretch",
                a.clip
            ));
        }

        dancer_budget(a, cues, warnings);
        canon_budget(a, cues, warnings);
        text_top_up(a, cues, scenes, routines, warnings);
        pace_show(a, cues, scenes, &chosen, warnings);
        text_off_other_words(a, cues, warnings);
        // Sign blocks the model planned end after their words. The words
        // themselves go to the native neon text layer over any scene; the
        // forced cuts to the sign wall (sign moments) started and ended
        // scenes off the phrase grid (owner: "the phrasing was way off").
        let in_stutter = |lo: f64, hi: f64| a.stutters.iter().any(|&(s, len, _)| s + len + 1.0 >= lo && s - 1.0 <= hi);
        let trimmed = trim_sign_blocks(a, cues, &in_stutter);
        if trimmed > 0 {
            warnings.push(format!("clip {}: {trimmed} neon sign block(s) cut away after their words", a.clip));
        }
        clear_for_text(a, cues, warnings);
        let n_fills = add_fills(a, &by_block, scenes, cues);
        if n_cuts + n_fills > 0 {
            warnings.push(format!("clip {}: {n_cuts} quick cut(s), {n_fills} fill hit(s)", a.clip));
        }
        warnings.push(pacing_note(a, cues));
    }
}

/// Schedule fills after pacing and text so the return uses the actual
/// scene on air and the chop cannot collide with a lyric or planned cut.
fn add_fills(a: &ClipAnalysis, plan: &[Option<&Value>], scenes: &[String], cues: &mut Vec<Cue>) -> usize {
    use crate::timeline::Transition;
    let clip = a.clip;
    let mut count = 0;
    let mut last_end = f64::NEG_INFINITY;
    for &f in &a.fills {
        let Some(bi) = a.blocks.iter().position(|&(_, s, e)| s <= f && f <= e) else { continue };
        let (kind, start, end) = &a.blocks[bi];
        let next = a.blocks.get(bi + 1).filter(|_| f == *end);
        let roll = a.rolls.iter().any(|r| r.0 == f);
        let treatment = match plan[bi].and_then(|it| it["fill"].as_str()) {
            Some("none") => continue,
            Some(k @ ("strobe" | "stutter" | "flash")) => k,
            _ if roll || next.is_some() => "stutter",
            _ => continue,
        };
        let (lo, hi) = fill_span(a, f);
        let lo = lo.max((start * 4) as f64).max(hi - 2.0);
        if hi > a.beats || hi - lo < 1.0 || lo - last_end < 4.0
            || matches!(kind.as_str(), "outro" | "silent")
            || next.is_some_and(|(k, _, _)| is_calm(k))
            || a.lines.iter().any(|l| l.b0 < hi && l.b1 > lo)
            || a.vocal.get(f).is_some_and(|v| *v > 0.65)
            || a.stutters.iter().any(|&(s, len, _)| s < hi && s + len > lo)
            || cues.iter().any(|c| c.clip == clip && c.beat < hi && match c.kind {
                CueKind::Scene(_) | CueKind::Transition(_) => c.beat >= lo,
                CueKind::Text(_) | CueKind::Blackout(true) | CueKind::Strobe(true) => c.beat + c.beats > lo,
                _ => false,
            })
        {
            continue;
        }
        let Some(scene) = scene_at(cues, clip, lo).filter(|s| s != "void") else { continue };
        if treatment == "stutter" || scene_meta(&scene).flight {
            let landing = scene_at(cues, clip, hi).filter(|s| *s != scene && s != "void");
            let mut flips = ((hi - lo) * 2.0) as usize;
            // A three-hit pickup ends on the alternate. Save the landing
            // for the one. With no distinct landing, flip back and hold.
            let alternate = || {
                // A half-beat insert needs to read immediately. Avoid
                // surprise holiday subjects, sign boards and fly-throughs.
                let pool: Vec<_> = scenes.iter().filter(|s| {
                    let m = scene_meta(s);
                    s.as_str() != NEON_SIGN && !m.flight && !m.tags.contains("seasonal")
                }).cloned().collect();
                alt_scene(
                    &pool, &[], &scene, &scene, landing.as_deref().unwrap_or_default(),
                    scene_target(kind).max(0.6), f, &|s| scene_uses(cues, clip, s, lo),
                )
            };
            let other = if flips % 2 == 1 {
                let alt = alternate();
                if landing.is_none() || alt.is_none() {
                    flips -= 1;
                }
                alt.or(landing)
            } else {
                landing.clone().or_else(alternate)
            };
            let Some(other) = other else { continue };
            // A two-beat dissolve would swallow every half-beat flip.
            // Restore the latch unless the incoming phrase sets its own.
            let prior = cues.iter().filter(|c| c.clip == clip && c.beat < lo)
                .filter_map(|c| match c.kind { CueKind::Transition(t) => Some((c.beat, t)), _ => None })
                .max_by(|x, y| x.0.total_cmp(&y.0)).map_or(Transition::Cut, |x| x.1);
            if prior != Transition::Cut {
                cues.push(Cue { clip, beat: lo, beats: hi - lo, kind: CueKind::Transition(Transition::Cut) });
                if !cues.iter().any(|c| c.clip == clip && c.beat == hi && matches!(c.kind, CueKind::Transition(_))) {
                    cues.push(Cue { clip, beat: hi, beats: 1.0, kind: CueKind::Transition(prior) });
                }
            }
            for k in 0..flips {
                let s = if k % 2 == 0 { &other } else { &scene };
                cues.push(Cue { clip, beat: lo + k as f64 * 0.5, beats: 0.5, kind: CueKind::Scene(s.clone()) });
            }
        } else {
            let beat = if treatment == "flash" { hi - 0.5 } else { lo };
            cues.push(Cue { clip, beat, beats: hi - beat, kind: CueKind::Strobe(true) });
        }
        count += 1;
        last_end = hi;
    }
    count
}

/// The scene on clip `clip` at beat `b` (the last scene cue at or before it).
fn scene_at(cues: &[Cue], clip: usize, b: f64) -> Option<String> {
    cues.iter()
        .filter(|c| c.clip == clip && c.beat <= b + 1e-6)
        .filter_map(|c| match &c.kind {
            CueKind::Scene(s) => Some((c.beat, s.clone())),
            _ => None,
        })
        .max_by(|x, y| x.0.total_cmp(&y.0))
        .map(|x| x.1)
}

// Keep deliberate callbacks in the plan. Automatic answers should
// first look outside both neighbouring phrases, even for future cues.
fn scene_uses(cues: &[Cue], clip: usize, scene: &str, at: f64) -> (usize, bool) {
    let mut visits = 0;
    let mut nearby = false;
    for c in cues.iter().filter(|c| c.clip == clip && matches!(&c.kind, CueKind::Scene(s) if s == scene)) {
        visits += 1;
        nearby |= (c.beat - at).abs() < 32.0;
    }
    (visits, nearby)
}

/// A scene to cut to from `cur` that shares a tag with `home` and is
/// near `target` energy. Try the plan's picks before the whole list.
fn alt_scene(
    scenes: &[String],
    chosen: &[String],
    home: &str,
    cur: &str,
    next: &str,
    target: f32,
    salt: usize,
    uses: &dyn Fn(&str) -> (usize, bool),
) -> Option<String> {
    let tags = |s: &str| -> Vec<String> {
        scene_meta(s).tags.split(',').map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect()
    };
    let home_tags = tags(home);
    // `next`: the scene coming after (a build's cut must not be the drop's).
    let ok = |s: &&String| s.as_str() != cur && s.as_str() != next && s.as_str() != "void";
    // Least used in the song first: taking the best fit every time sent
    // every drop back to the same one or two scenes (sunburst 20 times).
    let score = |s: &String| {
        let shared = tags(s).iter().filter(|t| home_tags.contains(t)).count() as f32;
        scene_distance(s, target) - 0.25 * shared.min(2.0) + 0.2 * uses(s).0 as f32
    };
    let mut own: Vec<&String> = chosen
        .iter()
        .filter(ok)
        .filter(|s| s.as_str() != home)
        .filter(|s| {
            let (count, nearby) = uses(s);
            !nearby && count + 1 < MAX_VISITS
        })
        .collect();
    own.sort_by(|x, y| score(x).total_cmp(&score(y)));
    if let Some(s) = own.get(salt % own.len().clamp(1, 3)) {
        return Some((*s).clone());
    }
    // The plan's own scenes are used up: a fresh one of the right energy.
    let mut avoid: Vec<String> = scenes.iter().filter(|s| uses(s).0 > 0).cloned().collect();
    avoid.extend([cur.to_string(), home.to_string(), next.to_string()]);
    avoid.retain(|s| !s.is_empty());
    pick_scene(scenes, target, &avoid, salt).or_else(|| {
        // A small enabled pool can run out halfway through a build.
        // Relax distance, retaining the visit limit and the next landing.
        scenes.iter().filter(ok)
            .filter(|s| s.as_str() != home && uses(s).0 < MAX_VISITS)
            .min_by(|x, y| score(x).total_cmp(&score(y)))
            .cloned()
    })
}

/// The pace the show needs whatever the plan said: drops and peaks change
/// scene at least every 2 bars (4 on a flight scene) (on through scenes that go with the
/// block's, least used first), and the build into a drop accelerates (cuts
/// 8, 4, 2 and 1 beats out) with the scenes speeding up (a Drive).
fn pace_show(a: &ClipAnalysis, cues: &mut Vec<Cue>, scenes: &[String], chosen: &[String], warnings: &mut Vec<String>) {
    let mut added = 0usize;
    let mut held = 0usize;
    let changes = |cues: &[Cue], b0: f64, b1: f64| -> Vec<f64> {
        let mut v: Vec<f64> = cues
            .iter()
            .filter(|c| c.clip == a.clip && c.beat >= b0 - 1e-6 && c.beat < b1 && matches!(c.kind, CueKind::Scene(_)))
            .map(|c| c.beat)
            .collect();
        v.sort_by(f64::total_cmp);
        v
    };
    for (bi, (kind, s, e)) in a.blocks.iter().enumerate() {
        let (b0, b1) = ((*s * 4) as f64, ((*e + 1) * 4) as f64);
        if matches!(kind.as_str(), "drop" | "peak") {
            let Some(home) = scene_at(cues, a.clip, b0) else { continue };
            if home == "void" {
                continue;
            }
            // Count the hold from the previous cut, but choose the next
            // cut on the phrase. A stutter must never restart the grid.
            let mut k = 0;
            for at in std::iter::once(b0).chain(a.cut_offsets(bi).into_iter().map(|o| b0 + o as f64)) {
                let last = cues.iter()
                    .filter(|c| c.clip == a.clip && c.beat <= at && matches!(c.kind, CueKind::Scene(_)))
                    .map(|c| c.beat)
                    .fold(f64::NEG_INFINITY, f64::max);
                let next = changes(cues, at + 0.01, b1).first().copied().unwrap_or(b1);
                let cur = scene_at(cues, a.clip, at).unwrap_or_default();
                let hold = if scene_meta(&cur).flight { 16.0 } else { 8.0 };
                if last.is_finite() && at - last >= hold - 0.01 && next - at >= 4.0 {
                    let after = changes(cues, at + 0.01, b1 + 0.01).first().and_then(|&b| scene_at(cues, a.clip, b)).unwrap_or_default();
                    // On through the drop's family, not back to its first
                    // scene: every drop ping-ponged to its home scene.
                    let uses = |s: &str| scene_uses(cues, a.clip, s, at);
                    let pick = alt_scene(scenes, chosen, &home, &cur, &after, 0.75, bi + k, &uses);
                    if let Some(p) = pick.filter(|p| *p != cur) {
                        cues.push(Cue { clip: a.clip, beat: at, beats: a.beats - at, kind: CueKind::Scene(p) });
                        added += 1;
                    }
                    k += 1;
                }
            }
        }
        let into_drop = a.blocks.get(bi + 1).is_some_and(|(k, _, _)| k == "drop");
        if kind == "build" && into_drop {
            let span = b1 - b0;
            if changes(cues, b0 + 0.01, b1).len() < 3 && span >= 8.0 {
                let home = scene_at(cues, a.clip, b0).unwrap_or_default();
                let drop_scene = scene_at(cues, a.clip, b1).unwrap_or_default();
                for (j, off) in a.cut_offsets(bi).into_iter().enumerate() {
                    let at = b0 + off as f64;
                    if at <= b0 || changes(cues, at - 0.5, at + 0.5).iter().any(|_| true) {
                        continue;
                    }
                    let cur = scene_at(cues, a.clip, at).unwrap_or_default();
                    // The last cut must not land on the drop's own scene, nor
                    // a cut on the scene that follows it.
                    let after = changes(cues, at + 0.01, b1 + 0.01)
                        .first()
                        .and_then(|&b| scene_at(cues, a.clip, b))
                        .unwrap_or(drop_scene.clone());
                    let uses = |s: &str| scene_uses(cues, a.clip, s, at);
                    if let Some(p) = alt_scene(scenes, chosen, &home, &cur, &after, 0.55 + 0.08 * j as f32, bi + j, &uses) {
                        cues.push(Cue { clip: a.clip, beat: at, beats: a.beats - at, kind: CueKind::Scene(p) });
                        added += 1;
                    }
                }
            }
            let driven = cues
                .iter()
                .any(|c| c.clip == a.clip && matches!(c.kind, CueKind::Drive(_)) && c.beat < b1 && c.beat + c.beats > b0);
            if !driven {
                cues.push(Cue { clip: a.clip, beat: b0, beats: span, kind: CueKind::Drive(1.4) });
            }
        }
        // A rise or release earns a speed ramp even if the model used the
        // same cut pattern throughout. Keep existing drive, lyrics and
        // camera flights intact. The ramp ends on the next phrase line.
        if matches!(kind.as_str(), "groove" | "peak" | "breakdown") && b1 - b0 >= 16.0 {
            let lift = a.phrase_lift(bi);
            let falls_away = a.blocks.get(bi + 1).is_some_and(|(_, ns, ne)| {
                mean(&a.energy[*s..=*e]) - mean(&a.energy[*ns..=*ne]) >= 0.25
            });
            // Thinner drums over a sustained loud chord can look like
            // a fall. Save the slowdown for the actual release.
            let ease = (lift < -0.12 && mean(&a.energy[*s..=*e]) < 0.75)
                || (falls_away && lift < 0.1);
            if (ease || (kind != "breakdown" && lift >= 0.12))
                && scene_at(cues, a.clip, b0).is_some_and(|s| !scene_meta(&s).flight)
                && !cues.iter().any(|c| c.clip == a.clip && c.beat < b1 && match &c.kind {
                    CueKind::Drive(_) | CueKind::Text(_) => c.beat + c.beats > b0,
                    CueKind::Scene(s) => c.beat >= b0 && scene_meta(s).flight,
                    _ => false,
                })
            {
                let speed = if ease { 0.72 } else { 1.2 + lift.min(0.35) };
                cues.push(Cue { clip: a.clip, beat: b0, beats: b1 - b0, kind: CueKind::Drive(speed) });
            }
        }
        if !matches!(kind.as_str(), "drop" | "peak" | "silent") {
            held += hold_cap(a, cues, scenes, chosen, kind, b0, b1, bi);
        }
    }
    if added + held > 0 {
        warnings.push(format!(
            "clip {}: {added} cut(s) added for pace (phrase answers and build countdowns), {held} long hold(s) split",
            a.clip
        ));
    }
}

/// The dancer is a guest, not the show (owner: "the dancers are over
/// used"; the model kept her on for 85% of The Reflex though the prompt
/// asks for a third off; at 57% she was still in every frame): at most
/// half the song and 16 bars at a stretch. Whole blocks go off, calm and instrumental ones first, a long
/// run split near its middle; she comes back with the routine she had.
fn dancer_budget(a: &ClipAnalysis, cues: &mut Vec<Cue>, warnings: &mut Vec<String>) {
    const MAX_SHARE: f64 = 0.5;
    const MAX_RUN_BARS: usize = 16;
    let n = a.blocks.len();
    if n == 0 {
        return;
    }
    let mut order: Vec<usize> = (0..cues.len())
        .filter(|&i| cues[i].clip == a.clip && matches!(cues[i].kind, CueKind::Dancer(_) | CueKind::Clip(_)))
        .collect();
    order.sort_by(|&x, &y| cues[x].beat.total_cmp(&cues[y].beat));
    let state_at = |b: f64| {
        let mut on = false;
        for &i in &order {
            if cues[i].beat > b + 1e-6 {
                break;
            }
            on = !matches!(cues[i].kind, CueKind::Dancer(false));
        }
        on
    };
    let routine_before = |b: f64| {
        order
            .iter()
            .filter(|&&i| cues[i].beat < b - 1e-6)
            .filter_map(|&i| match &cues[i].kind {
                CueKind::Clip(r) => Some(r.clone()),
                _ => None,
            })
            .next_back()
    };
    let span = |i: usize| ((a.blocks[i].1 * 4) as f64, ((a.blocks[i].2 + 1) * 4) as f64);
    let bars = |i: usize| a.blocks[i].2 + 1 - a.blocks[i].1;
    let was: Vec<bool> = (0..n).map(|i| state_at(span(i).0 + 1.0)).collect();
    let total: usize = (0..n).map(bars).sum();
    // Who keeps her: drops and peaks, then builds, grooves, calm blocks;
    // sung blocks over instrumental ones.
    let keep = |i: usize| -> f32 {
        let (k, s, e) = &a.blocks[i];
        let rank = match k.as_str() {
            "drop" | "peak" => 3.0,
            "build" => 2.0,
            k if is_calm(k) => 0.0,
            _ => 1.0,
        };
        // 1.5: a sung breakdown (the dancer's moment) outranks an
        // instrumental groove.
        rank + 1.5 * block_vocal(a, *s, *e)
    };
    let mut on = was.clone();
    loop {
        let mut runs: Vec<(usize, usize)> = Vec::new();
        for i in 0..n {
            if on[i] {
                match runs.last_mut() {
                    Some(r) if r.1 + 1 == i => r.1 = i,
                    _ => runs.push((i, i)),
                }
            }
        }
        let run_bars = |r: &(usize, usize)| (r.0..=r.1).map(bars).sum::<usize>();
        let share = (0..n).filter(|&i| on[i]).map(bars).sum::<usize>() as f64 / total.max(1) as f64;
        let Some(r) = runs.iter().copied().max_by_key(run_bars) else { break };
        // Never a run's first block (her entrance), unless it's alone.
        let open = |q: &(usize, usize)| if q.1 > q.0 { q.0 + 1 } else { q.0 };
        let j = if run_bars(&r) > MAX_RUN_BARS {
            // Too long a stretch: split it near its middle.
            let mid = (r.0 + r.1) as f32 / 2.0;
            (open(&r)..=r.1).min_by(|&x, &y| {
                let s = |i: usize| keep(i) + 0.15 * (i as f32 - mid).abs();
                s(x).total_cmp(&s(y))
            })
        } else if share > MAX_SHARE {
            // Too much of the song: the block that needs her least.
            runs.iter().flat_map(|q| open(q)..=q.1).min_by(|&x, &y| keep(x).total_cmp(&keep(y)))
        } else {
            break;
        };
        let Some(j) = j else { break };
        let r = runs.iter().copied().find(|q| q.0 <= j && j <= q.1).unwrap_or(r);
        on[j] = false;
        // A gap under 8 bars reads as a blink: take the next block of the
        // run too when it isn't a drop.
        if bars(j) < 8 && j < r.1 && keep(j + 1) < 3.0 {
            on[j + 1] = false;
        }
    }
    let gone: Vec<usize> = (0..n).filter(|&i| was[i] && !on[i]).collect();
    if gone.is_empty() {
        return;
    }
    let mut add = Vec::new();
    for i in 0..n {
        let (b0, _) = span(i);
        let prev = i.checked_sub(1).map(|p| on[p]).unwrap_or(false);
        if was[i] && !on[i] && (prev || i == 0) {
            add.push(Cue { clip: a.clip, beat: b0, beats: 4.0, kind: CueKind::Dancer(false) });
        }
        // Back on after a gap we made: the routine she had.
        if on[i] && i > 0 && !on[i - 1] && was[i - 1] {
            let own = order.iter().any(|&c| (cues[c].beat - b0).abs() < 0.01 && matches!(cues[c].kind, CueKind::Clip(_)));
            if !own {
                add.push(Cue { clip: a.clip, beat: b0, beats: 4.0, kind: CueKind::Dancer(true) });
                if let Some(r) = routine_before(b0) {
                    add.push(Cue { clip: a.clip, beat: b0, beats: 4.0, kind: CueKind::Clip(r) });
                }
            }
        }
    }
    let off_at = |b: f64| gone.iter().any(|&i| (span(i).0 - 1e-6..span(i).1 - 1e-6).contains(&b));
    cues.retain(|c| {
        !(c.clip == a.clip && matches!(c.kind, CueKind::Dancer(_) | CueKind::Clip(_)) && off_at(c.beat))
    });
    cues.extend(add);
    let on_bars: usize = (0..n).filter(|&i| on[i]).map(bars).sum();
    warnings.push(format!(
        "clip {}: dancer off over {} more block(s) (on {}% of the song, 16 bars at a time at most)",
        a.clip,
        gone.len(),
        on_bars * 100 / total.max(1)
    ));
}

/// The canon (two companions beside the dancer) is a drop's payoff, not
/// her default (owner: "seems to always use the full set of 3 on screen";
/// the model set canon "on" at beat 16 of The Reflex and never off). It
/// plays only in drop and peak blocks the plan wanted it in and the dancer
/// is on, 8 bars at a time and at most a quarter of the song, and is off
/// everywhere else, from
/// the first beat (so Auto's own canon roll stays out of the show too).
fn canon_budget(a: &ClipAnalysis, cues: &mut Vec<Cue>, warnings: &mut Vec<String>) {
    const MAX_SHARE: f64 = 0.25;
    let n = a.blocks.len();
    if n == 0 {
        return;
    }
    let mine = |c: &Cue| c.clip == a.clip;
    let mut by_beat: Vec<&Cue> = cues.iter().filter(|c| mine(c)).collect();
    by_beat.sort_by(|x, y| x.beat.total_cmp(&y.beat));
    let span = |i: usize| ((a.blocks[i].1 * 4) as f64, ((a.blocks[i].2 + 1) * 4) as f64);
    let bars = |i: usize| a.blocks[i].2 + 1 - a.blocks[i].1;
    // Dancer on, and canon wanted (on or auto), a beat into each block.
    let mut dancer = vec![false; n];
    let mut wanted = vec![false; n];
    let mut asked = 0usize;
    for i in 0..n {
        let b = span(i).0 + 1.0;
        let (mut on, mut want) = (false, false);
        for c in by_beat.iter().take_while(|c| c.beat <= b + 1e-6) {
            match &c.kind {
                CueKind::Dancer(v) => on = *v,
                CueKind::Clip(_) => on = true,
                CueKind::Canon(t) => want = !matches!(t, Tristate::Off),
                _ => {}
            }
        }
        dancer[i] = on;
        wanted[i] = want;
        asked += usize::from(want && on);
    }
    let total: usize = (0..n).map(bars).sum();
    let mut keep: Vec<bool> = (0..n)
        .map(|i| wanted[i] && dancer[i] && matches!(a.blocks[i].0.as_str(), "drop" | "peak"))
        .collect();
    // 8 bars at a stretch: a long run of drops gets the trio for its first
    // 8 bars, then the dancer alone for a block before it may come back.
    let mut run = 0usize;
    for i in 0..n {
        if !keep[i] {
            run = 0;
        } else if run + bars(i) > 8 && run > 0 {
            keep[i] = false;
            run = 0;
        } else {
            run += bars(i);
        }
    }
    // Over a quarter: thin runs of back-to-back drops first (every other
    // block), then the latest.
    loop {
        let share = (0..n).filter(|&i| keep[i]).map(bars).sum::<usize>() as f64 / total.max(1) as f64;
        if share <= MAX_SHARE {
            break;
        }
        let j = (1..n).rev().find(|&i| keep[i] && keep[i - 1]).or_else(|| (0..n).rev().find(|&i| keep[i]));
        let Some(j) = j else { break };
        keep[j] = false;
    }
    let before = cues.iter().filter(|c| mine(c) && matches!(c.kind, CueKind::Canon(Tristate::On | Tristate::Auto))).count();
    cues.retain(|c| !(mine(c) && matches!(c.kind, CueKind::Canon(_))));
    if !keep[0] {
        cues.push(Cue { clip: a.clip, beat: 0.0, beats: 4.0, kind: CueKind::Canon(Tristate::Off) });
    }
    for i in 0..n {
        let prev = i > 0 && keep[i - 1];
        if keep[i] && !prev {
            cues.push(Cue { clip: a.clip, beat: span(i).0, beats: 4.0, kind: CueKind::Canon(Tristate::On) });
        }
        if !keep[i] && prev {
            cues.push(Cue { clip: a.clip, beat: span(i).0, beats: 4.0, kind: CueKind::Canon(Tristate::Off) });
        }
    }
    let on_bars: usize = (0..n).filter(|&i| keep[i]).map(bars).sum();
    if before > 0 || asked > 0 {
        warnings.push(format!(
            "clip {}: canon trio only in drops (on {}% of the song)",
            a.clip,
            on_bars * 100 / total.max(1)
        ));
    }
}

/// Words on screen are part of the show (owner: "hardly any text"; the
/// model planned one title card for The Reflex though the prompt asks for
/// 3-6): with timed lyrics and under 4 text moments, the song's hooks go
/// up where they're sung (the title's words when they're sung, and the most
/// repeated 2-4 word phrase, in turn) until there are 5, 32 beats apart, off the
/// stutters and strobes, drops and peaks first.
fn text_top_up(a: &ClipAnalysis, cues: &mut Vec<Cue>, scenes: &[String], routines: &[String], warnings: &mut Vec<String>) {
    const WANT: usize = 5;
    let norm = |w: &str| w.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    let mut texts: Vec<f64> = cues
        .iter()
        .filter(|c| c.clip == a.clip && matches!(c.kind, CueKind::Text(_)))
        .map(|c| c.beat)
        .collect();
    texts.sort_by(f64::total_cmp);
    let moments = texts.windows(2).filter(|w| w[1] - w[0] > 8.0).count() + usize::from(!texts.is_empty());
    if moments >= 4 || a.words.len() < 8 {
        return;
    }
    let w: Vec<String> = a.words.iter().map(|x| norm(&x.1)).collect();
    let starts = |p: &[String]| -> Vec<usize> {
        (0..(w.len() + 1).saturating_sub(p.len())).filter(|&i| p.iter().enumerate().all(|(k, x)| w[i + k] == *x)).collect()
    };
    // The hook: the title when it's sung twice or more, else the most
    // repeated phrase that isn't all small words.
    let title: Vec<String> = title_of(&a.name).split_whitespace().map(norm).filter(|x| !x.is_empty()).collect();
    const SMALL: [&str; 24] = [
        "the", "a", "an", "and", "i", "you", "it", "to", "in", "on", "of", "is", "me", "my", "oh", "yeah", "na", "la", "da",
        "ooh", "do", "be", "so", "im",
    ];
    // The hooks: the title when it's sung twice or more, and the most
    // repeated 2-4 word phrase that isn't all small words (and isn't the
    // title or inside it), taken in turn so the words vary.
    let small = |g: &[String]| g.iter().all(|x| SMALL.contains(&x.as_str()) || x.len() < 2);
    let mut phrases: Vec<Vec<String>> = Vec::new();
    if (1..=4).contains(&title.len()) && starts(&title).len() >= 2 {
        phrases.push(title.clone());
    }
    let mut best: Option<(usize, Vec<String>)> = None;
    // A phrase that starts or ends on a joining word reads as a fragment
    // ("REFLEX IS"); an object can end one ("USE IT").
    const BAD_START: [&str; 11] = ["a", "an", "and", "of", "to", "in", "on", "is", "so", "be", "do"];
    const BAD_END: [&str; 15] = ["the", "a", "an", "and", "to", "in", "on", "of", "is", "my", "so", "be", "do", "im", "i"];
    let bad_start = |x: &String| BAD_START.contains(&x.as_str()) || x.len() < 2 && x != "i";
    let bad_end = |x: &String| BAD_END.contains(&x.as_str()) || x.len() < 2;
    for n in [4usize, 3, 2] {
        let mut seen: std::collections::HashMap<Vec<String>, usize> = std::collections::HashMap::new();
        for g in w.windows(n) {
            let in_title = g.iter().all(|x| title.contains(x));
            if small(g) || bad_start(&g[0]) || bad_end(&g[n - 1]) || in_title || g.iter().filter(|x| title.contains(x)).count() * 2 > n {
                continue;
            }
            *seen.entry(g.to_vec()).or_default() += 1;
        }
        if let Some((g, c)) = seen.into_iter().max_by(|x, y| x.1.cmp(&y.1).then(y.0.cmp(&x.0))) {
            if c >= 3 && best.as_ref().is_none_or(|b| c > b.0 + 1) {
                best = Some((c, g));
            }
        }
    }
    phrases.extend(best.map(|b| b.1));
    if phrases.is_empty() {
        return;
    }
    let kind_at = |b: f64| {
        let bar = (b / 4.0).floor().max(0.0) as usize;
        a.blocks.iter().find(|(_, s, e)| bar >= *s && bar <= *e).map(|(k, _, _)| k.clone()).unwrap_or_default()
    };
    let busy = |b: f64, e: f64| {
        a.stutters.iter().any(|&(s, len, _)| b < s + len + 2.0 && e > s - 2.0)
            || cues.iter().any(|c| {
                c.clip == a.clip && matches!(c.kind, CueKind::Strobe(_)) && b < c.beat + c.beats + 1.0 && e > c.beat - 1.0
            })
    };
    let rank = |b: f64| if matches!(kind_at(b).as_str(), "drop" | "peak") { 0 } else { 1 };
    // Per phrase: where it's sung and free, drops and peaks first.
    let cands: Vec<Vec<f64>> = phrases
        .iter()
        .map(|p| {
            let mut v: Vec<f64> = starts(p)
                .into_iter()
                .map(|i| (a.words[i].0, a.words[i + p.len() - 1].0 + 1.5))
                .filter(|&(b, e)| kind_at(b) != "silent" && !busy(b, e))
                .map(|(b, _)| b)
                .collect();
            v.sort_by(|x, y| rank(*x).cmp(&rank(*y)).then(x.total_cmp(y)));
            v
        })
        .collect();
    let looks = [
        json!({"style": "neon", "pos": "middle", "anim": "zoom", "size": 1.3}),
        json!({"style": "chrome", "pos": "middle", "anim": "drop", "size": 1.5}),
        json!({"style": "wave", "pos": "bottom", "anim": "type", "size": 1.0}),
        json!({"style": "pulse", "pos": "top", "anim": "zoom", "size": 1.2}),
    ];
    let mut taken: Vec<f64> = texts.clone();
    let mut added = 0;
    let mut used: Vec<String> = Vec::new();
    let mut stuck = 0;
    let mut turn = 0;
    while moments + added < WANT && stuck < phrases.len() {
        let k = turn % phrases.len();
        turn += 1;
        // As written where it's first sung ("DON'T", not "DONT").
        let at0 = starts(&phrases[k]).first().copied().unwrap_or(0);
        let shown: Vec<String> = (0..phrases[k].len())
            .map(|j| {
                let raw: String = a.words.get(at0 + j).map_or(String::new(), |x| {
                    x.1.chars().filter(|c| c.is_alphanumeric() || *c == '\'' || *c == '\u{2019}').collect()
                });
                if norm(&raw) == phrases[k][j] { raw.to_uppercase() } else { phrases[k][j].to_uppercase() }
            })
            .collect();
        let shown_ref: Vec<&str> = shown.iter().map(|s| s.as_str()).collect();
        let hit = cands[k].iter().find_map(|&b| {
            if taken.iter().any(|t| (t - b).abs() < 32.0) {
                return None;
            }
            sung_hits(&looks[added % looks.len()], &shown_ref, &a.words, &a.lines, b, 0.5, b + 8.0).map(|v| (b, v))
        });
        let Some((b, items)) = hit else {
            stuck += 1;
            continue;
        };
        stuck = 0;
        for t in items {
            if let Ok(mut c) = raw_to_cue(&t, &[], scenes, routines) {
                c.clip = a.clip;
                cues.push(c);
            }
        }
        taken.push(b);
        added += 1;
        let s = shown.join(" ");
        if !used.contains(&s) {
            used.push(s);
        }
    }
    if added > 0 {
        warnings.push(format!(
            "clip {}: plan had {moments} text moment(s), +{added} where sung ({})",
            a.clip,
            used.join(", ")
        ));
    }
}

/// The longest one scene stays up outside drops (owner: the show "hangs
/// on to some scenes for a little too long", a whole 4-bar groove block on
/// one scene, 5-6 bars across a block edge): grooves 3 bars, builds 2,
/// intros/breakdowns/outros 6, a flight scene half as long again
/// (a flight is a journey, but 6 bars of one still dragged).
fn hold_limit(kind: &str, flight: bool) -> f64 {
    let base = if is_calm(kind) {
        24.0
    } else if kind == "build" {
        8.0
    } else {
        12.0
    };
    if flight {
        base * 1.5
    } else {
        base
    }
}

/// Split long holds on phrase lines or two-bar answers, never inside a stutter.
#[allow(clippy::too_many_arguments)]
fn hold_cap(
    a: &ClipAnalysis,
    cues: &mut Vec<Cue>,
    scenes: &[String],
    chosen: &[String],
    kind: &str,
    b0: f64,
    b1: f64,
    bi: usize,
) -> usize {
    let scene_starts = |cues: &[Cue], lo: f64, hi: f64| -> Vec<f64> {
        let mut v: Vec<f64> = cues
            .iter()
            .filter(|c| c.clip == a.clip && c.beat > lo && c.beat < hi && matches!(c.kind, CueKind::Scene(_)))
            .map(|c| c.beat)
            .collect();
        v.sort_by(f64::total_cmp);
        v
    };
    let in_stutter = |b: f64| a.stutters.iter().any(|&(s, len, _)| b >= s - 1.0 && b <= s + len + 1.0);
    let target = if is_calm(kind) {
        0.3
    } else if kind == "build" {
        0.6
    } else {
        0.5
    };
    let mut added = 0;
    // From when the scene on screen came in (often the block before).
    let mut t = cues
        .iter()
        .filter(|c| c.clip == a.clip && c.beat <= b0 + 1e-6 && matches!(c.kind, CueKind::Scene(_)))
        .map(|c| c.beat)
        .fold(f64::NEG_INFINITY, f64::max);
    if !t.is_finite() {
        return 0;
    }
    for k in 0..16 {
        let next = scene_starts(cues, t + 0.01, b1).first().copied().unwrap_or(b1);
        let cur = scene_at(cues, a.clip, t.max(b0)).unwrap_or_default();
        let hold = hold_limit(kind, scene_meta(&cur).flight);
        let gap = next - t;
        // A quiet hold can end on the next phrase. A groove can also
        // answer at its midpoint. Never clamp a cut onto an odd bar.
        let at = if t < b0 - 0.01 {
            b0
        } else if a.cut_offsets(bi).contains(&8) {
            b0 + 8.0
        } else {
            b1
        };
        let ok = !cur.is_empty()
            && cur != "void"
            && gap > hold + 0.01
            && !(kind == "groove" && gap <= 16.0 && cues.iter().any(|c|
                c.clip == a.clip && c.beat <= t && c.beat + c.beats >= next && matches!(c.kind, CueKind::Drive(_))))
            && at > t + 3.99
            && at < next - 3.99
            && !in_stutter(at);
        let after = scene_starts(cues, at + 0.01, b1 + 0.01)
            .first()
            .and_then(|&b| scene_at(cues, a.clip, b))
            .unwrap_or_default();
        let uses = |s: &str| scene_uses(cues, a.clip, s, at);
        let pick = if ok { alt_scene(scenes, chosen, &cur, &cur, &after, target, bi + k, &uses) } else { None };
        match pick {
            Some(p) if p != cur => {
                cues.push(Cue { clip: a.clip, beat: at, beats: a.beats - at, kind: CueKind::Scene(p) });
                added += 1;
                t = at;
            }
            _ if next >= b1 => break,
            _ => t = next,
        }
    }
    added
}

/// The native scene that spells timeline text on its own sign. While it is
/// on air main.rs holds both text overlays off.
pub const NEON_SIGN: &str = "neon_wall_3d";
/// Beats a sign block holds at least (the words write in).
const SIGN_MIN: f64 = 8.0;

/// Sign blocks the plan made itself ran on long after their words (Silence:
/// "in this white wave" sung by beat 277 of a block to 288, the sign then
/// idle; owner: it should cut to another scene). Any sign block with words
/// ends like the added moments do, on the first 2-bar line (counted from the
/// block's start) 2+ beats after its last word, at least `SIGN_MIN` beats in:
/// the next scene comes in early (or, when the sign ran to the song's end,
/// the scene before it returns). Returns how many were cut short.
fn trim_sign_blocks(a: &ClipAnalysis, cues: &mut Vec<Cue>, in_stutter: &dyn Fn(f64, f64) -> bool) -> usize {
    let scene_cues = |cues: &[Cue]| -> Vec<(usize, f64, String)> {
        let mut v: Vec<(usize, f64, String)> = cues
            .iter()
            .enumerate()
            .filter(|(_, c)| c.clip == a.clip)
            .filter_map(|(i, c)| match &c.kind {
                CueKind::Scene(n) => Some((i, c.beat, n.clone())),
                _ => None,
            })
            .collect();
        v.sort_by(|x, y| x.1.total_cmp(&y.1));
        v
    };
    let mut trimmed = 0;
    let sc = scene_cues(cues);
    for k in 0..sc.len() {
        if sc[k].2 != NEON_SIGN || (k > 0 && sc[k - 1].2 == NEON_SIGN) {
            continue;
        }
        let start = sc[k].1;
        // The block runs until the first scene cue that isn't the sign.
        let next = sc[k + 1..].iter().find(|x| x.2 != NEON_SIGN).cloned();
        let end = next.as_ref().map_or(a.beats, |x| x.1);
        let last = cues
            .iter()
            .filter(|c| c.clip == a.clip && c.beat >= start - 1e-6 && c.beat < end)
            .filter(|c| matches!(&c.kind, CueKind::Text(t) if !t.text.trim().is_empty()))
            .map(|c| c.beat + c.beats.max(0.25))
            .fold(f64::NEG_INFINITY, f64::max);
        if !last.is_finite() || in_stutter(start, end) {
            continue;
        }
        let cut = (start + ((last + 2.0 - start) / 8.0).ceil() * 8.0).max(start + SIGN_MIN);
        if cut >= end - 1e-6 {
            continue;
        }
        match next {
            Some((i, _, _)) => {
                cues[i].beat = cut;
                cues[i].beats = a.beats - cut;
            }
            None => {
                let Some(back) = sc[..k].iter().rev().find(|x| x.2 != NEON_SIGN).map(|x| x.2.clone()) else { continue };
                cues.push(Cue { clip: a.clip, beat: cut, beats: a.beats - cut, kind: CueKind::Scene(back) });
            }
        }
        // Sign scene cues (and their time) past the cut go.
        let sign_after: Vec<usize> = sc[k + 1..].iter().take_while(|x| x.1 < end).filter(|x| x.1 >= cut - 1e-6).map(|x| x.0).collect();
        let mut idx = 0;
        cues.retain(|_| {
            let keep = !sign_after.contains(&idx);
            idx += 1;
            keep
        });
        trimmed += 1;
        return trimmed + trim_sign_blocks(a, cues, in_stutter);
    }
    trimmed
}

/// Words on screen get the screen: no scene cut, transform, echo or accent
/// runs under a text card (each waits until it's gone), and a card that
/// lands on a strobe is dropped (the strobe wins; text can't be read
/// through it).
/// A title or key-word hit never goes up over the singer singing other
/// words ("THE REFLEX" landed on "You've gone too far this time"): it
/// moves to the nearest gap in the singing within two bars (whole beats),
/// else it goes. Text that is the words being sung stays.
fn text_off_other_words(a: &ClipAnalysis, cues: &mut Vec<Cue>, warnings: &mut Vec<String>) {
    if a.words.is_empty() {
        return;
    }
    let norm = |w: &str| w.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    let sung_in = |s: f64, e: f64| -> Vec<String> {
        a.words.iter().filter(|w| w.0 >= s - 0.25 && w.0 < e).map(|w| norm(&w.1)).collect()
    };
    // Text cues of this clip by time, in runs: a word sequence ("THE",
    // "REFLEX") moves as one, or the title splits.
    let mut idx: Vec<usize> = (0..cues.len())
        .filter(|&i| cues[i].clip == a.clip && matches!(cues[i].kind, CueKind::Text(_)))
        .collect();
    idx.sort_by(|&x, &y| cues[x].beat.total_cmp(&cues[y].beat));
    let mut runs: Vec<Vec<usize>> = Vec::new();
    for i in idx {
        match runs.last_mut() {
            Some(r) if cues[i].beat - (cues[*r.last().unwrap()].beat + cues[*r.last().unwrap()].beats) <= 1.0 => r.push(i),
            _ => runs.push(vec![i]),
        }
    }
    let clash = |c: &Cue, d: f64| {
        let CueKind::Text(t) = &c.kind else { return false };
        let s = c.beat + d;
        let mine: Vec<String> = t.text.split_whitespace().map(norm).filter(|w| !w.is_empty()).collect();
        let sung = sung_in(s, s + c.beats.max(0.5));
        !sung.is_empty() && !mine.iter().all(|w| sung.contains(w))
    };
    // A card that is a placed lyric line stays on its singing: moving it
    // put a line into the instrumental before it (owner). It overlapping the
    // next line's words is cut short there instead.
    let line_at = |c: &Cue| {
        let CueKind::Text(t) = &c.kind else { return None };
        a.lines.iter().position(|l| (l.b0 - c.beat).abs() < 0.01 && l.text.to_uppercase() == t.text)
    };
    let (mut moved, mut dropped) = (0, 0);
    let mut gone = Vec::new();
    for r in runs {
        if !r.iter().any(|&i| clash(&cues[i], 0.0)) {
            continue;
        }
        if r.iter().all(|&i| line_at(&cues[i]).is_some()) {
            for &i in &r {
                let k = line_at(&cues[i]).unwrap_or(0);
                if let Some(n) = a.lines.get(k + 1) {
                    cues[i].beats = cues[i].beats.min(n.b0 - 0.25 - cues[i].beat).max(1.0);
                }
            }
            continue;
        }
        let (first, last) = (cues[r[0]].beat, r.iter().map(|&i| cues[i].beat + cues[i].beats.max(0.5)).fold(0.0, f64::max));
        let to = (1..=8)
            .flat_map(|k| [-(k as f64), k as f64])
            .find(|&d| first + d >= 0.0 && last + d <= a.beats && !r.iter().any(|&i| clash(&cues[i], d)));
        match to {
            Some(d) => {
                for &i in &r {
                    cues[i].beat += d;
                }
                moved += r.len();
            }
            None => {
                dropped += r.len();
                gone.extend(r);
            }
        }
    }
    gone.sort_unstable();
    for i in gone.into_iter().rev() {
        cues.remove(i);
    }
    if moved + dropped > 0 {
        warnings.push(format!(
            "clip {}: text off other sung words ({moved} moved, {dropped} dropped)",
            a.clip
        ));
    }
}

fn clear_for_text(a: &ClipAnalysis, cues: &mut Vec<Cue>, warnings: &mut Vec<String>) {
    let clip = a.clip;
    let span = |c: &Cue| (c.beat, c.beat + c.beats.max(0.0));
    let strobes: Vec<(f64, f64)> = cues
        .iter()
        .filter(|c| c.clip == clip && matches!(c.kind, CueKind::Strobe(true)))
        .map(span)
        .collect();
    // A card up for 2+ beats before a strobe ends where the strobe starts
    // (the opening title ran into the intro's first stutter and was lost);
    // anything else under a strobe goes.
    for c in cues.iter_mut().filter(|c| c.clip == clip && matches!(c.kind, CueKind::Text(_))) {
        if let Some(&(s, _)) = strobes
            .iter()
            .filter(|&&(s, e)| c.beat < e && c.beat + c.beats > s && s - c.beat >= 2.0)
            .min_by(|x, y| x.0.total_cmp(&y.0))
        {
            c.beats = s - c.beat;
        }
    }
    let before = cues.len();
    cues.retain(|c| {
        !(c.clip == clip
            && matches!(c.kind, CueKind::Text(_))
            && strobes.iter().any(|&(s, e)| c.beat < e && c.beat + c.beats > s))
    });
    let dropped = before - cues.len();
    // A lyric pickup just before a drop must not postpone the arrival by
    // half a phrase. Never move a sung word to a different part of the song.
    let mut pickups = 0;
    cues.retain_mut(|c| {
        if c.clip != clip || !matches!(c.kind, CueKind::Text(_)) { return true; }
        for &bar in &a.drops {
            let until = (bar * 4) as f64 - c.beat;
            if until > 0.01 && until < c.beats {
                pickups += 1;
                if until < 2.0 || c.beats - until > 1.0 { return false; }
                c.beats = until;
            }
        }
        true
    });
    if pickups != 0 {
        warnings.push(format!("clip {clip}: {pickups} text pickup(s) cleared for drop downbeats"));
    }
    // The text windows, merged.
    let mut w: Vec<(f64, f64)> = cues
        .iter()
        .filter(|c| c.clip == clip && matches!(c.kind, CueKind::Text(_)))
        .map(span)
        .collect();
    w.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut merged: Vec<(f64, f64)> = Vec::new();
    for (s, e) in w {
        match merged.last_mut() {
            Some(m) if s <= m.1 + 0.5 => m.1 = m.1.max(e),
            _ => merged.push((s, e)),
        }
    }
    let mut moved = 0usize;
    let scene_beats: Vec<f64> = cues
        .iter()
        .filter(|c| c.clip == clip && matches!(c.kind, CueKind::Scene(_)))
        .map(|c| c.beat)
        .collect();
    // A lyric can delay a scene to a phrase line or its two-bar answer.
    // Never turn the end of a word into the start of a new visual phrase.
    let mut landings = Vec::new();
    for (i, (_, start, _)) in a.blocks.iter().enumerate() {
        let beat = (start * 4) as f64;
        landings.push(beat);
        if a.cut_offsets(i).contains(&8) {
            landings.push(beat + 8.0);
        }
    }
    let mut late: Vec<usize> = Vec::new();
    for &(s, e) in &merged {
        // The transform on when the words arrive (folded from the fx cues).
        let mut fx_cues: Vec<&Cue> = cues
            .iter()
            .filter(|c| c.clip == clip && c.beat < s - 0.01 && matches!(c.kind, CueKind::Fx(_) | CueKind::FxAuto(_)))
            .collect();
        fx_cues.sort_by(|x, y| x.beat.total_cmp(&y.beat));
        let (mut fx, mut auto) = (Fx::Off, false);
        for c in fx_cues {
            match c.kind {
                CueKind::Fx(f) => {
                    fx = f;
                    auto = false;
                }
                CueKind::FxAuto(b) => auto = b,
                _ => {}
            }
        }
        let mut fx_moved = false;
        for (ci, c) in cues.iter_mut().enumerate().filter(|(_, c)| c.clip == clip) {
            let inside = c.beat > s + 0.01 && c.beat < e;
            match &c.kind {
                // Keep a cut on the card's first beat. Drop a delayed
                // cut if the next scene would already have taken over.
                CueKind::Scene(_) if inside => {
                    let to = landings.iter().copied().find(|&b| b >= e - 1e-6).unwrap_or(a.beats);
                    if to >= a.beats || scene_beats.iter().any(|&b| b > c.beat + 1e-6 && b <= to + 1e-6) {
                        late.push(ci);
                    } else {
                        c.beats -= to - c.beat;
                        c.beat = to;
                    }
                    moved += 1;
                }
                CueKind::Fx(_) | CueKind::FxAuto(_) if c.beat >= s - 0.01 && c.beat < e => {
                    c.beat = e;
                    fx_moved = true;
                    moved += 1;
                }
                CueKind::Echo(_) | CueKind::Accent(_) | CueKind::Drive(_) => {
                    let (cs, ce) = (c.beat, c.beat + c.beats);
                    if cs < e && ce > s {
                        if cs < s {
                            c.beats = s - cs;
                        } else if ce > e {
                            c.beat = e;
                            c.beats = ce - e;
                        } else {
                            c.beats = 0.0; // removed below
                        }
                        moved += 1;
                    }
                }
                _ => {}
            }
        }
        if auto || fx != Fx::Off {
            cues.push(Cue { clip, beat: s, beats: 1.0, kind: CueKind::Fx(Fx::Off) });
            if !fx_moved {
                let back = if auto { CueKind::FxAuto(true) } else { CueKind::Fx(fx) };
                cues.push(Cue { clip, beat: e, beats: 1.0, kind: back });
            }
            moved += 1;
        }
    }
    late.sort_unstable();
    late.dedup();
    for i in late.into_iter().rev() {
        cues.remove(i);
    }
    cues.retain(|c| !(c.clip == clip && matches!(c.kind, CueKind::Echo(_) | CueKind::Accent(_) | CueKind::Drive(_)) && c.beats <= 0.01));
    // Two cuts pushed to the same beat: the later pick wins.
    let mut seen: Vec<f64> = Vec::new();
    for i in (0..cues.len()).rev() {
        if cues[i].clip == clip && matches!(cues[i].kind, CueKind::Scene(_)) {
            if seen.iter().any(|&b| (b - cues[i].beat).abs() < 1e-6) {
                cues.remove(i);
            } else {
                seen.push(cues[i].beat);
            }
        }
    }
    if moved + dropped > 0 {
        warnings.push(format!(
            "clip {clip}: text kept clear ({moved} change(s) moved off the words{})",
            if dropped > 0 { format!(", {dropped} card(s) on a strobe dropped") } else { String::new() }
        ));
    }
}

/// How the built show moves: bars per scene by kind of block.
fn pacing_note(a: &ClipAnalysis, cues: &[Cue]) -> String {
    let mut by: Vec<(&str, f64, usize)> = Vec::new();
    for (kind, s, e) in &a.blocks {
        let group = match kind.as_str() {
            "drop" | "peak" => "drops",
            "build" => "builds",
            "groove" => "grooves",
            _ => "calm",
        };
        let (b0, b1) = ((*s * 4) as f64, ((*e + 1) * 4) as f64);
        let n = cues
            .iter()
            .filter(|c| c.clip == a.clip && c.beat >= b0 && c.beat < b1 && matches!(c.kind, CueKind::Scene(_)))
            .count();
        match by.iter_mut().find(|x| x.0 == group) {
            Some(x) => {
                x.1 += (b1 - b0) / 4.0;
                x.2 += n;
            }
            None => by.push((group, (b1 - b0) / 4.0, n)),
        }
    }
    let parts: Vec<String> = by
        .iter()
        .map(|(g, bars, n)| if *n == 0 { format!("{g} hold") } else { format!("{g} {:.1}", bars / *n as f64) })
        .collect();
    format!("clip {} pace (bars per scene): {}", a.clip, parts.join(", "))
}

fn raw_to_cue(item: &Value, clips: &[Clip], scenes: &[String], routines: &[String]) -> Result<Cue> {
    let get = |k: &str| item.get(k).filter(|v| !v.is_null());
    let kind = get("kind")
        .and_then(Value::as_str)
        .ok_or_else(|| anyhow!("missing kind"))?
        .to_lowercase()
        .replace(['-', ' '], "_");
    let clip = get("clip")
        .and_then(as_f64)
        .map(|c| c as usize)
        .unwrap_or(0);
    if clip >= clips.len().max(1) && !clips.is_empty() {
        return Err(anyhow!("clip index {clip} out of range"));
    }
    let beat = get("beat").and_then(as_f64).unwrap_or(0.0).max(0.0);
    let beats = get("beats")
        .and_then(as_f64)
        .unwrap_or(4.0)
        .clamp(0.25, 512.0);
    let max_beat = clips
        .get(clip)
        .map(|c| c.beat_at(c.duration_s))
        .unwrap_or(f64::MAX);
    if beat >= max_beat {
        return Err(anyhow!("beat {beat} past clip end ({max_beat:.0})"));
    }
    let on = || get("on").and_then(as_bool).unwrap_or(true);
    let kind = match kind.as_str() {
        "scene" | "scene_cut" | "visual" => CueKind::Scene(
            find_name(
                get("name")
                    .or_else(|| get("scene"))
                    .and_then(Value::as_str)
                    .ok_or_else(|| anyhow!("scene needs a name"))?,
                scenes,
            )
            .ok_or_else(|| anyhow!("unknown scene"))?,
        ),
        "next_scene" => CueKind::NextScene,
        "prev_scene" | "previous_scene" => CueKind::PrevScene,
        "mode" => CueKind::Mode(match str_field(get("mode")).as_deref() {
            Some("auto") => Mode::Auto,
            Some("static") => Mode::Static,
            _ => Mode::Manual,
        }),
        "dancer" | "dancer_on" | "dancer_off" => {
            CueKind::Dancer(if kind.ends_with("_off") { false } else { on() })
        }
        "routine" | "clip" => CueKind::Clip(
            find_name(
                get("name")
                    .or_else(|| get("routine"))
                    .and_then(Value::as_str)
                    .ok_or_else(|| anyhow!("routine needs a name"))?,
                routines,
            )
            .ok_or_else(|| anyhow!("unknown routine"))?,
        ),
        "next_routine" | "next_clip" => CueKind::NextClip,
        "next_look" | "next_style" => CueKind::NextLook,
        "look" | "style" => CueKind::Look(
            get("look")
                .or_else(|| get("style_index"))
                .and_then(as_f64)
                .map(|l| (l as usize).min(crate::dancer::STYLES.len() - 1)),
        ),
        "trails" => CueKind::Trails(on()),
        "canon" => CueKind::Canon(match str_field(get("canon")).as_deref() {
            Some("on") => Tristate::On,
            Some("off") => Tristate::Off,
            _ => Tristate::Auto,
        }),
        "blackout" | "black_out" => CueKind::Blackout(on()),
        "fx" | "transform" | "effect" => CueKind::Fx(
            str_field(get("fx"))
                .or_else(|| get("name").and_then(|v| str_field(Some(v))))
                .and_then(|n| Fx::from_name(&n))
                .unwrap_or(Fx::Off),
        ),
        "fx_auto" | "auto_fx" => CueKind::FxAuto(on()),
        "transition" => CueKind::Transition(
            get("transition")
                .or_else(|| get("name"))
                .and_then(Value::as_str)
                .and_then(crate::timeline::Transition::from_name)
                .ok_or_else(|| anyhow!("unknown transition"))?,
        ),
        "echo" => CueKind::Echo(get("amount").and_then(Value::as_f64).unwrap_or(0.7).clamp(0.1, 1.0) as f32),
        "drive" => CueKind::Drive(get("drive").or_else(|| get("x")).and_then(Value::as_f64).unwrap_or(1.4).clamp(0.65, 1.8) as f32),
        "accent" => CueKind::Accent(
            get("accent")
                .or_else(|| get("name"))
                .and_then(Value::as_str)
                .filter(|n| crate::accent::catalogue().iter().any(|(a, _)| a == n))
                .ok_or_else(|| anyhow!("unknown accent"))?
                .to_string(),
        ),
        "finish" => CueKind::Finish(
            get("finish")
                .or_else(|| get("name"))
                .and_then(finish_of)
                .ok_or_else(|| anyhow!("unknown finish"))?,
        ),
        "palette" | "palette_change" => CueKind::Palette(
            crate::palettes::all_names()
                .find(|p| {
                    p.eq_ignore_ascii_case(
                        &get("name")
                            .or_else(|| get("palette"))
                            .and_then(Value::as_str)
                            .unwrap_or_default(),
                    )
                })
                .ok_or_else(|| anyhow!("unknown palette"))?
                .to_string(),
        ),
        "text" | "text_card" => {
            let text = get("text")
                .and_then(Value::as_str)
                .ok_or_else(|| anyhow!("text cue needs text"))?
                .to_string();
            CueKind::Text(crate::text::TextSpec {
                text,
                style: match str_field(get("style")).as_deref() {
                    Some("fire") => TextStyle::Fire,
                    Some("wave") => TextStyle::Wave,
                    Some("glitch") => TextStyle::Glitch,
                    Some("pulse") => TextStyle::Pulse,
                    Some("chrome") => TextStyle::Chrome,
                    _ => TextStyle::Neon,
                },
                pos: match str_field(get("pos"))
                    .or_else(|| str_field(get("position")))
                    .as_deref()
                {
                    Some("top") => TextPos::Top,
                    Some("bottom") => TextPos::Bottom,
                    _ => TextPos::Center,
                },
                lane: get("lane")
                    .and_then(as_f64)
                    .map(|l| (l as u8) % crate::text::TEXT_SLOTS as u8)
                    .unwrap_or(0),
                anim: match str_field(get("anim")).as_deref() {
                    Some("rise") => crate::text::TextAnim::Rise,
                    Some("drop") => crate::text::TextAnim::Drop,
                    Some("slide") => crate::text::TextAnim::Slide,
                    Some("zoom") => crate::text::TextAnim::Zoom,
                    Some("type" | "typewriter") => crate::text::TextAnim::Type,
                    _ => crate::text::TextAnim::Fade,
                },
                fx: match str_field(get("fx")).as_deref() {
                    Some("punch") => crate::text::TextFx::Punch,
                    Some("shake") => crate::text::TextFx::Shake,
                    Some("strobe") => crate::text::TextFx::Strobe,
                    Some("bounce") => crate::text::TextFx::Bounce,
                    Some("shatter") => crate::text::TextFx::Shatter,
                    _ => crate::text::TextFx::None,
                },
                size: get("size").and_then(as_f64).map(|s| (s as f32).clamp(0.5, 2.2)),
            })
        }
        other => return Err(anyhow!("unknown kind {other:?}")),
    };
    Ok(Cue {
        clip,
        beat,
        beats,
        kind,
    })
}

fn str_field(v: Option<&Value>) -> Option<String> {
    v.and_then(Value::as_str)
        .map(|s| s.to_lowercase().replace(['-', ' '], "_"))
}

fn as_f64(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str()?.trim().parse().ok())
}

fn as_bool(v: &Value) -> Option<bool> {
    v.as_bool()
        .or_else(|| match v.as_str()?.to_lowercase().as_str() {
            "true" | "on" | "yes" | "1" => Some(true),
            "false" | "off" | "no" | "0" => Some(false),
            _ => None,
        })
}

/// A plan's finish: a preset name ("old film", "old_film") or an object of
/// 0..1 values by key ({"glare":0.4,"film":0.3}).
fn finish_of(v: &Value) -> Option<crate::config::Finish> {
    use crate::config::Finish;
    if let Some(n) = v.as_str() {
        return Finish::preset(&n.replace(['_', '-'], " "));
    }
    let o = v.as_object()?;
    let mut f = Finish::default();
    for (k, key) in Finish::KEYS.iter().enumerate() {
        if let Some(x) = o.get(*key).and_then(Value::as_f64) {
            f.set(k, x as f32);
        }
    }
    Some(f)
}

/// Exact → case-insensitive → prefix match against the palette — separators
/// normalised so "Rave Hall" finds `rave_hall`.
fn find_name(want: &str, pool: &[String]) -> Option<String> {
    let norm = |s: &str| s.trim().to_lowercase().replace(['-', ' ', '.'], "_");
    let w = norm(want);
    pool.iter()
        .find(|n| n.as_str() == want)
        .or_else(|| pool.iter().find(|n| norm(n) == w))
        .or_else(|| pool.iter().find(|n| norm(n).starts_with(&w)))
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_options_follow_provider() {
        let openai = chat_body(AiProvider::OpenAi, "gpt-6.2-sol", "Return JSON", "Plan");
        assert!(openai.get("temperature").is_none());
        assert_eq!(openai["response_format"]["type"], "json_object");
        assert_eq!(openai["model"], "gpt-6.2-sol");

        let compatible = chat_body(AiProvider::Compatible, "local", "Return JSON", "Plan");
        assert_eq!(compatible["temperature"], 0.6);
        assert!(compatible.get("response_format").is_none());
    }

    #[test]
    fn driving_and_flying_video_scenes_are_flight_scenes() {
        // No strobe fills on them (AGENTS.md): the flag comes from the
        // scene's blurb, so the wording of each video scene matters.
        for s in [
            "video_city_drive",
            "video_tunnel_drive",
            "video_aerial_city",
            "video_fpv_city",
            "video_fpv_rooftops",
            "video_fpv_dive",
            "video_fpv_club",
            "video_fpv_warehouse",
            "video_fpv_bridge",
        ] {
            assert!(scene_meta(s).flight, "{s} should be a flight scene");
        }
        for s in ["video_club_lasers", "video_club_lights", "video_ink_water", "video_smoke_colour", "video_liquid_chrome"] {
            assert!(!scene_meta(s).flight, "{s} isn't a flight scene");
        }
    }

    fn clip() -> Clip {
        Clip {
            song: "x.mp3".into(),
            name: "x".into(),
            offset_s: 0.0,
            bpm: 120.0,
            first_beat: 0.0,
            duration_s: 64.0, // 128 beats
            onsets: vec![],
            onset_fps: 0.0,
            overview: vec![],
            lyrics_shift_s: 0.0,
            beat_times: Vec::new(),
            phrases: Vec::new(),
        }
    }

    #[test]
    fn finishes_read_by_name_or_values() {
        use crate::config::Finish;
        assert_eq!(finish_of(&json!("old_film")), Finish::preset("old film"));
        assert_eq!(finish_of(&json!("Club Lights")), Finish::preset("club lights"));
        assert_eq!(finish_of(&json!("sepia")), None);
        let f = finish_of(&json!({"glare": 0.4, "film": 2.0})).unwrap();
        assert_eq!((f.glare, f.film, f.flare), (0.4, 1.0, 0.0));
        assert_eq!(Finish::preset("dreamy").unwrap().describe(), "dreamy");
        assert_eq!(f.describe(), "glare 0.40, film 1.00");
        // Every preset is reachable by the name the prompt gives it.
        for (n, p) in Finish::PRESETS {
            assert_eq!(finish_of(&json!(n.replace(' ', "_"))), Some(p), "{n}");
        }
    }

    #[test]
    fn parses_a_messy_response() {
        let scenes = vec!["rave_hall".to_string(), "void".to_string()];
        let routines = vec!["stock_arms".to_string()];
        let text = r#"```json
{"cues": [
  {"beat": 0, "beats": 16, "kind": "scene", "name": "Rave Hall"},
  {"beat": 16, "kind": "dancer", "on": true},
  {"beat": 20, "kind": "routine", "name": "stock_arms"},
  {"beat": 24, "beats": 1, "kind": "blackout", "on": "on"},
  {"beat": 32, "kind": "fx", "fx": "kaleido8"},
  {"beat": 40, "beats": 8, "kind": "text", "text": "LET'S GO", "style": "glitch", "pos": "top", "lane": 1},
  {"beat": 48, "kind": "scene", "name": "bogus_scene"},
  {"beat": 999, "kind": "scene", "name": "void"},
  {"kind": "trails", "on": "yes"}
]}
```"#;
        let (cues, warnings) =
            parse_cues(text, &[clip()], &scenes, &routines).expect("should parse");
        // bogus scene + out-of-range beat dropped, the rest survive.
        assert_eq!(cues.len(), 7);
        assert_eq!(warnings.len(), 2);
        assert!(matches!(&cues[0].kind, CueKind::Scene(n) if n == "rave_hall"));
        // trails defaults to beat 0 → sorts alongside the opening scene.
        assert!(matches!(cues[1].kind, CueKind::Trails(true)));
        assert!(matches!(cues[2].kind, CueKind::Dancer(true)));
        assert!(matches!(&cues[3].kind, CueKind::Clip(n) if n == "stock_arms"));
        assert!(matches!(cues[4].kind, CueKind::Blackout(true)));
        assert!(matches!(cues[5].kind, CueKind::Fx(Fx::Kaleido8)));
        assert!(
            matches!(&cues[6].kind, CueKind::Text(s) if s.text == "LET'S GO" && s.lane == 1 && s.style == TextStyle::Glitch)
        );
    }

    #[test]
    fn rejects_empty_cue_list() {
        assert!(parse_cues("{\"cues\":[]}", &[clip()], &[], &[]).is_err());
    }

    fn scene(beat: f64, n: &str) -> Cue {
        Cue { clip: 0, beat, beats: 128.0 - beat, kind: CueKind::Scene(n.into()) }
    }

    #[test]
    fn drops_cut_every_two_bars_and_builds_accelerate() {
        let a = analysis();
        // The plan held one scene through the build and one through the drop.
        let mut cues = vec![scene(0.0, "aurora"), scene(48.0, "warp_grid"), scene(64.0, "laser_show")];
        // Not flight scenes (they hold 4 bars).
        let chosen: Vec<String> = ["aurora", "warp_grid", "levels", "laser_show", "pulse_grid", "led_wall"]
            .map(String::from)
            .into_iter()
            .filter(|s| !scene_meta(s).flight)
            .collect();
        assert!(!scene_meta("laser_show").flight);
        let scenes = chosen.clone();
        let mut w = Vec::new();
        pace_show(&a, &mut cues, &scenes, &chosen, &mut w);
        let mut beats: Vec<f64> = cues.iter().filter(|c| matches!(c.kind, CueKind::Scene(_))).map(|c| c.beat).collect();
        beats.sort_by(f64::total_cmp);
        // The drop (64-79) and the peak (80-95): no scene holds over 8 beats.
        let inside: Vec<f64> = beats.iter().copied().filter(|b| *b >= 64.0 && *b < 96.0).collect();
        let mut t = 64.0;
        for b in inside.iter().skip(1).chain([96.0].iter()) {
            assert!(b - t <= 8.0 + 1e-9, "{inside:?}");
            t = *b;
        }
        // The build (48-63) speeds up into the drop: cuts 8, 4, 2, 1 beats out.
        for at in [56.0, 60.0, 62.0, 63.0] {
            assert!(beats.contains(&at), "{beats:?}");
        }
        assert!(cues.iter().any(|c| matches!(c.kind, CueKind::Drive(_)) && c.beat == 48.0));
        // No cut lands on the scene already showing.
        let mut cur = String::new();
        let mut sc: Vec<&Cue> = cues.iter().filter(|c| matches!(c.kind, CueKind::Scene(_))).collect();
        sc.sort_by(|x, y| x.beat.total_cmp(&y.beat));
        for c in sc {
            let CueKind::Scene(n) = &c.kind else { unreachable!() };
            assert_ne!(*n, cur, "at {}", c.beat);
            cur = n.clone();
        }
        assert!(pacing_note(&a, &cues).contains("drops"));
    }

    #[test]
    fn text_gets_the_screen() {
        let text = |beat: f64, beats: f64| Cue {
            clip: 0,
            beat,
            beats,
            kind: CueKind::Text(crate::text::TextSpec { text: "HI".into(), ..Default::default() }),
        };
        let mut cues = vec![
            scene(0.0, "aurora"),
            Cue { clip: 0, beat: 8.0, beats: 4.0, kind: CueKind::Fx(Fx::Kaleido6) },
            text(16.0, 8.0),
            scene(18.0, "levels"), // a cut under the words
            Cue { clip: 0, beat: 20.0, beats: 4.0, kind: CueKind::Fx(Fx::MirrorX) },
            Cue { clip: 0, beat: 12.0, beats: 8.0, kind: CueKind::Echo(0.7) },
            text(40.0, 4.0),
            text(43.0, 2.0),
            Cue { clip: 0, beat: 42.0, beats: 2.0, kind: CueKind::Strobe(true) },
        ];
        let mut w = Vec::new();
        clear_for_text(&analysis(), &mut cues, &mut w);
        let at = |pred: &dyn Fn(&CueKind) -> bool| -> Vec<f64> {
            let mut v: Vec<f64> = cues.iter().filter(|c| pred(&c.kind)).map(|c| c.beat).collect();
            v.sort_by(f64::total_cmp);
            v
        };
        // The cut waits for the words to go.
        assert_eq!(at(&|k| matches!(k, CueKind::Scene(s) if s == "levels")), vec![24.0]);
        // The kaleido is off under the words; the mirror asked for under
        // them arrives when they're gone (and is back after the card at 40).
        assert_eq!(at(&|k| matches!(k, CueKind::Fx(Fx::Off))), vec![16.0, 40.0]);
        assert_eq!(at(&|k| matches!(k, CueKind::Fx(Fx::MirrorX))), vec![24.0, 42.0]);
        // The echo stops where the words start.
        let echo = cues.iter().find(|c| matches!(c.kind, CueKind::Echo(_))).unwrap();
        assert_eq!((echo.beat, echo.beats), (12.0, 4.0));
        // The card that starts on the strobe is gone; the one up two beats
        // before it ends where it starts.
        assert_eq!(at(&|k| matches!(k, CueKind::Text(_))), vec![16.0, 40.0]);
        assert!(cues.iter().any(|c| matches!(c.kind, CueKind::Text(_)) && c.beat == 40.0 && c.beats == 2.0));
    }

    #[test]
    #[ignore]
    fn print_flight_changes() {
        // cargo test -- --ignored --nocapture print_flight_changes
        let dir = crate::render::find_shader_dir().unwrap();
        for n in crate::packs::scene_names(&dir) {
            let about = crate::packs::scene_file(&dir, &n)
                .and_then(|p| std::fs::read_to_string(p).ok())
                .map(|s| scene_blurb(&s))
                .unwrap_or_default();
            let low = format!("{n} {}", about.to_lowercase());
            let old = [
                "tunnel", "flight", " fly", "flies", "flying", "drive", "driving", "warp", "corridor",
                "highway", "road", "racing", "_run", "runner", "zoom",
            ]
            .iter()
            .any(|k| low.contains(k));
            let new = is_flight(&n, &about);
            if old != new {
                println!("{n}: {old} -> {new}  | {about}");
            }
        }
    }

    #[test]
    #[ignore]
    fn print_flight_tag_changes() {
        // cargo test -- --ignored --nocapture print_flight_tag_changes
        let dir = crate::render::find_shader_dir().unwrap();
        let tags = crate::packs::merged_json(&dir, "scene_tags.json");
        for n in crate::packs::scene_names(&dir) {
            let about = crate::packs::scene_file(&dir, &n)
                .and_then(|p| std::fs::read_to_string(p).ok())
                .map(|s| scene_blurb(&s))
                .unwrap_or_default();
            let tagged = tags.get(&n).and_then(|t| t.as_array()).is_some_and(|a| a.iter().any(|x| x == "flight"));
            if tagged != is_flight(&n, &about) {
                println!("{n}: words {} tag {tagged} | {about}", is_flight(&n, &about));
            }
        }
    }

    #[test]
    fn titles_keep_off_other_sung_words() {
        let mut a = analysis();
        // Sung: beats 32-35 and 40-41; nothing at 36-39.
        a.words = [(32.0, "You've"), (33.0, "gone"), (34.0, "too"), (35.0, "far"), (40.0, "why"), (41.0, "don't")]
            .map(|(b, w)| (b, w.to_string()))
            .to_vec();
        let text = |b: f64, len: f64, t: &str| Cue {
            clip: 0,
            beat: b,
            beats: len,
            kind: CueKind::Text(crate::text::TextSpec { text: t.into(), ..Default::default() }),
        };
        let mut cues = vec![text(32.0, 2.0, "THE REFLEX"), text(40.0, 1.0, "WHY"), text(50.0, 2.0, "HEY")];
        let mut w = Vec::new();
        text_off_other_words(&a, &mut cues, &mut w);
        let at: Vec<f64> = cues.iter().map(|c| c.beat).collect();
        // A title in two cues moves as one (it split: "THE" alone).
        let mut two = vec![text(33.0, 1.0, "THE"), text(34.0, 1.0, "REFLEX")];
        text_off_other_words(&a, &mut two, &mut w);
        assert_eq!(two.iter().map(|c| c.beat).collect::<Vec<_>>(), vec![30.0, 31.0]);
        // The title moves to the nearest clear stretch (just before the
        // singing); the sung word and the clear one stay.
        assert_eq!(at, vec![30.0, 40.0, 50.0], "{w:?}");
    }

    #[test]
    fn dancer_never_hogs_the_show() {
        let a = analysis();
        let mut cues = vec![
            Cue { clip: 0, beat: 0.0, beats: 4.0, kind: CueKind::Dancer(true) },
            Cue { clip: 0, beat: 0.0, beats: 4.0, kind: CueKind::Clip("stock_disco".into()) },
        ];
        let mut w = Vec::new();
        dancer_budget(&a, &mut cues, &mut w);
        cues.sort_by(|x, y| x.beat.total_cmp(&y.beat));
        let got: Vec<(f64, String)> = cues
            .iter()
            .map(|c| (c.beat, format!("{:?}", c.kind)))
            .collect();
        // On over 32 bars: the breakdown and outro go first (calm), then a
        // groove and the build split what's left (16 bars at most at a
        // stretch); she's back for the drop with her routine. On 16 of 32.
        assert_eq!(
            got,
            vec![
                (0.0, "Dancer(true)".to_string()),
                (0.0, "Clip(\"stock_disco\")".to_string()),
                (32.0, "Dancer(false)".to_string()),
                (64.0, "Dancer(true)".to_string()),
                (64.0, "Clip(\"stock_disco\")".to_string()),
                (96.0, "Dancer(false)".to_string()),
            ],
            "{w:?}"
        );
    }

    #[test]
    fn canon_trio_only_in_drops() {
        let a = analysis();
        let mut cues = vec![
            Cue { clip: 0, beat: 0.0, beats: 4.0, kind: CueKind::Dancer(true) },
            Cue { clip: 0, beat: 16.0, beats: 4.0, kind: CueKind::Canon(Tristate::On) },
        ];
        let mut w = Vec::new();
        canon_budget(&a, &mut cues, &mut w);
        cues.sort_by(|x, y| x.beat.total_cmp(&y.beat));
        let got: Vec<(f64, String)> = cues
            .iter()
            .filter(|c| matches!(c.kind, CueKind::Canon(_)))
            .map(|c| (c.beat, format!("{:?}", c.kind)))
            .collect();
        // Asked for from beat 16 to the end: only the drop and the peak.
        assert_eq!(
            got,
            vec![(0.0, "Canon(Off)".into()), (64.0, "Canon(On)".into()), (96.0, "Canon(Off)".into())],
            "{w:?}"
        );
        // Never asked for: off throughout.
        let mut none = vec![Cue { clip: 0, beat: 0.0, beats: 4.0, kind: CueKind::Dancer(true) }];
        canon_budget(&a, &mut none, &mut w);
        assert!(!none.iter().any(|c| matches!(c.kind, CueKind::Canon(Tristate::On))));
    }

    #[test]
    fn clean_scenes_take_no_distortion() {
        for s in ["laser_show", "beam_sweep", "stage_rig", "video_club_lasers"] {
            assert!(scene_meta(s).clean, "{s}");
        }
        assert!(!scene_meta("aurora").clean);
    }

    #[test]
    fn a_planned_sign_block_cuts_away_after_its_words() {
        let a = analysis();
        let scene = |b: f64, s: &str| Cue { clip: 0, beat: b, beats: 128.0 - b, kind: CueKind::Scene(s.into()) };
        let word = |b: f64, len: f64, t: &str| Cue {
            clip: 0,
            beat: b,
            beats: len,
            kind: CueKind::Text(crate::text::TextSpec { text: t.into(), ..Default::default() }),
        };
        // Silence: the model's own sign block, 16 beats for a line sung in 5.
        let mut cues = vec![
            scene(0.0, "aurora"),
            scene(16.0, NEON_SIGN),
            word(16.1, 2.0, "IN"),
            word(18.3, 1.1, "THIS"),
            word(19.4, 0.25, "WHITE"),
            word(19.5, 1.5, "WAVE"),
            scene(32.0, "pulse_grid"),
        ];
        let w = trim_sign_blocks(&a, &mut cues, &|_, _| false);
        assert_eq!(w, 1);
        assert_eq!(scene_at(&cues, 0, 23.5).as_deref(), Some(NEON_SIGN));
        assert_eq!(scene_at(&cues, 0, 24.5).as_deref(), Some("pulse_grid"), "the next scene comes in on the 2-bar line");
        // A sign running to the end brings back the scene before it.
        let mut tail = vec![scene(0.0, "aurora"), scene(96.0, NEON_SIGN), word(97.0, 2.0, "BYE")];
        assert_eq!(trim_sign_blocks(&a, &mut tail, &|_, _| false), 1);
        assert_eq!(scene_at(&tail, 0, 104.5).as_deref(), Some("aurora"));
        // Already short enough: untouched.
        let before = cues.len();
        assert_eq!(trim_sign_blocks(&a, &mut cues, &|_, _| false), 0);
        assert_eq!(cues.len(), before);
    }

    #[test]
    fn long_holds_split_in_the_middle() {
        assert_eq!(hold_limit("groove", false), 12.0);
        assert_eq!(hold_limit("groove", true), 18.0);
        assert_eq!(hold_limit("breakdown", false), 24.0);
        let a = analysis();
        let scene = |b: f64, s: &str| Cue { clip: 0, beat: b, beats: 128.0 - b, kind: CueKind::Scene(s.into()) };
        // A whole 4-bar groove block on one scene.
        let mut cues = vec![scene(0.0, "aurora"), scene(16.0, "pulse_grid"), scene(32.0, "aurora")];
        let list: Vec<String> = ["aurora", "pulse_grid", "led_wall"].map(String::from).to_vec();
        let n = hold_cap(&a, &mut cues, &list, &list, "groove", 16.0, 32.0, 1);
        assert_eq!(n, 1);
        let cut = cues.iter().find(|c| c.beat == 24.0).expect("a cut at the middle bar");
        assert!(matches!(&cut.kind, CueKind::Scene(s) if s == "led_wall"));
        // A 3-bar hold stays.
        let mut ok = vec![scene(16.0, "pulse_grid"), scene(28.0, "aurora")];
        assert_eq!(hold_cap(&a, &mut ok, &list, &list, "groove", 16.0, 32.0, 1), 0);
    }

    #[test]
    fn a_drop_off_the_grid_moves_the_phrases_after_it() {
        // Sections on 1 mod 4 (an edit a bar short), then on 0 mod 4 after
        // a breakdown whose drop lands on bar 56.
        let mut energy = vec![0.0f32; 80];
        let mut level = 0.3;
        for (b, e) in energy.iter_mut().enumerate() {
            if [9, 17, 25, 33, 41, 52, 60].contains(&b) {
                level = if level > 0.5 { 0.3 } else { 0.9 };
            }
            *e = level;
        }
        let z = vec![0.0; 80];
        let on_its_lines = Anchor { from: 43, drop: 56, by_phase: [30.0, 10.0, 5.0, 5.0] };
        let b = find_boundaries(&energy, &vec![0.5; 80], &z, &z, &z, &[], &[on_its_lines], &[]).0;
        assert!(b.contains(&52) && b.contains(&60), "{b:?}");
        assert!(b.contains(&9) && b.contains(&41), "{b:?}");
        // A drop the music after it doesn't follow leaves the grid alone.
        let not = Anchor { by_phase: [10.0, 30.0, 5.0, 5.0], ..on_its_lines };
        let b = find_boundaries(&energy, &vec![0.5; 80], &z, &z, &z, &[], &[not], &[]).0;
        assert!(!b.contains(&52) && !b.contains(&60), "{b:?}");
    }

    #[test]
    fn phrases_count_from_the_music_not_a_silent_lead_in() {
        // Silence (Tiesto edit): an empty first bar, then the track.
        assert_eq!(music_start(&[0.18, 0.92, 0.92, 0.93, 0.93, 0.94, 0.9, 0.9]), 1);
        // A fade-in and a quiet intro stay on bar 0.
        assert_eq!(music_start(&[0.0, 0.04, 0.22, 0.36, 0.52, 0.7, 0.7, 0.7]), 0);
        assert_eq!(music_start(&[0.26, 0.30, 0.82, 0.43, 0.79, 0.88, 0.88, 0.88]), 0);
        assert_eq!(music_start(&[0.46, 0.5, 0.49, 0.87, 0.87, 0.87, 0.87]), 0);
    }

    #[test]
    fn hooks_go_up_where_sung() {
        let mut a = analysis();
        a.name = "Duran Duran - The Reflex".into();
        let mut words = Vec::new();
        for b in [2.0, 66.0, 100.0] {
            words.push((b, "the".to_string()));
            words.push((b + 1.0, "reflex".to_string()));
        }
        for b in [20.0, 36.0, 84.0] {
            for (k, x) in ["why", "don't", "you", "use", "it"].iter().enumerate() {
                words.push((b + k as f64, x.to_string()));
            }
        }
        words.sort_by(|x, y| x.0.total_cmp(&y.0));
        a.words = words;
        let mut cues = Vec::new();
        let mut w = Vec::new();
        text_top_up(&a, &mut cues, &[], &[], &mut w);
        let texts: Vec<(f64, String)> = cues
            .iter()
            .filter_map(|c| match &c.kind {
                CueKind::Text(t) => Some((c.beat, t.text.clone())),
                _ => None,
            })
            .collect();
        // The title on the drop first, then the other hook (as written:
        // "DON'T"), 32 beats apart, each as one card; the intro's title is
        // too close.
        assert!(texts.contains(&(66.0, "THE REFLEX".into())), "{texts:?} {w:?}");
        assert!(texts.iter().any(|t| t.1.contains("DON'T")), "{texts:?}");
        assert!(texts.contains(&(100.0, "THE REFLEX".into())), "{texts:?}");
        assert!(!texts.iter().any(|t| t.0 < 10.0), "{texts:?}");
    }

    #[test]
    fn stutters_stand_out_from_the_song() {
        let mut c: Vec<(f64, f32, u32)> = (0..64).map(|b| (b as f64, 0.9 + 0.05 * (b % 3) as f32, 2)).collect();
        c[10].1 = 3.0;
        c[12].1 = 2.4; // joined across one quiet beat
        c[30].1 = 1.5; // a lone beat just over the line: no
        c[50].1 = 2.6; // a lone beat that stands right out: yes
        assert_eq!(stutter_spans(&c), vec![(10.0, 3.0, 2), (50.0, 1.0, 2)]);
    }

    #[test]
    fn two_bar_bridge_needs_repeated_evidence_to_move_the_grid() {
        let mut energy = [0.36; 160];
        let mut drums = [0.12; 160];
        for (lo, hi) in [(82, 98), (118, 150)] {
            energy[lo..hi].fill(0.9);
            drums[lo..hi].fill(0.8);
        }
        assert_eq!(repeated_half_phrase(&[0, 82, 98], 0, &energy, &drums), None);
        assert_eq!(repeated_half_phrase(&[0, 82, 98, 118, 150], 0, &energy, &drums), Some(82));
        assert_eq!(repeated_half_phrase(&[0, 82, 98, 118], 0, &energy, &[0.5; 160]), None);
        let flat = [0.1; 160];
        let (_, marks) = find_boundaries(&energy, &drums, &flat, &flat, &flat, &[], &[], &[0, 80]);
        assert_eq!(marks, [0, 80]);
    }

    #[test]
    fn leave_the_silent_tail_alone() {
        let mut a = analysis();
        a.blocks[7].0 = "silent".into();
        let scenes = ["aurora", "levels", "void"].map(String::from);
        for requested in ["levels", "aurora", "void"] {
            let plan = json!([
                {"block":0,"scene":"levels"}, {"block":5,"scene":"aurora"},
                {"block":6,"scene":"aurora"}, {"block":7,"scene":requested}
            ]);
            let mut cues = Vec::new();
            expand_plan(plan.as_array().unwrap(), std::slice::from_ref(&a), &scenes, &[], &[], &mut cues, &mut vec![]);
            // The pace pass can split a long hold in the preceding
            // breakdown. Whichever shot is live at its end must stay.
            let previous = scene_at(&cues, 0, 111.9).unwrap();
            let expected = if requested == "void" { "void" } else { &previous };
            assert_eq!(scene_at(&cues, 0, 127.0).as_deref(), Some(expected));
            if requested != "void" {
                assert!(!cues.iter().any(|c| c.beat >= 112. && matches!(c.kind, CueKind::Scene(_))));
            }
        }
    }

    #[test]
    fn fills_respect_the_vocal_rest_and_planned_silence() {
        let mut a = analysis();
        a.vocal[5] = 1.0;
        a.fills = vec![5, 15, 23];
        let scenes = ["levels", "aurora", "rave_hall"].map(String::from);
        let plan = json!([
            {"block":0,"scene":"aurora"}, {"block":1,"scene":"levels","fill":"strobe"},
            {"block":3,"scene":"levels","fill":"none"},
            {"block":4,"scene":"rave_hall","blackout":true,"transition":"flash"},
            {"block":5,"scene":"levels","fill":"flash"},
            {"block":6,"scene":"aurora"}
        ]);
        let mut cues = Vec::new();
        expand_plan(plan.as_array().unwrap(), &[a], &scenes, &[], &[], &mut cues, &mut vec![]);
        assert!(!cues.iter().any(|c| matches!(c.kind, CueKind::Strobe(true) | CueKind::Blackout(true))));
    }

    #[test]
    fn roll_needs_a_run_above_the_local_groove() {
        let mut hits = vec![0.1; 12 * 8];
        for b in hits.chunks_exact_mut(8) {
            b[0] = 1.0;
            b[4] = 1.0;
        }
        hits[5 * 8 + 4] = 0.1;
        hits[5 * 8 + 5..6 * 8].fill(0.9);
        hits[9 * 8 + 4..10 * 8].fill(0.9);
        assert_eq!(roll_bars(&hits), [(5, 3), (9, 4)]);
        assert!(roll_bars(&[0.9; 96]).is_empty());
        assert!(roll_bars(&[0.0; 96]).is_empty());
    }

    #[test]
    fn bass_run_needs_no_broadband_fill_and_follows_the_grid() {
        let mut bass = vec![0.0; 2400];
        let grid = |beat: f64| 0.3 + beat * 0.5 + (beat - 16.0).max(0.0) * 0.04;
        for beat in [22.5, 23.0, 23.5] {
            bass[(grid(beat) * 100.0).round() as usize] = 0.12;
        }
        assert_eq!(roll_fills(&[], &bass, 100.0, &grid, 10), [(5, 3)]);
        bass.fill(0.12);
        assert!(roll_fills(&[], &bass, 100.0, &grid, 10).is_empty());
    }

    #[test]
    fn chops_use_the_current_scene_and_restore_the_transition() {
        use crate::timeline::Transition;
        let mut a = analysis();
        a.fills = vec![5, 7];
        a.rolls = vec![(5, 3), (7, 4)];
        let scenes = ["aurora", "levels", "helix"].map(String::from);
        let mut cues = vec![
            Cue { clip: 0, beat: 16.0, beats: 4.0, kind: CueKind::Transition(Transition::Dissolve) },
            Cue { clip: 0, beat: 16.0, beats: 112.0, kind: CueKind::Scene(scenes[0].clone()) },
            Cue { clip: 0, beat: 24.0, beats: 104.0, kind: CueKind::Scene(scenes[1].clone()) },
            Cue { clip: 0, beat: 32.0, beats: 96.0, kind: CueKind::Scene(scenes[2].clone()) },
            Cue { clip: 0, beat: 32.0, beats: 4.0, kind: CueKind::Transition(Transition::Zoom) },
        ];
        assert_eq!(add_fills(&a, &[None; 8], &scenes, &mut cues), 2);
        for (beat, name) in [(22.5, 2), (23.0, 0), (23.5, 2), (24.0, 1), (30.0, 2), (30.5, 1), (31.0, 2), (31.5, 1), (32.0, 2)] {
            assert_eq!(scene_at(&cues, 0, beat).as_ref(), Some(&scenes[name]));
        }
        let trans: Vec<_> = cues.iter().filter_map(|c| match c.kind {
            CueKind::Transition(t) => Some((c.beat, t)), _ => None,
        }).collect();
        assert_eq!(&trans[2..], &[(22.5, Transition::Cut), (24.0, Transition::Dissolve), (30.0, Transition::Cut)]);
    }

    #[test]
    fn a_pickup_with_no_spare_scene_returns_before_the_downbeat() {
        let mut a = analysis();
        a.fills = vec![7];
        a.rolls = vec![(7, 3)];
        let scenes = ["aurora", "levels", "halloween", "block_tunnel", NEON_SIGN].map(String::from);
        let initial = vec![scene(16.0, "aurora"), scene(32.0, "levels")];
        let mut cues = initial.clone();
        assert_eq!(add_fills(&a, &[None; 8], &scenes, &mut cues), 1);
        assert_eq!(scene_at(&cues, 0, 30.5), Some(scenes[1].clone()));
        assert_eq!(scene_at(&cues, 0, 31.5), Some(scenes[0].clone()));
        assert_eq!(scene_at(&cues, 0, 32.0), Some(scenes[1].clone()));
        for kind in [CueKind::Blackout(true), CueKind::Text(Default::default()), CueKind::Scene("levels".into())] {
            let mut cues = initial.clone();
            cues.push(Cue { clip: 0, beat: 31.0, beats: 1.0, kind });
            assert_eq!(add_fills(&a, &[None; 8], &scenes, &mut cues), 0);
        }
        a.lines.push(SungLine { b0: 31.0, b1: 33.0, ..Default::default() });
        assert_eq!(add_fills(&a, &[None; 8], &scenes, &mut initial.clone()), 0);
    }

    #[test]
    fn a_sustained_chorus_is_not_a_fill() {
        let mut onsets = vec![0.1; 128];
        onsets[82..84].copy_from_slice(&[0.74, 0.69]);
        onsets[89..91].copy_from_slice(&[0.82, 0.8]);
        assert_eq!(playable_fills(&[81, 82, 83, 89, 90, 118], &[82, 118], &onsets), [81, 89]);
    }

    #[test]
    fn quiet_build_and_long_peak_change_pace_without_moving_the_grid() {
        let mut a = analysis();
        a.onsets[12..16].fill(0.02);
        assert!(a.cut_offsets(3).is_empty());
        for i in 5..8 { a.blocks[i].0 = "peak".into(); }
        assert_eq!(a.cut_offsets(5), [8]);
        assert!(a.cut_offsets(6).is_empty());
        assert_eq!(a.cut_offsets(7), [8]);
        a.energy[24..28].copy_from_slice(&[0.55, 0.55, 0.87, 0.88]);
        assert_eq!(a.cut_offsets(6), [8]);
        assert_eq!(a.block_delta(6, &a.energy), 21);
    }

    #[test]
    fn protect_the_drop_and_release_motion_for_words() {
        let a = analysis();
        let title = |beat, beats| Cue {
            clip: 0, beat, beats, kind: CueKind::Text(crate::text::TextSpec::default()),
        };
        let mut cues = vec![scene(48.0, "aurora"), scene(64.0, "levels"),
            title(62.5, 8.0), title(72.0, 4.0),
            Cue { clip: 0, beat: 64., beats: 16., kind: CueKind::Drive(1.4) }];
        clear_for_text(&a, &mut cues, &mut vec![]);
        assert!(cues.iter().any(|q| q.beat == 64. && matches!(q.kind, CueKind::Scene(_))));
        assert!(!cues.iter().any(|q| q.beat == 62.5));
        assert!(cues.iter().any(|q| matches!(q.kind, CueKind::Drive(_)) && q.beats == 8.));
    }

    #[test]
    fn groove_motion_follows_phrase_dynamics() {
        let mut a = analysis();
        a.energy[4..12].copy_from_slice(&[0.9, 0.8, 0.6, 0.5, 0.5, 0.6, 0.8, 0.9]);
        assert!(a.cut_offsets(1).is_empty());
        assert_eq!(a.cut_offsets(2), [8]);
        let scenes = ["aurora", "levels", "pulse_grid", "led_wall"].map(String::from);
        let mut cues = vec![scene(16., "pulse_grid"), scene(32., "levels"), scene(48., "aurora")];
        pace_show(&a, &mut cues, &scenes, &scenes, &mut vec![]);
        assert!(!cues.iter().any(|c| c.beat == 24.));
        assert!(cues.iter().any(|c| c.beat == 16. && matches!(c.kind, CueKind::Drive(x) if x < 1.0)));
        assert!(cues.iter().any(|c| c.beat == 32. && c.beats == 16. && matches!(c.kind, CueKind::Drive(x) if x > 1.3)));
    }

    #[test]
    fn no_scene_comes_on_more_than_four_times() {
        // Three drops each ping-ponging stage_rig and beam_sweep.
        let mut cues: Vec<Cue> = (0..18)
            .map(|k| Cue {
                clip: 0,
                beat: k as f64 * 8.0,
                beats: 400.0,
                kind: CueKind::Scene(if k % 2 == 0 { "stage_rig" } else { "beam_sweep" }.into()),
            })
            .collect();
        let scenes: Vec<String> = [
            "stage_rig", "beam_sweep", "laser_show", "laser_fan", "rave_hall", "sunburst", "flare_ring",
            "shockwaves", "synthwave", "aurora_veil", "bokeh_lights", "city_rain",
        ]
        .map(String::from)
        .to_vec();
        let swaps = spread_scenes(&mut cues, &SceneHistory::default(), &scenes);
        let names: Vec<String> = cues
            .iter()
            .map(|c| match &c.kind {
                CueKind::Scene(n) => n.clone(),
                _ => String::new(),
            })
            .collect();
        for n in &names {
            let c = names.iter().filter(|x| *x == n).count();
            assert!(c <= MAX_VISITS, "{n} x{c}: {names:?}");
        }
        assert!(names.windows(2).all(|w| w[0] != w[1]), "{names:?}");
        assert!(swaps.len() >= 2, "{swaps:?}");
    }

    #[test]
    fn scenes_that_led_recent_shows_rest() {
        let s = |b: f64, n: &str| Cue { clip: 0, beat: b, beats: 400.0 - b, kind: CueKind::Scene(n.into()) };
        let mut cues = vec![
            s(0.0, "aurora_veil"),
            s(64.0, "laser_show"),
            s(68.0, "laser_fan"),
            s(72.0, "laser_show"),
            s(76.0, "laser_fan"),
            s(80.0, "laser_show"),
            s(84.0, "laser_show"),
        ];
        let mut h = SceneHistory::default();
        for _ in 0..REST_AFTER {
            h.songs.push(vec!["laser_show".into(), "sunburst".into()]);
        }
        assert!(h.resting("laser_show") && !h.resting("laser_fan"));
        let scenes: Vec<String> =
            ["aurora_veil", "laser_show", "laser_fan", "beam_sweep", "sunburst", "stage_rig", "rain_window", "void"]
                .map(String::from)
                .to_vec();
        let swaps = spread_scenes(&mut cues, &h, &scenes);
        let names: Vec<String> = cues
            .iter()
            .map(|c| match &c.kind {
                CueKind::Scene(n) => n.clone(),
                _ => String::new(),
            })
            .collect();
        // The first two uses stay; the rest go to one stand-in that the song
        // doesn't use and that isn't resting.
        assert_eq!(&names[..4], ["aurora_veil", "laser_show", "laser_fan", "laser_show"]);
        let sub = &names[5];
        assert_eq!(&names[6], sub);
        assert!(!["laser_show", "laser_fan", "aurora_veil", "sunburst", "void"].contains(&sub.as_str()), "{sub}");
        assert_eq!(swaps.len(), 1);
        // The history keeps the last songs, the longest on screen first.
        h.record(&cues);
        assert_eq!(&h.songs.last().unwrap()[0], sub);
        for _ in 0..20 {
            h.record(&cues);
        }
        assert_eq!(h.songs.len(), HISTORY_SONGS);
    }

    #[test]
    fn plan_fields_for_moves() {
        use crate::timeline::Transition;
        assert_eq!(Transition::from_name("Fade"), Some(Transition::Dissolve));
        assert_eq!(Transition::from_name("whip"), Some(Transition::Whip));
        assert_eq!(Transition::from_name("spin"), None);
        let scenes = vec!["aurora".to_string(), "levels".to_string(), "rave_hall".to_string()];
        let text = r#"{"plan":[
          {"block":0,"scene":"aurora","transition":"dissolve"},
          {"block":3,"scene":"levels","echo":0.8,"drive":1.5,"transition":"zoom"},
          {"block":4,"scene":"rave_hall","transition":"cut"},
          {"block":5,"scene":"levels","accent":"streaks"}
        ]}"#;
        let v: Value = serde_json::from_str(text).unwrap();
        let mut cues = Vec::new();
        let mut w = Vec::new();
        expand_plan(v["plan"].as_array().unwrap(), &[analysis()], &scenes, &[], &[], &mut cues, &mut w);
        let has = |f: &dyn Fn(&Cue) -> bool| cues.iter().any(|c| f(c));
        assert!(has(&|c| c.kind == CueKind::Transition(Transition::Dissolve) && c.beat == 0.0));
        assert!(has(&|c| c.kind == CueKind::Transition(Transition::Zoom) && c.beat == 48.0));
        assert!(has(&|c| matches!(c.kind, CueKind::Echo(e) if (e - 0.8).abs() < 1e-6) && c.beat == 48.0 && c.beats == 16.0));
        assert!(has(&|c| matches!(c.kind, CueKind::Drive(x) if (x - 1.5).abs() < 1e-6)));
        assert!(has(&|c| c.kind == CueKind::Accent("streaks".into()) && c.beat == 80.0));
    }

    fn analysis() -> ClipAnalysis {
        // 8 blocks × 4 bars = 32 bars = 128 beats, matching clip().
        let kinds = [
            "intro",
            "groove",
            "groove",
            "build",
            "drop",
            "peak",
            "breakdown",
            "outro",
        ];
        ClipAnalysis {
            clip: 0,
            name: "x".into(),
            bpm: 120.0,
            bars: 32,
            beats: 128.0,
            energy: vec![0.5; 32],
            onsets: vec![0.5; 32],
            vocal: vec![0.0; 32],
            air: vec![0.0; 32],
            sections: vec![],
            blocks: kinds
                .iter()
                .enumerate()
                .map(|(i, k)| (k.to_string(), i * 4, i * 4 + 3))
                .collect(),
            drops: vec![16],
            builds: vec![],
            vocals: vec![],
            fills: vec![],
            rolls: vec![],
            beat_onsets: vec![],
            first_beat: 0.0,
            beat_times: Vec::new(),
            words: vec![],
            lines: vec![],
            lyric_words: vec![],
            stutters: vec![],
            phrase_marks: vec![],
        }
    }

    #[test]
    fn prompt_distinguishes_drum_activity_from_allowed_cut_offsets() {
        let mut a = analysis();
        a.energy[4..8].copy_from_slice(&[0.25, 0.5, 0.75, 1.0]);
        a.beat_onsets = vec![1.0; 126]; // final bar is only two beats
        a.beat_onsets[16..22].fill(0.05);
        let scenes = ["aurora".into(), "video_city_drive".into()];
        let prompt = user_prompt(&[a], &[], &scenes, &[], &[], &SceneHistory::default());
        let data: Value = serde_json::from_str(&prompt).unwrap();
        let blocks = &data["clips"][0]["blocks"];
        assert_eq!(blocks[0]["cut_offsets"], json!([]));
        assert_eq!(blocks[1]["cut_offsets"], json!([8]));
        assert_eq!(blocks[3]["cut_offsets"], json!([8, 12, 14, 15]));
        assert_eq!(blocks[1]["bar_energy"], json!([25, 50, 75, 100]));
        assert_eq!(blocks[1]["beat_drums"], "......##########");
        assert_eq!(blocks[7]["beat_drums"], "##############");
        let catalogue = data["scenes"].as_array().unwrap();
        let drive = catalogue.iter().find(|s| s["name"] == "video_city_drive").unwrap();
        assert_eq!(drive["flight"], true);
        assert_eq!(drive["clean"], true);
    }

    /// Every scene the AI can plan has a catalogue entry (what it shows, its
    /// mood, its colours), built in or in its pack's scene_catalog.json.
    #[test]
    fn every_plannable_scene_is_catalogued() {
        let dir = crate::render::find_shader_dir().expect("shaders dir");
        let cat = crate::packs::merged_json(&dir, "scene_catalog.json");
        let missing: Vec<String> = crate::packs::scene_names_all(&dir)
            .into_iter()
            .filter(|s| {
                let e = &cat.get(s.as_str());
                !e.is_some_and(|e| ["see", "mood", "colour"].iter().all(|k| e[*k].as_str().is_some_and(|v| !v.is_empty())))
            })
            .collect();
        assert!(missing.is_empty(), "scenes missing from scene_catalog.json: {missing:?}");
        let m = scene_meta("desert_highway");
        assert!(m.see.contains("highway") && !m.tags.is_empty(), "{m:?}");
    }

    #[test]
    fn sung_words_land_when_they_are_sung() {
        let sung: Vec<(f64, String)> = [(10.0, "money"), (10.5, "for"), (11.25, "nothin'"), (40.0, "money"), (40.4, "for"), (41.0, "nothin'")]
            .iter()
            .map(|(b, w)| (*b, w.to_string()))
            .collect();
        let base = json!({"text": "Money for nothing", "style": "neon"});
        // The run nearest the asked beat, not the first one; no lines: the
        // phrase as one card.
        let hits = sung_hits(&base, &["MONEY", "FOR", "NOTHIN'"], &sung, &[], 38.0, 8.0, 48.0).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0]["beat"], json!(40.0));
        assert_eq!(hits[0]["text"], json!("MONEY FOR NOTHIN'"));
        // Too far from where it's asked for, or words that aren't sung: none.
        assert!(sung_hits(&base, &["money"], &sung, &[], 25.0, 8.0, 30.0).is_none());
        assert!(sung_hits(&base, &["chicks"], &sung, &[], 10.0, 8.0, 20.0).is_none());
        // With lines: the whole line the words are in, to a beat after it.
        let lines = vec![
            SungLine { b0: 10.0, b1: 12.0, text: "Money for nothin'".into(), first: 0, n: 3 },
            SungLine { b0: 40.0, b1: 42.0, text: "Money for nothin' and your chicks".into(), first: 3, n: 3 },
        ];
        let hits = sung_hits(&base, &["FOR"], &sung, &lines, 40.0, 8.0, 48.0).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0]["text"], json!("MONEY FOR NOTHIN' AND YOUR CHICKS"));
        assert_eq!((hits[0]["beat"].as_f64(), hits[0]["beats"].as_f64()), (Some(40.0), Some(3.0)));
        // Never into the next line.
        let close = vec![
            SungLine { b0: 10.0, b1: 12.0, text: "Money for nothin'".into(), first: 0, n: 3 },
            SungLine { b0: 12.5, b1: 14.0, text: "Next".into(), first: 3, n: 3 },
        ];
        let h = sung_hits(&base, &["money"], &sung, &close, 10.0, 1.0, 48.0).unwrap();
        assert!((h[0]["beats"].as_f64().unwrap() - 2.25).abs() < 1e-9);
    }

    #[test]
    fn palettes_describe_their_colours() {
        let d = crate::palettes::describe("fire");
        assert!(d.contains("warm"), "{d}");
        for p in crate::palettes::names() {
            assert!(!crate::palettes::describe(p).starts_with(';'), "{p}");
        }
    }

    #[test]
    fn plan_expands_to_cues() {
        let scenes = vec![
            "aurora".to_string(),
            "rave_hall".to_string(),
            "levels".to_string(),
            "void".to_string(),
        ];
        let routines = vec!["stock_arms".to_string(), "stock_heels".to_string()];
        let text = r#"{"plan":[
          {"block":0,"scene":"aurora","dancer":"off"},
          {"block":1,"scene":"aurora","dancer":"stock_arms"},
          {"block":2,"scene":"aurora"},
          {"block":3,"scene":"aurora"},
          {"block":4,"scene":"Rave Hall","look":1,"blackout":true},
          {"block":5,"scene":"levels","dancer":"stock_heels","trails":true,"fx":"kaleido6"},
          {"block":6,"scene":"levels","dancer":"off","fx":"off"},
          {"block":7,"scene":"void"}
        ]}"#;
        let (cues, warnings) =
            parse_response(text, &[clip()], &[analysis()], &scenes, &routines, &[0.6, 0.33])
                .expect("should parse");

        // Block 4 forced a cut: aurora ran 4 blocks > MAX_SCENE_RUN.
        let scene_names: Vec<&str> = cues
            .iter()
            .filter_map(|c| match &c.kind {
                CueKind::Scene(n) => Some(n.as_str()),
                _ => None,
            })
            .collect();
        // aurora (block 0), a forced cut once it has run 2 groove blocks,
        // the build accelerating into the drop, the drop cutting every 2
        // bars, void (7) — and never a cut to the scene already showing.
        assert_eq!(scene_names.first(), Some(&"aurora"));
        assert_eq!(scene_names.last(), Some(&"void"));
        assert!(scene_names.len() >= 8, "{scene_names:?}");
        assert!(scene_names.windows(2).all(|w| w[0] != w[1]), "{scene_names:?}");
        // Final void lands inside the last 8 beats (128 - 8 = 120).
        let void_cue = cues
            .iter()
            .find(|c| matches!(&c.kind, CueKind::Scene(n) if n == "void"))
            .unwrap();
        assert!(void_cue.beat >= 120.0);

        // Dancer: on with stock_arms at block 1, off at block 6. The plan's
        // stock_heels (calm) on the peak at block 5 is refused for pace.
        assert!(cues.iter().any(|c| matches!(c.kind, CueKind::Dancer(true))));
        assert!(
            cues.iter()
                .any(|c| matches!(c.kind, CueKind::Dancer(false)))
        );
        assert!(
            !cues
                .iter()
                .any(|c| matches!(&c.kind, CueKind::Clip(n) if n == "stock_heels"))
        );
        assert!(warnings.iter().any(|w| w.contains("pace")));
        assert!(
            cues.iter()
                .any(|c| matches!(c.kind, CueKind::Look(Some(1))))
        );
        assert!(cues.iter().any(|c| matches!(c.kind, CueKind::Trails(true))));
        assert!(
            cues.iter()
                .any(|c| matches!(c.kind, CueKind::Fx(Fx::Kaleido6)))
        );
        assert!(cues.iter().any(|c| matches!(c.kind, CueKind::Fx(Fx::Off))));
        // The pre-drop blackout dips one beat before block 4 (beat 63).
        assert!(
            cues.iter()
                .any(|c| matches!(c.kind, CueKind::Blackout(true)) && c.beat == 63.0)
        );
        assert!(warnings.iter().any(|w| w.contains("ran 3 blocks")));
    }

    #[test]
    fn void_only_at_song_end() {
        // 128-beat clip: void at 24 (mid-song) and 100 (early tail) are
        // dropped; the fade at 122 survives as the final scene cue.
        let scenes = vec!["rave_hall".to_string(), "void".to_string()];
        let text = r#"{"cues":[
          {"beat":0,"kind":"scene","name":"rave_hall"},
          {"beat":24,"kind":"scene","name":"void"},
          {"beat":32,"kind":"scene","name":"rave_hall"},
          {"beat":100,"kind":"scene","name":"void"},
          {"beat":108,"kind":"scene","name":"rave_hall"},
          {"beat":122,"kind":"scene","name":"void"}
        ]}"#;
        let (cues, warnings) = parse_cues(text, &[clip()], &scenes, &[]).expect("should parse");
        let voids: Vec<f64> = cues
            .iter()
            .filter(|c| matches!(&c.kind, CueKind::Scene(n) if n == "void"))
            .map(|c| c.beat)
            .collect();
        assert_eq!(voids, vec![122.0]);
        assert_eq!(warnings.len(), 2);
    }

    #[test]
    fn plan_rules_pace_drops_text() {
        let scenes = vec!["aurora".to_string(), "rave_hall".to_string(), "void".to_string()];
        // calm, fast, medium
        let routines = vec![
            "stock_dress".to_string(),
            "stock_break".to_string(),
            "stock_pink".to_string(),
        ];
        let energies = [0.18, 0.8, 0.5];
        let mut a = analysis();
        a.name = "Some Artist - Northern Lights (Extended Mix)".into();
        // Sung breakdown at block 6.
        for b in 24..28 {
            a.vocal[b] = 1.0;
        }
        // Fast routine requested in the intro and the sung breakdown, an
        // invented routine on the groove, the drop keeps the scene and adds
        // nothing, void mid-song, no text anywhere.
        let text = r#"{"plan":[
          {"block":0,"scene":"aurora","dancer":"stock_break"},
          {"block":1,"scene":"rave_hall","dancer":"stock_house"},
          {"block":2,"scene":"void"},
          {"block":3,"scene":"aurora"},
          {"block":4,"scene":"aurora"},
          {"block":5,"scene":"rave_hall"},
          {"block":6,"scene":"aurora","dancer":"stock_break"},
          {"block":7,"scene":"void"}
        ]}"#;
        let (cues, warnings) =
            parse_response(text, &[clip()], &[a], &scenes, &routines, &energies)
                .expect("should parse");
        let routine_at = |beat: f64| {
            cues.iter()
                .filter(|c| c.beat <= beat && matches!(c.kind, CueKind::Clip(_)))
                .last()
                .and_then(|c| match &c.kind {
                    CueKind::Clip(n) => Some(n.clone()),
                    _ => None,
                })
        };
        // Intro and sung breakdown get the calm routine, never the fast one.
        assert_eq!(routine_at(0.0).as_deref(), Some("stock_dress"));
        assert_eq!(routine_at(24.0 * 4.0).as_deref(), Some("stock_dress"));
        // The drop (block 4, beat 64) runs something that isn't calm.
        assert_ne!(routine_at(64.0).as_deref(), Some("stock_dress"));
        // The invented routine was replaced, not left dangling.
        assert!(warnings.iter().any(|w| w.contains("stock_house") && w.contains("pace")));
        // Neon look in the sung breakdown.
        assert!(cues.iter().any(|c| c.beat == 96.0 && matches!(c.kind, CueKind::Look(Some(1)))));
        // The flat drop was cut to a new scene, with a blackout before it.
        assert!(cues.iter().any(|c| c.beat == 64.0 && matches!(c.kind, CueKind::Scene(_))));
        // Scene + fast routine already land on it, so the top-up is an fx
        // burst — held until the title's words are off the screen.
        assert!(cues.iter().any(|c| c.beat > 64.0 && c.beat <= 80.0 && matches!(c.kind, CueKind::FxAuto(true))));
        assert!(!cues.iter().any(|c| c.beat == 64.0 && matches!(c.kind, CueKind::FxAuto(true))));
        // Mid-song void ignored; the final one survives as the end fade.
        let voids: Vec<f64> = cues
            .iter()
            .filter(|c| matches!(&c.kind, CueKind::Scene(n) if n == "void"))
            .map(|c| c.beat)
            .collect();
        assert_eq!(voids, vec![120.0]);
        // Title hits the drop a word per beat, punching.
        assert!(cues.iter().any(|c| c.beat == 64.0
            && matches!(&c.kind, CueKind::Text(s) if s.text == "NORTHERN" && s.fx == crate::text::TextFx::Punch)));
        assert!(cues.iter().any(|c| c.beat == 65.0
            && matches!(&c.kind, CueKind::Text(s) if s.text == "LIGHTS" && s.lane == 1)));
        // The peak never gets the calm routine, the sung breakdown does.
        assert_ne!(routine_at(80.0).as_deref(), Some("stock_dress"));
    }

    #[test]
    fn drum_hits_and_lyric_ends_do_not_move_scene_changes_off_phrase() {
        let scenes = ["aurora", "levels", "pulse_grid", "rave_hall", "led_wall"].map(String::from);
        let a = analysis();
        let text = r#"{"plan":[
            {"block":0,"scene":"aurora","cuts":[{"beat":8,"scene":"levels"}]},
            {"block":1,"scene":"levels","cuts":[{"beat":4,"scene":"led_wall"},
                {"beat":6,"scene":"aurora"},{"beat":8,"scene":"pulse_grid"},
                {"beat":12,"scene":"led_wall"}]},
            {"block":2,"scene":"aurora"},
            {"block":3,"scene":"levels","cuts":[{"beat":3,"scene":"aurora"}]},
            {"block":4,"scene":"rave_hall"}
        ]}"#;
        let (cues, _) = parse_response(text, &[clip()], std::slice::from_ref(&a), &scenes, &[], &[]).unwrap();
        let changes: Vec<_> = cues.iter().filter_map(|c| match &c.kind {
            CueKind::Scene(n) if c.beat < 32.0 => Some((c.beat, n.as_str())),
            _ => None,
        }).collect();
        assert_eq!(changes, [(0.0, "aurora"), (16.0, "levels"), (24.0, "pulse_grid")]);
        assert!(!cues.iter().any(|c| c.beat == 51.0 && matches!(c.kind, CueKind::Scene(_))));

        let mut cues = vec![scene(16.0, "levels"), Cue {
            clip: 0, beat: 14.0, beats: 5.5,
            kind: CueKind::Text(crate::text::TextSpec { text: "HI".into(), ..Default::default() }),
        }];
        clear_for_text(&a, &mut cues, &mut vec![]);
        assert_eq!(cues[0].beat, 24.0);
    }

    #[test]
    fn plan_cuts_fills_and_text_seq() {
        let scenes: Vec<String> = ["aurora", "rave_hall", "tunnel", "levels", "void"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let mut a = analysis();
        // Fills at the end of block 3 (into the drop) and inside block 5.
        a.fills = vec![15, 21];
        let text = r#"{"plan":[
          {"block":0,"scene":"aurora"},
          {"block":1,"scene":"levels","cuts":[{"beat":8,"scene":"rave_hall"},{"beat":0,"scene":"aurora"},{"beat":99,"scene":"aurora"}]},
          {"block":2,"scene":"aurora"},
          {"block":3,"scene":"levels"},
          {"block":4,"scene":"rave_hall","text":{"text":"HOUSE ARREST NOW","seq":"beat","fx":"shake","size":1.8}},
          {"block":5,"scene":"tunnel","fill":"strobe"},
          {"block":6,"scene":"aurora","text":{"text":"FREE","at":6,"fx":"bounce"}},
          {"block":7,"scene":"levels"}
        ]}"#;
        let (cues, _) = parse_response(text, &[clip()], &[a], &scenes, &[], &[]).unwrap();
        let at = |b: f64| cues.iter().filter(move |c| c.beat == b);
        // One valid in-block cut at beat 4+8; offsets 0 and 99 are rejected.
        assert!(at(24.0).any(|c| matches!(&c.kind, CueKind::Scene(n) if n == "rave_hall")));
        assert_eq!(
            cues.iter().filter(|c| matches!(&c.kind, CueKind::Scene(_)) && c.beat > 16.0 && c.beat < 32.0).count(),
            1
        );
        // The fill into the drop (bar 15) defaults to a short chop.
        for b in [62.0, 62.5, 63.0, 63.5] {
            assert!(at(b).any(|c| matches!(c.kind, CueKind::Scene(_)) && c.beats == 0.5));
        }
        assert!(!cues.iter().any(|c| matches!(c.kind, CueKind::Strobe(true))));
        // The strobe asked for on the tunnel scene (bar 21) becomes a stutter.
        assert!(!cues.iter().any(|c| matches!(c.kind, CueKind::Strobe(true)) && c.beat >= 84.0 && c.beat < 88.0));
        assert!(at(86.0).any(|c| matches!(c.kind, CueKind::Scene(_))));
        // A word per beat from the drop, the last word holding to block end.
        let words: Vec<(f64, f64, String)> = cues
            .iter()
            .filter_map(|c| match &c.kind {
                CueKind::Text(s) if c.beat >= 64.0 && c.beat < 80.0 => Some((c.beat, c.beats, s.text.clone())),
                _ => None,
            })
            .collect();
        assert_eq!(
            words,
            vec![
                (64.0, 1.0, "HOUSE".to_string()),
                (65.0, 1.0, "ARREST".to_string()),
                (66.0, 14.0, "NOW".to_string()),
            ]
        );
        // "at" lands a word mid-block.
        assert!(at(102.0).any(|c| matches!(&c.kind, CueKind::Text(s) if s.text == "FREE" && s.fx == crate::text::TextFx::Bounce)));
    }

    #[test]
    fn an_editor_phrase_shift_survives_a_flat_section() {
        let flat = |marks: &[usize]| finish_analysis(
            0, "x", 120.0, 92.0, vec![0.7; 23], vec![0.5; 23],
            vec![0.0; 23], vec![0.0; 23], vec![0.0; 23], &[], marks,
        );
        let a = flat(&[0, 11]);
        let starts: Vec<_> = a.blocks.iter().map(|b| b.1).collect();
        assert_eq!(starts, [0, 4, 8, 11, 15, 19]);
        assert!(a.cut_offsets(2).is_empty());
        assert_eq!(flat(&[]).phrase_marks, [0]);
    }

    #[test]
    fn blocks_restart_on_drops() {
        // A 1-bar pickup before the music: the drop at bar 17 must start a
        // block, not sit in the middle of one.
        let mut energy = vec![0.2f32; 40];
        for e in energy.iter_mut().skip(17) {
            *e = 0.9;
        }
        let a = finish_analysis(0, "x", 120.0, 160.0, energy, vec![0.5; 40], vec![0.0; 40], vec![0.0; 40], vec![0.0; 40], &[], &[]);
        assert!(a.drops.contains(&17), "drops {:?}", a.drops);
        assert!(a.blocks.iter().any(|(_, s, _)| *s == 17), "blocks {:?}", a.blocks);
        // No block shorter than 2 bars.
        assert!(a.blocks.iter().all(|(_, s, e)| e - s + 1 >= 2));
    }

    #[test]
    fn title_and_blurb() {
        assert_eq!(title_of("Calvin Harris - Free (Extended Mix)"), "FREE");
        assert_eq!(title_of("03. Take Me Away"), "TAKE ME AWAY");
        let src = "// @heavy — raymarched. A gyroid sculpture turning in space: an endless\n// porous lattice. More.\n\nfn x() {}";
        assert_eq!(scene_blurb(src), "A gyroid sculpture turning in space: an endless porous lattice.");
        let src = "// @heavy — raymarched; only in rotation when the GPU tier allows.\n// Fly through a curving tunnel of boxes. Two looks.\n";
        assert_eq!(scene_blurb(src), "Fly through a curving tunnel of boxes.");
        let src = "// @heavy — Synesthesia-style abstract. @bloom 0.8 @tonemap agx\n// Looking up into volumetric aurora curtains: layered sheets of light.\n";
        assert_eq!(scene_blurb(src), "Looking up into volumetric aurora curtains: layered sheets of light.");
        let src = "// @heavy — raymarched neon city canyon: a street through an endless block\n// grid. More.\n";
        assert_eq!(scene_blurb(src), "Neon city canyon: a street through an endless block grid.");
    }
}
