//! Performance desk. All short-lived overrides live on the render thread.
//! Only layout, preferences and per-Style controls go into trippin.json.
pub mod performance;
pub mod studio;
use crate::config::{Fx, Settings, Tristate};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, time::Instant};

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Mix {
    pub energy: f32,
    pub variety: f32,
    pub complexity: f32,
    pub pace: f32,
}
impl Default for Mix {
    fn default() -> Self {
        Self {
            energy: 0.5,
            variety: 0.5,
            complexity: 0.5,
            pace: 0.5,
        }
    }
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Desk {
    pub live: bool,
    pub studio: studio::Studio,
    pub cue_library: bool,
    pub bank: usize,
    pub dock: usize,
    pub pads: BTreeMap<usize, Pad>,
    pub mixes: BTreeMap<String, Mix>,
    pub pickup: bool,
    pub relative: Vec<crate::midimap::Src>,
    pub animated: bool,
}
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pad {
    pub target: String,
    pub label: String,
    pub colour: usize,
    pub trigger: usize,
}
pub fn mix(s: &Settings) -> Mix {
    s.desk
        .mixes
        .get(s.style.as_deref().unwrap_or(""))
        .copied()
        .unwrap_or_default()
}
pub fn mix_mut(s: &mut Settings) -> &mut Mix {
    s.desk
        .mixes
        .entry(s.style.clone().unwrap_or_default())
        .or_default()
}
impl Mix {
    pub fn apply(&self, s: &mut Settings) {
        let pace = self.pace.clamp(0., 1.);
        if pace < 0.4 {
            s.phrase_bars = (s.phrase_bars * if pace < 0.2 { 4 } else { 2 }).min(64)
        }
        if pace > 0.6 {
            s.phrase_bars = (s.phrase_bars / if pace > 0.8 { 4 } else { 2 }).max(2)
        }
        let scale = self.complexity.clamp(0., 1.) * 2.;
        for value in [&mut s.fx_amt, &mut s.accent_amt, &mut s.echo_amt] {
            *value = (*value * scale).min(1.);
        }
        if scale < 0.01 {
            s.fx_auto = false;
            s.fx = Fx::Off;
            s.echo = Tristate::Off;
            s.accent_auto = false;
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Launch {
    Now,
    Bar,
    Phrase,
}
#[derive(Clone, Debug)]
pub enum Command {
    Preview(usize),
    Take(Launch),
    /// Target the clicked pad atomically, even when a different cue is ready.
    TakeScene(usize, Launch),
    Cancel,
    Extend(u32),
    Surprise,
    Undo,
    Palette,
    Effect,
    Dancer,
    Clean,
    Rehearse,
    Record,
    Replay,
    Recall(usize),
    Momentary(Option<(usize, Fx)>),
    Release(usize),
    TestFx(Fx),
    Gesture(performance::Gesture),
}
#[derive(Clone, Default)]
pub struct Status {
    pub preview: Option<usize>,
    pub due: Option<u32>,
    pub hold: Option<u32>,
    pub message: String,
    pub palette: bool,
    pub effect: bool,
    pub dancer: bool,
    pub clean: bool,
    pub rehearse: bool,
    pub history: Vec<(usize, String)>,
    pub recording: bool,
    pub replay: bool,
    pub recalled: bool,
    pub live: bool,
    pub gpu_ms: Option<f32>,
    pub render_scale: f32,
    pub recovery_count: u32,
    pub retry_secs: Option<u32>,
    pub building: bool,
    pub gesture_block: Option<&'static str>,
    pub gesture: Option<performance::Gesture>,
    pub warming: Option<String>,
    pub aspect: f32,
    pub recent: Vec<usize>,
    pub preview_fx: Option<Fx>,
    pub phase: f32,
    pub bars: u32,
}
#[derive(Default)]
pub struct Rig {
    pub state: Status,
    pub inbox: Vec<Command>,
    pub gesture: Option<performance::Gesture>,
    pending: Option<(usize, f64)>,
    previous: Option<(Instant, f64)>,
    hold: Option<f64>,
    pub palette: Option<String>,
    pub effect: Option<(Fx, f32)>,
    pub momentary: Option<(usize, Fx, Instant)>,
    plays: BTreeMap<usize, u32>,
    pub history: Vec<Shot>,
    pub tape: Tape,
    pub recall: Option<Shot>,
    pub current: Option<usize>,
}
fn next(pos: f64, anchor: f64, step: f64) -> f64 {
    anchor + ((pos - anchor) / step).floor() * step + step
}
impl Rig {
    pub fn cancel(&mut self) {
        self.pending = None;
        self.hold = None;
        self.state.message.clear();
    }
    pub fn direct(&mut self) {
        self.cancel();
        self.recall = None;
        self.tape.play = None;
        self.tape.loading = None;
    }
    pub fn holding(&self) -> bool {
        self.pending.is_some() || self.hold.is_some() || self.tape.play.is_some()
    }
    pub fn update(
        &mut self,
        dir: &mut crate::director::Director,
        s: &Settings,
        allowed: &[usize],
        pool: &[usize],
        names: &[String],
        pos: f64,
        down: f64,
        live: bool,
        last: impl FnOnce() -> (String, Fx, f32),
        now: Instant,
    ) -> bool {
        let mut last = Some(last);
        let mut snapshot = None;
        self.state.live = live;
        // An audio engine rebuild may restart its beat count. A sleeping rig
        // can also wake well past the promised cut. Don't carry an old take
        // into a later phrase or fire it on the first frame after wake.
        if let Some((then, beat)) = self.previous.replace((now, pos))
            && let Some(target) = self.pending.map(|(_, t)| t).or(self.hold)
            && (pos < beat - 1.
                || pos > target + 1.
                || now.saturating_duration_since(then).as_secs_f32() > 2.)
        {
            self.cancel();
            self.state.message = "Clock changed · take cancelled".into();
        }
        if self.momentary.is_some_and(|(_, _, at)| now >= at) {
            self.momentary = None;
        }
        let phrase = if dir.phrase_anchor().is_finite() {
            dir.phrase_anchor()
        } else {
            down
        };
        let len = s.phrase_bars.max(1) as f64 * 4.;
        self.state.bars = s.phrase_bars;
        self.state.phase = ((pos - phrase).rem_euclid(len) / len) as f32;
        if !live {
            self.direct();
            self.momentary = None;
            self.state.clean = false;
            self.state.rehearse = false;
            self.state.preview_fx = None;
            self.palette = None;
            self.effect = None;
            self.state.dancer = false;
            if self.tape.record.is_some() {
                self.state.message = self.tape.stop(now);
            }
        }
        if self.current != Some(dir.scene) {
            self.direct();
            self.current = Some(dir.scene)
        }
        if let Some(msg) = self.tape.poll(now) {
            self.state.message = msg;
        }
        let mut cut = None;
        for cmd in std::mem::take(&mut self.inbox) {
            use Command::*;
            if let Preview(i) = cmd {
                if self.pending.is_some() {
                    self.cancel();
                }
                self.state.preview = Some(i);
                continue;
            }
            if !live
                || (self.state.rehearse
                    && !matches!(
                        cmd,
                        Cancel | Surprise | Rehearse | TestFx(_) | Momentary(None) | Release(_)
                    ))
            {
                continue;
            }
            if matches!(cmd, Palette | Effect)
                && let Some(read) = last.take()
            {
                snapshot = Some(read());
            }
            match cmd {
                Preview(_) => unreachable!(),
                Take(how) | TakeScene(_, how) => {
                    let target = match cmd {
                        TakeScene(i, _) => Some(i),
                        _ => self.state.preview.or(dir.next),
                    };
                    if let Some(i) = target {
                        if !allowed.contains(&i) {
                            self.state.message = "Scene unavailable".into();
                            continue;
                        }
                        self.direct();
                        self.state.preview = Some(i);
                        self.pending = Some((
                            i,
                            match how {
                                Launch::Now => pos,
                                Launch::Bar => next(pos, down, 4.),
                                Launch::Phrase => next(pos, phrase, len),
                            },
                        ));
                    }
                }
                Cancel => {
                    self.cancel();
                    if !self.state.rehearse && self.tape.play.is_none() {
                        self.recall = None;
                    }
                    self.state.preview = None;
                    self.state.preview_fx = None;
                }
                Extend(n) => {
                    if self.tape.play.is_some() {
                        continue;
                    }
                    self.pending = None;
                    let (bar, total) = dir.bars_progress(s.phrase_bars);
                    let boundary = next(pos, down, 4.) + total.saturating_sub(bar) as f64 * 4.;
                    self.hold = Some(self.hold.unwrap_or(boundary) + n as f64 * 4.);
                }
                Surprise => {
                    let mut options: Vec<_> =
                        pool.iter().copied().filter(|i| *i != dir.scene).collect();
                    options.sort_by_key(|i| self.plays.get(i).copied().unwrap_or(0));
                    let n = options.len().div_ceil(4);
                    if n > 0 {
                        if self.pending.is_some() {
                            self.cancel();
                        }
                        // Don't advance the director's random stream during a rehearsal.
                        let seed = chrono::Utc::now().timestamp_micros() as usize;
                        let limit = options
                            .iter()
                            .take_while(|i| {
                                self.plays.get(i).copied().unwrap_or(0)
                                    <= self.plays.get(&options[n - 1]).copied().unwrap_or(0)
                            })
                            .count();
                        self.state.preview = Some(options[seed % limit])
                    }
                }
                Palette => {
                    self.palette = if self.palette.is_some() {
                        None
                    } else {
                        snapshot.as_ref().map(|(p, _, _)| p.clone())
                    }
                }
                Effect => {
                    self.effect = if self.effect.is_some() {
                        None
                    } else {
                        snapshot.as_ref().map(|(_, fx, amt)| (*fx, *amt))
                    }
                }
                Dancer => self.state.dancer = !self.state.dancer,
                Clean => self.state.clean = !self.state.clean,
                Momentary(f) => {
                    self.momentary =
                        f.map(|(key, fx)| (key, fx, now + std::time::Duration::from_secs(15)))
                }
                Release(key) => {
                    if self.momentary.is_some_and(|(k, _, _)| k == key) {
                        self.momentary = None;
                    }
                }
                Gesture(g) => self.gesture = Some(g),
                TestFx(fx) => {
                    if self.state.rehearse {
                        self.state.preview_fx = Some(fx);
                    }
                }
                Rehearse => {
                    if self.pending.is_some() {
                        self.cancel();
                    }
                    if self.tape.play.is_none()
                        && self.tape.loading.is_none()
                        && self.tape.record.is_none()
                    {
                        self.state.preview_fx = None;
                        self.state.rehearse = !self.state.rehearse;
                    } else {
                        self.state.message = "Stop recording or replay before rehearsal".into();
                    }
                }
                Undo | Recall(_) => {
                    let index = if let Recall(i) = cmd { i } else { 1 };
                    if let Some(shot) = self.history.iter().rev().nth(index).cloned() {
                        self.direct();
                        self.recall = Some(shot)
                    }
                }
                Record => {
                    self.state.message = if self.tape.record.is_some() {
                        self.tape.stop(now)
                    } else {
                        self.tape.start(now)
                    }
                }
                Replay => {
                    if self.tape.play.is_some() || self.tape.loading.is_some() {
                        self.direct()
                    } else {
                        self.direct();
                        self.state.message = self.tape.replay(now)
                    }
                }
            }
        }
        if let Some((i, at)) = self.pending {
            if !allowed.contains(&i) {
                self.cancel();
                self.state.message = "Scene unavailable".into()
            } else if pos >= at {
                self.cancel();
                cut = Some(i);
                self.state.preview = Some(dir.scene);
            }
        }
        if self.hold.is_some_and(|at| pos >= at) {
            self.hold = None;
            self.recall = None;
            cut = dir.next.filter(|i| allowed.contains(i));
        }
        let playing = self.tape.play.is_some();
        if let Some(shot) = self.tape.tick(now) {
            self.recall = Some(shot);
        }
        if playing && self.tape.play.is_none() {
            self.recall = None;
            self.state.message = "Replay complete".into();
        }
        if let Some(shot) = &self.recall {
            if let Some(i) = allowed.iter().find(|&&i| names[i] == shot.scene) {
                if dir.scene != *i {
                    cut = Some(*i)
                }
            } else {
                self.recall = None;
                self.state.message = "Recorded scene unavailable".into();
            }
        }
        self.state.due = self.pending.map(|(_, at)| (at - pos).ceil() as u32);
        self.state.hold = self.hold.map(|at| ((at - pos) / 4.).ceil() as u32);
        self.state.palette = self.palette.is_some();
        self.state.effect = self.effect.is_some();
        self.state.replay = self.tape.play.is_some() || self.tape.loading.is_some();
        self.state.recording = self.tape.record.is_some();
        self.state.recalled = self.recall.is_some() && !self.state.replay;
        if let Some(i) = cut {
            dir.cut_to(i);
            self.current = Some(i);
            return true;
        }
        false
    }
}

// Decision log only. No audio, pixels, device names, overlay text or credentials.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shot {
    pub scene: String,
    pub palette: String,
    pub fx: Fx,
    pub amount: f32,
    pub dancer: bool,
    pub style: usize,
    pub clip: Option<String>,
    pub controls: BTreeMap<String, f32>,
}
#[derive(Default, Serialize, Deserialize)]
struct Set {
    duration: u64,
    events: Vec<(u64, Shot)>,
}
#[derive(Default)]
pub struct Tape {
    record: Option<Instant>,
    play: Option<Instant>,
    index: usize,
    set: Set,
    saving: Option<std::thread::JoinHandle<(Set, String)>>,
    loading: Option<std::thread::JoinHandle<Option<Set>>>,
}
fn folder() -> std::path::PathBuf {
    crate::config::data_dir().join("visual-sets")
}
impl Drop for Tape {
    fn drop(&mut self) {
        // Shutdown is the only time we wait for disk IO.
        if let Some(job) = self.saving.take() {
            let _ = job.join();
        }
    }
}
impl Tape {
    fn start(&mut self, now: Instant) -> String {
        if self.saving.is_some() {
            return "Finishing previous save".into();
        }
        if self.play.is_some() || self.loading.is_some() {
            return "Stop replay first".into();
        }
        self.record = Some(now);
        self.set = Set::default();
        "Recording scene and look decisions".into()
    }
    pub fn stop(&mut self, now: Instant) -> String {
        let Some(start) = self.record.take() else {
            return String::new();
        };
        self.set.duration = now.duration_since(start).as_millis() as u64;
        if self.set.events.is_empty() {
            return "Empty set".into();
        }
        let set = std::mem::take(&mut self.set);
        self.saving = Some(std::thread::spawn(move || {
            use std::io::Write;
            let save = || -> anyhow::Result<()> {
                let dir = folder();
                std::fs::create_dir_all(&dir)?;
                let path = dir.join(format!(
                    "set-{}.json",
                    chrono::Utc::now().timestamp_millis()
                ));
                let temp = path.with_extension("part");
                let mut out = std::io::BufWriter::new(std::fs::File::create_new(&temp)?);
                serde_json::to_writer(&mut out, &set)?;
                out.flush()?;
                drop(out);
                std::fs::rename(temp, path)?;
                Ok(())
            };
            let msg = match save() {
                Ok(()) => format!("Saved {} changes in visual-sets", set.events.len()),
                Err(e) => format!("Save failed: {e}"),
            };
            (set, msg)
        }));
        "Saving visual set…".into()
    }
    fn poll(&mut self, now: Instant) -> Option<String> {
        if self.saving.as_ref().is_some_and(|j| j.is_finished()) {
            return Some(match self.saving.take()?.join() {
                Ok((set, msg)) => {
                    self.set = set;
                    msg
                }
                Err(_) => "Save failed".into(),
            });
        }
        if self.loading.as_ref().is_some_and(|j| j.is_finished()) {
            let Some(set) = self.loading.take()?.join().ok().flatten() else {
                return Some("No saved set".into());
            };
            self.set = set;
            return Some(self.replay(now));
        }
        None
    }
    fn replay(&mut self, now: Instant) -> String {
        if self.record.is_some() {
            return "Stop recording first".into();
        }
        if self.saving.is_some() {
            return "Finishing save…".into();
        }
        if self.set.events.is_empty() {
            self.loading = Some(std::thread::spawn(|| {
                let path = std::fs::read_dir(folder())
                    .ok()?
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| {
                        p.extension().is_some_and(|v| v == "json")
                            && p.file_name()
                                .is_some_and(|n| n.to_string_lossy().starts_with("set-"))
                    })
                    .max()?;
                let f = std::io::BufReader::new(std::fs::File::open(path).ok()?);
                serde_json::from_reader::<_, Set>(f)
                    .ok()
                    .filter(|s| !s.events.is_empty())
            }));
            return "Loading last set…".into();
        }
        self.index = 0;
        self.play = Some(now);
        "Replaying visual decisions".into()
    }
    fn tick(&mut self, now: Instant) -> Option<Shot> {
        let t = now.duration_since(self.play?).as_millis() as u64;
        let mut change = None;
        while let Some((at, shot)) = self.set.events.get(self.index) {
            if *at > t {
                break;
            }
            change = Some(shot.clone());
            self.index += 1;
        }
        if t >= self.set.duration {
            self.play = None
        }
        change
    }
}
impl Rig {
    pub fn observe(&mut self, now: Instant, i: usize, names: &[String], shot: Shot) {
        if self.history.last() == Some(&shot) {
            if self.tape.record.is_some() && self.tape.set.events.is_empty() {
                self.set_event(0, &shot)
            }
            return;
        }
        if let Some(start) = self.tape.record {
            let ms = if self.tape.set.events.is_empty() {
                0
            } else {
                now.duration_since(start).as_millis() as u64
            };
            self.set_event(ms, &shot);
        }
        if self.history.last().is_none_or(|v| v.scene != shot.scene) {
            *self.plays.entry(i).or_default() += 1;
            self.state.recent.retain(|j| *j != i);
            self.state.recent.insert(0, i);
            self.state.recent.truncate(16);
        }
        // Keep one undo point for a continuous fader gesture.
        if self.history.len() >= 2 {
            let same_layer = |v: &Shot| {
                v.scene == shot.scene
                    && v.palette == shot.palette
                    && v.fx == shot.fx
                    && v.dancer == shot.dancer
                    && v.style == shot.style
                    && v.clip == shot.clip
            };
            if self.history.iter().rev().take(2).all(same_layer) {
                self.history.pop();
            }
        }
        if self.history.len() >= 32 {
            self.history.remove(0);
        }
        self.history.push(shot);
        self.state.history = self
            .history
            .iter()
            .rev()
            .take(12)
            .map(|v| {
                let idx = names.iter().position(|n| *n == v.scene).unwrap_or(i);
                (idx, format!("{} · {}", v.palette, v.fx.label()))
            })
            .collect();
    }
    fn set_event(&mut self, ms: u64, shot: &Shot) {
        self.tape.set.events.push((ms, shot.clone()))
    }
}

pub fn buttons() -> [crate::config::Action; 8] {
    use crate::config::Action::*;
    [Pad1, Pad2, Pad3, Pad4, Pad5, Pad6, Pad7, Pad8]
}
pub fn pad(s: &Settings, key: usize) -> Pad {
    if let Some(p) = s.desk.pads.get(&key) {
        return p.clone();
    }
    let bank = key / 8;
    let k = key % 8;
    let mut target = [
        [
            "scene:cassini_drift",
            "scene:midnight_manta_3d",
            "scene:laser_fan",
            "scene:fluid_3d",
            "scene:particle_knot",
            "scene:particle_cube",
            "scene:stage_rig",
            "scene:aurora",
        ],
        [
            "act:Look1",
            "act:Look2",
            "act:Look3",
            "act:Look4",
            "act:Look5",
            "act:Look6",
            "act:Look7",
            "act:Look8",
        ],
        [
            "fx:MirrorX",
            "fx:GlassFan",
            "fx:Anamorphic",
            "fx:Kaleido6",
            "fx:Twist",
            "fx:GlassRibs",
            "fx:Melt",
            "fx:Off",
        ],
        [
            "scene:spectrum_3d",
            "scene:basscore_3d",
            "scene:laser_show",
            "scene:tunnel_3d",
            "act:Disintegrate",
            "act:CycleEcho",
            "act:NextScene",
            "act:MarkPhrase",
        ],
        [
            "act:ToggleLogo",
            "act:ToggleName",
            "act:ToggleTicker",
            "act:ShowNowPlaying",
            "act:ToggleCamera",
            "act:ToggleDancer",
            "act:SaveClip",
            "act:RecordSet",
        ],
        [
            "scene:fireworks",
            "event:Rehearse NYE",
            "act:MarkDownbeat",
            "act:MarkPhrase",
            "act:ModeAuto",
            "act:ModeStatic",
            "act:ModeManual",
            "act:Blackout",
        ],
    ][bank.min(5)][k]
        .to_string();
    if bank == 0
        && let Some(name) = s.favourite_scenes.get(k)
    {
        target = format!("scene:{name}");
    }
    Pad {
        target,
        label: String::new(),
        colour: bank % 5,
        trigger: if bank == 3 { 2 } else { 0 },
    }
}
pub fn label(pad: &Pad, st: &crate::panel::Status) -> String {
    if !pad.label.trim().is_empty() {
        return pad.label.clone();
    }
    let (kind, id) = pad.target.split_once(':').unwrap_or(("", ""));
    match kind {
        "look" => st
            .looks
            .iter()
            .find(|l| l.id == id)
            .map_or("Missing Look".into(), |l| l.name.clone()),
        "act" => crate::config::Action::ALL
            .into_iter()
            .find(|a| format!("{a:?}") == id)
            .map_or(id.into(), |a| {
                if let Some(n) = a.look_slot() {
                    return st
                        .looks
                        .iter()
                        .find(|l| l.slot == Some(n))
                        .map_or(format!("Look {n}"), |l| l.name.clone());
                }
                a.label().split(" (").next().unwrap_or(id).to_string()
            }),
        "scene" => crate::config::titleize(id),
        "fx" => Fx::ALL
            .into_iter()
            .find(|a| format!("{a:?}") == id)
            .map_or(id.into(), |f| f.label().into()),
        _ => id.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::director::Director;
    use Command::*;
    use std::time::Duration;

    fn run(r: &mut Rig, d: &mut Director, pos: f64, live: bool, commands: &[Command]) -> bool {
        r.inbox.extend_from_slice(commands);
        let mut s = Settings::default();
        s.phrase_bars = 4;
        r.update(
            d,
            &s,
            &[0, 1, 2],
            &[0, 1, 2],
            &["a".into(), "b".into(), "c".into()],
            pos,
            1.,
            live,
            || ("aurora".into(), Fx::MirrorX, 0.4),
            Instant::now(),
        )
    }

    #[test]
    fn pad_menu_targets_the_clicked_scene_instead_of_the_old_preview() {
        let mut d = Director::new();
        let mut r = Rig::default();
        run(
            &mut r,
            &mut d,
            2.,
            true,
            &[Preview(1), Take(Launch::Phrase)],
        );
        assert!(run(&mut r, &mut d, 3., true, &[TakeScene(2, Launch::Now)]));
        assert_eq!((d.scene, r.state.preview, r.state.due), (2, Some(0), None));
        assert!(!run(&mut r, &mut d, 4., true, &[TakeScene(1, Launch::Bar)]));
        assert_eq!(r.state.preview, Some(1));
        assert!(run(&mut r, &mut d, 5., true, &[]));
        assert_eq!(d.scene, 1);
    }

    #[test]
    fn pad_menu_respects_rehearsal_show_and_scene_availability() {
        let mut d = Director::new();
        let mut r = Rig::default();
        let take = TakeScene(1, Launch::Now);
        assert!(!run(&mut r, &mut d, 2., true, &[Rehearse, take.clone()]));
        assert!(!run(&mut r, &mut d, 3., false, &[take]));
        assert!(!run(&mut r, &mut d, 4., true, &[TakeScene(9, Launch::Now)]));
        assert_eq!(d.scene, 0);
        assert!(!r.holding());
        assert_eq!(r.state.message, "Scene unavailable");
    }

    #[test]
    fn preview_and_bar_take_are_independent_of_auto() {
        let mut d = Director::new();
        let mut r = Rig::default();
        d.queue_next(2);
        assert!(!run(&mut r, &mut d, 1.25, true, &[Preview(1)]));
        assert_eq!((d.scene, d.next), (0, Some(2)));
        assert!(!run(&mut r, &mut d, 2., true, &[Take(Launch::Bar)]));
        assert_eq!(r.state.due, Some(3));
        assert!(r.holding());
        assert!(!run(&mut r, &mut d, 4.99, true, &[]));
        assert!(run(&mut r, &mut d, 5., true, &[]));
        assert_eq!((d.scene, r.state.preview), (1, Some(0)));
        assert!(!r.holding());
    }

    #[test]
    fn pending_take_replacement_cancel_and_unavailable() {
        let mut d = Director::new();
        let mut r = Rig::default();
        run(&mut r, &mut d, 2., true, &[Preview(1), Take(Launch::Bar)]);
        run(
            &mut r,
            &mut d,
            3.,
            true,
            &[Preview(2), Take(Launch::Phrase)],
        );
        assert!(!run(&mut r, &mut d, 5., true, &[]));
        assert_eq!(r.state.due, Some(12));
        assert!(run(&mut r, &mut d, 17., true, &[]));
        assert_eq!(d.scene, 2);
        run(
            &mut r,
            &mut d,
            18.,
            true,
            &[Preview(0), Take(Launch::Phrase), Cancel],
        );
        assert!(!run(&mut r, &mut d, 33., true, &[]));
        assert!(!run(
            &mut r,
            &mut d,
            34.,
            true,
            &[Preview(9), Take(Launch::Now)]
        ));
        assert!(!r.holding());
        assert_eq!(d.scene, 2);
    }

    #[test]
    fn rehearsal_and_show_takeover_never_leak_commands() {
        let mut d = Director::new();
        let mut r = Rig::default();
        assert!(!run(
            &mut r,
            &mut d,
            3.,
            true,
            &[
                Rehearse,
                Preview(2),
                Take(Launch::Now),
                Clean,
                TestFx(Fx::Quad),
                Record,
                Extend(4),
                Effect,
                Momentary(Some((2, Fx::Quad)))
            ]
        ));
        assert!(!r.state.clean && !r.state.effect && !r.state.recording && !r.holding());
        assert_eq!(r.state.preview_fx, Some(Fx::Quad));
        assert!(r.momentary.is_none());
        run(
            &mut r,
            &mut d,
            4.,
            true,
            &[Rehearse, Palette, Effect, Dancer, Clean, Take(Launch::Bar)],
        );
        assert!(
            r.holding() && r.state.effect && r.state.dancer && r.state.palette && r.state.clean
        );
        assert!(!run(&mut r, &mut d, 5., false, &[Take(Launch::Now)]));
        assert!(
            !r.holding()
                && !r.state.effect
                && !r.state.dancer
                && !r.state.palette
                && !r.state.clean
        );
        assert_eq!(r.state.preview_fx, None);
        assert!(!run(&mut r, &mut d, 6., true, &[]));
        assert_eq!(d.scene, 0);
    }

    #[test]
    fn clock_restart_or_late_wake_disarms_a_take() {
        for after in [0.1, 41.0] {
            let mut d = Director::new();
            let mut r = Rig::default();
            run(&mut r, &mut d, 30., true, &[Preview(2), Take(Launch::Bar)]);
            assert!(r.holding());
            assert!(!run(&mut r, &mut d, after, true, &[]));
            assert_eq!(r.state.due, None);
            assert!(r.state.message.contains("cancelled"));
            assert!(!run(&mut r, &mut d, 45., true, &[]));
            assert_eq!(d.scene, 0);
            assert!(run(&mut r, &mut d, 45.1, true, &[Take(Launch::Now)]));
        }
    }

    #[test]
    fn preview_keeps_a_hold_and_clear_releases_recalled_controls() {
        let mut d = Director::new();
        let mut r = Rig::default();
        run(&mut r, &mut d, 2., true, &[Extend(4), Preview(2)]);
        assert!(r.holding());
        run(&mut r, &mut d, 3., true, &[Cancel]);
        r.recall = Some(shot("a"));
        run(&mut r, &mut d, 4., true, &[]);
        assert!(r.state.recalled);
        run(&mut r, &mut d, 5., true, &[Cancel]);
        assert!(!r.state.recalled && !r.holding());
    }

    #[test]
    fn extension_and_release_are_scoped() {
        let mut d = Director::new();
        let mut r = Rig::default();
        run(
            &mut r,
            &mut d,
            2.,
            true,
            &[Extend(4), Momentary(Some((0, Fx::Quad))), Release(1)],
        );
        assert!(r.momentary.is_some());
        let at = r.hold.unwrap();
        run(&mut r, &mut d, 3., true, &[Extend(8), Release(0)]);
        assert_eq!(r.hold, Some(at + 32.));
        assert!(r.momentary.is_none());
        d.queue_next(1);
        assert!(run(&mut r, &mut d, at + 32., true, &[]));
        assert_eq!(d.scene, 1);
    }

    fn shot(id: &str) -> Shot {
        Shot {
            scene: id.into(),
            palette: "sunset".into(),
            fx: Fx::Off,
            amount: 0.3,
            dancer: false,
            style: 0,
            clip: None,
            controls: Default::default(),
        }
    }

    #[test]
    fn tape_deduplicates_and_replays_by_elapsed_time() {
        let mut r = Rig::default();
        let now = Instant::now();
        let names = vec!["a".into(), "b".into()];
        r.tape.start(now);
        r.observe(now, 0, &names, shot("a"));
        r.observe(now + Duration::from_millis(50), 0, &names, shot("a"));
        r.observe(now + Duration::from_millis(300), 1, &names, shot("b"));
        let mut d = Director::new();
        d.scene = 1;
        run(&mut r, &mut d, 0., true, &[Undo]);
        assert_eq!(d.scene, 0);
        let json = serde_json::to_string(&r.tape.set).unwrap();
        let mut t = Tape::default();
        t.set = serde_json::from_str(&json).unwrap();
        assert_eq!(t.set.events.len(), 2);
        t.set.duration = 900;
        t.replay(now);
        assert_eq!(t.tick(now), Some(shot("a")));
        assert_eq!(t.tick(now + Duration::from_millis(299)), None);
        assert_eq!(t.tick(now + Duration::from_millis(300)), Some(shot("b")));
        t.tick(now + Duration::from_secs(1));
        assert!(t.play.is_none());
    }

    #[test]
    fn saved_layout_and_style_controls_are_independent() {
        let mut s = Settings::default();
        s.style = Some("club".into());
        mix_mut(&mut s).pace = 1.;
        mix_mut(&mut s).complexity = 0.;
        s.desk.pads.insert(
            7,
            Pad {
                label: "Custom".into(),
                ..Default::default()
            },
        );
        let desk: Desk = serde_json::from_str(&serde_json::to_string(&s.desk).unwrap()).unwrap();
        assert_eq!(desk.pads[&7].label, "Custom");
        s.phrase_bars = 16;
        mix(&s).apply(&mut s);
        assert_eq!((s.phrase_bars, s.fx_amt), (4, 0.));
        s.style = None;
        assert_eq!(mix(&s), Mix::default());
    }
}
