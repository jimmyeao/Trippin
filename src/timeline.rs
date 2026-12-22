//! Timelines: a multi-song cue sheet — Clipchamp-style song regions ("clips")
//! laid out on one global timeline in seconds, with visual cues pinned to
//! beats inside each clip.
//!
//! Docs are JSON in `<config>/timelines/*.json`. Cues fire while the show
//! plays (the player's playhead drives dispatch) or, with follow-live on,
//! when the onset-envelope matcher recognises a clip's track playing in the
//! room and locks to the right bar.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::config::{Action, Fx, Mode, Settings, Tristate};
use crate::panel::Status;

/// A song region on the global timeline — where a track sits in the show,
/// plus the offline analysis the strip and live matcher need.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Clip {
    /// Audio file path (playback needs it; the strip doesn't).
    pub song: PathBuf,
    pub name: String,
    /// Global timeline seconds where this clip starts.
    pub offset_s: f64,
    pub bpm: f64,
    /// Seconds *within the song* where beat 0 sits.
    pub first_beat: f64,
    pub duration_s: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub onsets: Vec<f32>,
    #[serde(default)]
    pub onset_fps: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overview: Vec<f32>,
    /// Seconds the user slid the lyrics by in the editor (to line a remix
    /// up by hand); any shift counts as placed.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub lyrics_shift_s: f64,
    /// Song seconds of each grid beat from `first_beat` on, for a song
    /// whose tempo moves (`beats::tempo_map`); empty: one tempo, `bpm`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beat_times: Vec<f64>,
    /// The phrase grid, as beats where a run of 4-bar phrases starts (each
    /// runs to the next mark): the AI builder's, or the user's after a
    /// shift in the editor (an edit that drops a bar moves every phrase
    /// after it). Empty: phrases every 4 bars from beat 0. The AI builder
    /// phrases on these when they're set.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub phrases: Vec<f64>,
}

/// Beat -> song seconds on a grid: the beat map when there is one (beat k
/// at `times[k]`, straight between, the end beats' spacing carried on past
/// either end), else `first_beat + beat * 60 / bpm`.
pub fn grid_time(bpm: f64, first_beat: f64, times: &[f64], beat: f64) -> f64 {
    let n = times.len();
    if n < 2 {
        return first_beat + beat * 60.0 / bpm;
    }
    if beat <= 0.0 {
        return times[0] + beat * (times[1] - times[0]);
    }
    let k = beat.floor() as usize;
    if k >= n - 1 {
        return times[n - 1] + (beat - (n - 1) as f64) * (times[n - 1] - times[n - 2]);
    }
    times[k] + (beat - k as f64) * (times[k + 1] - times[k])
}

/// Song seconds -> beat on a grid (`grid_time`'s inverse).
pub fn grid_beat(bpm: f64, first_beat: f64, times: &[f64], t: f64) -> f64 {
    let n = times.len();
    if n < 2 {
        return (t - first_beat) * bpm / 60.0;
    }
    if t <= times[0] {
        return (t - times[0]) / (times[1] - times[0]);
    }
    if t >= times[n - 1] {
        return (n - 1) as f64 + (t - times[n - 1]) / (times[n - 1] - times[n - 2]);
    }
    let k = times.partition_point(|&x| x <= t) - 1;
    k as f64 + (t - times[k]) / (times[k + 1] - times[k])
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

impl Clip {
    pub fn from_song(song: &crate::song::Song, offset_s: f64) -> Self {
        Self {
            song: song.path.clone(),
            name: song.name.clone(),
            offset_s,
            bpm: song.bpm,
            first_beat: song.first_beat,
            duration_s: song.duration,
            onsets: song.onsets.clone(),
            onset_fps: song.onset_fps,
            overview: song.overview.clone(),
            lyrics_shift_s: 0.0,
            beat_times: song.beat_times.clone(),
            phrases: Vec::new(),
        }
    }

    /// Beats where each phrase starts, up to `end` beats (see `phrases`).
    pub fn phrase_lines(&self, end: f64) -> Vec<f64> {
        let marks: Vec<f64> = if self.phrases.is_empty() { vec![0.0] } else { self.phrases.clone() };
        let mut out = Vec::new();
        for (k, &m) in marks.iter().enumerate() {
            let stop = marks.get(k + 1).copied().unwrap_or(end).min(end);
            let mut b = m;
            while b < stop - 1e-6 {
                out.push(b);
                b += 16.0;
            }
        }
        out
    }

    /// Clip-local seconds → beat position (beat 0 = first_beat).
    pub fn beat_at(&self, local_s: f64) -> f64 {
        grid_beat(self.bpm, self.first_beat, &self.beat_times, local_s)
    }
    /// Beat position → clip-local seconds.
    pub fn time_at(&self, beat: f64) -> f64 {
        grid_time(self.bpm, self.first_beat, &self.beat_times, beat)
    }
    /// Cue beat → global timeline seconds.
    pub fn cue_time(&self, beat: f64) -> f64 {
        self.offset_s + self.time_at(beat)
    }
    pub fn end_s(&self) -> f64 {
        self.offset_s + self.duration_s
    }
    /// Beats spanned by the clip (from first_beat to its end).
    #[cfg(test)]
    pub fn total_beats(&self) -> f64 {
        self.beat_at(self.duration_s).max(0.0)
    }
    pub fn contains_s(&self, t: f64) -> bool {
        t >= self.offset_s && t < self.end_s()
    }
}

/// A visual action pinned to a beat inside one clip. `beat` counts from 0 at
/// the clip's `first_beat`, so integer beats are the grid and quarters are
/// `x.25`/`x.5`/`x.75`. The cue moves with its clip if the clip is dragged.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Cue {
    /// Index into `Timeline::clips`.
    #[serde(default)]
    pub clip: usize,
    pub beat: f64,
    /// Block length in beats — cues are Resolve-style blocks on the lane.
    /// Point actions ignore it; toggle kinds fire their `end_kind` when the
    /// block ends (e.g. `Blackout(true)` switches back off).
    #[serde(default = "default_beats")]
    pub beats: f64,
    pub kind: CueKind,
}

fn default_beats() -> f64 {
    4.0
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum CueKind {
    /// Jump straight to a named scene.
    Scene(String),
    NextScene,
    PrevScene,
    /// Auto / Manual / Static.
    Mode(Mode),
    /// Dancer overlay on/off.
    Dancer(bool),
    /// Jump to a named routine clip.
    Clip(String),
    NextClip,
    NextLook,
    /// `None` = back to auto-pilot look.
    Look(Option<usize>),
    /// Motion-trail echoes on the dancer (all looks).
    Trails(bool),
    Canon(Tristate),
    Blackout(bool),
    /// Hard strobe for the block's length: the picture cuts on and off on
    /// the eighth notes, beat-synced, with no fade (blackout eases over a
    /// third of a second — far too slow for a strobe).
    Strobe(bool),
    /// Fade the picture to black over the block's span, releasing at the
    /// end — the gentle alternative to cutting to `void`.
    FadeOut,
    /// Apply a transform (also turns auto-pick off).
    Fx(Fx),
    FxAuto(bool),
    /// Switch the global colour palette (latches until the next palette cue).
    Palette(String),
    /// The lens & film finish for the show from here on (latches); it wins
    /// over the global and per-scene finishes until the show ends.
    Finish(crate::config::Finish),
    /// How scene changes from here move (latches): a cut, a dissolve, a
    /// zoom through, a whip pan or a white flash.
    Transition(Transition),
    /// Echo trails for the block's span, building from a third of `amount`
    /// to all of it by the block's end (a build into a drop).
    Echo(f32),
    /// An accent overlay (`shaders/accents/<name>.wgsl`) over the scene for
    /// the block's span.
    Accent(String),
    /// Scene speed for the block's span: from 1x at its start to `x` at its
    /// end (a build or deceleration), back to 1x after it.
    Drive(f32),
    /// Show a text overlay (lane 0/1 chooses which of the two text tracks).
    Text(crate::text::TextSpec),
    /// Internal: fired when a Text block's end passes — fades that lane out.
    TextOff(u8),
}

impl CueKind {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Scene(_) => "Scene",
            Self::NextScene => "Next scene",
            Self::PrevScene => "Prev scene",
            Self::Mode(_) => "Mode",
            Self::Dancer(_) => "Dancer",
            Self::Clip(_) => "Routine",
            Self::NextClip => "Next routine",
            Self::NextLook => "Next look",
            Self::Look(_) => "Look",
            Self::Trails(_) => "Trails",
            Self::Canon(_) => "Canon",
            Self::Blackout(_) => "Blackout",
            Self::Strobe(_) => "Strobe",
            Self::FadeOut => "Fade out",
            Self::Fx(_) => "Transform",
            Self::FxAuto(_) => "Auto FX",
            Self::Palette(_) => "Palette",
            Self::Finish(_) => "Finish",
            Self::Transition(_) => "Transition",
            Self::Echo(_) => "Echo",
            Self::Accent(_) => "Accent",
            Self::Drive(_) => "Drive",
            Self::Text(_) => "Text",
            Self::TextOff(_) => "Text off",
        }
    }

    /// Editor cue track: 0 scenes · 1 dancer · 2 fx · 3 show · 4-5 text lanes.
    /// A block's track is derived from its kind, so it can't be dragged sideways.
    pub fn track(&self) -> usize {
        match self {
            Self::Scene(_) | Self::NextScene | Self::PrevScene => 0,
            Self::Dancer(_)
            | Self::Clip(_)
            | Self::NextClip
            | Self::NextLook
            | Self::Look(_)
            | Self::Trails(_)
            | Self::Canon(_) => 1,
            Self::Fx(_) | Self::FxAuto(_) | Self::Echo(_) | Self::Accent(_) | Self::Drive(_) => 2,
            Self::Mode(_)
            | Self::Blackout(_)
            | Self::Strobe(_)
            | Self::FadeOut
            | Self::Palette(_)
            | Self::Finish(_)
            | Self::Transition(_) => 3,
            Self::Text(s) => 4 + (s.lane as usize % crate::text::TEXT_SLOTS),
            Self::TextOff(lane) => 4 + (*lane as usize % crate::text::TEXT_SLOTS),
        }
    }

    /// What fires when the cue's block ends. Only *durational* kinds
    /// release — a blackout flash or a text card lives for the block's
    /// span. State kinds latch instead: `Dancer(true)`, `Fx`, `Canon` stay
    /// in effect until an explicit off/auto cue, so a block's length is
    /// just visual.
    pub fn end_kind(&self) -> Option<CueKind> {
        match self {
            Self::Blackout(true) => Some(Self::Blackout(false)),
            Self::Strobe(true) => Some(Self::Strobe(false)),
            Self::Text(s) => Some(Self::TextOff(s.lane)),
            _ => None,
        }
    }

    /// Short text for a block on the lane.
    pub fn text(&self) -> String {
        match self {
            Self::Scene(n) => n.clone(),
            Self::Clip(n) => n.clone(),
            Self::Mode(m) => format!("{m:?}"),
            Self::Canon(c) => format!("canon {c:?}"),
            Self::Trails(on) => format!("trails {}", if *on { "on" } else { "off" }),
            Self::Dancer(on) => format!("dancer {}", if *on { "on" } else { "off" }),
            Self::Blackout(on) => format!("blackout {}", if *on { "on" } else { "off" }),
            Self::Strobe(on) => format!("strobe {}", if *on { "on" } else { "off" }),
            Self::FadeOut => "fade out".into(),
            Self::Fx(f) => f.label().to_string(),
            Self::FxAuto(on) => format!("auto FX {}", if *on { "on" } else { "off" }),
            Self::Look(l) => match l {
                Some(i) => format!("look {}", i + 1),
                None => "auto look".into(),
            },
            Self::Palette(n) => format!("palette {n}"),
            Self::Finish(f) => format!("finish {}", f.describe()),
            Self::Transition(t) => format!("transition {}", t.name()),
            Self::Echo(a) => format!("echo {a:.1}"),
            Self::Accent(n) => format!("accent {n}"),
            Self::Drive(x) => format!("drive {x:.1}x"),
            Self::Text(s) => format!("\"{}\"", s.text),
            _ => self.label().to_lowercase(),
        }
    }
}

/// How a show's scene changes move (`CueKind::Transition`).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Transition {
    #[default]
    Cut,
    /// The old scene fades out over the new one (~2 beats).
    Dissolve,
    /// The old scene rushes at the camera and opens (~1 beat).
    Zoom,
    /// The old scene slides off sideways, motion-blurred (~3/4 beat).
    Whip,
    /// A white flash on the cut.
    Flash,
    /// The new scene opens out of the middle in a growing circle, a neon
    /// rim on its edge (~1 beat).
    Iris,
    /// The same as a hexagon, turning as it grows.
    Hex,
    /// A chevron sweeps across, the new scene behind it.
    Chevron,
}

impl Transition {
    pub const ALL: [Transition; 8] =
        [Self::Cut, Self::Dissolve, Self::Zoom, Self::Whip, Self::Flash, Self::Iris, Self::Hex, Self::Chevron];

    pub fn name(self) -> &'static str {
        match self {
            Self::Cut => "cut",
            Self::Dissolve => "dissolve",
            Self::Zoom => "zoom",
            Self::Whip => "whip",
            Self::Flash => "flash",
            Self::Iris => "iris",
            Self::Hex => "hex",
            Self::Chevron => "chevron",
        }
    }

    pub fn from_name(n: &str) -> Option<Self> {
        let n = n.trim().to_ascii_lowercase();
        Self::ALL.into_iter().find(|t| t.name() == n).or(match n.as_str() {
            "fade" | "crossfade" | "xfade" => Some(Self::Dissolve),
            "zoom_through" | "zoom through" => Some(Self::Zoom),
            "whip_pan" | "whip pan" | "pan" => Some(Self::Whip),
            "hard" | "none" => Some(Self::Cut),
            "circle" | "iris_wipe" | "wipe" => Some(Self::Iris),
            "hexagon" | "hex_wipe" => Some(Self::Hex),
            "chevron_wipe" | "arrow" => Some(Self::Chevron),
            _ => None,
        })
    }

    /// The renderer's kind (`start_transition`) and length in beats; `None`
    /// for a cut or a flash (the flash is the director's cut flash).
    pub fn render(self) -> Option<(u32, f32)> {
        match self {
            Self::Dissolve => Some((1, 2.0)),
            Self::Zoom => Some((2, 1.0)),
            Self::Whip => Some((3, 0.75)),
            Self::Iris => Some((4, 1.0)),
            Self::Hex => Some((5, 1.0)),
            Self::Chevron => Some((6, 1.0)),
            Self::Cut | Self::Flash => None,
        }
    }
}

/// A show's effects at the playhead (`Timeline::show_fx_at`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShowFx {
    pub transition: Transition,
    /// Echo amount and how far through its block.
    pub echo: Option<(f32, f32)>,
    pub accent: Option<String>,
    /// Drive target and how far through its block.
    pub drive: Option<(f32, f32)>,
}

/// What a hotkey/UI action becomes when recorded into the timeline.
/// `s`/`st` are the state *after* the action was applied, so toggles record
/// the state they moved to (a blackout keypress while blacked out records
/// `Blackout(false)` — pressing play reproduces what you saw).
pub fn cue_for_action(action: Action, s: &Settings, st: &Status) -> Option<CueKind> {
    Some(match action {
        Action::NextScene => CueKind::NextScene,
        Action::PrevScene => CueKind::PrevScene,
        Action::ModeAuto => CueKind::Mode(Mode::Auto),
        Action::ModeStatic => CueKind::Mode(Mode::Static),
        Action::ModeManual => CueKind::Mode(Mode::Manual),
        // Toggles record POST-action state: the render thread applies the
        // action asynchronously, so `s` still holds the pre-action values.
        Action::ToggleDancer => CueKind::Dancer(!s.dancer_enabled),
        Action::NextClip => CueKind::NextClip,
        Action::NextStyle => CueKind::NextLook,
        Action::CycleCanon => CueKind::Canon(match s.canon {
            Tristate::Auto => Tristate::On,
            Tristate::On => Tristate::Off,
            Tristate::Off => Tristate::Auto,
        }),
        Action::Blackout => CueKind::Blackout(!st.blackout),
        Action::CycleFx => CueKind::Fx(s.fx.next()),
        _ => return None,
    })
}

/// The show state the playhead implies at a given time — see
/// [`Timeline::state_at`]. Baseline is *everything off*: dancers, FX and
/// text start disabled and the director stays Manual until a cue on some
/// track explicitly turns them on.
#[derive(Clone, Debug)]
pub struct PlayheadState {
    /// Last absolute scene cue, if any.
    pub scene: Option<String>,
    /// Net next/prev steps after the last absolute scene cue (or from the
    /// start of the song when `scene` is `None`).
    pub scene_steps: i64,
    pub mode: Mode,
    pub dancer: bool,
    /// Last absolute routine cue, if any.
    pub clip: Option<String>,
    /// Net next-routine steps after `clip`.
    pub clip_steps: i64,
    /// `Some(l)` = a Look cue ran (`l = None` means "auto look");
    /// `None` = no Look cue yet — leave the setting alone.
    pub look: Option<Option<usize>>,
    pub look_steps: i64,
    pub trails: bool,
    pub canon: Tristate,
    pub blackout: bool,
    pub strobe: bool,
    pub fx: Fx,
    pub fx_auto: bool,
    /// Last palette cue, if any — `None` leaves the user's pick alone.
    pub palette: Option<String>,
    /// Last finish cue, if any — `None` leaves the scene's own finish.
    pub finish: Option<crate::config::Finish>,
    /// Live text card per lane.
    pub text: [Option<crate::text::TextSpec>; crate::text::TEXT_SLOTS],
}

impl Default for PlayheadState {
    fn default() -> Self {
        Self {
            scene: None,
            scene_steps: 0,
            mode: Mode::Manual,
            dancer: false,
            clip: None,
            clip_steps: 0,
            look: None,
            look_steps: 0,
            trails: false,
            canon: Tristate::Auto,
            blackout: false,
            strobe: false,
            fx: Fx::Off,
            fx_auto: false,
            palette: None,
            finish: None,
            text: Default::default(),
        }
    }
}

/// A timeline document — the serialisable show. Each clip carries its
/// `onsets`/`overview` so the strip and the live matcher work without
/// re-decoding audio (playback still needs the audio files themselves).
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Timeline {
    pub name: String,
    #[serde(default)]
    pub clips: Vec<Clip>,
    /// Dancers in this show: off keeps the dancer hidden while the show
    /// plays, whatever its dancer cues say (they stay in the show, so it can
    /// be switched back on), and the AI builder plans none.
    #[serde(default = "yes")]
    pub dancers: bool,
    #[serde(default)]
    pub cues: Vec<Cue>,
    // ---- legacy single-song fields (v1 docs); migrated on load ----
    #[serde(default, skip_serializing)]
    song: Option<PathBuf>,
    #[serde(default, skip_serializing)]
    bpm: Option<f64>,
    #[serde(default, skip_serializing)]
    first_beat: Option<f64>,
    #[serde(default, skip_serializing)]
    duration: Option<f64>,
    #[serde(default, skip_serializing)]
    onsets: Option<Vec<f32>>,
    #[serde(default, skip_serializing)]
    onset_fps: Option<f64>,
    #[serde(default, skip_serializing)]
    overview: Option<Vec<f32>>,
}

impl Default for Timeline {
    fn default() -> Self {
        Self {
            name: "untitled".into(),
            clips: Vec::new(),
            dancers: true,
            cues: Vec::new(),
            song: None,
            bpm: None,
            first_beat: None,
            duration: None,
            onsets: None,
            onset_fps: None,
            overview: None,
        }
    }
}

impl Timeline {
    /// The clip (if any) covering global time `t`.
    pub fn clip_at(&self, t: f64) -> Option<(usize, &Clip)> {
        self.clips.iter().enumerate().find(|(_, c)| c.contains_s(t))
    }

    /// End of the last clip on the timeline.
    pub fn end_s(&self) -> f64 {
        self.clips.iter().map(|c| c.end_s()).fold(0.0, f64::max)
    }

    /// Where a dropped/added clip would go: the current end of the timeline.
    pub fn next_offset_s(&self) -> f64 {
        self.end_s()
    }

    /// Append a decoded song as a clip at the end of the timeline. A fresh
    /// "untitled" doc takes the song's name.
    pub fn add_song(&mut self, song: &crate::song::Song) {
        let clip = Clip::from_song(song, self.next_offset_s());
        if self.clips.is_empty() && self.name == "untitled" {
            self.name = song.name.clone();
        }
        self.clips.push(clip);
    }

    /// Playback regions for the show player — clips whose audio file has
    /// been decoded into `songs`, in offset order.
    pub fn regions(
        &self,
        songs: &std::collections::HashMap<PathBuf, Arc<crate::song::Song>>,
    ) -> Vec<crate::song::Region> {
        let mut out: Vec<_> = self
            .clips
            .iter()
            .filter_map(|c| {
                songs.get(&c.song).map(|s| crate::song::Region {
                    offset_s: c.offset_s,
                    song: s.clone(),
                })
            })
            .collect();
        out.sort_by(|a, b| a.offset_s.total_cmp(&b.offset_s));
        out
    }

    /// Global seconds for a cue (None if its clip index is dangling).
    pub fn cue_time(&self, cue: &Cue) -> Option<f64> {
        self.clips.get(cue.clip).map(|c| c.cue_time(cue.beat))
    }

    /// Starts the clip's phrase at `line` (a phrase start, in beats) `delta`
    /// beats later (negative: earlier), and moves every later phrase and
    /// every cue of the clip from `line` on with it: scenes, effects and text
    /// keep their place in the music. Moving earlier, the cues it runs over
    /// that the moved ones replace (the same kind, from the first moved one
    /// on) go. Cues that ran to the song's end still do.
    pub fn shift_phrase(&mut self, clip: usize, line: f64, delta: f64) {
        let Some(c) = self.clips.get_mut(clip) else { return };
        let end = c.beat_at(c.duration_s).max(0.0);
        if c.phrases.is_empty() {
            c.phrases.push(0.0);
        }
        let mut marks: Vec<f64> = c.phrases.iter().copied().filter(|&m| m < line - 1e-6).collect();
        marks.push(line + delta);
        marks.extend(c.phrases.iter().filter(|&&m| m > line + 1e-6).map(|&m| m + delta));
        marks.retain(|&m| m >= -1e-6 && m < end);
        marks.sort_by(f64::total_cmp);
        marks.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        c.phrases = marks;
        let moved: Vec<bool> = self.cues.iter().map(|q| q.clip == clip && q.beat >= line - 1e-6).collect();
        if delta < 0.0 {
            // The first moved cue of each kind takes over from there.
            let mut first: Vec<(std::mem::Discriminant<CueKind>, usize, f64)> = Vec::new();
            for (q, &m) in self.cues.iter().zip(&moved) {
                if m {
                    let key = (std::mem::discriminant(&q.kind), q.kind.track());
                    let nb = q.beat + delta;
                    match first.iter_mut().find(|f| (f.0, f.1) == key) {
                        Some(f) => f.2 = f.2.min(nb),
                        None => first.push((key.0, key.1, nb)),
                    }
                }
            }
            let mut i = 0;
            self.cues.retain(|q| {
                let keep = moved[i]
                    || q.clip != clip
                    || !first.iter().any(|f| {
                        (f.0, f.1) == (std::mem::discriminant(&q.kind), q.kind.track())
                            && q.beat >= f.2 - 1e-6
                            && q.beat < line - 1e-6
                    });
                i += 1;
                keep
            });
        }
        for q in self.cues.iter_mut().filter(|q| q.clip == clip && q.beat >= line - 1e-6) {
            let to_end = q.beat + q.beats >= end - 1e-3;
            q.beat = (q.beat + delta).max(0.0);
            if to_end {
                q.beats = (end - q.beat).max(0.0);
            } else {
                q.beats = q.beats.min((end - q.beat).max(0.0));
            }
        }
        self.cues.retain(|q| q.clip != clip || q.beat < end);
        self.sort_cues();
    }

    /// Keep cues ordered by global position; call after any edit or load.
    pub fn sort_cues(&mut self) {
        // Global time needs clip offsets — copy them out so the sort
        // doesn't borrow `self` while sorting `self.cues`.
        let mut cues = std::mem::take(&mut self.cues);
        let clips = &self.clips;
        let t_of = |c: &Cue| -> f64 { clips.get(c.clip).map_or(f64::MAX, |k| k.cue_time(c.beat)) };
        cues.sort_by(|a, b| t_of(a).total_cmp(&t_of(b)));
        self.cues = cues;
    }

    /// Cues whose global time lies in (after_s, up_to_s].
    #[cfg(test)]
    pub fn cues_between_s(&self, after_s: f64, up_to_s: f64) -> Vec<&Cue> {
        self.cues
            .iter()
            .filter(|c| {
                self.cue_time(c)
                    .is_some_and(|t| t > after_s && t <= up_to_s)
            })
            .collect()
    }

    /// Global end time of a cue block (start + beats→seconds in its clip).
    pub fn cue_end_s(&self, cue: &Cue) -> Option<f64> {
        let c = self.clips.get(cue.clip)?;
        Some(c.cue_time(cue.beat + cue.beats.max(0.0)))
    }

    /// Everything the playhead crosses in (after_s, up_to_s], ordered: cue
    /// starts fire their `kind`, block ends fire the toggle's `end_kind`.
    pub fn edges_between_s(&self, after_s: f64, up_to_s: f64) -> Vec<CueKind> {
        let mut edges: Vec<(f64, CueKind)> = Vec::new();
        for c in &self.cues {
            if let Some(t) = self.cue_time(c) {
                if t > after_s && t <= up_to_s {
                    edges.push((t, c.kind.clone()));
                }
            }
            if let (Some(e), Some(off)) = (self.cue_end_s(c), c.kind.end_kind()) {
                if e > after_s && e <= up_to_s {
                    edges.push((e, off));
                }
            }
        }
        edges.sort_by(|a, b| a.0.total_cmp(&b.0));
        edges.into_iter().map(|(_, k)| k).collect()
    }

    /// A live DJ seek or a stalled renderer may cross many cue edges.
    /// Reconstruct the state once instead of leaving missed end events
    /// latched or playing a burst of stale cues.
    pub fn playback_update(&self, after_s: f64, t: f64) -> (Option<PlayheadState>, Vec<CueKind>) {
        if (t - after_s).abs() > 4.0 {
            (Some(self.state_at(t)), Vec::new())
        } else {
            (None, self.edges_between_s(after_s, t))
        }
    }

    /// What "played straight through to `t`" would leave switched on —
    /// folded from every cue edge at or before it. Applied when playback
    /// starts and after every seek, so the visuals match the playhead
    /// instead of whatever the last-fired cues happened to leave behind.
    pub fn state_at(&self, t: f64) -> PlayheadState {
        let mut st = PlayheadState::default();
        for k in self.edges_between_s(f64::NEG_INFINITY, t) {
            match k {
                CueKind::Scene(n) => {
                    st.scene = Some(n);
                    st.scene_steps = 0;
                }
                CueKind::NextScene => st.scene_steps += 1,
                CueKind::PrevScene => st.scene_steps -= 1,
                CueKind::Mode(m) => st.mode = m,
                CueKind::Dancer(b) => st.dancer = b,
                CueKind::Clip(n) => {
                    st.clip = Some(n);
                    st.clip_steps = 0;
                    st.dancer = true;
                }
                CueKind::NextClip => {
                    st.clip_steps += 1;
                    st.dancer = true;
                }
                CueKind::NextLook => st.look_steps += 1,
                CueKind::Look(l) => {
                    st.look = Some(l);
                    st.look_steps = 0;
                }
                CueKind::Trails(b) => st.trails = b,
                CueKind::Canon(c) => st.canon = c,
                CueKind::Blackout(b) => st.blackout = b,
                CueKind::Strobe(b) => st.strobe = b,
                // Positional ramp — driven per frame, no folded state.
                CueKind::FadeOut => {}
                CueKind::Fx(f) => {
                    st.fx = f;
                    st.fx_auto = false;
                }
                CueKind::FxAuto(b) => st.fx_auto = b,
                CueKind::Palette(n) => st.palette = Some(n),
                CueKind::Finish(f) => st.finish = Some(f),
                // Positional: read per frame (`show_fx_at`), no folded state.
                CueKind::Transition(_) | CueKind::Echo(_) | CueKind::Accent(_) | CueKind::Drive(_) => {}
                CueKind::Text(spec) => {
                    let lane = spec.lane as usize % crate::text::TEXT_SLOTS;
                    st.text[lane] = Some(spec);
                }
                CueKind::TextOff(l) => {
                    st.text[l as usize % crate::text::TEXT_SLOTS] = None;
                }
            }
        }
        st
    }

    /// What the `sign` scene should spell at `t`: `None` when the sign isn't
    /// on air from a scene cue here, `Some(None)` for a sign block with no
    /// words (it spells the title line), else the whole sung line. The AI
    /// puts every word in a cue of its own, a quarter beat for some, and the
    /// sign used to spell only the cues live that instant: "WHITE" flashed
    /// and was replaced by "WAVE", and the title showed before the first word
    /// and after the last (owner). Now a block's words are grouped into
    /// lines (a gap over `LINE_GAP_S` starts the next) and the line under the
    /// playhead, or the first one before it starts, is spelled whole and held
    /// until the next line or the block's end.
    pub fn sign_text_at(&self, t: f64, sign: &str) -> Option<Option<String>> {
        const LINE_GAP_S: f64 = 1.5;
        let (ci, clip) = self.clip_at(t)?;
        let mut scenes: Vec<(f64, &str)> = self
            .cues
            .iter()
            .filter(|c| c.clip == ci)
            .filter_map(|c| match &c.kind {
                // A show saved before a scene was replaced names the old id.
                CueKind::Scene(n) => Some((self.cue_time(c)?, crate::config::scene_successor(n))),
                _ => None,
            })
            .collect();
        scenes.sort_by(|a, b| a.0.total_cmp(&b.0));
        let k = scenes.iter().rposition(|s| s.0 <= t)?;
        if scenes[k].1 != sign {
            return None;
        }
        let (start, end) = (scenes[k].0, scenes.get(k + 1).map_or(clip.end_s(), |s| s.0));
        let mut texts: Vec<(f64, f64, &str)> = self
            .cues
            .iter()
            .filter(|c| c.clip == ci)
            .filter_map(|c| match &c.kind {
                CueKind::Text(s) if !s.text.trim().is_empty() => Some((self.cue_time(c)?, self.cue_end_s(c)?, s.text.trim())),
                _ => None,
            })
            .filter(|x| x.0 >= start - 0.05 && x.0 < end)
            .collect();
        texts.sort_by(|a, b| a.0.total_cmp(&b.0));
        // Lines: (first start, words).
        let mut lines: Vec<(f64, String)> = Vec::new();
        let mut last_end = f64::NEG_INFINITY;
        for (s0, e0, w) in texts {
            let up = w.to_uppercase();
            match lines.last_mut() {
                Some(l) if s0 - last_end <= LINE_GAP_S => {
                    // A card repeating the line's last words (the AI's held
                    // phrase) adds nothing.
                    if !l.1.to_uppercase().ends_with(&up) {
                        l.1.push(' ');
                        l.1.push_str(w);
                    }
                }
                _ => lines.push((s0, w.to_string())),
            }
            last_end = last_end.max(e0);
        }
        let line = lines.iter().rev().find(|l| l.0 <= t).or(lines.first());
        Some(line.map(|l| l.1.clone()))
    }

    /// The show's effects at global time `t`: the latched transition style,
    /// and the echo, accent and drive blocks under the playhead with how far
    /// through each it is (0..1). Read every frame while a show plays, so a
    /// seek lands right without folding state.
    pub fn show_fx_at(&self, t: f64) -> ShowFx {
        let mut fx = ShowFx::default();
        let mut trans_at = f64::NEG_INFINITY;
        for c in &self.cues {
            let Some(s) = self.cue_time(c) else { continue };
            if let CueKind::Transition(k) = &c.kind {
                if s <= t && s >= trans_at {
                    trans_at = s;
                    fx.transition = *k;
                }
                continue;
            }
            let Some(e) = self.cue_end_s(c) else { continue };
            if t < s || t >= e {
                continue;
            }
            let p = ((t - s) / (e - s).max(0.05)).clamp(0.0, 1.0) as f32;
            match &c.kind {
                CueKind::Echo(a) => fx.echo = Some((*a, p)),
                CueKind::Accent(n) => fx.accent = Some(n.clone()),
                CueKind::Drive(x) => fx.drive = Some((*x, p)),
                _ => {}
            }
        }
        fx
    }

    /// Re-index cues after a clip is removed (indices above shift down).
    pub fn remove_clip(&mut self, i: usize) {
        if i < self.clips.len() {
            self.clips.remove(i);
            self.cues.retain(|c| c.clip != i);
            for c in &mut self.cues {
                if c.clip > i {
                    c.clip -= 1;
                }
            }
        }
    }

    pub fn save(&self, dir: &Path) -> Result<PathBuf> {
        std::fs::create_dir_all(dir).context("create timelines dir")?;
        let file = dir.join(format!("{}.json", sanitize(&self.name)));
        let json = serde_json::to_string_pretty(self).context("encode timeline")?;
        std::fs::write(&file, json).with_context(|| format!("write {}", file.display()))?;
        Ok(file)
    }

    pub fn load(path: &Path) -> Result<Self> {
        let text =
            std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
        let mut doc: Self =
            serde_json::from_str(&text).with_context(|| format!("parse {}", path.display()))?;
        // v1 migration: a bare `song` field becomes clip 0, its cues point at it.
        if doc.clips.is_empty() {
            if let Some(song) = doc.song.take() {
                doc.clips.push(Clip {
                    song,
                    name: doc.name.clone(),
                    offset_s: 0.0,
                    bpm: doc.bpm.take().unwrap_or(120.0),
                    first_beat: doc.first_beat.take().unwrap_or(0.0),
                    duration_s: doc.duration.take().unwrap_or(0.0),
                    onsets: doc.onsets.take().unwrap_or_default(),
                    onset_fps: doc.onset_fps.take().unwrap_or(0.0),
                    overview: doc.overview.take().unwrap_or_default(),
                    lyrics_shift_s: 0.0,
                    beat_times: Vec::new(),
                    phrases: Vec::new(),
                });
            }
        }
        doc.sort_cues();
        Ok(doc)
    }

    /// All timelines saved under the given dir (file paths, not parsed).
    pub fn list(dir: &Path) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                    .map(|e| e.path())
                    .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json"))
                    .collect()
            })
            .unwrap_or_default();
        out.sort();
        out
    }
}

fn sanitize(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let s = s.trim().to_string();
    if s.is_empty() { "timeline".into() } else { s }
}

/// Playback state the panel/editor shows and the render loop steers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayMode {
    Stopped,
    Playing,
    Paused,
}

/// Player controls the UI sends to the render thread.
#[derive(Clone, Copy, Debug)]
pub enum SongCtl {
    /// Play, or pause if playing.
    Toggle,
    Stop,
    /// Global timeline seconds.
    Seek(f64),
}

/// Everything the UI and render thread share about the timeline.
pub struct TimelineState {
    pub doc: Option<Timeline>,
    pub mode: PlayMode,
    /// Playhead in global timeline seconds (player clock or live-match estimate).
    pub pos_s: f64,
    /// Where the edit cursor / strip click sits — used by "add cue".
    pub cursor_s: f64,
    /// Recording: actions are written into the cue list at the playhead.
    pub recording: bool,
    /// Follow-live: cross-correlate room audio onsets against the clips and
    /// fire cues at the matched position. Off until the user turns it on:
    /// on by default, merely loading a timeline let its show take over Auto
    /// whenever one of its tracks played.
    pub autosync: bool,
    pub live_locked: bool,
    pub live_score: f32,
    /// Cues/clips changed since last save.
    pub dirty: bool,
    /// Snap cue placement and clip moves (¼-beat cues, ½-s clip edges).
    pub snap: bool,
    /// Status line for the UI ("loading…", "saved x.json", errors).
    pub message: String,
    /// Decoding in the background — the transport is disabled meanwhile.
    pub busy: bool,
}

impl TimelineState {
    pub fn new() -> Shared {
        Arc::new(Mutex::new(Self {
            doc: None,
            mode: PlayMode::Stopped,
            pos_s: 0.0,
            cursor_s: 0.0,
            recording: false,
            autosync: false,
            live_locked: false,
            live_score: 0.0,
            dirty: false,
            snap: true,
            message: String::new(),
            busy: false,
        }))
    }
}

pub type Shared = Arc<Mutex<TimelineState>>;

// ---------------------------------------------------------------------------
// Follow-live matcher: normalised cross-correlation of the live onset
// envelope against each clip's. Cheap enough to run on the render thread
// every half-second (a few million FLOPs at ~21 Hz subsampled resolution).
// ---------------------------------------------------------------------------

/// Seconds of live audio needed before a match is attempted.
const MIN_WINDOW_S: f64 = 12.0;
/// Live window actually correlated (tail of the tap).
const WINDOW_S: f64 = 20.0;
/// Subsample factor — correlation runs at onset_fps/4 (~21 Hz).
const SUB: usize = 4;
/// A distinct match scoring this locks.
const LOCK_SCORE: f32 = 0.5;
/// While locked, the match nearest the coasted position is scored too,
/// within `NEAR_S`: well under half a beat, so it refines clock drift but
/// can't step a beat. At ±1 s, on four-on-the-floor music, offsets one or
/// two beats apart scored alike, every refinement could slip a beat, and the
/// next search centred on the slip: the playhead ratcheted ahead of the
/// music (median: +19 s in 60 s).
const NEAR_S: f64 = 0.15;
/// A match further away is a jump, and a jump needs evidence, not just a
/// high score (median, House Arrest, four test rounds):
/// - The peak must be distinct: `DISTINCT` above the best match more than
///   `DISTINCT_S` away. A repeated section or a flat breakdown scores many
///   offsets alike, and seeking to the luckiest one hopped the playhead.
/// - Candidates must advance with the music: each evaluation's must land
///   within `AGREE_S` of the last one plus the time between. A fixed
///   "magnet" at 68.6 s agreed with itself at the old 0.5 s slack.
/// - While the near match holds (>= `LOST_SCORE`), a jump also needs
///   `JUMP_SCORE`, `JUMP_MARGIN` over the near match and `JUMP_EVALS`
///   agreeing evaluations (~3 s). Once it's lost, a distinct `LOCK_SCORE`
///   match on `LOST_EVALS` (~2 s) seeks.
/// - Lost with no such match (a breakdown, a mix-out), the playhead coasts;
///   the lock drops only after `LOST_HOLD_S`.
const LOST_SCORE: f32 = 0.38;
const JUMP_SCORE: f32 = 0.6;
const JUMP_MARGIN: f32 = 0.2;
const JUMP_EVALS: u32 = 6;
const LOST_EVALS: u32 = 4;
const DISTINCT: f32 = 0.1;
const DISTINCT_S: f64 = 2.0;
const AGREE_S: f64 = 0.25;
const LOST_HOLD_S: f64 = 30.0;

pub struct Matcher {
    pub locked: bool,
    pub score: f32,
    /// Global timeline seconds the latest live sample maps to when locked.
    pub pos_s: f64,
    /// Clip the lock is on — kept sticky across evals so a jittery tie
    /// doesn't teleport the playhead between regions.
    locked_clip: Option<usize>,
    /// Wall clock the last position estimate was taken at — between
    /// evaluations the estimate coasts forward at 1× speed.
    coasted_at: Instant,
    /// Skip evaluation until this instant (runs ~2×/sec max).
    next_eval: Instant,
    /// A jump candidate awaiting confirmation: (global seconds, when seen,
    /// evaluations in a row that agreed).
    pending_jump: Option<(f64, Instant, u32)>,
    /// When the near match was lost (None while it holds).
    lost_since: Option<Instant>,
}

impl Matcher {
    pub fn new() -> Self {
        Self {
            locked: false,
            score: 0.0,
            pos_s: 0.0,
            locked_clip: None,
            coasted_at: Instant::now(),
            next_eval: Instant::now(),
            pending_jump: None,
            lost_since: None,
        }
    }

    /// A full correlation is expensive — run at most twice a second.
    pub fn due(&self) -> bool {
        Instant::now() >= self.next_eval
    }

    /// Advance the locked estimate by wall-clock — cheap, call every frame.
    /// Returns the live-estimated global position while locked.
    pub fn coast(&mut self) -> Option<f64> {
        let now = Instant::now();
        if self.locked {
            self.pos_s += now.duration_since(self.coasted_at).as_secs_f64();
        }
        self.coasted_at = now;
        self.locked.then_some(self.pos_s)
    }

    /// Run a correlation pass — call only when `due()`. `live_env`/`live_fps`
    /// come from the analyser tap. Returns the global position while locked.
    pub fn update(&mut self, live_env: &[f32], live_fps: f64, doc: &Timeline) -> Option<f64> {
        self.next_eval = Instant::now() + Duration::from_millis(500);

        let window_hops = (WINDOW_S * live_fps) as usize;
        let min_hops = (MIN_WINDOW_S * live_fps) as usize;
        if live_env.len() < min_hops {
            self.locked = false;
            self.locked_clip = None;
            self.score = 0.0;
            return None;
        }
        let n_live = live_env.len().min(window_hops);
        let live = &live_env[live_env.len() - n_live..];
        let lw = n_live / SUB;
        if lw < 16 {
            self.locked = false;
            return None;
        }
        let l_sub: Vec<f32> = (0..lw).map(|i| live[i * SUB]).collect();
        let l_mean = l_sub.iter().sum::<f32>() / lw as f32;
        let l_norm = l_sub
            .iter()
            .map(|v| (v - l_mean).powi(2))
            .sum::<f32>()
            .sqrt()
            .max(1e-9);

        // Correlate every clip; keep the best. While locked, also the best
        // match on the locked clip near the coasted position.
        let now = Instant::now();
        let coasted = self.pos_s + now.duration_since(self.coasted_at).as_secs_f64();
        let mut best: Option<(usize, f64, f32, f32)> = None; // (clip, local pos s, score, distinct)
        let mut near: Option<(f64, f32)> = None; // (global pos s, score)
        for (ci, clip) in doc.clips.iter().enumerate() {
            if clip.onsets.is_empty() || clip.onset_fps <= 0.0 {
                continue;
            }
            let expect = (self.locked && self.locked_clip == Some(ci))
                .then(|| ((coasted - clip.offset_s) * live_fps, NEAR_S * live_fps));
            if let Some((pos_hops, score, distinct, n)) =
                correlate(&l_sub, l_mean, l_norm, clip, live_fps, expect)
            {
                if best.is_none_or(|b| score > b.2) {
                    best = Some((ci, pos_hops / live_fps, score, distinct));
                }
                if let Some((h, sc)) = n {
                    near = Some((clip.offset_s + h / live_fps, sc));
                }
            }
        }
        let Some((ci, local_s, score, distinct)) = best else {
            self.locked = false;
            self.locked_clip = None;
            self.score = 0.0;
            return None;
        };

        let found = doc.clips[ci].offset_s + local_s;
        let debug = std::env::var_os("TRIPPIN_FOLLOW_DEBUG").is_some();
        if self.locked {
            let near_score = near.map_or(f32::MIN, |n| n.1);
            let hold = near_score >= LOST_SCORE;
            if hold {
                self.lost_since = None;
            } else if self.lost_since.is_none() {
                self.lost_since = Some(now);
            }
            let far = (found - coasted).abs() > NEAR_S || self.locked_clip != Some(ci);
            let (cand, need) = if hold {
                (score >= JUMP_SCORE && score >= near_score + JUMP_MARGIN, JUMP_EVALS)
            } else {
                (score >= LOCK_SCORE, LOST_EVALS)
            };
            let cand = cand && far && distinct >= DISTINCT;
            let mut seeked = false;
            if cand {
                let n = match self.pending_jump {
                    Some((p, t, k))
                        if (found - (p + now.duration_since(t).as_secs_f64())).abs() <= AGREE_S =>
                    {
                        k + 1
                    }
                    _ => 1,
                };
                if n >= need {
                    self.pos_s = found;
                    self.locked_clip = Some(ci);
                    self.pending_jump = None;
                    self.lost_since = None;
                    self.score = score;
                    seeked = true;
                } else {
                    self.pending_jump = Some((found, now, n));
                }
            } else {
                self.pending_jump = None;
            }
            if !seeked {
                // Refine where we are while it still matches; else coast.
                self.pos_s = match near {
                    Some((p, _)) if hold => p,
                    _ => coasted,
                };
                self.score = near_score.max(0.0);
                if self.lost_since.is_some_and(|t| now.duration_since(t).as_secs_f64() > LOST_HOLD_S) {
                    self.locked = false;
                    self.locked_clip = None;
                    self.pending_jump = None;
                    self.lost_since = None;
                }
            }
            if debug {
                eprintln!(
                    "follow: coast {coasted:.2} near {:.2}@{:.2} best {found:.2}@{score:.2} d{distinct:.2} {} -> {} {:.2}",
                    near.map_or(-1.0, |n| n.0),
                    near_score.max(0.0),
                    match (seeked, self.pending_jump) {
                        (true, _) => "SEEK".to_string(),
                        (false, Some((_, _, k))) => format!("cand{k}/{need}"),
                        _ if hold => "hold".to_string(),
                        _ => "lost".to_string(),
                    },
                    if self.locked { "locked" } else { "UNLOCKED" },
                    self.pos_s,
                );
            }
            self.coasted_at = now;
            self.locked.then_some(self.pos_s)
        } else if score >= LOCK_SCORE && distinct >= DISTINCT {
            if debug {
                eprintln!("follow: LOCK {found:.2}@{score:.2} d{distinct:.2}");
            }
            self.score = score;
            self.locked = true;
            self.locked_clip = Some(ci);
            self.pending_jump = None;
            self.lost_since = None;
            self.pos_s = found;
            self.coasted_at = now;
            Some(self.pos_s)
        } else {
            if debug {
                eprintln!("follow: listen best {found:.2}@{score:.2} d{distinct:.2}");
            }
            self.score = score;
            None
        }
    }

    /// Forget the lock — e.g. the timeline was unloaded or switched.
    pub fn reset(&mut self) {
        self.locked = false;
        self.score = 0.0;
        self.pos_s = 0.0;
        self.locked_clip = None;
        self.pending_jump = None;
        self.lost_since = None;
    }
}

/// z-normalised cross-correlation of the live window against one clip's
/// onset envelope. Returns (clip-local position in hops at live rate, score).
fn correlate(
    l_sub: &[f32],
    l_mean: f32,
    l_norm: f32,
    clip: &Clip,
    live_fps: f64,
    // (expected "now" position, tolerance), both in live hops: also report
    // the best match whose "now" lands within the tolerance.
    expect: Option<(f64, f64)>,
) -> Option<(f64, f32, f32, Option<(f64, f32)>)> {
    let lw = l_sub.len();
    let scale = clip.onset_fps / live_fps;
    let n_song = (clip.onsets.len() as f64 / scale) as usize;
    if n_song <= lw * SUB + SUB {
        return None;
    }
    let sw = n_song / SUB;
    let song_at = |i: usize| -> f32 {
        let x = i as f64 * scale;
        let j = x as usize;
        let f = (x - j as f64) as f32;
        clip.onsets.get(j).copied().unwrap_or(0.0) * (1.0 - f)
            + clip.onsets.get(j + 1).copied().unwrap_or(0.0) * f
    };

    let s_sub: Vec<f32> = (0..sw + 1).map(|i| song_at(i * SUB)).collect();
    let s_mean = s_sub.iter().take(sw).sum::<f32>() / sw as f32;
    // Prefix sums of (s - mean) and (s - mean)² for per-lag window norms.
    let mut ps = Vec::with_capacity(sw + 1);
    let mut pss = Vec::with_capacity(sw + 1);
    let (mut a, mut b) = (0.0f64, 0.0f64);
    ps.push(0.0f32);
    pss.push(0.0f32);
    for &v in s_sub.iter().take(sw) {
        let d = (v - s_mean) as f64;
        a += d;
        b += d * d;
        ps.push(a as f32);
        pss.push(b as f32);
    }

    // The last live sample ("now") sits at song hop lag + (lw-1)*SUB.
    let last_hop = |lag: i64| -> i64 { lag + (lw as i64 - 1) * SUB as i64 };
    let mut best = (0usize, f32::MIN);
    let mut best_near = (0usize, f32::MIN);
    let mut scores = vec![f32::MIN; sw - lw + 1];
    for lag in 0..=(sw - lw) {
        // Window norm: sqrt( Σd² - (Σd)²/w ) over song[lag..lag+lw].
        let sd = (pss[lag + lw] - pss[lag]) - (ps[lag + lw] - ps[lag]).powi(2) / lw as f32;
        if sd <= 1e-9 {
            continue;
        }
        let mut dot = 0.0f32;
        for i in 0..lw {
            dot += (l_sub[i] - l_mean) * (s_sub[lag + i] - s_mean);
        }
        let score = dot / (l_norm * sd.sqrt());
        scores[lag] = score;
        if score > best.1 {
            best = (lag, score);
        }
        if let Some((e, tol)) = expect {
            if (last_hop(lag as i64 * SUB as i64) as f64 - e).abs() <= tol && score > best_near.1 {
                best_near = (lag, score);
            }
        }
    }
    // f32::MIN is the "none yet" sentinel, and it is finite: test against it,
    // not is_finite().
    if best.1 == f32::MIN {
        return None;
    }

    // Full-res refinement around a subsampled lag: same stride, shifted by hops.
    let refine = |lag: usize, coarse: f32| -> (f64, f32) {
        let (mut pos_hops, mut score) = (last_hop(lag as i64 * SUB as i64), coarse);
        for off in -3..=3i64 {
            // `base` is in full-res hops; the last valid lag is (sw - lw)
            // SUBSAMPLED lags, i.e. (sw - lw) * SUB hops. Clamping to
            // (sw - lw) folded every later lag onto one constant spot, which
            // then often out-scored the coarse match (the 68.53 s magnet).
            let base = (lag as i64 * SUB as i64 + off).clamp(0, ((sw - lw) * SUB) as i64) as usize;
            let mut dot = 0.0f32;
            let mut ss = 0.0f32;
            for i in 0..lw {
                let v = song_at(base + i * SUB);
                dot += (l_sub[i] - l_mean) * (v - s_mean);
                ss += (v - s_mean).powi(2);
            }
            let sc = dot / (l_norm * ss.sqrt().max(1e-9));
            if sc > score {
                score = sc;
                pos_hops = last_hop(base as i64);
            }
        }
        (pos_hops.max(0) as f64, score)
    };
    let (pos_hops, score) = refine(best.0, best.1);
    // No lag within the tolerance leaves the sentinel: no near match (the
    // caller treats that as lost and coasts). With is_finite() this became
    // refine(lag 0), a constant spot the lock then "held" (the 68.53 s magnet
    // in the Windows House Arrest runs).
    let near = (best_near.1 > f32::MIN).then(|| refine(best_near.0, best_near.1));
    // Distinctness: how far the peak stands above the best match more than
    // DISTINCT_S away (in subsampled lags).
    let away = (DISTINCT_S * live_fps / SUB as f64) as usize;
    let runner = scores
        .iter()
        .enumerate()
        .filter(|(l, _)| l.abs_diff(best.0) > away)
        .map(|(_, v)| *v)
        .fold(f32::MIN, f32::max);
    let distinct = if runner == f32::MIN { 1.0 } else { best.1 - runner };
    Some((pos_hops, score, distinct, near))
}

#[cfg(test)]
mod tests {

    #[test]
    fn show_fx_follow_the_playhead() {
        let mut tl = Timeline::default();
        tl.clips.push(Clip {
            song: "x.mp3".into(),
            name: "x".into(),
            offset_s: 0.0,
            bpm: 120.0,
            first_beat: 0.0,
            duration_s: 60.0,
            onsets: vec![],
            onset_fps: 0.0,
            overview: vec![],
            lyrics_shift_s: 0.0,
            beat_times: Vec::new(),
            phrases: Vec::new(),
        });
        let cue = |beat: f64, beats: f64, kind: CueKind| Cue { clip: 0, beat, beats, kind };
        tl.cues = vec![
            cue(0.0, 4.0, CueKind::Transition(Transition::Dissolve)),
            cue(16.0, 4.0, CueKind::Transition(Transition::Zoom)),
            cue(8.0, 8.0, CueKind::Echo(0.8)),
            cue(8.0, 8.0, CueKind::Drive(1.5)),
            cue(20.0, 4.0, CueKind::Accent("embers".into())),
        ];
        // 2 beats a second: beat 12 is 6 s, halfway through the echo block.
        let f = tl.show_fx_at(6.0);
        assert_eq!(f.transition, Transition::Dissolve);
        assert_eq!(f.echo, Some((0.8, 0.5)));
        assert_eq!(f.drive, Some((1.5, 0.5)));
        assert_eq!(f.accent, None);
        let f = tl.show_fx_at(10.5);
        assert_eq!(f.transition, Transition::Zoom);
        assert_eq!((f.echo, f.accent.as_deref()), (None, Some("embers")));
        // The latch holds after its block; seeking back undoes it.
        assert_eq!(tl.show_fx_at(30.0).transition, Transition::Zoom);
        assert_eq!(tl.show_fx_at(1.0).transition, Transition::Dissolve);
    }

    use super::*;

    #[test]
    fn a_clock_jump_releases_missed_lyric_and_blackout_ends() {
        let mut tl = Timeline::default();
        tl.clips.push(Clip { first_beat: 0.0, ..clip(0.0) });
        let spec = crate::text::TextSpec { text: "HELLO".into(), ..Default::default() };
        let cue = |beat, kind| Cue { clip: 0, beat, beats: 4., kind };
        tl.cues = vec![
            cue(2., CueKind::Text(spec)),
            cue(2., CueKind::Blackout(true)),
            cue(8., CueKind::Scene("aurora".into())),
        ];
        let (seek, edges) = tl.playback_update(0., 1.5);
        assert!(seek.is_none());
        assert_eq!(edges.len(), 2);
        let (seek, edges) = tl.playback_update(1.5, 7.);
        let state = seek.unwrap();
        assert!(edges.is_empty());
        assert_eq!(state.scene.as_deref(), Some("aurora"));
        assert!(!state.blackout && state.text.iter().all(Option::is_none));
        let (seek, _) = tl.playback_update(7., 1.5);
        assert!(seek.unwrap().blackout);
    }

    #[test]
    fn a_phrase_shift_moves_everything_after_it() {
        // 120 BPM, first beat 0, 120 s: 240 beats.
        let mut tl = Timeline::default();
        tl.clips.push(Clip { first_beat: 0.0, ..clip(0.0) });
        let cue = |beat: f64, beats: f64, kind: CueKind| Cue { clip: 0, beat, beats, kind };
        let text = |t: &str| CueKind::Text(crate::text::TextSpec { text: t.into(), ..Default::default() });
        tl.cues = vec![
            cue(0.0, 240.0, CueKind::Scene("a".into())),
            cue(60.0, 180.0, CueKind::Scene("b".into())),
            cue(64.0, 176.0, CueKind::Scene("c".into())),
            cue(66.0, 4.0, text("HI")),
        ];
        // Phrase 5 (beat 64) starts a bar earlier: c and the text come with
        // it, and b, which c now takes over from, goes.
        tl.shift_phrase(0, 64.0, -4.0);
        let at: Vec<(f64, f64)> = tl.cues.iter().map(|c| (c.beat, c.beats)).collect();
        assert_eq!(at, vec![(0.0, 240.0), (60.0, 180.0), (62.0, 4.0)], "{:?}", tl.cues);
        assert!(matches!(&tl.cues[1].kind, CueKind::Scene(s) if s == "c"));
        assert_eq!(tl.clips[0].phrases, vec![0.0, 60.0]);
        let lines = tl.clips[0].phrase_lines(240.0);
        assert_eq!(&lines[..6], &[0.0, 16.0, 32.0, 48.0, 60.0, 76.0]);
        // And back a bar later: the same show again, the earlier cut gone.
        tl.shift_phrase(0, 60.0, 4.0);
        let at: Vec<(f64, f64)> = tl.cues.iter().map(|c| (c.beat, c.beats)).collect();
        assert_eq!(at, vec![(0.0, 240.0), (64.0, 176.0), (66.0, 4.0)]);
        assert_eq!(tl.clips[0].phrases, vec![0.0, 64.0]);
    }

    #[test]
    fn the_sign_spells_the_whole_line_and_holds_it() {
        let mut tl = Timeline::default();
        tl.clips.push(Clip { first_beat: 0.0, ..clip(0.0) });
        let cue = |beat: f64, beats: f64, kind: CueKind| Cue { clip: 0, beat, beats, kind };
        let word = |beat: f64, beats: f64, t: &str| cue(beat, beats, CueKind::Text(crate::text::TextSpec { text: t.into(), ..Default::default() }));
        tl.cues = vec![
            cue(0.0, 200.0, CueKind::Scene("aurora".into())),
            cue(16.0, 200.0, CueKind::Scene("sign".into())),
            word(16.1, 2.0, "IN"),
            word(18.3, 1.1, "THIS"),
            word(19.4, 0.25, "WHITE"),
            word(19.5, 1.5, "WAVE"),
            word(21.0, 3.0, "THIS WHITE WAVE"),
            word(40.0, 1.0, "LATER"),
            cue(48.0, 200.0, CueKind::Scene("aurora".into())),
            cue(56.0, 200.0, CueKind::Scene("sign".into())),
        ];
        tl.sort_cues();
        let at = |beat: f64| tl.sign_text_at(beat / 2.0, "sign");
        let line = Some(Some("IN THIS WHITE WAVE".to_string()));
        // Before the first word, between them, and after the last: the line.
        assert_eq!(at(16.02), line);
        assert_eq!(at(19.45), line);
        assert_eq!(at(30.0), line);
        assert_eq!(at(41.0), Some(Some("LATER".into())));
        assert_eq!(at(10.0), None, "not the sign");
        assert_eq!(at(60.0), Some(None), "a sign block with no words: the title");
    }

    fn clip(offset: f64) -> Clip {
        Clip {
            song: PathBuf::from("x.wav"),
            name: "x".into(),
            offset_s: offset,
            bpm: 120.0,
            first_beat: 0.5,
            duration_s: 120.0,
            onsets: Vec::new(),
            onset_fps: 0.0,
            overview: Vec::new(),
            lyrics_shift_s: 0.0,
            beat_times: Vec::new(),
            phrases: Vec::new(),
        }
    }

    /// A 120 s onset envelope at 60 fps whose 30-60 s section repeats at
    /// 60-90 s (a dance track's repeated chorus); the rest is unique.
    fn repeating_clip() -> Clip {
        let fps = 60.0;
        let mut x: u32 = 12345;
        let mut rnd = || {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            (x % 1000) as f32 / 1000.0
        };
        let mut on: Vec<f32> = (0..(120.0 * fps) as usize).map(|_| rnd()).collect();
        let (a, b) = ((30.0 * fps) as usize, (60.0 * fps) as usize);
        for i in 0..(b - a) {
            on[b + i] = on[a + i];
        }
        Clip { onsets: on, onset_fps: fps, duration_s: 120.0, ..clip(0.0) }
    }

    #[test]
    fn follow_live_holds_through_a_repeated_section() {
        let c = repeating_clip();
        let doc = Timeline { clips: vec![c.clone()], ..Timeline::default() };
        let live = |end_s: f64| c.onsets[(end_s * 60.0) as usize - 20 * 60..(end_s * 60.0) as usize].to_vec();
        // Locked in the second chorus (80 s): the identical first chorus at
        // 50 s ties for best (and wins the argmax as the earlier lag) but
        // must not pull the playhead.
        // A window wholly inside the repeat is ambiguous: no first lock there.
        let mut m = Matcher::new();
        assert!(m.update(&live(80.0), 60.0, &doc).is_none(), "locked on an ambiguous window");
        m.locked = true;
        m.locked_clip = Some(0);
        m.pos_s = 80.0;
        m.coasted_at = Instant::now();
        for _ in 0..5 {
            let p = m.update(&live(80.0), 60.0, &doc).unwrap();
            assert!((p - 80.0).abs() < 0.5, "hopped to {p}");
        }
        // Locked somewhere wrong (20 s, unique material) while the room
        // plays 100 s: the near match is lost, so the better match wins
        // after LOST_EVALS.
        m.pos_s = 20.0;
        let mut seeks = Vec::new();
        for _ in 0..LOST_EVALS {
            seeks.push(m.update(&live(100.0), 60.0, &doc).unwrap_or(-1.0));
        }
        assert!((seeks.last().unwrap() - 100.0).abs() < 0.5, "{seeks:?}");
        assert!(seeks[..seeks.len() - 1].iter().all(|p| (p - 100.0).abs() > 5.0), "{seeks:?}");
    }

    #[test]
    fn follow_live_does_not_ratchet_on_a_steady_beat() {
        // 130 BPM four-on-the-floor: offsets a beat apart score alike. The
        // live tap is the song plus noise (a DJ mix never matches the file).
        let fps = 60.0;
        let mut x: u32 = 777;
        let mut rnd = move || {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            (x % 1000) as f32 / 1000.0
        };
        let beat = 60.0 / 130.0;
        let on: Vec<f32> = (0..(180.0 * fps) as usize)
            .map(|i| {
                let ph = (i as f64 / fps / beat).fract();
                (if ph < 0.08 { 1.0 } else { 0.1 }) + 0.15 * rnd()
            })
            .collect();
        let live_tap: Vec<f32> = on.iter().map(|v| v + 0.3 * rnd()).collect();
        let c = Clip { onsets: on, onset_fps: fps, duration_s: 180.0, ..clip(0.0) };
        let doc = Timeline { clips: vec![c], ..Timeline::default() };
        let live = |end_s: f64| {
            let e = (end_s * fps) as usize;
            live_tap[e - 20 * 60..e].to_vec()
        };
        // A pure beat has no distinct peak, so it never makes a first lock;
        // start locked and right: the test is about staying right.
        let mut m = Matcher::new();
        m.locked = true;
        m.locked_clip = Some(0);
        m.pos_s = 30.0;
        let mut t = 30.0;
        while t < 170.0 {
            // Coast like the render loop does between evaluations.
            t += 0.5;
            m.pos_s += 0.5;
            m.coasted_at = Instant::now();
            let p = m.update(&live(t), fps, &doc).unwrap_or(m.pos_s);
            assert!((p - t).abs() < 0.3, "drifted to {p:.2} at true {t:.1}");
        }
    }

    #[test]
    fn follow_live_coasts_through_a_flat_breakdown() {
        // Unique material, except 70-100 s: a breakdown of low, featureless
        // noise that matches nothing (median: House Arrest from ~76 s).
        let fps = 60.0;
        let mut x: u32 = 4242;
        let mut rnd = move || {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            (x % 1000) as f32 / 1000.0
        };
        let on: Vec<f32> = (0..(180.0 * fps) as usize)
            .map(|i| {
                let t = i as f64 / fps;
                if (70.0..100.0).contains(&t) { 0.05 * rnd() } else { rnd() }
            })
            .collect();
        let live_tap: Vec<f32> = on.iter().map(|v| v + 0.2 * rnd()).collect();
        let c = Clip { onsets: on, onset_fps: fps, duration_s: 180.0, ..clip(0.0) };
        let doc = Timeline { clips: vec![c], ..Timeline::default() };
        let live = |end_s: f64| {
            let e = (end_s * fps) as usize;
            live_tap[e - 20 * 60..e].to_vec()
        };
        let mut m = Matcher::new();
        let p = m.update(&live(60.0), fps, &doc).expect("locks on unique material");
        assert!((p - 60.0).abs() < 0.3, "{p}");
        let mut t = 60.0;
        while t < 130.0 {
            t += 0.5;
            m.pos_s += 0.5;
            m.coasted_at = Instant::now();
            let p = m.update(&live(t), fps, &doc).expect("stays locked");
            assert!((p - t).abs() < 0.5, "jumped to {p:.2} at true {t:.1}");
        }
    }

    fn doc() -> Timeline {
        Timeline {
            clips: vec![clip(0.0), clip(130.0)],
            cues: vec![
                Cue {
                    clip: 0,
                    beat: 8.0,
                    beats: 4.0,
                    kind: CueKind::NextScene,
                },
                Cue {
                    clip: 0,
                    beat: 4.0,
                    beats: 4.0,
                    kind: CueKind::Blackout(true),
                },
                // Same local beat in clip 1 lands 130 s later.
                Cue {
                    clip: 1,
                    beat: 0.0,
                    beats: 4.0,
                    kind: CueKind::Dancer(true),
                },
            ],
            ..doc_default("test")
        }
    }

    fn doc_default(name: &str) -> Timeline {
        Timeline {
            name: name.into(),
            ..Default::default()
        }
    }

    #[test]
    fn beat_map_round_trip() {
        let times: Vec<f64> = (0..100).map(|k| 1.0 + k as f64 * 0.5 + (k * k) as f64 * 0.0005).collect();
        for b in [-2.5, 0.0, 0.25, 7.5, 50.0, 98.9, 99.0, 104.0] {
            let t = grid_time(120.0, 1.0, &times, b);
            assert!((grid_beat(120.0, 1.0, &times, t) - b).abs() < 1e-9, "beat {b}");
        }
        assert_eq!(grid_time(120.0, 1.0, &times, 10.0), times[10]);
        // No map: the one-tempo line.
        assert_eq!(grid_time(120.0, 1.0, &[], 4.0), 3.0);
        assert_eq!(grid_beat(120.0, 1.0, &[], 3.0), 4.0);
    }

    #[test]
    fn clip_beat_time_and_global_windows() {
        let mut d = doc();
        d.sort_cues();
        let c0 = &d.clips[0];
        assert_eq!(c0.beat_at(0.5), 0.0);
        assert_eq!(c0.beat_at(1.0), 1.0);
        assert_eq!(c0.time_at(4.0), 2.5);
        assert_eq!(c0.total_beats(), 239.0);
        assert_eq!(d.end_s(), 250.0);
        // clip 1 starts at 130 s — clip_at picks the right region.
        assert_eq!(d.clip_at(5.0).unwrap().0, 0);
        assert_eq!(d.clip_at(135.0).unwrap().0, 1);
        assert!(d.clip_at(125.0).is_none()); // the gap between the clips
        // Global window: clip-0 cues at t 2.5 and 4.5; clip-1 cue at 130.5.
        assert_eq!(d.cues_between_s(0.0, 5.0).len(), 2);
        assert_eq!(d.cues_between_s(2.5, 4.5).len(), 1);
        assert_eq!(d.cues_between_s(130.0, 131.0).len(), 1);
        assert_eq!(d.cues_between_s(5.0, 130.0).len(), 0);
    }

    #[test]
    fn end_kinds_release_to_baseline() {
        // Durational kinds release at the block's end…
        assert_eq!(
            CueKind::Blackout(true).end_kind(),
            Some(CueKind::Blackout(false))
        );
        // …state kinds latch — nothing fires at the block end; they stay
        // until an explicit off/auto cue.
        assert_eq!(CueKind::Dancer(true).end_kind(), None);
        assert_eq!(CueKind::Clip("x".into()).end_kind(), None);
        assert_eq!(CueKind::Canon(Tristate::On).end_kind(), None);
        assert_eq!(CueKind::Mode(Mode::Manual).end_kind(), None);
        assert_eq!(CueKind::Mode(Mode::Auto).end_kind(), None);
        assert_eq!(CueKind::Look(Some(2)).end_kind(), None);
        assert_eq!(CueKind::Fx(Fx::Quad).end_kind(), None);
        assert_eq!(CueKind::FxAuto(true).end_kind(), None);
        assert_eq!(CueKind::Scene("x".into()).end_kind(), None);
        // Palette cues latch too — no revert at the block end.
        assert_eq!(CueKind::Palette("fire".into()).end_kind(), None);
        // Tracks stay fixed per kind.
        assert_eq!(CueKind::Scene("x".into()).track(), 0);
        assert_eq!(CueKind::Canon(Tristate::On).track(), 1);
        assert_eq!(CueKind::FxAuto(true).track(), 2);
        assert_eq!(CueKind::Blackout(true).track(), 3);
        assert_eq!(CueKind::Palette("fire".into()).track(), 3);
    }

    #[test]
    fn state_at_folds_edges_to_baseline() {
        let mut d = doc();
        d.sort_cues();
        // t=0: untouched — the baseline is everything off and Manual.
        let st = d.state_at(0.0);
        assert_eq!(st.mode, Mode::Manual);
        assert!(!st.dancer && !st.blackout && st.fx == Fx::Off && !st.fx_auto);
        // Beat 4 = 2s: the blackout block is live…
        assert!(d.state_at(3.0).blackout);
        // …ends at beat 8 (4s), but NextScene also landed at beat 8.
        let st = d.state_at(5.0);
        assert!(!st.blackout && st.scene_steps == 1);
        // Clip 1's Dancer(true) starts at 130s and LATCHES — its 4-beat
        // block ending must not switch the dancer back off.
        let st = d.state_at(200.0);
        assert!(st.dancer);
        assert_eq!(st.scene_steps, 1);
    }

    #[test]
    fn palette_cues_latch_through_state_at() {
        let mut d = doc();
        d.cues.push(Cue {
            clip: 0,
            beat: 12.0, // 120 BPM + first_beat 0.5 → global t = 6.5 s
            beats: 4.0,
            kind: CueKind::Palette("fire".into()),
        });
        d.sort_cues();
        // Before the cue: no opinion — the user's live pick stays.
        assert_eq!(d.state_at(0.0).palette, None);
        assert_eq!(d.state_at(6.0).palette, None);
        // After it: latched, and still latched well past the block end.
        assert_eq!(d.state_at(7.0).palette.as_deref(), Some("fire"));
        assert_eq!(d.state_at(200.0).palette.as_deref(), Some("fire"));
        // And it survives JSON.
        let dir = std::env::temp_dir().join("trippin_tl_pal");
        let path = d.save(&dir).unwrap();
        let back = Timeline::load(&path).unwrap();
        assert!(
            back.cues
                .iter()
                .any(|c| c.kind == CueKind::Palette("fire".into()))
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn remove_clip_reindexes_cues() {
        let mut d = doc();
        d.remove_clip(0);
        assert_eq!(d.clips.len(), 1);
        assert_eq!(d.cues.len(), 1);
        assert_eq!(d.cues[0].clip, 0);
        assert_eq!(d.cues[0].kind, CueKind::Dancer(true));
    }

    #[test]
    fn timeline_json_roundtrip() {
        let mut d = doc();
        d.cues.clear();
        d.cues.push(Cue {
            clip: 0,
            beat: 0.0,
            beats: 4.0,
            kind: CueKind::Scene("clouds".into()),
        });
        d.cues.push(Cue {
            clip: 0,
            beat: 16.5,
            beats: 4.0,
            kind: CueKind::Fx(Fx::Kaleido6),
        });
        d.cues.push(Cue {
            clip: 1,
            beat: 4.0,
            beats: 4.0,
            kind: CueKind::Look(Some(2)),
        });
        d.cues.push(Cue {
            clip: 1,
            beat: 5.0,
            beats: 4.0,
            kind: CueKind::Canon(Tristate::On),
        });
        d.sort_cues();
        let dir = std::env::temp_dir().join("trippin_tl_test");
        let path = d.save(&dir).unwrap();
        let back = Timeline::load(&path).unwrap();
        assert_eq!(back.clips.len(), 2);
        assert_eq!(back.cues.len(), 4);
        assert_eq!(back.cues[0].kind, CueKind::Scene("clouds".into()));
        assert_eq!(back.cues[1].kind, CueKind::Fx(Fx::Kaleido6));
        // Clip-1 cues sort by global time (offset 130 + local) — after clip-0's.
        assert_eq!(back.cues[2].clip, 1);
        assert_eq!(back.cues[2].kind, CueKind::Look(Some(2)));
        assert_eq!(back.cues[3].kind, CueKind::Canon(Tristate::On));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn v1_doc_migrates_to_clips() {
        // The single-song shape written before clip regions existed —
        // cue JSON built from the real serializer so the format is exact.
        let legacy = serde_json::json!({
            "name": "old set",
            "song": "a.wav",
            "bpm": 128.0,
            "first_beat": 0.25,
            "duration": 200.0,
            "cues": [{"beat": 8.0, "kind": CueKind::Blackout(true)}],
            "onsets": [0.1, 0.2],
            "onset_fps": 86.0,
            "overview": [0.5]
        })
        .to_string();
        let dir = std::env::temp_dir().join("trippin_tl_v1");
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("old.json");
        std::fs::write(&p, legacy).unwrap();
        let d = Timeline::load(&p).unwrap();
        assert_eq!(d.name, "old set");
        assert_eq!(d.clips.len(), 1);
        assert_eq!(d.clips[0].offset_s, 0.0);
        assert_eq!(d.clips[0].bpm, 128.0);
        assert_eq!(d.clips[0].onsets.len(), 2);
        assert_eq!(d.cues.len(), 1);
        assert_eq!(d.cues[0].clip, 0);
        assert_eq!(d.cues[0].beat, 8.0);
        let _ = std::fs::remove_dir_all(dir);
    }
}

fn yes() -> bool {
    true
}
