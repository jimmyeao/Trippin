//! Lyrics for timeline songs: where the words come from, and when they're
//! sung in *this* file.
//!
//! Sources, in order:
//! 1. The file's own tags (`lofty`: ID3 USLT, Vorbis/FLAC `LYRICS`, MP4
//!    `©lyr`). Plain text, or LRC when the tagger stored timestamps.
//! 2. LRCLIB (lrclib.net, free, no key; only artist, title, album and
//!    length are sent), when `Settings::lyrics_online` is on. Its
//!    `lyricsfile` carries per-word timings for many tracks; otherwise
//!    `syncedLyrics` (LRC, per line); otherwise plain text (no timing).
//!
//! Answers (found or not) are cached per track in `<data dir>/lyrics`, so a
//! show rebuild never asks twice; a miss is retried after a week.
//!
//! LRC times are for the released recording. A club mix or DJ edit with a
//! longer intro puts every line later in the file, so `align` slides the
//! lyrics against the file's own vocal envelope (`ai::vocal_curve`) and
//! keeps the offset only when the fit is clearly better than none.
//!
//! Words without their own times are spread over their line by syllables
//! (`fill_words`): close enough to land a word near its beat.

use anyhow::{Result, anyhow};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// One sung word: its text and when it starts (seconds in the file).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Word {
    pub text: String,
    pub t: f64,
    /// The time came from the source (true) or was estimated (false).
    #[serde(default)]
    pub timed: bool,
}

/// One lyric line: when it's sung (seconds in the file) and its words.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub t0: f64,
    pub t1: f64,
    pub text: String,
    pub words: Vec<Word>,
}

/// The lyrics of one track, placed on its file.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Lyrics {
    /// Where they came from and how finely timed: "tags (lines)",
    /// "tags (text)", "lrclib (words)", "lrclib (lines)", "lrclib (text)".
    pub source: String,
    /// Lines with times (empty when only plain text is known).
    pub lines: Vec<Line>,
    /// The words as text, for the AI's reading of mood and themes even
    /// when nothing is timed.
    pub plain: String,
    /// The source says it's an instrumental.
    pub instrumental: bool,
    /// Seconds added to the source's times to fit this file (`align`).
    pub offset_s: f64,
    /// How far the chosen offset's score stands out from all the others
    /// (standard deviations over their median; `align`).
    pub fit: f32,
    /// The times fit this file: the source matched its length, or `align`
    /// found a clear offset. False: the words are for meaning only (a remix
    /// or edit that couldn't be placed) until the user lines them up.
    pub placed: bool,
    /// The source's times are for this very cut (same length, or the
    /// file's own tags), so they needed no slide.
    #[serde(default)]
    pub fits_file: bool,
}

impl Lyrics {
    pub fn timed(&self) -> bool {
        !self.lines.is_empty()
    }

    /// Placed by Trippin and saved into the song's tags.
    pub fn saved(&self) -> bool {
        self.source == "saved in the song"
    }
}

/// What a file says about itself.
#[derive(Clone, Debug, Default)]
pub struct TrackMeta {
    pub artist: String,
    pub title: String,
    pub album: String,
    pub duration: f64,
    /// Lyrics stored in the tags, if any.
    pub tag_lyrics: Option<String>,
}

/// Artist, title, album, length and any lyrics from the tags; artist and
/// title fall back to an "Artist - Title" file name.
pub fn track_meta(path: &Path) -> TrackMeta {
    use lofty::file::{AudioFile, TaggedFileExt};
    use lofty::tag::{Accessor, ItemKey};
    let mut m = TrackMeta::default();
    if let Ok(tf) = lofty::read_from_path(path) {
        m.duration = tf.properties().duration().as_secs_f64();
        if let Some(tag) = tf.primary_tag().or_else(|| tf.first_tag()) {
            m.artist = tag.artist().map(|s| s.to_string()).unwrap_or_default();
            m.title = tag.title().map(|s| s.to_string()).unwrap_or_default();
            m.album = tag.album().map(|s| s.to_string()).unwrap_or_default();
            // Trippin's own saved lyrics win over any others in the tag.
            let all: Vec<&str> = tag.get_strings(&ItemKey::Lyrics).filter(|s| !s.trim().is_empty()).collect();
            m.tag_lyrics = all
                .iter()
                .find(|s| s.trim_start().starts_with(SAVED_MARK))
                .or(all.first())
                .map(|s| s.to_string());
        }
    }
    if m.artist.is_empty() || m.title.is_empty() {
        let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        // "03 Artist - Title (Extended Mix)" -> artist, title.
        let stem = stem.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ' ' || c == '-');
        if let Some((a, t)) = stem.split_once(" - ") {
            if m.artist.is_empty() {
                m.artist = a.trim().to_string();
            }
            if m.title.is_empty() {
                m.title = t.trim().to_string();
            }
        }
    }
    m
}

/// A title as databases know it: mix names and features dropped
/// ("One More Time (Extended Mix) [feat. X]" -> "One More Time").
pub fn base_title(t: &str) -> String {
    let t = t.split(['(', '[']).next().unwrap_or(t);
    let lower = t.to_lowercase();
    let cut = [" feat.", " feat ", " ft.", " ft "]
        .iter()
        .filter_map(|k| lower.find(k))
        .min()
        .unwrap_or(t.len());
    t[..cut].trim().to_string()
}

// ---- parsing ---------------------------------------------------------------

/// `mm:ss.xx` (or `mm:ss`, `h:mm:ss.xx`) -> seconds.
fn stamp(s: &str) -> Option<f64> {
    let mut secs = 0.0;
    for part in s.trim().split(':') {
        secs = secs * 60.0 + part.trim().parse::<f64>().ok()?;
    }
    Some(secs)
}

/// LRC: `[mm:ss.xx]` line tags (several per line repeat it), with optional
/// enhanced `<mm:ss.xx>` word tags. Metadata tags (`[ar:..]`) and empty
/// lines are skipped; a line ends where the next begins (at most 8 s).
pub fn parse_lrc(text: &str) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::new();
    let mut offset = 0.0;
    for raw in text.lines() {
        let mut rest = raw.trim();
        let mut times = Vec::new();
        while let Some(r) = rest.strip_prefix('[') {
            let Some(end) = r.find(']') else { break };
            let tag = &r[..end];
            if let Some(o) = tag.strip_prefix("offset:") {
                // LRC offset is in ms, positive = lyrics earlier.
                offset = -o.trim().parse::<f64>().unwrap_or(0.0) / 1000.0;
            } else if let Some(t) = stamp(tag) {
                times.push(t);
            }
            rest = r[end + 1..].trim_start();
        }
        if times.is_empty() {
            continue;
        }
        // Enhanced LRC word tags.
        let mut words = Vec::new();
        let mut plain = String::new();
        if rest.contains('<') {
            let mut s = rest;
            while let Some(i) = s.find('<') {
                let before = &s[..i];
                if !before.trim().is_empty() {
                    if let Some(w) = words.last_mut() {
                        let w: &mut Word = w;
                        w.text.push_str(before);
                    }
                }
                plain.push_str(before);
                let Some(j) = s[i..].find('>') else { break };
                let t = stamp(&s[i + 1..i + j]);
                s = &s[i + j + 1..];
                let next = s.find('<').unwrap_or(s.len());
                let w = &s[..next];
                if let (Some(t), false) = (t, w.trim().is_empty()) {
                    words.push(Word { text: w.trim().to_string(), t, timed: true });
                }
                plain.push_str(w);
                s = &s[next..];
            }
        } else {
            plain = rest.to_string();
        }
        let text = plain.split_whitespace().collect::<Vec<_>>().join(" ");
        for t in times {
            out.push(Line {
                t0: t + offset,
                t1: t + offset,
                text: text.clone(),
                words: words.iter().map(|w| Word { t: w.t + offset, ..w.clone() }).collect(),
            });
        }
    }
    out.sort_by(|a, b| a.t0.total_cmp(&b.t0));
    // A line lasts until the next starts; blank lines were pauses.
    for i in 0..out.len() {
        let next = out.get(i + 1).map_or(out[i].t0 + 4.0, |n| n.t0);
        out[i].t1 = next.min(out[i].t0 + 8.0);
    }
    out.retain(|l| !l.text.is_empty());
    out
}

/// LRCLIB's `lyricsfile` (YAML: `lines:` of `text`, `start_ms`, `end_ms`,
/// `words:` of `text`, `start_ms`). A tiny reader for exactly that shape,
/// so the app needs no YAML crate.
pub fn parse_lyricsfile(text: &str) -> Vec<Line> {
    fn val(s: &str) -> String {
        let s = s.trim();
        if let Some(q) = s.strip_prefix('\'').and_then(|q| q.strip_suffix('\'')) {
            return q.replace("''", "'");
        }
        if let Some(q) = s.strip_prefix('"').and_then(|q| q.strip_suffix('"')) {
            return q.replace("\\\"", "\"");
        }
        s.to_string()
    }
    fn apply_line(l: &mut Line, key: &str, v: &str) {
        match key {
            "text" => l.text = val(v),
            "start_ms" => l.t0 = val(v).parse::<f64>().unwrap_or(0.0) / 1000.0,
            "end_ms" => l.t1 = val(v).parse::<f64>().unwrap_or(0.0) / 1000.0,
            _ => {}
        }
    }
    fn apply_word(w: &mut Word, key: &str, v: &str) {
        match key {
            "text" => w.text = val(v).trim().to_string(),
            "start_ms" => w.t = val(v).parse::<f64>().unwrap_or(0.0) / 1000.0,
            _ => {}
        }
    }
    let mut out: Vec<Line> = Vec::new();
    let mut in_lines = false;
    let mut in_words = false;
    // The indent of the line items and of the word items (whatever the
    // emitter chose).
    let mut line_ind: Option<usize> = None;
    let mut word_ind: Option<usize> = None;
    for raw in text.lines() {
        let indent = raw.len() - raw.trim_start().len();
        let l = raw.trim();
        if l.is_empty() {
            continue;
        }
        let is_item = l.starts_with("- ");
        if indent == 0 && !is_item {
            // A top-level key: only `lines:` is ours.
            in_lines = l == "lines:";
            in_words = false;
            line_ind = None;
            continue;
        }
        if !in_lines {
            continue;
        }
        let body = if is_item { &l[2..] } else { l };
        let Some((key, v)) = body.split_once(':') else { continue };
        let key = key.trim();
        if is_item && line_ind.is_none_or(|li| li == indent) {
            line_ind = Some(indent);
            in_words = false;
            word_ind = None;
            out.push(Line { t0: 0.0, t1: 0.0, text: String::new(), words: Vec::new() });
            apply_line(out.last_mut().unwrap(), key, v);
            continue;
        }
        let Some(line) = out.last_mut() else { continue };
        if is_item && in_words {
            word_ind = Some(indent);
            let mut w = Word { text: String::new(), t: line.t0, timed: true };
            apply_word(&mut w, key, v);
            line.words.push(w);
            continue;
        }
        if in_words && word_ind.is_some_and(|wi| indent > wi) {
            if let Some(w) = line.words.last_mut() {
                apply_word(w, key, v);
            }
            continue;
        }
        if key == "words" {
            in_words = true;
            continue;
        }
        apply_line(line, key, v);
    }
    out.retain(|l| !l.text.trim().is_empty());
    for l in &mut out {
        l.words.retain(|w| !w.text.is_empty());
        if l.t1 <= l.t0 {
            l.t1 = l.words.last().map_or(l.t0 + 2.0, |w| w.t + 0.5);
        }
    }
    out.sort_by(|a, b| a.t0.total_cmp(&b.t0));
    out
}

/// Rough syllable count (vowel groups), at least one.
fn syllables(w: &str) -> usize {
    let w = w.to_lowercase();
    let mut n = 0;
    let mut prev = false;
    for c in w.chars() {
        let v = "aeiouy".contains(c);
        if v && !prev {
            n += 1;
        }
        prev = v;
    }
    if w.ends_with('e') && n > 1 {
        n -= 1;
    }
    n.max(1)
}

/// Lines without word times get them spread over the line by syllables,
/// sung over at most ~0.32 s a syllable from the line's start (a line held
/// to the next one's start shouldn't stretch its words over a long pause).
pub fn fill_words(lines: &mut [Line]) {
    for l in lines {
        if !l.words.is_empty() {
            continue;
        }
        let ws: Vec<&str> = l.text.split_whitespace().collect();
        let syl: Vec<usize> = ws.iter().map(|w| syllables(w)).collect();
        let total: usize = syl.iter().sum::<usize>().max(1);
        let span = (l.t1 - l.t0).min(total as f64 * 0.32 + 0.2).max(0.1);
        let mut acc = 0usize;
        for (w, s) in ws.iter().zip(&syl) {
            l.words.push(Word { text: w.to_string(), t: l.t0 + span * acc as f64 / total as f64, timed: false });
            acc += s;
        }
    }
}

// ---- LRCLIB ----------------------------------------------------------------

/// The parts of an LRCLIB record we use.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Found {
    #[serde(default)]
    pub plain: String,
    #[serde(default)]
    pub synced: String,
    #[serde(default)]
    pub lyricsfile: String,
    #[serde(default)]
    pub instrumental: bool,
    #[serde(default)]
    pub duration: f64,
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .tls_config(crate::config::tls())
        // No user details: the app's name and version only.
        .user_agent(concat!("Trippin/", env!("CARGO_PKG_VERSION")))
        .http_status_as_error(false)
        .build()
        .new_agent()
}

fn found_of(v: &serde_json::Value) -> Found {
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    Found {
        plain: s("plainLyrics"),
        synced: s("syncedLyrics"),
        lyricsfile: s("lyricsfile"),
        instrumental: v["instrumental"].as_bool().unwrap_or(false),
        duration: v["duration"].as_f64().unwrap_or(0.0),
    }
}

/// Look a track up: the exact record for this length first, then a search
/// (the nearest length wins, preferring synced lyrics). Ok(None) = not
/// found; Err = the network failed (not cached, so it's retried).
pub fn lrclib(artist: &str, title: &str, album: &str, duration: f64) -> Result<Option<Found>> {
    let a = agent();
    let title = base_title(title);
    let mut req = a
        .get("https://lrclib.net/api/get")
        .query("artist_name", artist)
        .query("track_name", &title);
    if !album.is_empty() {
        req = req.query("album_name", album);
    }
    if duration > 0.0 {
        req = req.query("duration", format!("{}", duration.round() as i64));
    }
    let mut r = req.call().map_err(|e| anyhow!("lrclib: {e}"))?;
    if r.status() == 200 {
        let v: serde_json::Value = r.body_mut().read_json()?;
        return Ok(Some(found_of(&v)));
    }
    let mut r = a
        .get("https://lrclib.net/api/search")
        .query("artist_name", artist)
        .query("track_name", &title)
        .call()
        .map_err(|e| anyhow!("lrclib search: {e}"))?;
    if r.status() != 200 {
        return Ok(None);
    }
    let v: serde_json::Value = r.body_mut().read_json()?;
    let best = v.as_array().and_then(|arr| {
        arr.iter()
            .map(found_of)
            .filter(|f| !f.plain.is_empty() || f.instrumental)
            .min_by(|x, y| {
                let k = |f: &Found| {
                    let d = if duration > 0.0 { (f.duration - duration).abs() } else { 0.0 };
                    d + if f.synced.is_empty() { 30.0 } else { 0.0 } + if f.lyricsfile.is_empty() { 5.0 } else { 0.0 }
                };
                k(x).total_cmp(&k(y))
            })
    });
    Ok(best)
}

// ---- cache -----------------------------------------------------------------

#[derive(Serialize, Deserialize)]
struct CacheEntry {
    /// Unix seconds of the lookup.
    at: u64,
    found: Option<Found>,
}

fn cache_dir() -> PathBuf {
    crate::config::data_dir().join("lyrics")
}

fn cache_key(artist: &str, title: &str, duration: f64) -> String {
    let s = format!("{}|{}|{}", artist.to_lowercase(), base_title(title).to_lowercase(), duration.round() as i64);
    let h = s.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    format!("{h:016x}")
}

fn now_s() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// LRCLIB through the cache: a hit is kept for good, a miss for a week.
pub fn lrclib_cached(artist: &str, title: &str, album: &str, duration: f64) -> Result<Option<Found>> {
    let path = cache_dir().join(format!("{}.json", cache_key(artist, title, duration)));
    if let Some(e) = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice::<CacheEntry>(&b).ok()) {
        if e.found.is_some() || now_s().saturating_sub(e.at) < 7 * 86400 {
            return Ok(e.found);
        }
    }
    let found = lrclib(artist, title, album, duration)?;
    let _ = std::fs::create_dir_all(cache_dir());
    let e = CacheEntry { at: now_s(), found: found.clone() };
    if let Ok(b) = serde_json::to_vec_pretty(&e) {
        let _ = std::fs::write(&path, b);
    }
    Ok(found)
}

// ---- alignment ---------------------------------------------------------------

/// Slide the lines along the file's vocal envelope (`env`, `fps` values a
/// second, roughly 0..1) to fit a file whose length differs from the
/// source's (an extended mix's longer intro moves vocals later; a radio
/// edit cuts it). Tried over -30..+240 s. The score is the mean vocal
/// inside sung lines minus outside them. Returns (offset, prominence,
/// placed): the best offset is trusted only when it stands well clear of
/// every other offset (prominence = (best - median) / spread > 4). The
/// heuristic vocal envelope mostly hears exposed vocals (breakdowns) and
/// is fooled by synth leads, so a weak, flat score curve means "unknown",
/// not "offset 0".
pub fn align(lines: &[Line], env: &[f32], fps: f64) -> (f64, f32, bool) {
    if lines.is_empty() || env.len() < 16 || fps <= 0.0 {
        return (0.0, 0.0, false);
    }
    // Only shifts that keep every line inside the file.
    let first = lines.iter().map(|l| l.t0).fold(f64::MAX, f64::min);
    let last = lines.iter().map(|l| l.t1).fold(0.0f64, f64::max);
    let file_s = env.len() as f64 / fps;
    let lo = -(30.0f64.min(first.max(0.0)));
    let hi = 240.0f64.min(file_s - last.min(file_s));
    align_in(lines, env, fps, lo, hi, false, 1.0)
}

/// `align` for audio heard live (`livelyrics.rs`): the envelope starts
/// when the track came on and ends now, so what lies outside it is
/// unknown, not silence. Shifts in `lo_s..=hi_s`; at least `min_sung_s`
/// of sung lines must fall inside the envelope.
pub fn align_live(lines: &[Line], env: &[f32], fps: f64, lo_s: f64, hi_s: f64, min_sung_s: f64) -> (f64, f32, bool) {
    if lines.is_empty() || env.len() < 16 || fps <= 0.0 {
        return (0.0, 0.0, false);
    }
    align_in(lines, env, fps, lo_s, hi_s, true, min_sung_s)
}

fn align_in(lines: &[Line], env: &[f32], fps: f64, lo_s: f64, hi_s: f64, open: bool, min_sung_s: f64) -> (f64, f32, bool) {
    // 10 values a second is plenty for a line-level fit.
    let step = (fps / 10.0).max(1.0) as usize;
    let e: Vec<f32> = env.chunks(step).map(|c| c.iter().sum::<f32>() / c.len() as f32).collect();
    let efps = fps / step as f64;
    let n = e.len();
    let mean = e.iter().sum::<f32>() / n as f32;
    // The envelope's own range (p10..p90): a fit must be a real share of it.
    let range = {
        let mut v = e.clone();
        v.sort_by(f32::total_cmp);
        (v[n * 9 / 10] - v[n / 10]).max(1e-6)
    };
    // Sung frames at offset 0 (line spans, capped at 6 s each).
    let last = lines.iter().map(|l| l.t1).fold(0.0f64, f64::max);
    let len = ((last + 1.0) * efps) as usize + 1;
    let mut sung = vec![false; len];
    for l in lines {
        let a = (l.t0 * efps).max(0.0) as usize;
        let b = ((l.t1.min(l.t0 + 6.0)) * efps) as usize;
        for s in sung.iter_mut().take(b.min(len)).skip(a) {
            *s = true;
        }
    }
    let score = |shift: i64| -> Option<f32> {
        let (mut sin, mut nin, mut sout, mut nout) = (0.0f32, 0usize, 0.0f32, 0usize);
        for (i, &s) in sung.iter().enumerate() {
            let j = i as i64 + shift;
            // A sung frame off either end of the file is silence (shifting
            // lines out of the song must cost); an unsung one doesn't count.
            let off = j < 0 || j >= n as i64;
            if off && (!s || open) {
                continue;
            }
            let v = if off { -mean } else { e[j as usize] - mean };
            if s {
                sin += v;
                nin += 1;
            } else {
                sout += v;
                nout += 1;
            }
        }
        (nin as f64 >= (min_sung_s * efps).max(10.0)).then(|| sin / nin as f32 - if nout > 0 { sout / nout as f32 } else { 0.0 })
    };
    let debug = std::env::var_os("TRIPPIN_LYRICS_DEBUG").is_some();
    let lo = (lo_s * efps).round() as i64;
    let hi = (hi_s * efps).round() as i64;
    let mut all: Vec<(i64, f32)> = (lo..=hi).filter_map(|k| score(k).map(|s| (k, s))).collect();
    if all.len() < 20 {
        return (0.0, 0.0, false);
    }
    let &(best, bs) = all.iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
    // The spread of the scores away from the peak (beyond +-2 s of it, so
    // the peak's own shoulders don't count as competition).
    let near = (2.0 * efps) as i64;
    all.retain(|&(k, _)| (k - best).abs() > near);
    let mut v: Vec<f32> = all.iter().map(|x| x.1).collect();
    v.sort_by(f32::total_cmp);
    let med = v[v.len() / 2];
    let mad = {
        let mut d: Vec<f32> = v.iter().map(|x| (x - med).abs()).collect();
        d.sort_by(f32::total_cmp);
        (d[d.len() / 2] * 1.4826).max(0.02 * range)
    };
    // The best rival: another local peak (highest within +-1 s), not a
    // point on the winning peak's own slope.
    let w = efps.max(1.0) as usize;
    let runner = all
        .iter()
        .enumerate()
        .filter(|&(i, &(_, s))| {
            let a = i.saturating_sub(w);
            let b = (i + w + 1).min(all.len());
            all[a..b].iter().all(|x| x.1 <= s)
        })
        .map(|(_, x)| x.1)
        .fold(med, f32::max);
    let prom = (bs - med) / mad;
    // Clear of the median AND of the best competitor elsewhere.
    // Clear of the median and the best rival peak, and a real vocal
    // contrast (not a sliver of an even envelope).
    let placed = prom > 3.0 && (bs - runner) / mad > 0.4 && bs > 0.2 * range;
    if debug {
        eprintln!(
            "align: best {:+.1} s score {bs:.4}, median {med:.4}, spread {mad:.4}, runner-up {runner:.4}, prominence {prom:.1} -> {}",
            best as f64 / efps,
            if placed { "placed" } else { "not placed" }
        );
    }
    (best as f64 / efps, prom, placed)
}

/// Fine timing. Synced lyrics' line stamps often come before the singing
/// (LRCLIB lines measured 0.45-1.45 s early on four of the owner's tracks),
/// so words put up on them showed a second early. The shift (-1..+2 s) that
/// puts the most vocal *rise* on the line starts; None when under 6 lines
/// are heard or no shift stands out. `env` time = lyric time + `base`, and
/// only lines starting after `from_s` (env time) count.
pub fn refine(lines: &[Line], env: &[f32], fps: f64, base: f64, from_s: f64) -> Option<f64> {
    if fps <= 0.0 {
        return None;
    }
    let len_s = env.len() as f64 / fps;
    let starts: Vec<f64> = lines
        .iter()
        .map(|l| l.t0 + base)
        .filter(|&t| t >= from_s + 1.0 && t + 2.5 < len_s)
        .collect();
    if starts.len() < 6 {
        return None;
    }
    let at = |t: f64| env.get((t * fps).round().max(0.0) as usize).copied().unwrap_or(0.0) as f64;
    // The eased curve's rise just after t: a step in the singing at t
    // scores most at t.
    let rise = |t: f64| at(t + 0.2) - at(t);
    let score = |d: f64| starts.iter().map(|&t| rise(t + d)).sum::<f64>() / starts.len() as f64;
    let raw: Vec<(f64, f64)> = (-20..=40).map(|k| k as f64 * 0.05).map(|d| (d, score(d))).collect();
    // Eased over +-0.1 s so one lucky frame doesn't win.
    let sm: Vec<(f64, f64)> = (0..raw.len())
        .map(|i| {
            let (lo, hi) = (i.saturating_sub(2), (i + 2).min(raw.len() - 1));
            (raw[i].0, raw[lo..=hi].iter().map(|x| x.1).sum::<f64>() / (hi - lo + 1) as f64)
        })
        .collect();
    let (d, best) = sm.iter().copied().max_by(|a, b| a.1.total_cmp(&b.1))?;
    let zero = sm.iter().find(|x| x.0.abs() < 1e-9).map_or(0.0, |x| x.1);
    (best > 0.0 && best - zero.max(0.0) > 0.25 * best).then_some(d)
}

/// `refine` applied: every line and word moved by the shift it finds.
pub fn refine_lines(lines: &mut [Line], env: &[f32], fps: f64) -> f64 {
    let d = refine(lines, env, fps, 0.0, 0.0).unwrap_or(0.0);
    for l in lines.iter_mut() {
        l.t0 += d;
        l.t1 += d;
        for w in &mut l.words {
            w.t += d;
        }
    }
    d
}

// ---- putting it together -------------------------------------------------------

/// The lyrics of the song at `path`, placed on it: tags first, then LRCLIB
/// (when `online`), aligned to the file's vocals (`env`/`fps` from
/// `ai::vocal_curve`), then by ear when that's on (`whisper.rs`). None:
/// none found.
pub fn for_song(path: &Path, env: &[f32], fps: f64, online: bool) -> Result<Option<Lyrics>> {
    for_song_opts(path, env, fps, online, crate::whisper::enabled())
}

/// `for_song`, choosing whether to listen (`by_ear`): the editor shows the
/// lyrics first without, then again once the song has been heard.
pub fn for_song_opts(path: &Path, env: &[f32], fps: f64, online: bool, by_ear: bool) -> Result<Option<Lyrics>> {
    let base = for_song_base(path, env, fps, online)?;
    if !by_ear || base.as_ref().is_some_and(|l| l.instrumental || l.saved()) {
        return Ok(base);
    }
    let Some(ear) = crate::whisper::heard(path) else {
        return Ok(base);
    };
    Ok(with_ear(base, &ear))
}

fn for_song_base(path: &Path, env: &[f32], fps: f64, online: bool) -> Result<Option<Lyrics>> {
    let meta = track_meta(path);
    let mut ly = Lyrics::default();
    let mut src_len = 0.0;
    // The tags first. Timed (LRC) tag lyrics win outright; plain ones are
    // kept as the fallback while LRCLIB is asked for times.
    let tag_lines = meta.tag_lyrics.as_deref().map(parse_lrc).unwrap_or_default();
    if !tag_lines.is_empty() && meta.tag_lyrics.as_deref().is_some_and(|t| t.trim_start().starts_with(SAVED_MARK)) {
        // Placed and saved by Trippin: as they are.
        ly.source = "saved in the song".into();
        ly.plain = tag_lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("
");
        ly.lines = tag_lines;
        ly.placed = true;
        ly.fits_file = true;
        return Ok(Some(ly));
    }
    if !tag_lines.is_empty() {
        ly.source = "tags (lines)".into();
        ly.plain = tag_lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("
");
        ly.lines = tag_lines;
        src_len = meta.duration;
    } else {
        let found = if online && !meta.artist.is_empty() && !meta.title.is_empty() {
            match lrclib_cached(&meta.artist, &meta.title, &meta.album, meta.duration) {
                Ok(f) => f,
                // Offline: the tags' text is still worth having.
                Err(e) if meta.tag_lyrics.is_some() => {
                    eprintln!("lyrics: {e:#}");
                    None
                }
                Err(e) => return Err(e),
            }
        } else {
            None
        };
        match (found, &meta.tag_lyrics) {
            (Some(f), _) if !f.synced.is_empty() || !f.lyricsfile.is_empty() || meta.tag_lyrics.is_none() => {
                ly.instrumental = f.instrumental;
                ly.plain = f.plain.clone();
                src_len = f.duration;
                let lf = parse_lyricsfile(&f.lyricsfile);
                ly.lines = if !lf.is_empty() { lf } else { parse_lrc(&f.synced) };
                let words = ly.lines.iter().any(|l| l.words.iter().any(|w| w.timed));
                ly.source = match (ly.lines.is_empty(), words) {
                    (true, _) => "lrclib (text)",
                    (false, true) => "lrclib (words)",
                    (false, false) => "lrclib (lines)",
                }
                .into();
                if ly.plain.is_empty() {
                    if let Some(t) = &meta.tag_lyrics {
                        ly.plain = t.clone();
                    }
                }
            }
            (_, Some(t)) => {
                ly.source = "tags (text)".into();
                ly.plain = t.clone();
            }
            (Some(f), None) => {
                ly.source = "lrclib (text)".into();
                ly.plain = f.plain;
                ly.instrumental = f.instrumental;
            }
            (None, None) => {}
        }
    }
    if ly.timed() {
        // Synced to this very length (LRCLIB matches the length we send, and
        // tag lyrics belong to their file): the times stand as they are.
        let same = src_len > 0.0 && (src_len - meta.duration).abs() < 3.0;
        ly.fits_file = same;
        let (off, fit, placed) = if same { (0.0, 0.0, true) } else { align(&ly.lines, env, fps) };
        ly.placed = placed;
        let off = if placed { off } else { 0.0 };
        ly.fit = fit;
        for l in &mut ly.lines {
            l.t0 += off;
            l.t1 += off;
            for w in &mut l.words {
                w.t += off;
            }
        }
        // Then onto the singing itself (the stamps run early), only once
        // the lyrics sit on this file.
        let fine = if placed { refine_lines(&mut ly.lines, env, fps) } else { 0.0 };
        ly.offset_s = off + fine;
        fill_words(&mut ly.lines);
    }
    let any = ly.timed() || !ly.plain.trim().is_empty() || ly.instrumental;
    Ok(any.then_some(ly))
}

// ---- by ear (whisper.rs) ---------------------------------------------------

/// How the lyrics matched what was heard: lines heard (half their words or
/// more, in order), of how many, and the median shift of the heard lines.
#[derive(Clone, Copy, Debug, Default)]
pub struct EarFit {
    pub heard: usize,
    pub lines: usize,
    pub median_abs: f64,
}

fn ear_norm(w: &str) -> String {
    w.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

fn ear_tokens(s: &str) -> Vec<String> {
    s.split(|c: char| c.is_whitespace() || matches!(c, '-' | '\u{2013}' | '/'))
        .map(ear_norm)
        .filter(|w| !w.is_empty())
        .collect()
}

/// For each of `a`, the `b` it matches in a longest common subsequence
/// (words matched in order; repeats and gaps on either side allowed).
fn lcs(a: &[String], b: &[String]) -> Vec<Option<usize>> {
    let (n, m) = (a.len(), b.len());
    let w = m + 1;
    let mut dp = vec![0u16; (n + 1) * w];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i * w + j] = if a[i] == b[j] { dp[(i + 1) * w + j + 1] + 1 } else { dp[(i + 1) * w + j].max(dp[i * w + j + 1]) };
        }
    }
    let mut out = vec![None; n];
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if a[i] == b[j] {
            out[i] = Some(j);
            i += 1;
            j += 1;
        } else if dp[(i + 1) * w + j] >= dp[i * w + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

/// Each line put where it's heard sung. A heard line moves so its first
/// heard word lands on the singing, and its heard words take the times they
/// were heard at; a line not heard (Whisper missed it, or this mix cuts it)
/// moves with the heard line before it (the next one at the start), or is
/// dropped when `keep_unheard` is off or it would crowd a heard line. On a
/// remix that repeats or drops sections, that is a slide per section rather
/// than one slide for the whole song.
pub fn place_by_ear(lines: &[Line], heard: &[crate::whisper::Heard], keep_unheard: bool) -> (Vec<Line>, EarFit) {
    let (kept, fit) = place_by_ear_marked(lines, heard, keep_unheard);
    (kept.into_iter().map(|(_, _, l)| l).collect(), fit)
}

/// `place_by_ear`, each line with its index in `lines` and whether it was heard.
fn place_by_ear_marked(lines: &[Line], heard: &[crate::whisper::Heard], keep_unheard: bool) -> (Vec<(usize, bool, Line)>, EarFit) {
    let mut a = Vec::new();
    let mut a_own: Vec<(usize, usize)> = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        if l.words.is_empty() {
            for t in ear_tokens(&l.text) {
                a.push(t);
                a_own.push((i, usize::MAX));
            }
        } else {
            for (k, w) in l.words.iter().enumerate() {
                for t in ear_tokens(&w.text) {
                    a.push(t);
                    a_own.push((i, k));
                }
            }
        }
    }
    let mut b = Vec::new();
    let mut b_own = Vec::new();
    for (j, h) in heard.iter().enumerate() {
        for t in ear_tokens(&h.text) {
            b.push(t);
            b_own.push(j);
        }
    }
    let hits = lcs(&a, &b);
    // Per line: tokens, tokens heard, and each word's first heard word.
    let mut tokens = vec![0usize; lines.len()];
    let mut got = vec![0usize; lines.len()];
    let mut word_hit: Vec<Vec<Option<usize>>> = lines.iter().map(|l| vec![None; l.words.len()]).collect();
    let mut pairs: Vec<Vec<(usize, usize)>> = vec![Vec::new(); lines.len()];
    for (x, &(i, k)) in a_own.iter().enumerate() {
        tokens[i] += 1;
        if let Some(y) = hits[x] {
            got[i] += 1;
            pairs[i].push((k, b_own[y]));
        }
    }
    let is_heard = |i: usize| tokens[i] > 0 && got[i] * 2 >= tokens[i] && got[i] >= tokens[i].min(2);
    // The shift of each heard line: the median over its heard words of
    // (heard time - the word's place in the line), so one stray match (a
    // "we" from a line before) can't drag it; words more than 2 s from that
    // shift don't count as heard.
    let mut delta: Vec<Option<f64>> = vec![None; lines.len()];
    let mut last_t1: Vec<f64> = vec![f64::NEG_INFINITY; lines.len()];
    for (i, l) in lines.iter().enumerate() {
        if !is_heard(i) {
            continue;
        }
        let lead = |k: usize| if k == usize::MAX { 0.0 } else { (l.words[k].t - l.t0).max(0.0) };
        let mut ds: Vec<f64> = pairs[i].iter().map(|&(k, h)| heard[h].t0 - lead(k) - l.t0).collect();
        ds.sort_by(f64::total_cmp);
        let d = ds[ds.len() / 2];
        delta[i] = Some(d);
        // A drawn-out line ("Comfort me ... I can't hold it all in", 9 s)
        // strays from the median at its ends: words in order and within
        // 4.5 s of a counted neighbour count too.
        let ts: Vec<f64> = pairs[i].iter().map(|&(_, h)| heard[h].t0).collect();
        let mut ok: Vec<bool> = pairs[i].iter().map(|&(k, h)| (heard[h].t0 - lead(k) - l.t0 - d).abs() <= 2.0).collect();
        loop {
            let mut grew = false;
            for x in 0..ok.len() {
                if ok[x] {
                    continue;
                }
                let near_prev = x > 0 && ok[x - 1] && (0.0..=4.5).contains(&(ts[x] - ts[x - 1]));
                let near_next = x + 1 < ok.len() && ok[x + 1] && (0.0..=4.5).contains(&(ts[x + 1] - ts[x]));
                if near_prev || near_next {
                    ok[x] = true;
                    grew = true;
                }
            }
            if !grew {
                break;
            }
        }
        for (x, &(k, h)) in pairs[i].iter().enumerate() {
            if !ok[x] {
                continue;
            }
            if k != usize::MAX && word_hit[i][k].is_none() {
                word_hit[i][k] = Some(h);
            }
            last_t1[i] = last_t1[i].max(heard[h].t1);
        }
    }
    let mut ds: Vec<f64> = delta.iter().flatten().map(|d| d.abs()).collect();
    ds.sort_by(f64::total_cmp);
    let fit = EarFit {
        heard: ds.len(),
        lines: lines.iter().filter(|l| !l.text.trim().is_empty()).count(),
        median_abs: ds.get(ds.len() / 2).copied().unwrap_or(0.0),
    };
    // Unheard lines ride with the heard line before (the next one, at the start).
    let first_d = delta.iter().flatten().next().copied();
    let mut prev = first_d;
    let mut out: Vec<(Line, bool, usize)> = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        let h = delta[i].is_some();
        if !h && (!keep_unheard || l.text.trim().is_empty()) {
            continue;
        }
        let Some(d) = delta[i].or(prev) else { continue };
        if h {
            prev = Some(d);
        }
        let mut words = Vec::with_capacity(l.words.len());
        let mut last = f64::NEG_INFINITY;
        for (k, w) in l.words.iter().enumerate() {
            let (t, timed) = match word_hit[i][k] {
                Some(hh) if h => (heard[hh].t0, true),
                _ => (w.t + d, w.timed),
            };
            let t = t.max(last + 0.05);
            last = t;
            words.push(Word { text: w.text.clone(), t, timed });
        }
        let t0 = words.first().map_or(l.t0 + d, |w| w.t.min(l.t0 + d));
        let mut t1 = (l.t1 + d).max(last + 0.3);
        if h && last_t1[i].is_finite() {
            t1 = t1.max(last_t1[i] + 0.2);
        }
        out.push((Line { t0, t1, text: l.text.clone(), words }, h, i));
    }
    // Unheard lines that would crowd a heard one aren't in this cut.
    let mut kept: Vec<(usize, bool, Line)> = Vec::new();
    for idx in 0..out.len() {
        let (l, h, i) = &out[idx];
        if !h {
            let next_heard = out[idx + 1..].iter().find(|x| x.1).map(|x| x.0.t0);
            let crowds_prev = kept.last().is_some_and(|p| l.t0 < p.2.t0 + 0.3);
            let crowds_next = next_heard.is_some_and(|n| l.t0 > n - 0.3);
            if crowds_prev || crowds_next {
                continue;
            }
        }
        kept.push((*i, *h, l.clone()));
    }
    for i in 0..kept.len() {
        if let Some(n) = kept.get(i + 1).map(|n| n.2.t0) {
            let l = &mut kept[i].2;
            l.t1 = l.t1.min(n).max(l.t0 + 0.3);
        }
    }
    (kept, fit)
}

//// Where the separated vocal is sung: runs of the helper's loudness curve
/// (one value per `hop` s) over a level set by the song's own loud vocal,
/// gaps under 0.8 s closed, runs under 0.4 s dropped.
pub fn vocal_runs(vocal: &[f32], hop: f64) -> Vec<(f64, f64)> {
    if vocal.is_empty() || hop <= 0.0 {
        return Vec::new();
    }
    let mut s: Vec<f32> = vocal.to_vec();
    s.sort_by(f32::total_cmp);
    let p95 = s[(s.len() * 95 / 100).min(s.len() - 1)];
    let thr = (p95 * 0.15).max(0.008);
    let mut runs: Vec<(f64, f64)> = Vec::new();
    let mut start: Option<usize> = None;
    for (k, &v) in vocal.iter().chain(std::iter::once(&0.0)).enumerate() {
        match (v > thr, start) {
            (true, None) => start = Some(k),
            (false, Some(a)) => {
                let (t0, t1) = (a as f64 * hop, k as f64 * hop);
                match runs.last_mut() {
                    Some(r) if t0 - r.1 < 0.8 => r.1 = t1,
                    _ => runs.push((t0, t1)),
                }
                start = None;
            }
            _ => {}
        }
    }
    runs.retain(|r| r.1 - r.0 >= 0.4);
    runs
}

/// Whisper stamps the first word after a pause from the end of the word
/// before (or the gap's start): "In" of "In this white wave" was put at
/// 118.6 s with no vocal until 119.5, and at 125.3 s (where "silence" ended)
/// with the singing back later (owner: the words came up early). Where the
/// separated vocal dips at a word's start, the word starts where it rises
/// again: the first frame at 60% of the level that follows the dip, only
/// ever later, never past the next word.
pub fn refine_starts(words: &[crate::whisper::Heard], vocal: &[f32], hop: f64) -> Vec<crate::whisper::Heard> {
    let mut out: Vec<crate::whisper::Heard> = words.to_vec();
    if vocal.is_empty() || hop <= 0.0 {
        return out;
    }
    let f = |t: f64| ((t / hop).round().max(0.0) as usize).min(vocal.len() - 1);
    for i in 0..out.len() {
        let (t0, t1) = (out[i].t0, out[i].t1);
        let next = words.get(i + 1).map_or(f64::MAX, |n| n.t0);
        let (f0, f1) = (f(t0), f(t1));
        if f1 <= f0 + 1 {
            continue;
        }
        // Look a little past the stamped end for the rise.
        let fe = f((t1 + 0.6).min(next)).max(f1);
        let reach = f0 + ((f1 - f0) as f64 * 0.7) as usize;
        let (m, low) = (f0..=reach).map(|k| (k, vocal[k])).fold((f0, f32::MAX), |a, b| if b.1 < a.1 { b } else { a });
        let before = vocal[f0..=m].iter().copied().fold(0.0f32, f32::max);
        let after = vocal[m..=fe].iter().copied().fold(0.0f32, f32::max);
        let peak = before.max(after);
        if peak < 0.01 || low > 0.45 * peak {
            continue;
        }
        let Some(k) = (m..=fe).find(|&k| vocal[k] >= 0.6 * after) else { continue };
        let t = (k as f64 - 0.5) * hop;
        if t > t0 + hop && t < next - 0.05 {
            out[i].t0 = t;
            out[i].t1 = t1.max(t + 0.15);
        }
    }
    out
}

/// Share of the sung lines that start where the vocal is (within 0.6 s).
pub fn vocal_fit(lines: &[Line], runs: &[(f64, f64)]) -> f64 {
    let sung: Vec<&Line> = lines.iter().filter(|l| !l.text.trim().is_empty()).collect();
    if sung.is_empty() || runs.is_empty() {
        return 0.0;
    }
    let on = sung.iter().filter(|l| runs.iter().any(|r| l.t0 >= r.0 - 0.6 && l.t0 <= r.1)).count();
    on as f64 / sung.len() as f64
}

/// The lines Whisper heard where it heard them, and the rest, in order,
/// into the stretches where the vocal is sung between them, each for about
/// as long as its words take: for a processed vocal Whisper can't read
/// (Supermode's 1991 remix: one line in fifteen heard), whose found lyrics
/// were timed for another cut. A line that won't fit before the next heard
/// one isn't in this cut. Repeats in a remix are still a guess.
pub fn place_by_vocal(lines: &[Line], ear: &crate::whisper::Ear) -> (Vec<Line>, EarFit) {
    let runs = vocal_runs(&ear.vocal, ear.hop);
    let (heard, mut fit) = place_by_ear_marked(lines, &ear.words, false);
    let anchors: Vec<(usize, Line)> = heard.into_iter().filter(|x| x.1).map(|(i, _, l)| (i, l)).collect();
    fit.heard = anchors.len();
    let Some(song_end) = runs.last().map(|r| r.1) else {
        return (anchors.into_iter().map(|x| x.1).collect(), fit);
    };
    // The first sung moment at or after `t`.
    let sung_from = |t: f64| runs.iter().find(|r| r.1 > t + 0.2).map(|r| r.0.max(t));
    let mut out: Vec<Line> = Vec::new();
    let mut cursor = 0.0f64;
    for (i, l) in lines.iter().enumerate() {
        if l.text.trim().is_empty() {
            continue;
        }
        if let Some((_, a)) = anchors.iter().find(|x| x.0 == i) {
            cursor = cursor.max(a.t1.min(a.words.last().map_or(a.t1, |w| w.t + 0.5)));
            out.push(a.clone());
            continue;
        }
        let end = anchors.iter().find(|x| x.0 > i).map_or(song_end, |x| x.1.t0);
        let n = l.words.len().max(l.text.split_whitespace().count()).max(1);
        let most = if l.t1 > l.t0 { (l.t1 - l.t0).max(1.2) } else { 8.0 };
        let dur = (n as f64 * 0.42 + 0.4).clamp(1.2, most);
        let Some(t0) = sung_from(cursor) else { break };
        if t0 + dur * 0.5 > end {
            continue;
        }
        let step = dur * 0.9 / n as f64;
        let words = if l.words.is_empty() {
            l.text.split_whitespace().enumerate().map(|(k, w)| Word { text: w.into(), t: t0 + k as f64 * step, timed: false }).collect()
        } else {
            l.words.iter().enumerate().map(|(k, w)| Word { text: w.text.clone(), t: t0 + k as f64 * step, timed: false }).collect()
        };
        out.push(Line { t0, t1: t0 + dur, text: l.text.clone(), words });
        cursor = t0 + dur + 0.15;
    }
    out.sort_by(|a, b| a.t0.total_cmp(&b.t0));
    for i in 0..out.len() {
        if let Some(n) = out.get(i + 1).map(|n| n.t0) {
            let l = &mut out[i];
            l.t1 = l.t1.min(n).max(l.t0 + 0.3);
        }
    }
    (out, fit)
}

// Lines from words alone (no lyrics to be found): confident words, a new
/// line at a breath (0.8 s) or after 7 words, without filler-only lines and
/// Whisper's habit of hearing "thank you" in the quiet.
pub fn lines_from_heard(heard: &[crate::whisper::Heard]) -> Vec<Line> {
    const FILLER: &[&str] = &["oh", "ah", "ooh", "uh", "yeah", "la", "na", "hey", "mm", "hmm", "woah", "whoa", "ha"];
    // A line ends at a breath, a full stop, after 7 words, or (3 words in)
    // where Whisper starts a sentence with a capital or ended on a comma.
    let mut groups: Vec<Vec<&crate::whisper::Heard>> = Vec::new();
    for h in heard.iter().filter(|h| h.p >= 0.5) {
        let joins = groups.last().is_some_and(|g| {
            let p = g.last().unwrap();
            let pt = p.text.trim_end();
            let cap = h.text.trim().chars().next().is_some_and(char::is_uppercase) && !h.text.trim().starts_with("I ") && h.text.trim() != "I" && !h.text.trim().starts_with("I'");
            g.len() < 7
                && h.t0 - p.t1 <= 0.8
                && !pt.ends_with(['.', '?', '!'])
                && !(g.len() >= 3 && (cap || pt.ends_with(',')))
        });
        match groups.last_mut() {
            Some(g) if joins => g.push(h),
            _ => groups.push(vec![h]),
        }
    }
    groups
        .into_iter()
        .filter_map(|g| {
            let toks: Vec<String> = g.iter().flat_map(|h| ear_tokens(&h.text)).collect();
            if toks.is_empty() {
                return None;
            }
            let filler = toks.iter().filter(|t| FILLER.contains(&t.as_str())).count();
            let joined = toks.join(" ");
            if filler * 10 > toks.len() * 6 || matches!(joined.as_str(), "thank you" | "thanks for watching" | "thank you for watching" | "you") {
                return None;
            }
            let text = g.iter().map(|h| h.text.trim()).collect::<Vec<_>>().join(" ");
            Some(Line {
                t0: g[0].t0,
                t1: g.last().unwrap().t1 + 0.2,
                text,
                words: g.iter().map(|h| Word { text: h.text.trim().to_string(), t: h.t0, timed: true }).collect(),
            })
        })
        .collect()
}

/// The found lyrics placed by ear, or lyrics made from the words heard
/// when none were found. Timed lyrics whose word times are for this very
/// cut and agree with the ear (median within a second) keep their own
/// times, which were the tighter of the two on the owner's tracks; any
/// other timing is replaced when at least 40% of the lines were heard.
pub fn with_ear(base: Option<Lyrics>, ear: &crate::whisper::Ear) -> Option<Lyrics> {
    let refined = refine_starts(&ear.words, &ear.vocal, ear.hop);
    let heard = &refined[..];
    let runs = vocal_runs(&ear.vocal, ear.hop);
    match base {
        Some(mut ly) if ly.timed() => {
            let (marked, fit) = place_by_ear_marked(&ly.lines, heard, true);
            // An unheard line riding with the line before keeps its place
            // only where the vocal is sung: this edit of Silence skips the
            // first "In this white wave" verse, and it was put over 12 s of
            // no vocal at all.
            let sung_at = |t: f64| runs.is_empty() || runs.iter().any(|r| t >= r.0 - 0.6 && t <= r.1);
            // ...and only where nothing else was heard: the singing there is
            // other words. Silence's skipped "In this white wave" was slotted
            // in over the heard "I can't help this longing" (owner: it came
            // up in the instrumental, nowhere near where it's sung).
            let taken = |l: &Line| {
                let end = l.words.last().map_or(l.t1, |w| w.t + 0.3).max(l.t0 + 0.5);
                heard.iter().any(|w| w.t0 < end && w.t1 > l.t0 + 0.15)
            };
            let mut lines: Vec<Line> = marked.into_iter().filter(|(_, h, l)| *h || (sung_at(l.t0) && !taken(l))).map(|(_, _, l)| l).collect();
            // A line ends with the singing, not at the next line: held to the
            // next one, a card stayed up through 6 s of no vocal.
            for l in &mut lines {
                let last = l.words.last().map_or(l.t0, |w| w.t);
                if let Some(r) = runs.iter().find(|r| last >= r.0 - 0.6 && last <= r.1 + 0.3) {
                    l.t1 = l.t1.min(r.1 + 0.5).max(last + 0.3);
                }
            }
            let share = fit.heard as f64 / fit.lines.max(1) as f64;
            let trust = ly.placed && ly.fits_file && ly.source.contains("(words)") && fit.median_abs < 1.0;
            // Do the times as they are start lines where the vocal is?
            let on_vocal = vocal_fit(&ly.lines, &runs);
            if share >= 0.4 && !trust && !lines.is_empty() {
                ly.lines = lines;
                ly.placed = true;
                ly.source = format!("{} · placed by ear ({}/{} lines heard)", ly.source, fit.heard, fit.lines);
            } else if !trust && ly.placed && on_vocal >= 0.7 {
                ly.source = format!("{} · checked against the vocal ({}/{} lines heard)", ly.source, fit.heard, fit.lines);
            } else if !trust && !runs.is_empty() {
                let (lines, f) = place_by_vocal(&ly.lines, ear);
                if lines.is_empty() {
                    ly.placed = false;
                    ly.source = format!("{} · not lined up (nothing heard)", ly.source);
                } else {
                    ly.lines = lines;
                    ly.placed = true;
                    ly.source = format!("{} · placed by the vocal ({}/{} lines heard)", ly.source, f.heard, f.lines);
                }
            } else if !trust && fit.heard >= 3 {
                // Few lines heard (a club mix that uses a few lines of the
                // song: Proper Education's club mix, 6 of 29, all ~95 s
                // after the slide put them): only those, where they're sung.
                let (lines, _) = place_by_ear(&ly.lines, heard, false);
                ly.lines = lines;
                ly.placed = true;
                ly.source = format!("{} · placed by ear, heard lines only ({}/{})", ly.source, fit.heard, fit.lines);
            } else if !trust && !ly.fits_file {
                // Timed for another cut and too little heard to say where:
                // say so, rather than "checked".
                ly.placed = false;
                ly.source = format!("{} · not lined up ({}/{} lines heard)", ly.source, fit.heard, fit.lines);
            } else {
                ly.source = format!("{} · checked by ear ({}/{} lines heard)", ly.source, fit.heard, fit.lines);
            }
            Some(ly)
        }
        Some(mut ly) if !ly.plain.trim().is_empty() => {
            // Text without times: each line where it's heard; unheard lines
            // have nowhere to go (the text still reads for meaning).
            let lines: Vec<Line> = ly
                .plain
                .lines()
                .map(str::trim)
                .filter(|t| !t.is_empty() && !t.starts_with('['))
                .map(|t| Line {
                    t0: 0.0,
                    t1: 0.0,
                    text: t.to_string(),
                    words: t.split_whitespace().enumerate().map(|(k, w)| Word { text: w.into(), t: 0.3 * k as f64, timed: false }).collect(),
                })
                .collect();
            let (placed, fit) = if runs.is_empty() { place_by_ear(&lines, heard, false) } else { place_by_vocal(&lines, ear) };
            if fit.heard >= 3 || (!runs.is_empty() && !placed.is_empty()) {
                ly.lines = placed;
                ly.placed = true;
                ly.source = format!("{} · placed by ear ({}/{} lines heard)", ly.source, fit.heard, fit.lines);
            }
            Some(ly)
        }
        other => {
            let lines = lines_from_heard(heard);
            if lines.len() < 3 {
                return other;
            }
            let plain = lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
            Some(Lyrics { source: "heard by ear (no lyrics found)".into(), lines, plain, placed: true, ..Default::default() })
        }
    }
}

// ---- saved back into the song ---------------------------------------------

/// The first line of lyrics Trippin saved into a song's tags: read back,
/// they're taken as placed (no alignment, no listening).
pub const SAVED_MARK: &str = "[re:Trippin]";

fn lrc_stamp(t: f64) -> String {
    let cs = (t.max(0.0) * 100.0).round() as u64;
    format!("{:02}:{:02}.{:02}", cs / 6000, (cs / 100) % 60, cs % 100)
}

/// Enhanced LRC (a stamp per line and per word), with a blank stamp where
/// a line ends a second or more before the next starts.
pub fn to_lrc(l: &Lyrics) -> String {
    let mut s = format!("{SAVED_MARK}\n[by:{}]\n", l.source.replace([']', '\n'], " "));
    let lines: Vec<&Line> = l.lines.iter().filter(|x| !x.text.trim().is_empty()).collect();
    for (i, ln) in lines.iter().enumerate() {
        s += &format!("[{}]", lrc_stamp(ln.t0));
        if ln.words.is_empty() {
            s += ln.text.trim();
        } else {
            let ws: Vec<String> = ln.words.iter().map(|w| format!("<{}>{}", lrc_stamp(w.t), w.text.trim())).collect();
            s += &ws.join(" ");
        }
        s.push('\n');
        if lines.get(i + 1).is_none_or(|n| n.t0 > ln.t1 + 1.0) {
            s += &format!("[{}]\n", lrc_stamp(ln.t1));
        }
    }
    s
}

/// Write `l` into the song's own lyrics tag (MP3 ID3v2 USLT, FLAC/Ogg
/// LYRICS, M4A ©lyr) as enhanced LRC, touching nothing else: the rest of
/// the tag (DJ software keeps cue points and beat grids there) and the
/// audio stay as they are (MP3 frames byte for byte, `id3_set_lyrics`).
pub fn save_to_song(path: &Path, l: &Lyrics) -> Result<()> {
    write_song_lyrics(path, Some(to_lrc(l)))
}

/// Take lyrics Trippin saved back out of the song (any lyrics of the
/// user's own in the tag stay), so they're looked up and placed again.
pub fn remove_from_song(path: &Path) -> Result<()> {
    write_song_lyrics(path, None)
}

fn write_song_lyrics(path: &Path, lrc: Option<String>) -> Result<()> {
    use lofty::config::{ParseOptions, WriteOptions};
    use lofty::file::AudioFile;
    use std::io::Seek;
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let opts = ParseOptions::new().read_properties(false);
    let mut f = std::fs::OpenOptions::new().read(true).write(true).open(path)?;
    match ext.as_str() {
        "mp3" => {
            drop(f);
            id3_set_lyrics(path, lrc.as_deref())?;
        }
        "flac" => {
            let mut ff = lofty::flac::FlacFile::read_from(&mut f, opts)?;
            if ff.vorbis_comments().is_none() {
                ff.set_vorbis_comments(Default::default());
            }
            if let Some(vc) = ff.vorbis_comments_mut() {
                // Only Trippin's own; the user's lyrics stay.
                let others: Vec<String> = vc.remove("LYRICS").filter(|v| !v.trim_start().starts_with(SAVED_MARK)).collect();
                if let Some(lrc) = lrc {
                    vc.push("LYRICS".into(), lrc);
                }
                for o in others {
                    vc.push("LYRICS".into(), o);
                }
            }
            f.rewind()?;
            ff.save_to(&mut f, WriteOptions::default())?;
        }
        "m4a" | "mp4" | "aac" | "alac" => {
            use lofty::mp4::{Atom, AtomData, AtomIdent};
            let mut mf = lofty::mp4::Mp4File::read_from(&mut f, opts)?;
            if mf.ilst().is_none() {
                mf.set_ilst(Default::default());
            }
            if let Some(ilst) = mf.ilst_mut() {
                let id = AtomIdent::Fourcc(*b"\xa9lyr");
                match lrc {
                    // M4A holds one lyrics atom: saving replaces it.
                    Some(lrc) => ilst.replace_atom(Atom::new(id, AtomData::UTF8(lrc))),
                    None => {
                        let ours = ilst.get(&id).is_some_and(|a| a.data().any(|d| matches!(d, AtomData::UTF8(t) if t.trim_start().starts_with(SAVED_MARK))));
                        if ours {
                            let _ = ilst.remove(&id).count();
                        }
                    }
                }
            }
            f.rewind()?;
            mf.save_to(&mut f, WriteOptions::default())?;
        }
        other => anyhow::bail!("can't write lyrics into .{other} files (MP3, FLAC and M4A only)"),
    }
    Ok(())
}

/// Put `lrc` in an MP3's ID3v2 tag as its only USLT frame, copying every
/// other frame byte for byte (a library round trip re-encoded frames and
/// dropped a 2.4-only TSOP from a 2.3 tag). In place when the tag's padding
/// has room, else the file is rewritten through a temporary next to it.
fn id3_set_lyrics(path: &Path, lrc: Option<&str>) -> Result<()> {
    let lrc = lrc.unwrap_or("");
    let add = !lrc.is_empty();
    use std::io::{Read, Seek, SeekFrom, Write};
    let mut f = std::fs::OpenOptions::new().read(true).write(true).open(path)?;
    let mut head = [0u8; 10];
    let has = f.read_exact(&mut head).is_ok() && &head[..3] == b"ID3";
    let (ver, old_len) = if has {
        anyhow::ensure!(matches!(head[3], 3 | 4), "ID3v2.{} tags aren't supported", head[3]);
        // Unsynchronised or extended-header tags: don't guess.
        anyhow::ensure!(head[5] & 0xC0 == 0, "this ID3 tag uses unsynchronisation or an extended header");
        let ss = |b: &[u8]| ((b[0] as usize) << 21) | ((b[1] as usize) << 14) | ((b[2] as usize) << 7) | b[3] as usize;
        (head[3], 10 + ss(&head[6..10]) + if head[5] & 0x10 != 0 { 10 } else { 0 })
    } else {
        (3, 0)
    };
    anyhow::ensure!(!has || head[5] & 0x10 == 0, "this ID3 tag has a footer");
    let mut body = vec![0u8; old_len.saturating_sub(10)];
    f.seek(SeekFrom::Start(if has { 10 } else { 0 }))?;
    if has {
        f.read_exact(&mut body)?;
    }
    // The frames, without Trippin's own USLT (the user's lyrics stay).
    let mark8 = SAVED_MARK.as_bytes();
    let mark16: Vec<u8> = SAVED_MARK.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let ours = |f: &[u8]| &f[..4] == b"USLT" && (f.windows(mark8.len()).any(|w| w == mark8) || f.windows(mark16.len()).any(|w| w == mark16.as_slice()));
    let mut kept = Vec::with_capacity(body.len());
    let mut i = 0;
    while i + 10 <= body.len() && body[i] != 0 {
        let b = &body[i + 4..i + 8];
        let size = if ver == 4 {
            ((b[0] as usize) << 21) | ((b[1] as usize) << 14) | ((b[2] as usize) << 7) | b[3] as usize
        } else {
            u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize
        };
        let end = i + 10 + size;
        anyhow::ensure!(end <= body.len(), "a frame runs past the ID3 tag");
        if !ours(&body[i..end]) {
            kept.extend_from_slice(&body[i..end]);
        }
        i = end;
    }
    // USLT: encoding, "eng", description "Trippin", the text; first, so a
    // reader that takes one lyrics frame takes it.
    let mut data = Vec::new();
    if ver == 4 {
        data.push(3); // UTF-8
        data.extend_from_slice(b"engTrippin\0");
        data.extend_from_slice(lrc.as_bytes());
    } else {
        data.push(1); // UTF-16 with BOM (2.3 has no UTF-8)
        data.extend_from_slice(b"eng\xff\xfe");
        for u in "Trippin".encode_utf16() {
            data.extend_from_slice(&u.to_le_bytes());
        }
        data.extend_from_slice(b"\0\0\xff\xfe");
        for u in lrc.encode_utf16() {
            data.extend_from_slice(&u.to_le_bytes());
        }
    }
    let n = data.len() as u32;
    let size = if ver == 4 { (n & 0x7f) | ((n >> 7) & 0x7f) << 8 | ((n >> 14) & 0x7f) << 16 | ((n >> 21) & 0x7f) << 24 } else { n };
    let mut frames = Vec::with_capacity(kept.len() + data.len() + 10);
    if add {
        frames.extend_from_slice(b"USLT");
        frames.extend_from_slice(&size.to_be_bytes());
        frames.extend_from_slice(&[0, 0]);
        frames.extend_from_slice(&data);
    }
    frames.extend_from_slice(&kept);
    let tag = |len: usize| {
        let mut t = Vec::with_capacity(len + 10);
        t.extend_from_slice(b"ID3");
        t.extend_from_slice(&[ver, 0, if has { head[5] } else { 0 }]);
        t.extend_from_slice(&[(len >> 21) as u8 & 0x7f, (len >> 14) as u8 & 0x7f, (len >> 7) as u8 & 0x7f, len as u8 & 0x7f]);
        t.extend_from_slice(&frames);
        t.resize(len + 10, 0);
        t
    };
    if has && frames.len() + 10 <= old_len {
        // Fits: the same tag length, the rest is padding.
        let t = tag(old_len - 10);
        f.seek(SeekFrom::Start(0))?;
        f.write_all(&t)?;
        f.flush()?;
        return Ok(());
    }
    // Grow: write the new file beside it, then swap.
    let t = tag(frames.len() + 4096);
    let tmp = path.with_extension("mp3.trippin-tmp");
    {
        let mut out = std::io::BufWriter::new(std::fs::File::create(&tmp)?);
        out.write_all(&t)?;
        f.seek(SeekFrom::Start(old_len as u64))?;
        std::io::copy(&mut f, &mut out)?;
        out.flush()?;
    }
    drop(f);
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.into());
    }
    Ok(())
}

/// Forget the editor's lyrics, so they're looked up again (the by-ear
/// setting changed).
pub fn forget_editor() {
    if let Ok(mut g) = EDITOR.lock() {
        *g = None;
    }
}

/// Look a song's lyrics up again from scratch: LRCLIB's cached answer and
/// the cached listen are dropped, so the editor asks LRCLIB again and (by
/// ear) listens again. Lyrics saved into the song still win: remove those
/// first to replace them.
pub fn refresh(path: &Path) {
    let m = track_meta(path);
    if !m.artist.is_empty() && !m.title.is_empty() {
        let _ = std::fs::remove_file(cache_dir().join(format!("{}.json", cache_key(&m.artist, &m.title, m.duration))));
    }
    crate::whisper::forget(path);
    forget_editor_song(path);
}

/// Forget one song's lyrics in the editor (they were just saved into it).
pub fn forget_editor_song(path: &Path) {
    if let Ok(mut g) = EDITOR.lock() {
        if let Some(m) = g.as_mut() {
            m.remove(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lrc_lines_words_and_offsets() {
        let l = parse_lrc("[ar:Someone]\n[00:10.50]Hello there\n[00:12.00]\n[00:13.00][01:00.00]Again <00:13.20>and <00:13.60>again\n[offset:500]\n");
        assert_eq!(l.len(), 3);
        assert_eq!(l[0].text, "Hello there");
        assert!((l[0].t0 - 10.5).abs() < 1e-9 && (l[0].t1 - 12.0).abs() < 1e-9, "ends where the blank line starts");
        assert_eq!(l[1].text, "Again and again");
        assert_eq!(l[1].words.len(), 2);
        assert!((l[1].words[1].t - 13.6).abs() < 1e-9);
        assert!((l[2].t0 - 60.0).abs() < 1e-9, "a repeated stamp repeats the line");
    }

    fn said(words: &[(&str, f64)]) -> Vec<crate::whisper::Heard> {
        words.iter().map(|&(w, t)| crate::whisper::Heard { t0: t, t1: t + 0.3, text: w.into(), p: 0.9 }).collect()
    }

    fn line(t0: f64, text: &str) -> Line {
        let words = text.split_whitespace().enumerate().map(|(k, w)| Word { text: w.into(), t: t0 + 0.4 * k as f64, timed: true }).collect();
        Line { t0, t1: t0 + 2.0, text: text.into(), words }
    }

    #[test]
    fn lines_move_to_where_they_are_heard_section_by_section() {
        // The released timing: three lines 3 s apart. This mix sings the
        // first two 20 s later, then the third 50 s later (a longer break).
        let lines = vec![line(10.0, "we don't need no education"), line(13.0, "teacher leave them kids alone"), line(16.0, "another brick in the wall"), line(18.5, "hey teacher")];
        let heard = said(&[
            ("We", 30.0), ("don't", 30.4), ("need", 30.8), ("no", 31.2), ("education", 31.6),
            ("Teacher", 33.0), ("leave", 33.4), ("them", 33.8), ("kids", 34.2), ("alone", 34.6),
            ("Another", 66.0), ("brick", 66.4), ("in", 66.8), ("the", 67.2), ("wall", 67.6),
        ]);
        let (placed, fit) = place_by_ear(&lines, &heard, true);
        assert_eq!((fit.heard, fit.lines), (3, 4));
        assert!((placed[0].t0 - 30.0).abs() < 0.01 && (placed[1].t0 - 33.0).abs() < 0.01 && (placed[2].t0 - 66.0).abs() < 0.01, "{placed:?}");
        // The unheard last line rides with the heard line before it.
        assert!((placed[3].t0 - 68.5).abs() < 0.01, "{placed:?}");
        // Heard words take the times they were heard at.
        assert!((placed[2].words[1].t - 66.4).abs() < 1e-9);
        // Without unheard lines, only the three heard ones.
        assert_eq!(place_by_ear(&lines, &heard, false).0.len(), 3);
    }

    #[test]
    fn a_stray_early_match_does_not_drag_a_line() {
        let lines = vec![line(10.0, "we could just run them red lights")];
        // A "we" heard 40 s early, then the line itself at 60 s.
        let heard = said(&[("we", 20.0), ("could", 60.4), ("just", 60.8), ("run", 61.2), ("them", 61.6), ("red", 62.0), ("lights", 62.4)]);
        let (placed, _) = place_by_ear(&lines, &heard, true);
        assert!((placed[0].t0 - 60.0).abs() < 0.01, "{placed:?}");
    }

    #[test]
    fn saved_lrc_reads_back_the_same_times() {
        let ly = Lyrics { source: "x".into(), lines: vec![line(61.25, "we don't need"), line(70.0, "no education")], ..Default::default() };
        let back = parse_lrc(&to_lrc(&ly));
        let sung: Vec<&Line> = back.iter().filter(|l| !l.text.trim().is_empty()).collect();
        assert_eq!(sung.len(), 2);
        assert_eq!(sung[0].text, "we don't need");
        assert!((sung[0].t0 - 61.25).abs() < 0.006 && (sung[0].words[2].t - 62.05).abs() < 0.006);
        assert!(to_lrc(&ly).starts_with(SAVED_MARK));
    }

    #[test]
    fn id3_lyrics_leave_every_other_frame_and_the_audio_alone() {
        fn frame(id: &[u8; 4], data: &[u8]) -> Vec<u8> {
            let mut f = id.to_vec();
            f.extend_from_slice(&(data.len() as u32).to_be_bytes());
            f.extend_from_slice(&[0, 0]);
            f.extend_from_slice(data);
            f
        }
        // The user's own lyrics frame stays; only Trippin's is replaced.
        let mut frames = frame(b"TSOP", b"\x00Faithless");
        frames.extend(frame(b"GEOB", b"\x00application/octet-stream\x00\x00Serato Markers2\x00\x01\x02\x03\xff"));
        frames.extend(frame(b"USLT", b"\x00eng\x00their own words"));
        let pad = 16;
        let len = frames.len() + pad;
        let mut file = b"ID3\x03\x00\x00".to_vec();
        file.extend_from_slice(&[(len >> 21) as u8 & 0x7f, (len >> 14) as u8 & 0x7f, (len >> 7) as u8 & 0x7f, len as u8 & 0x7f]);
        file.extend_from_slice(&frames);
        file.extend(std::iter::repeat_n(0u8, pad));
        let audio: Vec<u8> = (0..5000u32).map(|i| (i * 7 % 251) as u8 | 1).collect();
        file.extend_from_slice(&audio);
        let dir = std::env::temp_dir().join(format!("trippin-id3-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("t.mp3");
        std::fs::write(&p, &file).unwrap();
        let n = |b: &[u8]| (b[0] as usize) << 21 | (b[1] as usize) << 14 | (b[2] as usize) << 7 | b[3] as usize;
        // Grows (no room), then fits in place (shorter text).
        id3_set_lyrics(&p, Some(&"[re:Trippin]\n[00:01.00]long ".repeat(20))).unwrap();
        id3_set_lyrics(&p, Some("[re:Trippin]\n[00:01.00]short")).unwrap();
        let out = std::fs::read(&p).unwrap();
        assert!(out.ends_with(&audio), "audio changed");
        let body = &out[10..10 + n(&out[6..10])];
        assert_eq!(&body[..4], b"USLT", "Trippin's lyrics first");
        let size = u32::from_be_bytes([body[4], body[5], body[6], body[7]]) as usize;
        let ours = &body[10..10 + size];
        let text: Vec<u16> = ours[1 + 3 + 2 + 14 + 2 + 2..].chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        assert_eq!(String::from_utf16(&text).unwrap(), "[re:Trippin]\n[00:01.00]short");
        let rest = &body[10 + size..];
        assert_eq!(&rest[..frames.len()], &frames[..], "the other frames, byte for byte");
        assert!(rest[frames.len()..].iter().all(|&b| b == 0));
        // Removing takes ours out and leaves the rest exactly.
        id3_set_lyrics(&p, None).unwrap();
        let out = std::fs::read(&p).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(out.ends_with(&audio));
        let body = &out[10..10 + n(&out[6..10])];
        assert_eq!(&body[..frames.len()], &frames[..]);
        assert!(body[frames.len()..].iter().all(|&b| b == 0));
    }

    #[test]
    #[ignore]
    fn print_refined_starts() {
        // TRIPPIN_EAR=<heard cache json>: print each word whose start moved.
        let Some(p) = std::env::var_os("TRIPPIN_EAR") else { return };
        let ear: crate::whisper::Ear = serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap();
        let r = refine_starts(&ear.words, &ear.vocal, ear.hop);
        for (a, b) in ear.words.iter().zip(&r) {
            if (a.t0 - b.t0).abs() > 1e-6 {
                println!("{:8.2} -> {:8.2}  {}", a.t0, b.t0, a.text);
            }
        }
    }

    #[test]
    fn a_word_starts_where_the_vocal_rises() {
        use crate::whisper::Heard;
        let w = |t0: f64, t1: f64, s: &str| Heard { t0, t1, text: s.into(), p: 1.0 };
        // Silence until 2.0 s, then singing: "In" stamped at 1.0 s.
        let vocal: Vec<f32> = (0..60).map(|i| if i < 20 { 0.0 } else { 0.1 }).collect();
        let r = refine_starts(&[w(1.0, 2.2, "In"), w(2.3, 2.6, "this")], &vocal, 0.1);
        assert!((r[0].t0 - 1.95).abs() < 0.06, "{}", r[0].t0);
        assert_eq!(r[1].t0, 2.3);
        // Sung from the stamp: unchanged.
        let flat = vec![0.1f32; 60];
        assert_eq!(refine_starts(&[w(1.0, 2.2, "In")], &flat, 0.1)[0].t0, 1.0);
    }

    #[test]
    fn unheard_lines_go_where_the_vocal_is_sung() {
        // Vocal sung 30-40 s and 60-64 s (0.1 s hop); nothing heard but the
        // first line, at 30 s. The lyrics were timed for another cut (0-9 s).
        let mut vocal = vec![0.0f32; 800];
        for v in &mut vocal[300..400] {
            *v = 0.2;
        }
        for v in &mut vocal[600..640] {
            *v = 0.2;
        }
        let lines = vec![line(0.0, "run away turn away"), line(3.0, "tell me why"), line(6.0, "cry boy cry"), line(9.0, "never cried")];
        let ear = crate::whisper::Ear { words: said(&[("run", 30.0), ("away", 30.4), ("turn", 30.8), ("away", 31.2)]), vocal, hop: 0.1 };
        let (out, fit) = place_by_vocal(&lines, &ear);
        assert_eq!(fit.heard, 1);
        let at: Vec<f64> = out.iter().map(|l| l.t0).collect();
        assert!((at[0] - 30.0).abs() < 0.01, "{at:?}");
        // The rest follow inside the sung stretches, never in the silence.
        for l in &out[1..] {
            assert!((30.0..40.0).contains(&l.t0) || (60.0..64.0).contains(&l.t0), "{at:?}");
        }
        assert!(at.windows(2).all(|w| w[1] > w[0]));
        // The old times started 0 of 4 lines on the vocal.
        assert_eq!(vocal_fit(&lines, &vocal_runs(&ear.vocal, ear.hop)), 0.0);
    }

    #[test]
    fn heard_words_make_lines_without_filler_or_thanks() {
        let heard = said(&[
            ("Thank", 1.0), ("you.", 1.3),
            ("When", 10.0), ("she", 10.4), ("was", 10.8), ("just", 11.2), ("a", 11.5), ("girl", 11.8),
            ("Oh,", 20.0), ("oh,", 20.4), ("oh,", 20.8), ("oh", 21.2),
            ("Para,", 30.0), ("para,", 30.4), ("paradise", 30.8),
        ]);
        let ls = lines_from_heard(&heard);
        let texts: Vec<&str> = ls.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(texts, ["When she was just a girl", "Para, para, paradise"]);
    }

    #[test]
    fn lyricsfile_reads_words() {
        let y = "version: '1.0'\nmetadata:\n  title: X\nlines:\n- text: One more time\n  start_ms: 30370\n  end_ms: 31830\n  words:\n  - text: 'One '\n    start_ms: 30370\n  - text: 'more '\n    start_ms: 30794\n  - text: time\n    start_ms: 31262\n- text: We're gonna\n  start_ms: 64700\n  end_ms: 66237\n  words:\n  - text: 'We''re '\n    start_ms: 64700\n  - text: gonna\n    start_ms: 64913\n";
        let l = parse_lyricsfile(y);
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].text, "One more time");
        assert_eq!(l[0].words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>(), ["One", "more", "time"]);
        assert!((l[0].words[2].t - 31.262).abs() < 1e-9);
        assert!((l[0].t1 - 31.83).abs() < 1e-9);
        assert_eq!(l[1].words[0].text, "We're");
    }

    #[test]
    fn words_spread_by_syllables() {
        let mut l = vec![Line { t0: 10.0, t1: 30.0, text: "We celebrate tonight".into(), words: vec![] }];
        fill_words(&mut l);
        let w = &l[0].words;
        assert_eq!(w.len(), 3);
        assert_eq!(w[0].t, 10.0);
        assert!(w[1].t > 10.0 && w[2].t > w[1].t);
        assert!(w[2].t < 12.5, "a long hold doesn't stretch the words");
    }

    #[test]
    fn refine_moves_early_stamps_onto_the_singing() {
        // Lines stamped every 4 s; the singing (eased like vocal_curve)
        // starts 0.9 s after each stamp and lasts 2.5 s.
        let fps = 86.0;
        let lines: Vec<Line> = (0..12)
            .map(|k| {
                let t0 = 5.0 + k as f64 * 4.0 + (k % 3) as f64 * 0.7;
                Line { t0, t1: t0 + 3.0, text: "la la".into(), words: vec![] }
            })
            .collect();
        let n = (70.0 * fps) as usize;
        let mut ema = 0.0f32;
        let env: Vec<f32> = (0..n)
            .map(|i| {
                let t = i as f64 / fps;
                let sung = lines.iter().any(|l| t >= l.t0 + 0.9 && t < l.t0 + 3.4);
                ema += 0.08 * ((if sung { 0.8 } else { 0.1 }) - ema);
                ema
            })
            .collect();
        let d = refine(&lines, &env, fps, 0.0, 0.0).expect("a clear shift");
        assert!((d - 0.9).abs() < 0.1, "shift {d}");
        let mut moved = lines.clone();
        refine_lines(&mut moved, &env, fps);
        assert!(refine(&moved, &env, fps, 0.0, 0.0).is_none_or(|d| d.abs() < 0.1));
        // In live use the curve starts later (`base`).
        let late: Vec<f32> = std::iter::repeat_n(0.1, (10.0 * fps) as usize).chain(env.iter().copied()).collect();
        let d = refine(&lines, &late, fps, 10.0, 0.0).unwrap();
        assert!((d - 0.9).abs() < 0.1, "live shift {d}");
    }

    #[test]
    fn align_finds_a_longer_intro() {
        // Vocals at 40-50 s and 80-95 s in the file; the lyrics say 10-20
        // and 50-65 (an edit with 30 s more intro).
        let fps = 20.0;
        let mut env = vec![0.1f32; (120.0 * fps) as usize];
        for (a, b) in [(40.0, 50.0), (80.0, 95.0)] {
            for v in &mut env[(a * fps) as usize..(b * fps) as usize] {
                *v = 0.9;
            }
        }
        let lines: Vec<Line> = [(10.0, 15.0), (15.0, 20.0), (50.0, 56.0), (56.0, 62.0)]
            .iter()
            .map(|&(t0, t1)| Line { t0, t1, text: "la".into(), words: vec![] })
            .collect();
        let (off, _, placed) = align(&lines, &env, fps);
        assert!(placed);
        assert!((off - 30.0).abs() < 0.3, "offset {off}");
        // Already in place: no shift.
        let (off0, _, placed) = align(&lines.iter().map(|l| Line { t0: l.t0 + 30.0, t1: l.t1 + 30.0, ..l.clone() }).collect::<Vec<_>>(), &env, fps);
        assert!(placed && off0.abs() < 0.3, "offset {off0}");
        // No vocals to go by (flat noise): not placed.
        let flat: Vec<f32> = (0..env.len()).map(|i| 0.4 + 0.1 * ((i * 7919) % 13) as f32 / 13.0).collect();
        assert!(!align(&lines, &flat, fps).2, "a flat envelope places nothing");
    }

    #[test]
    fn base_titles() {
        assert_eq!(base_title("One More Time (Extended Mix)"), "One More Time");
        assert_eq!(base_title("Levels feat. Someone [Radio Edit]"), "Levels");
    }
}

/// The lyrics slid by `shift` seconds (the user lining them up in the
/// editor); a shift marks them placed.
pub fn shifted(mut l: Lyrics, shift: f64) -> Lyrics {
    if shift == 0.0 {
        return l;
    }
    for ln in &mut l.lines {
        ln.t0 += shift;
        ln.t1 += shift;
        for w in &mut ln.words {
            w.t += shift;
        }
    }
    l.offset_s += shift;
    l.placed = true;
    l
}

/// What the editor knows about a song's lyrics.
#[derive(Clone)]
pub enum EditorLyrics {
    Loading,
    None,
    Found(Arc<Lyrics>),
}

static EDITOR: Mutex<Option<HashMap<PathBuf, EditorLyrics>>> = Mutex::new(None);

/// The editor's lyrics for a song, looked up on a worker thread the first
/// time it's asked for (decoding, the vocal curve and the lookup take a few
/// seconds); `repaint` is called when they arrive.
pub fn for_editor(path: &Path, online: bool, repaint: impl Fn() + Send + 'static) -> EditorLyrics {
    let mut g = EDITOR.lock().unwrap_or_else(|e| e.into_inner());
    let map = g.get_or_insert_with(HashMap::new);
    if let Some(v) = map.get(path) {
        return v.clone();
    }
    map.insert(path.to_path_buf(), EditorLyrics::Loading);
    let p = path.to_path_buf();
    std::thread::spawn(move || {
        let publish = |found: Option<Lyrics>| {
            let v = match found {
                Some(l) if !l.lines.is_empty() => EditorLyrics::Found(Arc::new(l)),
                _ => EditorLyrics::None,
            };
            let mut g = EDITOR.lock().unwrap_or_else(|e| e.into_inner());
            g.get_or_insert_with(HashMap::new).insert(p.clone(), v);
        };
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let song = crate::song::load(&p).ok();
            let (env, fps) = song.as_ref().map(crate::ai::vocal_curve).unwrap_or_default();
            // What's known at once, then (by ear) where it's really sung.
            let ear = crate::whisper::enabled();
            let first = song.is_some().then(|| for_song_opts(&p, &env, fps, online, false).ok().flatten()).flatten();
            let skip_ear = first.as_ref().is_some_and(|l| l.instrumental || l.saved());
            publish(first.clone());
            repaint();
            if ear && !skip_ear && song.is_some() {
                if let Some(heard) = crate::whisper::heard(&p) {
                    publish(with_ear(first, &heard));
                }
            }
        }));
        let mut g = EDITOR.lock().unwrap_or_else(|e| e.into_inner());
        if matches!(g.get_or_insert_with(HashMap::new).get(&p), Some(EditorLyrics::Loading)) {
            g.get_or_insert_with(HashMap::new).insert(p.clone(), EditorLyrics::None);
        }
        drop(g);
        repaint();
    });
    EditorLyrics::Loading
}
