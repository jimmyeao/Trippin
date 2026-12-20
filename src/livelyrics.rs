//! Lyrics in live shows (no timeline): the now-playing track's lyrics from
//! LRCLIB, shown as text cards as they're sung.
//!
//! The hard part is knowing where the player is in the track:
//! - The OS media session (Spotify, browsers, Music) reports a play position
//!   (`Track::pos`): exact, used as it is.
//! - DJ software's history files only say a track came on. Then the singing
//!   in the live audio is matched against the lyric times
//!   (`lyrics::align_live` on a vocal curve built from the analyser's
//!   spectrum since the track came on). A fit counts only once two fits in
//!   a row agree, and lines show only while one holds. Loops, cue jumps and
//!   big pitch changes break the fit until the next two fits agree.

use std::sync::mpsc;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::audio::Features as Frame;
use crate::lyrics::{self, Line};
use crate::nowplaying::Track;

/// What to put on screen.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LiveLyricsMode {
    #[default]
    Off,
    /// Lines sung more than once: the chorus and hooks.
    Hooks,
    /// Every line.
    Lines,
    #[serde(other)]
    Unknown,
}

impl LiveLyricsMode {
    pub const ALL: [LiveLyricsMode; 3] = [Self::Off, Self::Hooks, Self::Lines];
    pub fn label(&self) -> &'static str {
        match self {
            Self::Off | Self::Unknown => "Off",
            Self::Hooks => "Choruses",
            Self::Lines => "Every line",
        }
    }
    pub fn on(&self) -> bool {
        matches!(self, Self::Hooks | Self::Lines)
    }
}

/// For the panel: what the live lyrics are doing.
pub static STATUS: Mutex<String> = Mutex::new(String::new());

fn set_status(s: impl Into<String>) {
    let s = s.into();
    let mut st = STATUS.lock().unwrap_or_else(|e| e.into_inner());
    // TRIPPIN_LYRICS_DEBUG=1 logs every change (the M2 saw no lyrics and
    // couldn't tell a missing lookup from a placement that never landed).
    if *st != s && std::env::var_os("TRIPPIN_LYRICS_DEBUG").is_some() {
        eprintln!("live lyrics: {s}");
    }
    *st = s;
}

/// A line to put up now, for `secs` seconds.
pub struct Show {
    pub text: String,
    pub secs: f64,
}

/// The vocal curve's rate (values a second).
const FPS: f64 = 10.0;
/// Fit no sooner than this much heard, and again this often.
const FIRST_FIT_S: f64 = 25.0;
const REFIT_S: f64 = 8.0;
/// Two fits this close agree.
const AGREE_S: f64 = 1.0;
/// Up to this long of the track heard is kept (enough for a whole track).
const MAX_ENV_S: f64 = 600.0;

#[derive(Default)]
pub struct LiveLyrics {
    /// The track the state below is for (artist, title).
    key: Option<(String, String)>,
    fetch: Option<mpsc::Receiver<Vec<Line>>>,
    lines: Vec<Line>,
    hook: Vec<bool>,
    // Placing by ear (no play position from the source).
    env: Vec<f32>,
    acc: (f32, u32),
    ema: f32,
    /// The agreed offset (lyric time + offset = time since the track came
    /// on) and the last fit's, waiting for agreement.
    fit: Option<f64>,
    cand: Option<f64>,
    next_fit: f64,
    /// The fine timing (`lyrics::refine`: line stamps run early), seconds
    /// added to every line, and when to look at it again.
    fine: f64,
    next_fine: f64,
    /// The last line put up (index), so each shows once per pass.
    shown: Option<usize>,
}

impl LiveLyrics {
    /// Call every frame. `since`: when the track came on. Returns a line to
    /// put up now.
    pub fn tick(
        &mut self,
        track: Option<&Track>,
        since: Option<Instant>,
        f: &Frame,
        mode: LiveLyricsMode,
        online: bool,
    ) -> Option<Show> {
        let Some(t) = track.filter(|_| mode.on()) else {
            if self.key.is_some() {
                *self = Self::default();
                set_status("");
            }
            return None;
        };
        let key = (t.artist.clone(), t.title.clone());
        if self.key.as_ref() != Some(&key) {
            *self = Self::default();
            self.key = Some(key.clone());
            if !online {
                set_status("off: online lyrics lookups are off (Settings)");
                return None;
            }
            if t.artist.is_empty() || t.title.is_empty() {
                set_status("no artist and title to look up");
                return None;
            }
            set_status(format!("looking up {} - {}", t.artist, t.title));
            let (tx, rx) = mpsc::channel();
            let (artist, title, dur) = (t.artist.clone(), t.title.clone(), t.duration);
            std::thread::Builder::new()
                .name("live-lyrics".into())
                .spawn(move || {
                    let lines = std::panic::catch_unwind(|| fetch(&artist, &title, dur)).unwrap_or_default();
                    let _ = tx.send(lines);
                })
                .ok();
            self.fetch = Some(rx);
        }
        if let Some(rx) = &self.fetch {
            match rx.try_recv() {
                Ok(lines) => {
                    self.fetch = None;
                    self.hook = hooks(&lines);
                    set_status(if lines.is_empty() {
                        "no timed lyrics found for this track".to_string()
                    } else {
                        format!("{} lines, {} in choruses", lines.len(), self.hook.iter().filter(|h| **h).count())
                    });
                    self.lines = lines;
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(_) => self.fetch = None,
            }
        }
        // Where we are in the track, in lyric time.
        let heard = since.map(|s| self.listen(s, f));
        let pos = match t.pos {
            Some(p) => Some(p.now()),
            None => self.by_ear(heard?),
        };
        let pos = pos?;
        if self.lines.is_empty() {
            return None;
        }
        // Fine timing from the last two minutes heard (env time = lyric
        // time + heard - pos; a seek inside that stretch blurs it, and
        // `refine` then finds nothing and keeps the last value).
        if let Some(heard) = heard.filter(|&h| h >= FIRST_FIT_S && h >= self.next_fine && h < MAX_ENV_S) {
            self.next_fine = heard + REFIT_S;
            if let Some(d) = lyrics::refine(&self.lines, &self.env, FPS, heard - pos, heard - 120.0) {
                self.fine = d;
            }
        }
        // The line starting now (a little early: the card takes 0.35 s to
        // come up).
        let at = pos + 0.15 - self.fine;
        let i = self.lines.iter().rposition(|l| l.t0 <= at)?;
        let l = &self.lines[i];
        if at - l.t0 > 0.6 || self.shown == Some(i) {
            // Seeking back to before the shown line lets it show again.
            if self.shown.is_some_and(|s| s > i) {
                self.shown = None;
            }
            return None;
        }
        self.shown = Some(i);
        if mode == LiveLyricsMode::Hooks && !self.hook[i] {
            return None;
        }
        let end = l.t1.min(self.lines.get(i + 1).map_or(f64::MAX, |n| n.t0));
        Some(Show { text: l.text.clone(), secs: (end - l.t0).clamp(1.5, 6.0) })
    }

    /// Add this frame to the vocal curve; returns the seconds heard of the
    /// track.
    fn listen(&mut self, since: Instant, f: &Frame) -> f64 {
        let heard = since.elapsed().as_secs_f64();
        // The vocal curve, as `ai::vocal_curve` makes it from a file:
        // tonal mid-band share of a loud enough signal, eased over ~1 s.
        let raw = if f.silent { 0.0 } else { vocal_now(f) };
        self.acc.0 += raw;
        self.acc.1 += 1;
        let want = ((heard * FPS) as usize).min((MAX_ENV_S * FPS) as usize);
        while self.env.len() < want {
            let v = if self.acc.1 > 0 { self.acc.0 / self.acc.1 as f32 } else { 0.0 };
            self.ema += 0.5 * (v - self.ema);
            self.env.push(self.ema);
            self.acc = (0.0, 0);
        }
        heard
    }

    /// Place the track by matching the live singing to the lyric times.
    fn by_ear(&mut self, heard: f64) -> Option<f64> {
        if !self.lines.is_empty() && heard >= FIRST_FIT_S && heard >= self.next_fit && heard < MAX_ENV_S {
            self.next_fit = heard + REFIT_S;
            // The track came on up to 4 minutes before we heard it (mixed
            // in from its intro, or the history file lagging) or a little
            // after (loaded early).
            let (off, prom, placed) = lyrics::align_live(&self.lines, &self.env, FPS, -240.0, 30.0, 8.0);
            if placed {
                if self.cand.is_some_and(|c| (c - off).abs() < AGREE_S) {
                    if self.fit.is_none() {
                        set_status(format!("placed by ear ({prom:.1})"));
                    }
                    self.fit = Some(off);
                }
                self.cand = Some(off);
            } else if self.fit.is_none() {
                set_status("listening for the singing to place the lyrics");
            }
        }
        // Lyric time = time since the track came on - offset.
        self.fit.map(|off| heard - off)
    }
}

/// The analyser's spectrum as a vocal measure (`ai::vocal_envelope` from
/// the 32 log bins: 30 Hz-16 kHz; 11..25 is about 250 Hz-4 kHz).
fn vocal_now(f: &Frame) -> f32 {
    let s = &f.spectrum;
    let total: f32 = s.iter().map(|v| v * v).sum::<f32>().max(1e-9);
    let mid = &s[11..25];
    let share = mid.iter().map(|v| v * v).sum::<f32>() / total;
    let mean = mid.iter().sum::<f32>() / mid.len() as f32;
    let geo = (mid.iter().map(|v| v.max(1e-4).ln()).sum::<f32>() / mid.len() as f32).exp();
    let flat = if mean > 1e-6 { (geo / mean).clamp(0.0, 1.0) } else { 1.0 };
    let loud = (f.lvl4[1] + f.lvl4[2]).min(1.0);
    share * (1.0 - flat) * loud
}

/// Lines sung more than once (by their words), at least two words long.
fn hooks(lines: &[Line]) -> Vec<bool> {
    let norm = |s: &str| {
        s.to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric() || c.is_whitespace())
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let keys: Vec<String> = lines.iter().map(|l| norm(&l.text)).collect();
    keys.iter()
        .map(|k| k.split(' ').count() >= 2 && keys.iter().filter(|o| *o == k).count() >= 2)
        .collect()
}

/// The track's timed lines from LRCLIB (cached), or none.
fn fetch(artist: &str, title: &str, duration: f64) -> Vec<Line> {
    // A network failure is retried a few times (it isn't cached).
    for attempt in 0..3 {
        match lyrics::lrclib_cached(artist, title, "", duration) {
            Ok(Some(f)) if !f.instrumental => {
                let lf = lyrics::parse_lyricsfile(&f.lyricsfile);
                let mut lines = if !lf.is_empty() { lf } else { lyrics::parse_lrc(&f.synced) };
                lyrics::fill_words(&mut lines);
                return lines;
            }
            Ok(_) => return Vec::new(),
            Err(e) => {
                eprintln!("live lyrics: {e:#}");
                std::thread::sleep(Duration::from_secs(5 << attempt));
            }
        }
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nowplaying::PlayPos;

    fn line(t0: f64, t1: f64, text: &str) -> Line {
        Line { t0, t1, text: text.into(), words: vec![] }
    }

    #[test]
    fn choruses_are_lines_sung_twice() {
        let l = [line(0.0, 2.0, "Red lights, red lights"), line(3.0, 5.0, "Oh"), line(6.0, 8.0, "red LIGHTS red lights!"), line(9.0, 10.0, "Oh")];
        assert_eq!(hooks(&l), [true, false, true, false]);
    }

    #[test]
    fn exact_position_puts_each_chorus_up_once() {
        let mut ll = LiveLyrics::default();
        let mut t = Track { artist: "A".into(), title: "T".into(), ..Default::default() };
        let f = Frame::default();
        // Lines already fetched.
        ll.key = Some(("A".into(), "T".into()));
        ll.lines = vec![line(10.0, 13.0, "Red lights"), line(14.0, 16.0, "Verse line"), line(20.0, 23.0, "Red lights")];
        ll.hook = hooks(&ll.lines);
        let mut at = |p: f64, ll: &mut LiveLyrics| {
            t.pos = Some(PlayPos { secs: p, at: Instant::now() });
            ll.tick(Some(&t), None, &f, LiveLyricsMode::Hooks, true).map(|s| s.text)
        };
        assert_eq!(at(9.0, &mut ll), None);
        assert_eq!(at(10.0, &mut ll).as_deref(), Some("Red lights"));
        assert_eq!(at(10.1, &mut ll), None, "once");
        assert_eq!(at(14.0, &mut ll), None, "not a chorus");
        assert_eq!(at(20.05, &mut ll).as_deref(), Some("Red lights"));
        // Seek back: it plays again.
        assert_eq!(at(10.0, &mut ll).as_deref(), Some("Red lights"));
    }

    #[test]
    fn live_alignment_finds_where_the_track_is() {
        // Singing in 4 s stretches with gaps; we started hearing the track
        // 37 s in, so the lyrics sit 37 s earlier in what we heard.
        // Irregular line lengths and gaps, as real songs are.
        let mut t = 20.0;
        let lines: Vec<Line> = (0..30u32)
            .map(|k| {
                let h = k.wrapping_mul(2654435761) >> 16;
                let len = 2.0 + (h % 40) as f64 / 10.0;
                let gap = 1.0 + ((h >> 6) % 60) as f64 / 10.0;
                let l = line(t, t + len, "la la");
                t += len + gap;
                l
            })
            .collect();
        let late = 37.0;
        let env: Vec<f32> = (0..(120.0 * FPS) as usize)
            .map(|i| {
                let song_t = i as f64 / FPS + late;
                let sung = lines.iter().any(|l| song_t >= l.t0 && song_t < l.t1);
                if sung { 0.6 } else { 0.1 }
            })
            .collect();
        let (off, _, placed) = lyrics::align_live(&lines, &env, FPS, -240.0, 30.0, 8.0);
        assert!(placed);
        assert!((off + late).abs() < 0.3, "{off}");
    }

    #[test]
    fn a_strictly_repeating_song_is_not_placed() {
        // Every 7 s the same: any whole period fits as well, so no guess.
        let lines: Vec<Line> = (0..30).map(|k| line(20.0 + k as f64 * 7.0, 24.0 + k as f64 * 7.0, "la")).collect();
        let env: Vec<f32> = (0..(120.0 * FPS) as usize)
            .map(|i| {
                let t = i as f64 / FPS + 37.0;
                if lines.iter().any(|l| t >= l.t0 && t < l.t1) { 0.6 } else { 0.1 }
            })
            .collect();
        assert!(!lyrics::align_live(&lines, &env, FPS, -240.0, 30.0, 8.0).2);
    }
}
