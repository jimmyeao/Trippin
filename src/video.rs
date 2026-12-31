//! Video clip scenes. A scene named `video_<clip>` plays `<clip>.tvid`: a
//! short loop (generated offline, packed by `tools/video_pack.py`) stored as
//! JPEG frames plus an index, so playback needs no codec or ffmpeg on the
//! user's machine. The clips ship in effects packs (packs.rs) beside their
//! scenes, and a `video_*` scene is only in rotation while its clip is on
//! disk (`scene_ready`).
//!
//! Playback never jumps with the audio: the rate follows a smoothed drive
//! (`Player::tick`), and the shader blends the two frames around the play
//! head (`vid()` in common.wgsl), so slow rates stay fluid instead of
//! stepping.
//!
//! `.tvid` layout (little-endian): `TVID`, u32 version (1), u32 width,
//! u32 height, u32 frames, f32 fps, then `frames` x (u32 offset, u32 len)
//! into the file, then the JPEG data.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};

use crate::gfx::{VID_H, VID_W};

/// Clip names found on disk (refreshed by `rescan`).
static AVAILABLE: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// One packed clip, held in memory (a few MB of JPEG).
pub struct Clip {
    pub fps: f32,
    index: Vec<(u32, u32)>,
    data: Vec<u8>,
}

impl Clip {
    pub fn frames(&self) -> usize {
        self.index.len()
    }

    pub fn open(path: &Path) -> Result<Clip> {
        let data = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
        let u = |o: usize| -> Result<u32> {
            data.get(o..o + 4)
                .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                .ok_or_else(|| anyhow!("truncated header"))
        };
        if data.get(0..4) != Some(b"TVID".as_slice()) || u(4)? != 1 {
            bail!("{}: not a v1 .tvid", path.display());
        }
        let (w, h, n) = (u(8)?, u(12)?, u(16)? as usize);
        let fps = f32::from_bits(u(20)?);
        if (w, h) != (VID_W, VID_H) || n == 0 || !(1.0..=120.0).contains(&fps) {
            bail!("{}: {w}x{h}, {n} frames at {fps} fps", path.display());
        }
        let mut index = Vec::with_capacity(n);
        for i in 0..n {
            let (off, len) = (u(24 + i * 8)?, u(28 + i * 8)?);
            if off as usize + len as usize > data.len() {
                bail!("{}: frame {i} out of range", path.display());
            }
            index.push((off, len));
        }
        Ok(Clip { fps, index, data })
    }

    pub fn len(&self) -> usize {
        self.index.len()
    }

    /// Frame `i` as RGBA8, VID_W x VID_H.
    pub fn decode(&self, i: usize) -> Result<Vec<u8>> {
        let (off, len) = self.index[i % self.index.len()];
        let jpg = &self.data[off as usize..(off + len) as usize];
        let img = image::load_from_memory_with_format(jpg, image::ImageFormat::Jpeg)?.to_rgba8();
        if img.dimensions() != (VID_W, VID_H) {
            bail!("frame {i} is {:?}", img.dimensions());
        }
        Ok(img.into_raw())
    }
}

/// Folders searched for `<clip>.tvid`: `TRIPPIN_VIDEOS`, then each loaded
/// pack's `videos/`.
fn dirs() -> Vec<PathBuf> {
    let mut d = Vec::new();
    if let Some(p) = std::env::var_os("TRIPPIN_VIDEOS") {
        d.push(PathBuf::from(p));
    }
    d.extend(crate::packs::video_dirs());
    d
}

pub fn clip_path(name: &str) -> Option<PathBuf> {
    dirs().into_iter().map(|d| d.join(format!("{name}.tvid"))).find(|p| p.is_file())
}

/// Re-list the clips on disk (startup, and after a download).
pub fn rescan() {
    let mut names: Vec<String> = dirs()
        .iter()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            (p.extension()? == "tvid").then(|| p.file_stem()?.to_str().map(str::to_string))?
        })
        .collect();
    names.sort();
    names.dedup();
    *lock(&AVAILABLE) = names;
}

/// Is the clip for scene `video_<clip>` on disk? Non-video scenes: true.
pub fn scene_ready(scene: &str) -> bool {
    match scene.strip_prefix("video_") {
        Some(clip) => lock(&AVAILABLE).iter().any(|c| c == clip),
        None => true,
    }
}

/// The footage's own hits in clip seconds, from `<clip>.beats.json` next to
/// the clip (tools/video_beats.py); None for a clip with no clear rhythm.
fn clip_hits(clip: &str) -> Option<Vec<f64>> {
    let p = clip_path(clip)?.with_extension("beats.json");
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok()?;
    let fps = v["fps"].as_f64().filter(|f| *f > 0.0)?;
    let mut h: Vec<f64> = v["hits"].as_array()?.iter().filter_map(|x| x.as_f64()).map(|f| f / fps).collect();
    h.sort_by(f64::total_cmp);
    h.dedup();
    (h.len() >= 4).then_some(h)
}

/// Does the scene's header ask for bar-locked playback (`// @video-lock`)?
fn scene_locked(scene: &str) -> bool {
    crate::render::find_shader_dir()
        .ok()
        .and_then(|d| crate::packs::scene_file(&d, scene))
        .and_then(|p| std::fs::read_to_string(p).ok())
        .is_some_and(|b| b.lines().take(8).any(|l| l.contains("@video-lock")))
}

/// What the decoder has ready for the clip on air.
#[derive(Default)]
struct Ready {
    clip: String,
    frames: usize,
    fps: f32,
    decoded: HashMap<usize, Arc<Vec<u8>>>,
}

#[derive(Default)]
struct Want {
    clip: String,
    frame: usize,
    stop: bool,
}

/// Plays the on-air `video_*` scene: advances the play head, asks the
/// decoder thread for the frames around it, and hands the render loop the
/// frames to upload plus the blend weight for `vid()`.
/// Where the beat is, for bar-locked clips (`// @video-lock` in a scene's
/// header): the latency-compensated beat position, tempo, the beat in the
/// bar, breakdown amount, and the director's fill and drop.
#[derive(Clone, Copy, Debug, Default)]
pub struct Beat {
    pub pos: f64,
    pub bpm: f32,
    pub beat_in_bar: u64,
    pub calm: f32,
    pub fill: bool,
    pub drop: bool,
}

/// Bar-locked playback state.
#[derive(Default)]
struct Locked {
    on: bool,
    /// Fill: the clip time the stutter repeats from.
    stutter: Option<f64>,
    /// Drop: scratch back until this beat, then land on the grid.
    rewind_until: Option<f64>,
}

/// The fastest locked footage may run. Rounding to the *nearest* power of
/// two let it reach 1.4x (an 11.3 s dancer at 119 BPM got 4 bars, not 8),
/// which read as "very fast"; slow motion down to half this reads fine.
const MAX_SPEED: f64 = 1.15;

/// The power of two to scale a natural speed `r` by so the footage runs at
/// most `MAX_SPEED` (and above half of it).
fn fit_speed(r: f64) -> f64 {
    2f64.powi((MAX_SPEED / r.max(1e-6)).log2().floor() as i32)
}

/// Bars per loop for a clip of `len` seconds at `bpm`: the fewest (a power
/// of two) that keep the footage at or under `MAX_SPEED`.
fn loop_bars(len: f64, bpm: f32) -> f64 {
    let raw = len / (4.0 * 60.0 / bpm.max(40.0) as f64);
    (1.0 / fit_speed(raw)).clamp(1.0, 8.0)
}

/// The most the play head's speed is nudged to drift back onto the grid:
/// small enough that the footage's motion never visibly speeds or slows.
const MAX_NUDGE: f64 = 0.03;

/// Hit matching: the footage's own hits (clip seconds, ascending, from
/// `tools/video_beats.py`) land one per beat — or two, or one every two or
/// four beats, the most per beat that keeps the footage at or under
/// `MAX_SPEED` (half as many through a breakdown). Returns the target and
/// the clip seconds per second it implies: the hits' mean spacing per beat,
/// so the speed is steady.
fn hit_target(hits: &[f64], len: f64, b: &Beat, wpos: f64) -> (f64, f64) {
    let spb = 60.0 / b.bpm.max(40.0) as f64;
    let n = hits.len();
    let gap = len / n as f64;
    let mut step = fit_speed(gap / spb).clamp(0.25, 2.0);
    if b.calm > 0.5 {
        step *= 0.5;
    }
    let x = wpos * step;
    let k = x.floor() as i64;
    let a = hits[k.rem_euclid(n as i64) as usize];
    let mut next = hits[(k + 1).rem_euclid(n as i64) as usize];
    if next <= a {
        next += len;
    }
    ((a + (x - k as f64) * (next - a)).rem_euclid(len), gap * step / spb)
}

/// Where the grid puts the head (clip seconds) for a locked clip, and the
/// clip seconds per second that implies: the footage's own hits on the
/// beats when it has a rhythm, else the loop over whole bars from the
/// downbeat.
fn grid_target(len: f64, b: &Beat, hits: Option<&[f64]>) -> (f64, f64) {
    let spb = 60.0 / b.bpm.max(40.0) as f64;
    let mut bars = loop_bars(len, b.bpm);
    if b.calm > 0.5 {
        bars *= 2.0;
    }
    let loop_beats = 4.0 * bars;
    let start = b.pos.floor() - b.beat_in_bar as f64;
    let bar = (start / 4.0).round() as i64;
    match hits.filter(|h| h.len() >= 4) {
        Some(h) => hit_target(h, len, b, b.pos),
        None => {
            let in_loop = ((bar.rem_euclid(bars as i64)) as f64 * 4.0 + (b.pos - start)) / loop_beats;
            // Clip seconds per second at the loop's tempo.
            (in_loop.rem_euclid(1.0) * len, len / (loop_beats * spb))
        }
    }
}

/// Snapshots (`--snap`): the head for a locked scene at a beat position, on
/// the grid (no stutter or catch-up); None for a scene that isn't locked.
pub fn snap_time(scene: &str, len: f64, b: &Beat) -> Option<f64> {
    let clip = scene.strip_prefix("video_")?;
    scene_locked(scene).then(|| grid_target(len, b, clip_hits(clip).as_deref()).0)
}

/// One step of bar-locked playback: the play head `t` (clip seconds) for a
/// `len`-second loop. The loop spans whole bars from the downbeat (twice as
/// many in a breakdown). The head runs at a steady speed set by the tempo
/// and drifts back onto the grid by nudging that speed a few percent (more
/// than a beat off, it cuts onto the grid on a bar line instead), except on
/// a fill (stutter: the half beat it started on, repeated) and a drop
/// (scratch back half a beat, then land on the grid). The beat never moves
/// the footage within the beat: that read as unnatural; scenes show the
/// kick in their light instead.
fn lock_step(l: &mut Locked, t: f64, len: f64, b: &Beat, dt: f32, hits: Option<&[f64]>) -> f64 {
    let spb = 60.0 / b.bpm.max(40.0) as f64;
    let start = b.pos.floor() - b.beat_in_bar as f64;
    let (target, nominal) = grid_target(len, b, hits);
    let dt = dt as f64;
    if !l.on {
        l.on = true;
        return target;
    }
    if b.fill && b.calm < 0.5 {
        let s = *l.stutter.get_or_insert(t);
        return (s + (b.pos * 2.0).fract() * nominal * spb * 0.5).rem_euclid(len);
    }
    if l.stutter.take().is_some() {
        // Fill over (it ends on a bar line): back on the grid.
        return target;
    }
    if b.drop {
        l.rewind_until = Some(b.pos + 0.5);
    }
    if let Some(until) = l.rewind_until {
        if b.pos < until {
            return (t - dt * nominal * 3.0).rem_euclid(len);
        }
        l.rewind_until = None;
        return target;
    }
    // Phase error, wrapped to the nearest way round the loop.
    let mut err = (target - t).rem_euclid(len);
    if err > len / 2.0 {
        err -= len;
    }
    let beat_len = nominal * spb;
    // Far off (a tempo change, a breakdown halving the speed): cut onto
    // the grid on the next bar line, where a cut reads as meant, rather
    // than racing to catch up.
    if err.abs() > beat_len && b.pos - start < 0.1 {
        return target;
    }
    // Steady speed, nudged so the error closes over a couple of bars.
    let nudge = (err / beat_len / 8.0).clamp(-MAX_NUDGE, MAX_NUDGE);
    (t + nominal * dt * (1.0 + nudge)).rem_euclid(len)
}

pub struct Player {
    locked: Locked,
    want: Arc<(Mutex<Want>, Condvar)>,
    ready: Arc<Mutex<Ready>>,
    clip: String,
    /// Play head in seconds of clip time.
    pos: f64,
    rate: f32,
    /// The scene on air asks for bar-locked playback.
    lock_on: bool,
    /// The clip's own hits (seconds), when it has a rhythm (`clip_hits`).
    hits: Option<Vec<f64>>,
    /// Which frame each slot of `vid_tex` holds.
    slots: [Option<usize>; 2],
    /// Weight of slot 1 in `vid()` (u.misc4.y).
    pub blend: f32,
}

impl Player {
    pub fn new() -> Player {
        let want = Arc::new((Mutex::new(Want::default()), Condvar::new()));
        let ready = Arc::new(Mutex::new(Ready::default()));
        let (w, r) = (want.clone(), ready.clone());
        std::thread::Builder::new()
            .name("video".into())
            .spawn(move || decode_loop(&w, &r))
            .ok();
        Player {
            locked: Locked::default(),
            want,
            ready,
            clip: String::new(),
            pos: 0.0,
            rate: 1.0,
            lock_on: false,
            hits: None,
            slots: [None; 2],
            blend: 0.0,
        }
    }

    /// Use the existing decoder only while the programme is not using it.
    /// Prime three frames without advancing a clock or uploading to vid_tex.
    pub fn preload(&mut self, scene:&str) {
        let Some(clip)=scene.strip_prefix("video_") else {return};
        if clip == self.clip {return;}
        self.clip.clear();
        self.slots=[None;2];
        let (m,cv)=&*self.want;
        let mut w=lock(m);
        if w.clip!=clip {
            w.clip=clip.to_owned();
            w.frame=0;
            cv.notify_one();
        }
    }

    /// Something else drew into `vid_tex` (a panel thumbnail): re-upload.
    pub fn invalidate(&mut self) {
        self.slots = [None; 2];
    }

    /// Advance playback for `scene` and return the frames to upload as
    /// (slot, rgba). `drive` is the smoothed intensity (0..1), `beat` the
    /// grid (breakdown amount included). Scenes with `// @video-lock` in
    /// their header play locked to the bar (`lock_step`); the rest run at a
    /// speed that follows the drive. Nothing happens unless a `video_*`
    /// scene is on air.
    pub fn tick(&mut self, scene: &str, dt: f32, drive: f32, beat: &Beat) -> Vec<(u32, Arc<Vec<u8>>)> {
        let Some(clip) = scene.strip_prefix("video_") else { return Vec::new() };
        let calm = beat.calm;
        if clip != self.clip {
            self.clip = clip.to_string();
            self.pos = 0.0;
            self.slots = [None; 2];
            self.locked = Locked::default();
            self.lock_on = scene_locked(scene);
            self.hits = clip_hits(clip);
        }

        let r = lock(&self.ready);
        if r.clip != self.clip || r.frames == 0 {
            drop(r);
            self.request(0);
            return Vec::new();
        }
        let n = r.frames;
        if self.lock_on {
            self.pos = lock_step(&mut self.locked, self.pos, n as f64 / r.fps.max(1.0) as f64, beat, dt, self.hits.as_deref());
        } else {
            // Speed follows the track's drive, eased over ~1.5 s: slow and
            // floaty in breakdowns, up to 1.35x on a drop. Never raw audio.
            let target = (0.55 + 0.8 * drive.clamp(0.0, 1.0)) * (1.0 - 0.35 * calm.clamp(0.0, 1.0));
            self.rate += (target - self.rate) * (1.0 - (-dt / 1.5).exp());
            self.pos += (dt * self.rate) as f64;
        }
        let fpos = self.pos * r.fps as f64;
        let f0 = fpos.floor() as usize % n;
        let f1 = (f0 + 1) % n;
        let frac = fpos.fract() as f32;
        let mut up = Vec::new();
        for f in [f0, f1] {
            if self.slots.contains(&Some(f)) {
                continue;
            }
            let Some(px) = r.decoded.get(&f) else { continue };
            // Overwrite a slot that holds neither frame we need.
            let s = (0..2).find(|&s| self.slots[s] != Some(f0) && self.slots[s] != Some(f1)).unwrap_or(0);
            self.slots[s] = Some(f);
            up.push((s as u32, px.clone()));
        }
        drop(r);
        self.blend = match (self.slots[0] == Some(f0), self.slots[1] == Some(f0)) {
            (true, _) if self.slots[1] == Some(f1) => frac,
            (_, true) if self.slots[0] == Some(f1) => 1.0 - frac,
            (true, _) => 0.0,
            (_, true) => 1.0,
            // Not decoded yet (just cut to the clip): hold what's there.
            _ => self.blend,
        };
        self.request(f0);
        up
    }

    fn request(&self, frame: usize) {
        let (m, cv) = &*self.want;
        let mut w = lock(m);
        if w.clip != self.clip || w.frame != frame {
            w.clip = self.clip.clone();
            w.frame = frame;
            cv.notify_one();
        }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        let (m, cv) = &*self.want;
        lock(m).stop = true;
        cv.notify_one();
    }
}

/// Decoder thread: keeps the wanted frame and the next two decoded, drops
/// the rest. Loading a clip reads the whole file (a few MB).
fn decode_loop(want: &(Mutex<Want>, Condvar), ready: &Mutex<Ready>) {
    let (m, cv) = want;
    let mut clip: Option<(String, Clip)> = None;
    loop {
        let (name, frame) = {
            let mut w = lock(m);
            loop {
                if w.stop {
                    return;
                }
                if !w.clip.is_empty() {
                    let have = lock(ready);
                    let n = have.frames.max(1);
                    let missing = have.clip != w.clip
                        || (0..3).any(|k| !have.decoded.contains_key(&((w.frame + k) % n)));
                    drop(have);
                    if missing {
                        break;
                    }
                }
                w = cv.wait_timeout(w, Duration::from_millis(250)).unwrap_or_else(|p| p.into_inner()).0;
            }
            (w.clip.clone(), w.frame)
        };
        if clip.as_ref().is_none_or(|(n, _)| *n != name) {
            let loaded = clip_path(&name).ok_or_else(|| anyhow!("no clip {name}")).and_then(|p| Clip::open(&p));
            match loaded {
                Ok(c) => {
                    *lock(ready) = Ready { clip: name.clone(), frames: c.len(), fps: c.fps, decoded: HashMap::new() };
                    clip = Some((name.clone(), c));
                }
                Err(e) => {
                    eprintln!("video: {e:#}");
                    // Don't spin on a broken clip: wait for a different want.
                    let mut w = lock(m);
                    while w.clip == name && !w.stop {
                        w = cv.wait(w).unwrap_or_else(|p| p.into_inner());
                    }
                    continue;
                }
            }
        }
        let Some((_, c)) = clip.as_ref() else { continue };
        let n = c.len();
        for k in 0..3 {
            let f = (frame + k) % n;
            if lock(ready).decoded.contains_key(&f) {
                continue;
            }
            match c.decode(f) {
                Ok(px) => {
                    let mut r = lock(ready);
                    if r.clip == name {
                        r.decoded.insert(f, Arc::new(px));
                    }
                }
                Err(e) => {
                    eprintln!("video: {name} frame {f}: {e:#}");
                    break;
                }
            }
            // A newer request (a seek, or the next frame already) wins.
            if lock(m).frame != frame {
                break;
            }
        }
        let keep = |f: usize| (0..4).any(|k| (frame + n - 1 + k) % n == f);
        lock(ready).decoded.retain(|&f, _| keep(f));
    }
}

/// `--snap` / thumbnails: the two frames around clip time `t` (rate 1) and
/// the blend weight, decoded synchronously.
pub fn frames_at(name: &str, t: f64) -> Option<(Vec<u8>, Vec<u8>, f32)> {
    let c = Clip::open(&clip_path(name)?).ok()?;
    let fpos = t * c.fps as f64;
    let f0 = fpos.floor() as usize % c.len();
    Some((c.decode(f0).ok()?, c.decode(f0 + 1).ok()?, fpos.fract() as f32))
}

#[cfg(test)]
mod tests {

    fn beat(pos: f64) -> Beat {
        Beat { pos, bpm: 128.0, beat_in_bar: (pos.floor() as u64) % 4, ..Default::default() }
    }

    /// An 11.3 s loop at 128 BPM is ~6 bars: it spans 8 (0.75x, rather than
    /// a frantic 1.5x over 4). Locked, it follows the grid from wherever
    /// it joins, and never jumps.
    #[test]
    fn locked_clip_runs_on_the_bar() {
        let len = 11.3;
        assert_eq!(loop_bars(len, 128.0), 8.0);
        assert_eq!(loop_bars(len, 64.0), 4.0);
        let mut l = Locked::default();
        // Joined mid-bar: lands where the grid is, not at 0.
        let mut t = lock_step(&mut l, 0.0, len, &beat(17.0), 1.0 / 60.0, None);
        let want = |p: f64| ((p / 32.0).rem_euclid(1.0)) * len;
        assert!((t - want(17.0)).abs() < 1e-6, "{t}");
        let mut p = 17.0;
        for _ in 0..600 {
            p += 128.0 / 60.0 / 60.0;
            let nt = lock_step(&mut l, t, len, &beat(p), 1.0 / 60.0, None);
            let step = (nt - t).rem_euclid(len);
            assert!(step < 0.05, "jumped {step}");
            t = nt;
        }
        assert!((t - want(p)).abs() < 0.02, "drifted: {t} vs {}", want(p));
    }

    /// The footage never surges on the beat: frame to frame the head moves
    /// at a steady speed, a little off the grid or on it.
    #[test]
    fn footage_runs_at_a_steady_speed() {
        let len = 11.3;
        let mut l = Locked::default();
        let mut p = 20.0;
        let mut t = lock_step(&mut l, 0.0, len, &beat(p), 1.0 / 60.0, None);
        t = (t + 0.1).rem_euclid(len); // knocked a little off the grid
        let (mut lo, mut hi) = (f64::MAX, 0.0f64);
        for _ in 0..240 {
            p += 128.0 / 60.0 / 60.0;
            let nt = lock_step(&mut l, t, len, &beat(p), 1.0 / 60.0, None);
            let step = (nt - t).rem_euclid(len);
            lo = lo.min(step);
            hi = hi.max(step);
            t = nt;
        }
        assert!(hi / lo < 1.0 + 2.0 * MAX_NUDGE + 1e-9, "speed varied {lo}..{hi}");
    }

    /// Hit matching: on every beat the head is on (or within a hair of) one
    /// of the footage's own hits, taking them in order, one per beat when
    /// the footage's rhythm is near the tempo.
    #[test]
    fn footage_hits_land_on_the_beats() {
        let len = 11.25;
        let hits: Vec<f64> = (0..24).map(|k| 0.1 + k as f64 * len / 24.0).collect(); // ~0.47 s apart
        let mut l = Locked::default();
        let mut t = 0.0;
        let mut seen = Vec::new();
        let mut p = 40.0;
        while p < 48.0 {
            let b = beat(p);
            // A sixtieth of a beat per step, in seconds at 128 BPM.
            t = lock_step(&mut l, t, len, &b, (60.0 / 128.0 / 60.0) as f32, Some(&hits));
            if (p - p.round()).abs() < 1e-6 {
                let k = hits.iter().position(|h| (h - t).abs() < 0.02);
                assert!(k.is_some(), "beat {p}: head {t} on no hit");
                seen.push(k.unwrap());
            }
            p = ((p * 60.0).round() + 1.0) / 60.0;
        }
        for w in seen.windows(2) {
            assert_eq!((w[1] + 24 - w[0]) % 24, 1, "hits taken in order: {seen:?}");
        }
    }

    /// No tempo in the 75-150 range plays footage fast: the shipped dance
    /// clips (11.3 s; b-boy 9 hits, popper 8, drummer 11) and a plain loop
    /// stay at or under MAX_SPEED (and above half of it).
    #[test]
    fn footage_never_runs_fast() {
        let len = 271.0 / 24.0;
        for bpm in 75..=150 {
            let b = Beat { pos: 8.0, bpm: bpm as f32, ..Default::default() };
            for n in [0usize, 8, 9, 11] {
                let hits: Vec<f64> = (0..n).map(|k| k as f64 * len / n as f64).collect();
                let (_, v) = grid_target(len, &b, (n > 0).then_some(&hits[..]));
                assert!(v <= MAX_SPEED + 1e-9 && v > MAX_SPEED / 2.0 - 1e-9, "{bpm} BPM, {n} hits: {v}x");
            }
        }
    }

    /// Far off the grid, the head cuts onto it on the next bar line (and
    /// runs forward until then).
    #[test]
    fn locked_clip_catches_up() {
        let len = 11.3;
        let mut l = Locked { on: true, ..Default::default() };
        let mut t = 0.0;
        let mut p = 9.0; // mid-bar, ~3.2 s off the grid
        for _ in 0..180 {
            p += 128.0 / 60.0 / 60.0;
            let nt = lock_step(&mut l, t, len, &beat(p), 1.0 / 60.0, None);
            if p < 12.0 {
                assert!((nt - t).rem_euclid(len) < 0.05, "cut before the bar line at {p}");
            }
            t = nt;
        }
        let want = ((p / 32.0).rem_euclid(1.0)) * len;
        assert!((t - want).abs() < 0.1, "{t} vs {want}");
    }

    /// A fill repeats the half beat it started on; after it, the head is
    /// back on the grid.
    #[test]
    fn fill_stutters_then_lands() {
        let len = 11.3;
        let mut l = Locked::default();
        let mut t = lock_step(&mut l, 0.0, len, &beat(12.0), 0.016, None);
        let start = t;
        let mut b = beat(12.0);
        b.fill = true;
        for k in 0..8 {
            b.pos = 12.0 + k as f64 * 0.25;
            t = lock_step(&mut l, t, len, &b, 0.016, None);
            assert!(t >= start - 1e-9 && t < start + 11.3 / 32.0, "left the slice: {t}");
        }
        b.fill = false;
        b.pos = 16.0;
        b.beat_in_bar = 0;
        t = lock_step(&mut l, t, len, &b, 0.016, None);
        assert!((t - ((16.0f64 / 32.0).rem_euclid(1.0)) * len).abs() < 1e-6);
    }

    use super::*;

    fn write_clip(path: &Path, frames: usize) {
        let mut jpgs = Vec::new();
        for i in 0..frames {
            let img = image::RgbImage::from_pixel(VID_W, VID_H, image::Rgb([(i * 40) as u8, 0, 0]));
            let mut b = Vec::new();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut b, 80).encode_image(&img).unwrap();
            jpgs.push(b);
        }
        let mut out = b"TVID".to_vec();
        for v in [1u32, VID_W, VID_H, frames as u32, 24.0f32.to_bits()] {
            out.extend(v.to_le_bytes());
        }
        let mut off = (24 + frames * 8) as u32;
        for j in &jpgs {
            out.extend(off.to_le_bytes());
            out.extend((j.len() as u32).to_le_bytes());
            off += j.len() as u32;
        }
        for j in &jpgs {
            out.extend(j);
        }
        std::fs::write(path, out).unwrap();
    }

    #[test]
    fn a_packed_clip_reads_back_frame_by_frame() {
        let dir = std::env::temp_dir().join(format!("tvid-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("t.tvid");
        write_clip(&p, 3);
        let c = Clip::open(&p).unwrap();
        assert_eq!((c.len(), c.fps), (3, 24.0));
        let f = c.decode(2).unwrap();
        assert_eq!(f.len(), (VID_W * VID_H * 4) as usize);
        assert!((f[0] as i32 - 80).abs() < 8, "red {}", f[0]);
        // Wraps rather than panicking past the end.
        assert!(c.decode(4).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn non_video_scenes_are_always_ready() {
        assert!(scene_ready("tunnel"));
        assert!(!scene_ready("video_definitely_not_a_clip"));
    }
}
