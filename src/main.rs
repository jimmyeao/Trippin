//! Trippin — live music-reactive visuals for DJ sets.
//!
//! Usage: trippin [--list-devices] [--list-midi] [--device "<name part>"] [--mic] [--scene <name>]
//!                [--dancer [style]] [--no-dancer] [--canon] [--no-panel]
//!                [--gpu low] [--scale 0.75] [--fullscreen] [--vsync]
//!                [--song <audio file>] [--analyze <audio file>]
//!
//! `--song` (or dropping an audio file / timeline .json on the window) loads a
//! track for the Timeline tab: waveform + beat grid, draggable cues, record
//! mode (G) that writes hotkey/panel actions as cues while it plays (T).
//!
//! A control panel window opens alongside the visuals (F1 toggles it): modes,
//! scene playlist, dancer options, sync and rebindable hotkeys. Settings are
//! saved to trippin.json. Close the visuals window to quit; Esc only leaves
//! fullscreen, so a stray key can't end the show.
//!
//! Rendering runs on its own thread (`render_loop`): Windows parks the event
//! loop in a modal message pump while a native window is being dragged, so
//! doing GPU work in `RedrawRequested` froze the show whenever the panel was
//! moved. The event thread only handles input and the panel UI now; the
//! render thread free-runs, paced by vsync.

// Installer builds (`--features gui`) are a windowed app with no console;
// plain `cargo run` keeps the console for shader errors and logs.
#![cfg_attr(all(feature = "gui", windows), windows_subsystem = "windows")]
// The remote state frame is one big json! literal; its field count passed
// the default macro recursion limit (128).
#![recursion_limit = "256"]

mod accent;
mod livelyrics;
mod albumart;
mod update;
mod artfind;
mod camera;
mod camflow;
mod segment;
mod ai;
mod echo;
mod audio;
mod beats;
mod hue;
mod lights;
mod feed;
mod looks;
mod lyrics;
mod whisper;
mod ear;
mod separate;
mod teach;
mod config;
mod dancer;
mod director;
mod desk;
mod editor;
mod fx_timing;
mod gfx;
mod egui_win;
mod midi;
mod midimap;
mod ndi;
mod nowplaying;
mod osc;
mod overlay;
mod remote;
mod rec;
#[cfg(windows)]
mod spout;
#[cfg(windows)]
mod virtualcam;
mod output;
mod palettes;
mod panel;
mod perf;
mod nye;
mod nye_media;
mod render;
mod rotation;
mod variations;
mod sim;
mod native3d;
mod snap;
mod song;
mod styles;
#[cfg(target_os = "macos")]
mod sysaudio;
mod tags;
mod text;
mod timeline;
mod ui_theme;
mod showparams;
mod packs;
mod video;

use std::sync::atomic::{AtomicBool, Ordering};

/// Strobe cue state (`CueKind::Strobe`) — set by timeline cues, read by the
/// render loop's master gate. A flag rather than another `&mut` threaded
/// through every cue path: it only lives inside a show, and
/// `apply_playhead` resets it on play / seek / stop.
static STROBE: AtomicBool = AtomicBool::new(false);
/// The playing show's finish (a Finish cue), over the scene's own; cleared
/// when the show ends. Show state, never saved.
static SHOW_FINISH: Mutex<Option<config::Finish>> = Mutex::new(None);
/// Echo (hold) is down, and for how long (milli-beats; a lost release lets
/// go after 16 beats).
static HOLD_ECHO: AtomicBool = AtomicBool::new(false);
static HOLD_ECHO_BEATS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Whether the visuals window is fullscreen. The event thread owns the
/// window and publishes this every `about_to_wait`; the render thread copies
/// it into `Status` so the remote's state frame (and anything else reading
/// the shared status) sees it — the panel used to patch only its own copy.
static FULLSCREEN: AtomicBool = AtomicBool::new(false);

use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use anyhow::Result;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::Key;
use winit::window::{Fullscreen, Icon, Window, WindowId};

use audio::{AudioEngine, Command};
use config::{Action, Fx, Mode, Seasonal, Settings, Tristate, in_season, key_name, today};
use dancer::DancerLayer;
use director::Director;
use panel::{Panel, Status, UiCommand};
use render::{Gpu, Renderer, Uniforms};
use timeline::{Cue, CueKind, Matcher, PlayMode, SongCtl};

/// State shared between the event thread and the render thread.
struct Shared {
    /// Panel and hotkeys write; the render loop reads a copy each frame.
    settings: Mutex<Settings>,
    /// Live status for the panel, written by the render thread.
    status: Mutex<Status>,
    /// Timeline doc + transport/follow-live state.
    timeline: timeline::Shared,
    /// Raw onset envelope for the live-match correlator.
    env: audio::SharedEnv,
    /// Settings changed on the render thread — the event thread saves them.
    dirty: AtomicBool,
    /// What a timeline show borrowed, while it holds the rig. The saver
    /// writes these values instead of the show's, so a save during a show
    /// (a Look recall marks dirty) can't persist its Manual mode or palette.
    show_baseline: Mutex<Option<ShowBaseline>>,
    /// The visuals window is closing.
    quit: AtomicBool,
    /// Fixed after init; the panel lists them.
    scene_names: Vec<String>,
    /// `@heavy` flags parallel with `scene_names` (raymarched scenes).
    scene_heavy: Vec<bool>,
    /// The GPU tier can run `@heavy` scenes (panel greys them otherwise).
    heavy_ok: bool,
    clip_names: Vec<String>,
    /// Display titles parallel with `scene_names`/`clip_names` — pickers
    /// and the remote show these; the ids stay the keys everywhere.
    scene_titles: Arc<Vec<String>>,
    clip_titles: Arc<Vec<String>>,
    /// Last GPU baseline (`perf.json`): which scenes measured too slow —
    /// the picker flags them and the check deselects them.
    perf: Mutex<perf::Report>,
    /// Now playing: detector output, its live config, and a "show the card
    /// again" request from the hotkey.
    np: nowplaying::SharedNowPlaying,
    np_cfg: Arc<Mutex<nowplaying::NpConfig>>,
    /// The playing track's cover (`albumart.rs`), and its online-lookup
    /// toggle (mirrors `Settings::np_art_online`).
    art: albumart::SharedArt,
    art_online: Arc<AtomicBool>,
    /// A Look recall waiting to glide (`looks::GlideReq`). Written while
    /// the settings lock is held, and taken by the render loop under the
    /// same lock, so a frame never sees the Look's settings without it.
    glide: Mutex<Option<looks::GlideReq>>,
    /// Track pushed by a LAN agent over the remote protocol; the
    /// now-playing worker's `Remote` source polls it.
    np_remote: nowplaying::RemoteNp,
    np_replay: AtomicBool,
    /// Clip recorder requests from hotkeys/panel, handled on the render thread.
    rec_clip: AtomicBool,
    rec_set: AtomicBool,
    /// Finished scene thumbnails: key ("scene:<name>") → (w, h, RGBA8).
    /// Produced on the render thread. A store, not a queue — the panel and
    /// the editor each look up the keys they asked for, so the two windows
    /// can't eat each other's results.
    thumbs: Mutex<std::collections::HashMap<String, (u32, u32, Vec<u8>)>>,
    /// MIDI connection state for the panel's status dot: (connected, label).
    /// Written by the event thread where the connection lives.
    midi_status: Mutex<(bool, String)>,
    /// Remote-server state for the Settings card: (listening, status line).
    remote_status: Mutex<(bool, String)>,
    /// Saved Looks (files in `looks::looks_dir()`), mirrored here for the panel
    /// and the remote. Written only by the event thread.
    looks: Mutex<Vec<looks::SavedLook>>,
    /// A line the Looks row shows for a few seconds (a Look that skipped a
    /// scene this machine lacks). The GUI build has no console to log to.
    look_notice: Mutex<Option<(String, Instant)>>,
}

/// A pad press on the MIDI keyboard, posted to the event loop from midir's
/// callback thread. The raw note (not the mapped action) travels so the
/// Keys page can capture it for MIDI-learn. Remote commands (the iOS app's
/// WebSocket clients, OSC controllers) arrive the same way.
enum AppEvent {
    /// A MIDI message (note on/off, CC, program change).
    Midi(midimap::Msg),
    Remote(remote::RemoteCmd),
}

/// Work the event thread hands to the render thread.
enum Msg {
    Desk(desk::Command),
    Countdown(nye::Command),
    ClearVariation,
    Resize(u32, u32),
    Act(Action),
    /// A hold action's key or pad came up.
    Release(Action),
    GoToScene(usize),
    /// Queue a scene as the next cut ("play next" — panel right-click).
    QueueNext(usize),
    ShowClip(usize),
    /// Decode an audio file and append it to the current timeline as a clip
    /// (a fresh doc is created when none is loaded).
    /// A song for the timeline: appended, or (true) as a new set that
    /// replaces the timeline (File > Open…).
    LoadSong(std::path::PathBuf, bool),
    /// Open a saved timeline `.json` — decodes every clip's audio file.
    LoadTimeline(std::path::PathBuf),
    /// Fire a cue's effect immediately (editor preview).
    FireCue(CueKind),
    /// Transport control for the show player.
    Transport(SongCtl),
    /// Render a scene thumbnail for the editor's cue blocks.
    Thumb(String),
    /// Fade out every live text overlay (editor closed / show tidied up).
    FadeText,
    /// GPU baseline: step through @heavy scenes, measure real
    /// frame cost, deselect anything under 30 fps.
    PerfCheck,
}

/// Lock even when poisoned: a panicking sibling thread shouldn't take the
/// visuals (or the panel) down with it mid-set.
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Scenes that compile, are ticked in the playlist and (for seasonal
/// scenes) are in season.
fn usable_scenes(r: &Renderer, s: &Settings) -> Vec<usize> {
    usable_scenes_mood(r, s, false)
}

/// `usable_scenes`, with the Style's calm pool in effect while `calm` (a
/// breakdown). Only the director's per-frame list wants `calm`; one-off picks
/// (next/prev, show playback) use the main pool.
fn usable_scenes_mood(r: &Renderer, s: &Settings, calm: bool) -> Vec<usize> {
    let names = r.scene_names();
    // The selected Style narrows what's left (never what the user turned off:
    // allowed_scenes removed those, so a Style can't bring them back).
    styles::narrow(&allowed_scenes(r, s), &|i| names[i].clone(), s, styles::catalog(), calm)
}

/// The director's per-frame list: `allowed` narrowed by the Style (its calm
/// pool while `calm`). A scene the DJ picked or queued by hand outside the pool
/// stays on air: the director cuts away at once from a scene that isn't usable
/// (meant for one switched off in the playlist) and drops a queued one at cut
/// time, so they are kept while the user allows them. The pickers skip the
/// live scene, so every automatic pick is still the Style's and the next phrase
/// cut goes back to the pool.
fn director_scenes(name: &dyn Fn(usize) -> String, s: &Settings, allowed: &[usize], calm: bool, dir: &Director) -> Vec<usize> {
    let mut usable = styles::narrow(allowed, name, s, styles::catalog(), calm);
    for keep in [Some(dir.scene), dir.next.filter(|_| dir.next_queued)].into_iter().flatten() {
        if allowed.contains(&keep) && !usable.contains(&keep) {
            usable.push(keep);
        }
    }
    usable.sort_unstable();
    usable
}

/// The scenes the user allows (compiled, ticked, in season, GPU tier), before
/// the Style narrows them.
fn allowed_scenes(r: &Renderer, s: &Settings) -> Vec<usize> {
    let names = r.scene_names();
    let heavy = r.scene_heavy();
    let mut all = r.usable_scenes();
    let live = !s.camera.trim().is_empty() && camera::LIVE.load(Ordering::Relaxed);
    all.retain(|&i| camera::scene_visible(&names[i], live));
    let date = today();
    // `@heavy` (raymarched) scenes need a GPU that can keep up; the user can
    // force them on or off regardless of the detected tier.
    let heavy_on = match s.heavy_scenes {
        Tristate::Auto => r.heavy_ok(),
        Tristate::On => true,
        Tristate::Off => false,
    };
    let on: Vec<usize> = all
        .iter()
        .copied()
        // Never rotate through the timeline's blank baseline. Live Auto
        // only uses it to clear the scene when the playlist is empty.
        .filter(|&i| names[i] != "void")
        // video_* scenes (from effects packs): only with their clip on disk.
        .filter(|&i| video::scene_ready(&names[i]))
        .filter(|&i| !s.disabled_scenes.contains(&names[i]))
        .filter(|&i| heavy_on || !heavy[i])
        .filter(|&i| s.flat_scenes || heavy[i])
        .filter(|&i| match (s.seasonal, in_season(&names[i], date)) {
            (_, None) | (Seasonal::Always, _) => true,
            (Seasonal::Off, Some(_)) => false,
            (Seasonal::Auto, Some(in_now)) => in_now,
        })
        .collect();
    on
}

/// Stop the show player and put the live audio engine back.
fn stop_song(
    player: &mut Option<song::ShowPlayer>,
    audio: &mut AudioEngine,
    cfg: &(Option<String>, bool),
    shared: &Shared,
) {
    if player.take().is_some() {
        match AudioEngine::start(cfg.0.as_deref(), cfg.1, Some(shared.env.clone())) {
            Ok(eng) => *audio = eng,
            Err(e) => eprintln!("live audio restart failed: {e:#}"),
        }
    }
}

/// The live rig's settings the first time a timeline takes over — the show
/// borrows mode/dancer/fx while it plays, and they must be handed back (and
/// never persisted) when it stops, or the live show looks "stuck" afterwards.
#[derive(Clone)]
struct ShowBaseline {
    mode: Mode,
    dancer_enabled: bool,
    dancer_style: Option<usize>,
    dancer_trails: bool,
    canon: Tristate,
    fx: Fx,
    fx_auto: bool,
    palette: String,
    scene: usize,
    blackout: bool,
    dancer_showing: bool,
}

impl ShowBaseline {
    fn take(shared: &Shared, dir: &Director, dancer: &DancerLayer, blackout: bool) -> Self {
        let s = lock(&shared.settings);
        Self {
            mode: s.mode,
            dancer_enabled: s.dancer_enabled,
            dancer_style: s.dancer_style,
            dancer_trails: s.dancer_trails,
            canon: s.canon,
            fx: s.fx,
            fx_auto: s.fx_auto,
            palette: s.palette.clone(),
            scene: dir.scene,
            blackout,
            dancer_showing: dancer.showing,
        }
    }

    /// Write the borrowed settings back into `s`.
    fn restore_into(&self, s: &mut Settings) {
        s.mode = self.mode;
        s.dancer_enabled = self.dancer_enabled;
        s.dancer_style = self.dancer_style;
        s.dancer_trails = self.dancer_trails;
        s.canon = self.canon;
        s.fx = self.fx;
        s.fx_auto = self.fx_auto;
        s.palette = self.palette.clone();
    }
}

/// End the show: stop the player, swap audio back to the live input, hand the
/// borrowed settings back, and fade any text the show (or a palette preview)
/// left on screen.
fn end_show(
    player: &mut Option<song::ShowPlayer>,
    audio: &mut AudioEngine,
    cfg: &(Option<String>, bool),
    shared: &Shared,
    pre_show: &mut Option<ShowBaseline>,
    dir: &mut Director,
    dancer: &mut DancerLayer,
    text_slots: &mut [Option<text::TextState>; text::TEXT_SLOTS],
    blackout: &mut bool,
    started: Instant,
) {
    stop_song(player, audio, cfg, shared);
    if let Some(b) = pre_show.take() {
        b.restore_into(&mut lock(&shared.settings));
        *lock(&shared.show_baseline) = None;
        // A save during the show wrote the baseline (see the saver); save
        // again so anything else changed since lands too.
        shared.dirty.store(true, Ordering::Relaxed);
        *blackout = b.blackout;
        STROBE.store(false, Ordering::Relaxed);
        dancer.showing = b.dancer_showing;
        if dir.scene != b.scene {
            dir.cut_to(b.scene);
        }
    }
    *lock(&SHOW_FINISH) = None;
    let now_t = (Instant::now() - started).as_secs_f32();
    for ts in text_slots.iter_mut().flatten() {
        ts.out_at.get_or_insert(now_t);
    }
}

/// Fire one timeline cue — mirrors `apply_render` for the cue kinds.
/// `usable` is this frame's usable-scenes list. `persist` marks the settings
/// dirty for saving — only for explicit user previews; cues fired by timeline
/// playback are show state and must never reach trippin.json.
fn fire_cue(
    kind: &CueKind,
    r: &mut Renderer,
    dir: &mut Director,
    dancer: &mut DancerLayer,
    text_slots: &mut [Option<text::TextState>; text::TEXT_SLOTS],
    now_t: f32,
    blackout: &mut bool,
    shared: &Shared,
    usable: &[usize],
    persist: bool,
) {
    let mut s = lock(&shared.settings);
    match kind {
        CueKind::Scene(name) => {
            if let Some(i) = config::scene_pos(&r.scene_names(), name) {
                dir.cut_to(i);
            }
        }
        CueKind::NextScene => dir.next_scene(usable, s.random_order),
        CueKind::PrevScene => dir.prev_scene(usable),
        CueKind::Mode(m) => s.mode = *m,
        CueKind::Dancer(on) => {
            s.dancer_enabled = *on;
            if *on {
                dancer.showing = true;
            }
        }
        CueKind::Clip(name) => {
            if let Some(i) = shared.clip_names.iter().position(|n| n == name) {
                dancer.pin(i);
            }
            dancer.showing = true;
            s.dancer_enabled = true;
        }
        CueKind::NextClip => {
            dancer.next_clip(&s.disabled_clips);
            dancer.showing = true;
            s.dancer_enabled = true;
        }
        CueKind::NextLook => s.dancer_style = Some((dancer.style + 1) % dancer::STYLES.len()),
        CueKind::Look(l) => {
            s.dancer_style = l.map(|i| i.min(dancer::STYLES.len() - 1));
        }
        CueKind::Trails(b) => s.dancer_trails = *b,
        CueKind::Canon(t) => s.canon = *t,
        CueKind::Blackout(b) => *blackout = *b,
        CueKind::Strobe(b) => STROBE.store(*b, Ordering::Relaxed),
        CueKind::Finish(f) => *lock(&SHOW_FINISH) = Some(*f),
        // The ramp is positional — applied per frame to `master` below.
        CueKind::FadeOut => {}
        // Positional too: read per frame through `Timeline::show_fx_at`.
        CueKind::Transition(_) | CueKind::Echo(_) | CueKind::Accent(_) | CueKind::Drive(_) => {}
        CueKind::Fx(f) => {
            s.fx_auto = false;
            s.fx = *f;
        }
        CueKind::FxAuto(b) => s.fx_auto = *b,
        CueKind::Palette(n) => {
            if crate::palettes::is_valid(n) {
                s.palette = n.clone();
            }
        }
        CueKind::Text(spec) => {
            let lane = spec.lane as usize % text::TEXT_SLOTS;
            if spec.text.trim().is_empty() {
                return;
            }
            let neon = r.prepare_words(spec);
            let (aspect, grow, fill_w, lines) = if neon {
                // No system font or distance-field upload needed for tube cues.
                (0., 1., 1., 1.)
            } else {
                let wrapped = text::overlay_lines(&spec.text);
                let Some(bmp) = text::rasterize_sdf(&wrapped) else {
                    lock(&shared.timeline).message = "text: no usable font found — drop a .ttf in fonts/".into();
                    return;
                };
                let aspect = bmp.width as f32 / bmp.height.max(1) as f32;
                // Keep the old 12%-padded size despite the wider SDF margin.
                let glyph_h = bmp.height as f32 - 2.0 * bmp.pad;
                let grow = bmp.height as f32 / (glyph_h + 2.0 * (text::SDF_PX * 0.12).ceil()).max(1.0);
                let fill_w = (1.0 - 2.0 * bmp.pad / bmp.width as f32).max(0.1);
                r.set_text_bitmap(lane, &bmp);
                (aspect, grow, fill_w, wrapped.lines().count().max(1) as f32)
            };
            // A word in the same place replaces the one before it.
            for (k, other) in text_slots.iter_mut().enumerate() {
                if let Some(o) = other.as_mut().filter(|o| k != lane && o.spec.pos == spec.pos) {
                    let gone = now_t - 0.35;
                    o.out_at = Some(o.out_at.map_or(gone, |t| t.min(gone)));
                }
            }
            text_slots[lane] = Some(text::TextState {
                spec: spec.clone(),
                neon,
                aspect,
                grow,
                fill_w,
                lines,
                born: now_t,
                out_at: None,
            });
        }
        CueKind::TextOff(lane) => {
            let lane = *lane as usize % text::TEXT_SLOTS;
            if let Some(ts) = text_slots[lane].as_mut() {
                ts.out_at.get_or_insert(now_t);
            }
        }
    }
    if persist {
        shared.dirty.store(true, Ordering::Relaxed);
    }
}

/// Apply the timeline's implied state at the playhead (see
/// [`Timeline::state_at`]) — called when playback starts and after every
/// seek, so skipping around lands on the right scene/dancer/fx state and a
/// fresh song starts with everything off until a cue turns it on.
fn apply_playhead(
    st: &timeline::PlayheadState,
    r: &mut Renderer,
    dir: &mut Director,
    dancer: &mut DancerLayer,
    text_slots: &mut [Option<text::TextState>; text::TEXT_SLOTS],
    now_t: f32,
    blackout: &mut bool,
    shared: &Shared,
    usable: &[usize],
    pre_show: &mut Option<ShowBaseline>,
) {
    // First borrow of the rig: remember what the live show looked like so the
    // show's state never leaks past its end (see `end_show`).
    if pre_show.is_none() {
        let b = ShowBaseline::take(shared, dir, dancer, *blackout);
        *lock(&shared.show_baseline) = Some(b.clone());
        *pre_show = Some(b);
    }
    {
        let mut s = lock(&shared.settings);
        s.mode = st.mode;
        s.dancer_enabled = st.dancer;
        dancer.showing = st.dancer;
        if let Some(l) = st.look {
            s.dancer_style = l;
        }
        if st.look_steps != 0 {
            let n = dancer::STYLES.len() as i64;
            let base = s.dancer_style.unwrap_or(dancer.style) as i64;
            s.dancer_style = Some((base + st.look_steps).rem_euclid(n) as usize);
        }
        s.dancer_trails = st.trails;
        s.canon = st.canon;
        s.fx = st.fx;
        s.fx_auto = st.fx_auto;
        if let Some(p) = &st.palette {
            s.palette = p.clone();
        }
        *blackout = st.blackout;
        STROBE.store(st.strobe, Ordering::Relaxed);
        *lock(&SHOW_FINISH) = st.finish;
    }

    // Scene: the last absolute cue wins; before any scene cue the baseline
    // is `void` (black) so a song starts with scenes "off". Net next/prev
    // steps then apply relative to whatever that leaves showing.
    let want = st.scene.as_deref().unwrap_or("void");
    if let Some(i) = config::scene_pos(&r.scene_names(), want) {
        if i != dir.scene {
            dir.cut_to(i);
        }
    }
    if st.scene_steps != 0 && !usable.is_empty() {
        let n = usable.len() as i64;
        let cur = usable.iter().position(|&x| x == dir.scene).unwrap_or(0) as i64;
        let target = usable[(cur + st.scene_steps).rem_euclid(n) as usize];
        if target != dir.scene {
            dir.cut_to(target);
        }
    }

    // Routine: request only on change — loading a PNG sequence isn't cheap.
    if let Some(name) = &st.clip {
        if let Some(i) = shared.clip_names.iter().position(|n| n == name) {
            let n = shared.clip_names.len().max(1) as i64;
            let idx = ((i as i64 + st.clip_steps).rem_euclid(n)) as usize;
            if dancer.current() != Some(idx) {
                dancer.pin(idx);
            }
        }
    }

    // Text lanes: diff against what's live so seeks don't re-rasterize a
    // card that's already up (but a faded-out one gets revived).
    for lane in 0..text::TEXT_SLOTS {
        let want = st.text[lane].as_ref();
        let have = text_slots[lane]
            .as_ref()
            .filter(|t| t.out_at.is_none())
            .map(|t| &t.spec);
        let kind = match (want, have) {
            (Some(w), Some(h)) if w == h => continue,
            (Some(w), _) => CueKind::Text(w.clone()),
            (None, Some(_)) => CueKind::TextOff(lane as u8),
            (None, None) => continue,
        };
        fire_cue(
            &kind, r, dir, dancer, text_slots, now_t, blackout, shared, usable, false,
        );
    }
}

/// The whole show, free-running on its own thread at vsync pace.
fn render_loop(
    mut r: Renderer,
    mut dir: Director,
    mut dancer: DancerLayer,
    mut audio: AudioEngine,
    mut audio_cfg: (Option<String>, bool),
    shared: Arc<Shared>,
    rx: mpsc::Receiver<Msg>,
) {
    let started = Instant::now();
    let mut last_frame = started;
    // Some present modes self-pace (vsync, or drawable back-pressure); when
    // they don't — macOS Immediate — cap the loop at the display's refresh.
    let mut frame_interval = r.frame_interval();
    let mut next_frame = started;
    let mut pace_recheck = started;
    let mut last_reload_check = started;
    let mut last_status = Instant::now();
    let mut fps = 0.0f32;
    let mut flow = 0.0f64;
    // Lights (WLED): a worker thread; the loop hands it a frame each tick.
    let lights = lights::Lights::start();
    let mut light_lut: (String, std::sync::Arc<[u8; palettes::LUT_SIZE * 4]>) =
        (String::new(), std::sync::Arc::new([0u8; palettes::LUT_SIZE * 4]));
    // Video clip scenes (video.rs): play head + decoder thread.
    let mut video = video::Player::new();
    // The webcam (camera.rs): idle until Settings > Camera names one.
    let cam = camera::Capture::start();
    let mut cam_seen = 0u64;
    video::rescan();
    let mut flow_bpm = 120.0f32;
    let rotation_log = std::env::var_os("TRIPPIN_ROTATION_LOG").is_some();
    let mut logged_scene = None;
    let log_origin = Instant::now();
    let groove_log = std::env::var_os("TRIPPIN_GROOVE_LOG").is_some();
    let mut last_groove_log = Instant::now();
    // Camera-clock speed: eases to ~0.55x in breakdowns (floaty), back to 1x
    // with the drums. Integrated into `flow`, so it never jumps.
    let mut flow_speed = 1.0f32;
    // Energy clocks (see Uniforms::clock4) and the smoothed levels driving
    // them — ~0.35 s smoothing, so a kick is a surge, never a jolt.
    let mut clock4 = [0.0f64; 4];
    let mut clock_lvl = [0.0f32; 4];
    let mut blackout = false;
    let mut master = 1.0f32;
    // Progress through the covering `FadeOut` cue's block, or -1.
    let mut fade_p = -1.0f32;
    // The playing show's transition style and its echo/accent/drive blocks.
    let mut show_fx = timeline::ShowFx::default();
    // What a show's neon sign block spells (`Timeline::sign_text_at`).
    let mut show_sign: Option<Option<String>>;
    let mut drive_now = 1.0f32;
    let mut trans_scene = usize::MAX;
    // Live lyrics: the now-playing track (refreshed when its serial moves)
    // and the line on screen (when it goes, its text).
    let mut live_ly = livelyrics::LiveLyrics::default();
    let mut live_np: (u64, Option<nowplaying::Track>) = (u64::MAX, None);
    let mut live_text: Option<(f32, String)> = None;
    // Dev aid: TRIPPIN_TRANS_TEST=<cut|dissolve|zoom|whip|flash> moves every
    // scene change that way, show or not (to look at a transition).
    let trans_test = std::env::var("TRIPPIN_TRANS_TEST").ok().and_then(|n| timeline::Transition::from_name(&n));
    // The playing show has its dancers switched off (Timeline::dancers).
    let mut show_no_dancers: bool;
    // The song a timeline show is playing (its file's tags), which names the
    // track for the title scenes and the neon sign while the show runs: the
    // live now-playing source still reports whatever played before.
    let mut show_song: Option<std::path::PathBuf> = None;
    let mut show_track: Option<nowplaying::Track> = None;
    // The now-playing card's view of a timeline show's song: the overlay
    // replays the card when `serial` changes, so a new song bumps it.
    let mut show_np = nowplaying::NowPlayingState::default();
    // `palette = "auto"` mood matcher (palettes::Auto).
    let mut auto_pal = palettes::Auto::default();
    // A LUT fade in progress: the `art` palette's cover changes, and Look
    // glides. While it runs the palette goes through `set_palette_lut`.
    let mut pal_fade: Option<palettes::Fade> = None;
    let mut moving_colour = false;
    // Look glide (looks::glide_overlay): a request taken with the settings
    // this frame, then the running glide with its beat window.
    struct GlideRun {
        req: looks::GlideReq,
        start: f64,
        end: f64,
        t0: Instant,
        secs: f32,
        p: f32,
        mid_done: bool,
    }
    let mut glide_req: Option<looks::GlideReq> = None;
    let mut glide: Option<GlideRun> = None;
    // The selected Style's auto-palette families, cached by Style id.
    let mut style_pals: Option<(String, [Vec<&'static str>; 4])> = None;
    // The track is in a breakdown, as far as a Style's calm pool is concerned
    // (same 0.7 in / 0.3 out hysteresis as the director's own breakdown mode).
    let mut countdown = nye::Player::load();
    let mut held = false;
    let mut rotation = rotation::Rotation::default();
    let mut rig = desk::Rig::default();
    let mut quality=desk::performance::Quality::default();
    let mut beat_effects=desk::performance::BeatFx::default();
    let mut variations = variations::Variations::default();
    let mut style_calm = false;
    // Audio watchdog: a stream that dies or goes silent gets rebuilt after
    // `audio_retry` of sustained silence, backing off when the source is
    // genuinely quiet so it isn't re-opened forever.
    let mut silent_since: Option<Instant> = None;
    let mut last_audio_attempt: Option<Instant> = None;
    let mut audio_retry = Duration::from_secs(15);
    // The post effect showing now — the auto-pilot's pick when `fx_auto` is on.
    let mut fx_current = lock(&shared.settings).fx;
    let mut fx_older = None;
    let mut fx_visible = None;
    let mut fx_envelope = fx_timing::Envelope::default();
    // Accent layer: a light scene the auto-pilot sometimes adds on top.
    let mut accent_layer = accent::Accent::default();
    let mut accent_deck = accent::Deck::default();
    let mut cue_accent = false;
    // The scene last seen, so a timeline show's scene changes roll accents.
    let mut accent_scene = None;
    let mut echo_fx = echo::Echo::default();
    let mut finish_now = config::Finish::default();
    // Type scenes: the now-playing line in the title texture, and the share
    // of its width the text covers (u.look4.w).
    let mut title_line = String::new();
    // neon_wall_3d spells timeline text on its sign (see below).
    let mut sign_text: Option<String> = None;
    let mut sign_scene = usize::MAX;
    let mut sign_seen = 0.0f32;
    // `born` of each text slot the sign spelled: the overlay never draws
    // those, not even fading out after the cut away from the sign (owner:
    // the neon words came back as plain text for a moment).
    let mut sign_born = [f32::NAN; text::TEXT_SLOTS];
    let mut title_frac = 0.0f32;
    // The image in the logo scene's texture (gfx::Statics::logo starts as
    // the Trippin logo, which is "").
    let mut logo_key = String::new();

    // --- Timeline state ---------------------------------------------------
    // Decodes run on throwaway threads; results land in `song_rx` tagged with
    // their path and the player swap happens here (cpal streams aren't Send).
    let (song_tx, song_rx) = mpsc::channel::<(std::path::PathBuf, Result<song::Song, String>)>();
    // Decoded audio, keyed by file path — clips reference songs by path.
    let mut songs: std::collections::HashMap<std::path::PathBuf, Arc<song::Song>> =
        Default::default();
    let mut player: Option<song::ShowPlayer> = None;
    // Decode jobs in flight, and which of them are "append as a new clip"
    // (vs filling a placeholder clip from a loaded .json).
    let mut pending_decodes = 0usize;
    let mut pending_adds: Vec<std::path::PathBuf> = Vec::new();
    let mut matcher = Matcher::new();
    // Live text overlays — one per text lane; `TextOff` starts the fade-out.
    let mut text_slots: [Option<text::TextState>; text::TEXT_SLOTS] = [None, None];
    let mut overlays = overlay::Overlays::default();
    // Clip recorder (replay buffer / whole-set), and whether a set is rolling.
    let mut recorder: Option<rec::Recorder> = None;
    let mut rec_err: Option<String> = None;
    let mut set_on = false;
    // Auto drop clips: when to save the clip for a drop (its tail has to
    // play out first), when the last one was saved, and how many this run.
    let mut drop_clip_at: Option<(Instant, u32)> = None;
    let mut last_auto_clip: Option<Instant> = None;
    let mut auto_clips = 0u32;
    // Live rig as it was before a timeline borrowed it — restored on show end.
    let mut pre_show: Option<ShowBaseline> = None;
    // GPU baseline (Settings > performance check): steps @heavy
    // scenes, measures real frame cost, deselects <30 fps stragglers.
    let mut check: Option<perf::Check> = None;
    // Global seconds up to which cues were already dispatched — one-shot.
    let mut fired_past = f64::MIN;
    let mut was_locked = false;
    // The saved audio source the running engine corresponds to — a panel
    // change to `audio_in` restarts capture live (see the frame loop).
    let mut audio_sel = lock(&shared.settings).audio_in.clone();
    let spawn_load = |tx: &mpsc::Sender<(std::path::PathBuf, Result<song::Song, String>)>,
                      path: std::path::PathBuf| {
        let tx = tx.clone();
        std::thread::spawn(move || {
            // A panicking decode must still reply — otherwise pending_decodes
            // never drains and the editor's busy flag wedges on.
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                song::load(&path).map_err(|e| format!("{e:#}"))
            }))
            .unwrap_or_else(|_| Err("decoder crashed".into()));
            let _ = tx.send((path, res));
        });
    };

    while !shared.quit.load(Ordering::Relaxed) {
        // Resize events can get lost or arrive out of order during fullscreen
        // transitions — trust the window's real size, checked every frame.
        r.sync_size();

        // Anything the event thread asked for since last frame.
        while let Ok(msg) = rx.try_recv() {
            match msg {
                // Route through the settling window too — fullscreen
                // transitions emit a burst of sizes.
                Msg::Countdown(command) => countdown.command(command),
                Msg::ClearVariation => variations.active = None,
                Msg::Resize(w, h) => r.note_size(w, h),
                Msg::Desk(c) => rig.inbox.push(c),
                Msg::GoToScene(i) => {
                    rig.direct();
                    dir.cut_to(i);
                }
                Msg::QueueNext(i) => {
                    rig.direct();
                    dir.queue_next(i);
                }
                Msg::PerfCheck => {
                    if let Some(chk) = check.take() {
                        // Pressed again = cancel: hand the user's scene back.
                        dir.cut_to(chk.home);
                    } else {
                        check = Some(perf::Check::new(&r, dir.scene));
                    }
                }
                Msg::ShowClip(i) => {
                    dancer.pin(i);
                    dancer.showing = true;
                }
                Msg::Release(Action::HoldEcho) => HOLD_ECHO.store(false, Ordering::Relaxed),
                Msg::Release(Action::HoldBurst) => dancer.burst.release(),
                Msg::Release(a) => {
                    if let Some(k) = desk::buttons().iter().position(|x| *x == a) {
                        rig.inbox.push(desk::Command::Release(k));
                    }
                }
                Msg::Act(a) => {
                    if matches!(
                        a,
                        Action::NextScene
                            | Action::PrevScene
                            | Action::ModeManual
                            | Action::ModeStatic
                            | Action::ModeAuto
                    ) {
                        rig.direct();
                    }
                    apply_render(&mut r, &mut dir, &mut dancer, &mut blackout, &audio, &shared, a);
                }
                Msg::LoadSong(path, fresh) => {
                    eprintln!(
                        "Timeline: load song {}{}",
                        path.display(),
                        if fresh { " (new set)" } else { "" }
                    );
                    if fresh {
                        // A new set: keep the old show (saved if it has
                        // changes), stop it, and start an empty timeline.
                        let saved = {
                            let mut tl = lock(&shared.timeline);
                            let saved = match tl.doc.as_ref() {
                                Some(d) if tl.dirty && !d.clips.is_empty() => match d.save(&config::timelines_dir()) {
                                    Ok(p) => Some(format!("saved {} first; ", p.file_stem().unwrap_or_default().to_string_lossy())),
                                    Err(e) => Some(format!("couldn't save the old show ({e:#}); ")),
                                },
                                _ => None,
                            };
                            tl.doc = Some(timeline::Timeline::default());
                            tl.mode = PlayMode::Stopped;
                            tl.pos_s = 0.0;
                            tl.cursor_s = 0.0;
                            tl.dirty = false;
                            saved
                        };
                        // Songs still decoding for the old set stay out of this one.
                        pending_adds.clear();
                        matcher.reset();
                        was_locked = false;
                        fired_past = f64::MIN;
                        end_show(
                            &mut player,
                            &mut audio,
                            &audio_cfg,
                            &shared,
                            &mut pre_show,
                            &mut dir,
                            &mut dancer,
                            &mut text_slots,
                            &mut blackout,
                            started,
                        );
                        if let Some(m) = saved {
                            eprintln!("Timeline: {m}");
                            lock(&shared.timeline).message = m;
                        }
                    }
                    // Already decoded? Append the clip straight away.
                    if let Some(sg) = songs.get(&path) {
                        let mut tl = lock(&shared.timeline);
                        if tl.doc.is_none() {
                            tl.doc = Some(timeline::Timeline::default());
                        }
                        tl.doc.as_mut().unwrap().add_song(sg);
                        tl.dirty = true;
                        tl.message = format!("added {}", sg.name);
                    } else if !pending_adds.contains(&path) {
                        pending_adds.push(path.clone());
                        pending_decodes += 1;
                        let mut tl = lock(&shared.timeline);
                        tl.busy = true;
                        tl.message = format!("loading {}…", path.display());
                        drop(tl);
                        spawn_load(&song_tx, path);
                    }
                }
                Msg::LoadTimeline(path) => match timeline::Timeline::load(&path) {
                    Ok(doc) => {
                        let name = doc.name.clone();
                        // Decode every clip's audio that isn't already loaded.
                        let missing: Vec<std::path::PathBuf> = doc
                            .clips
                            .iter()
                            .map(|c| c.song.clone())
                            .filter(|p| !songs.contains_key(p) && p.exists())
                            .collect();
                        let missing_n = missing.len();
                        let lacked: Vec<String> = doc
                            .clips
                            .iter()
                            .filter(|c| !songs.contains_key(&c.song) && !c.song.exists())
                            .map(|c| c.name.clone())
                            .collect();
                        {
                            let mut tl = lock(&shared.timeline);
                            tl.doc = Some(doc);
                            tl.mode = PlayMode::Stopped;
                            tl.pos_s = 0.0;
                            tl.cursor_s = 0.0;
                            tl.dirty = false;
                            tl.busy = missing_n > 0;
                            tl.message = if lacked.is_empty() {
                                format!("timeline {name}")
                            } else {
                                format!("timeline {name} — missing audio: {}", lacked.join(", "))
                            };
                        }
                        matcher.reset();
                        was_locked = false;
                        fired_past = f64::MIN;
                        end_show(
                            &mut player,
                            &mut audio,
                            &audio_cfg,
                            &shared,
                            &mut pre_show,
                            &mut dir,
                            &mut dancer,
                            &mut text_slots,
                            &mut blackout,
                            started,
                        );
                        pending_decodes += missing_n;
                        for p in missing {
                            spawn_load(&song_tx, p);
                        }
                    }
                    Err(e) => lock(&shared.timeline).message = format!("open failed: {e:#}"),
                },
                Msg::FireCue(kind) => {
                    let usable_now = {
                        let s = lock(&shared.settings);
                        usable_scenes(&r, &s)
                    };
                    fire_cue(
                        &kind,
                        &mut r,
                        &mut dir,
                        &mut dancer,
                        &mut text_slots,
                        (Instant::now() - started).as_secs_f32(),
                        &mut blackout,
                        &shared,
                        &usable_now,
                        true,
                    );
                }
                Msg::FadeText => {
                    let now_t = (Instant::now() - started).as_secs_f32();
                    for ts in text_slots.iter_mut().flatten() {
                        ts.out_at.get_or_insert(now_t);
                    }
                }
                Msg::Thumb(key) => {
                    // Editor keys thumbs "scene:<name>"; render by bare name.
                    let name = key.strip_prefix("scene:").unwrap_or(&key);
                    // A video scene's tile is a frame of its clip; without
                    // the clip it would cache black, so wait (the panel
                    // asks again).
                    if let Some(clip) = name.strip_prefix("video_") {
                        match video::frames_at(clip, 2.0) {
                            Some((a, _, _)) => {
                                r.upload_video(0, &a);
                                video.invalidate();
                            }
                            None => continue,
                        }
                    }
                    // A camera scene's tile: a stand-in for the webcam (a
                    // frame of the dance clip, else the Trippin logo), never
                    // the live camera; the next live frame re-uploads.
                    if name.starts_with("camera_") {
                        let px = video::frames_at("dance_solo", 2.0)
                            .map(|(a, _, _)| a)
                            .unwrap_or_else(|| camera::fit(&image::DynamicImage::ImageRgba8(gfx::app_logo()).to_rgb8()));
                        r.upload_cam(&px);
                        cam_seen = 0;
                    }
                    match r.scene_names().iter().position(|n| *n == name) {
                        Some(i) => match r.thumbnail(i, 128, 72) {
                            Some(px) => {
                                lock(&shared.thumbs).insert(key.clone(), (128, 72, px));
                            }
                            None => eprintln!("Thumb: render failed for {name}"),
                        },
                        None => eprintln!("Thumb: no scene named {name}"),
                    }
                }
                Msg::Transport(ctl) => {
                    eprintln!(
                        "Timeline: transport {ctl:?} (mode {:?})",
                        lock(&shared.timeline).mode
                    );
                    let mut tl = lock(&shared.timeline);
                    // State the playhead implies after this transport op —
                    // applied once the timeline lock is released below.
                    let mut apply_st = None;
                    match ctl {
                        SongCtl::Toggle => match tl.mode {
                            PlayMode::Playing => {
                                if let Some(p) = &player {
                                    p.set_playing(false);
                                }
                                tl.mode = PlayMode::Paused;
                            }
                            PlayMode::Paused => {
                                if let Some(p) = &player {
                                    p.set_playing(true);
                                }
                                tl.mode = PlayMode::Playing;
                            }
                            PlayMode::Stopped => {
                                let regions = tl
                                    .doc
                                    .as_ref()
                                    .map(|d| d.regions(&songs))
                                    .unwrap_or_default();
                                if regions.is_empty() {
                                    tl.message = if tl.busy {
                                        "still decoding…".into()
                                    } else {
                                        "no decoded songs on the timeline".into()
                                    };
                                } else {
                                    // Compile the tube renderer before the song clock
                                    // starts. A cold pipeline build on a lyric can
                                    // stall the picture past the end of that cue.
                                    if let Some(spec) = tl.doc.as_ref().and_then(|doc| {
                                        doc.cues.iter().find_map(|c| match &c.kind {
                                            CueKind::Text(spec) if native3d::neon_text::accepts(spec) => Some(spec),
                                            _ => None,
                                        })
                                    }) {
                                        r.prepare_words(spec);
                                    }
                                    match AudioEngine::start_show(
                                        regions,
                                        tl.cursor_s,
                                        Some(shared.env.clone()),
                                    ) {
                                        Ok((eng, pl)) => {
                                            fired_past = tl.cursor_s;
                                            apply_st =
                                                tl.doc.as_ref().map(|d| d.state_at(tl.cursor_s));
                                            audio = eng;
                                            player = Some(pl);
                                            tl.mode = PlayMode::Playing;
                                            tl.message.clear();
                                            println!("Timeline: playing");
                                        }
                                        Err(e) => {
                                            tl.message = format!("play failed: {e:#}");
                                            eprintln!("Timeline: {e:#}");
                                        }
                                    }
                                }
                            }
                        },
                        SongCtl::Stop => {
                            tl.mode = PlayMode::Stopped;
                            tl.pos_s = 0.0;
                            tl.live_locked = false;
                            drop(tl);
                            end_show(
                                &mut player,
                                &mut audio,
                                &audio_cfg,
                                &shared,
                                &mut pre_show,
                                &mut dir,
                                &mut dancer,
                                &mut text_slots,
                                &mut blackout,
                                started,
                            );
                            // A stale lock must not re-apply show state over
                            // the rig we just handed back.
                            matcher.reset();
                            was_locked = false;
                            fired_past = f64::MIN;
                            continue;
                        }
                        SongCtl::Seek(t) => {
                            if let Some(p) = &player {
                                p.seek(t);
                                tl.pos_s = t;
                                fired_past = t;
                            } else {
                                tl.cursor_s = t.max(0.0);
                                tl.pos_s = tl.cursor_s;
                            }
                            apply_st = tl.doc.as_ref().map(|d| d.state_at(t));
                        }
                    }
                    drop(tl);
                    if let Some(st) = apply_st {
                        let usable_now = {
                            let s = lock(&shared.settings);
                            usable_scenes(&r, &s)
                        };
                        apply_playhead(
                            &st,
                            &mut r,
                            &mut dir,
                            &mut dancer,
                            &mut text_slots,
                            (Instant::now() - started).as_secs_f32(),
                            &mut blackout,
                            &shared,
                            &usable_now,
                            &mut pre_show,
                        );
                    }
                }
            }
        }

        let now = Instant::now();
        let dt = (now - last_frame).as_secs_f32().min(0.1);
        last_frame = now;
        if dt > 0.0 {
            fps += (1.0 / dt - fps) * 0.05;
        }
        let mut s = {
            let g = lock(&shared.settings);
            if let Some(mut q) = lock(&shared.glide).take() {
                // A newer Look supersedes a glide in flight; its scene
                // still lands if the new one names none.
                if let Some(old) = glide.take() {
                    q.scene = q.scene.or(old.req.scene);
                    q.clip = q.clip.or(old.req.clip);
                }
                glide_req = Some(q);
            }
            g.clone()
        };
        // Look glide: in-between values on this per-frame clone (last
        // frame's progress; a new request starts at 0).
        if let Some((from, p)) = glide_req
            .as_ref()
            .map(|q| (&q.from, 0.0))
            .or(glide.as_ref().map(|g| (&g.req.from, g.p)))
        {
            looks::glide_overlay(&mut s, from, p);
        }
        // The Style's pacing overlays this per-frame clone; nothing is saved.
        styles::overlay(&mut s, styles::catalog());
        let allowed = allowed_scenes(&r, &s);
        let mut usable = director_scenes(&|i| r.scene_name(i).to_string(), &s, &allowed, style_calm, &dir);
        shared.art_online.store(s.np_art_online, Ordering::Relaxed);
        {
            let mut c = lock(&shared.np_cfg);
            if c.source != s.np_source || c.delay_s != s.np_delay_s || c.file != s.np_file {
                *c = nowplaying::NpConfig {
                    source: s.np_source,
                    delay_s: s.np_delay_s,
                    file: s.np_file.clone(),
                };
            }
        }
        // Audio-in picker: switching the saved source swaps the capture
        // live. While a show plays the engine belongs to it — the new
        // source takes over when the show ends (audio_cfg feeds stop_song).
        if s.audio_in != audio_sel {
            audio_sel = s.audio_in.clone();
            audio_cfg.0 = (!audio_sel.is_empty()).then(|| audio_sel.clone());
            if player.is_none() {
                match AudioEngine::start(
                    audio_cfg.0.as_deref(),
                    audio_cfg.1,
                    Some(shared.env.clone()),
                ) {
                    Ok(eng) => {
                        println!("Audio: {}", eng.device_name);
                        audio = eng;
                    }
                    Err(e) => eprintln!("audio input switch failed: {e:#}"),
                }
            }
        }
        // Global palette — a no-op while the name is unchanged. `auto` is
        // resolved against the live features below (they don't exist yet).
        let gliding = glide.is_some() || glide_req.is_some();
        if s.palette != palettes::AUTO && s.palette != palettes::ART && !gliding && pal_fade.is_none() {
            r.set_palette(&s.palette);
        }
        // NDI output — a conf change rebuilds it; otherwise a cheap no-op.
        r.transparent = s.out_transparent;
        // Clip recorder: runs while the buffer is armed or a set is rolling.
        {
            let want_set = shared.rec_set.load(Ordering::Relaxed);
            let want = s.rec_buffer || want_set || set_on;
            let conf = if want {
                match rec::find_ffmpeg(&s.ffmpeg_path) {
                    Some(ff) => {
                        let (w, h) = output::Conf {
                            name: String::new(),
                            ndi: false,
                            spout: false,
                            virtual_camera: false,
                            transparent: false,
                            record: true,
                            height: s.ndi_height,
                            fps: s.ndi_fps,
                        }
                        .size();
                        rec_err = None;
                        Some(rec::RecConf {
                            ffmpeg: ff,
                            width: w,
                            height: h,
                            fps: s.ndi_fps,
                            keep_s: s.rec_keep_s.clamp(10, 600),
                            out_dir: if s.rec_dir.trim().is_empty() {
                                rec::default_out_dir()
                            } else {
                                s.rec_dir.trim().into()
                            },
                        })
                    }
                    None => {
                        rec_err = Some(
                            "ffmpeg not found — install it (winget install ffmpeg / brew install ffmpeg) or pick ffmpeg in Stream → Recording".into(),
                        );
                        None
                    }
                }
            } else {
                None
            };
            if recorder.as_ref().map(|r| &r.conf) != conf.as_ref() {
                if let (Some(old), true) = (recorder.as_ref(), set_on) {
                    old.set_stop(s.rec_layout);
                    set_on = false;
                }
                // Drop first: the old one clears the global taps on drop, which
                // must happen before the new one installs its own.
                drop(recorder.take());
                recorder = conf.map(rec::Recorder::start);
            }
            if let Some(rc) = &recorder {
                if want_set != set_on {
                    if want_set {
                        rc.set_start();
                    } else {
                        rc.set_stop(s.rec_layout);
                    }
                    set_on = want_set;
                }
                if shared.rec_clip.swap(false, Ordering::Relaxed) {
                    rc.save_clip(s.rec_keep_s, s.rec_layout);
                }
                if let Some((_, secs)) = drop_clip_at.filter(|&(t, _)| now >= t) {
                    drop_clip_at = None;
                    rc.save_clip(secs, s.rec_layout);
                    auto_clips += 1;
                }
            } else {
                shared.rec_clip.store(false, Ordering::Relaxed);
                drop_clip_at = None;
                if !want {
                    set_on = false;
                }
            }
        }
        let virtual_camera = cfg!(windows) && s.virtual_camera && !camera::is_obs_input(&s.camera);
        r.set_output((s.ndi_enabled || s.spout_enabled || virtual_camera || recorder.is_some()).then(|| output::Conf {
            name: s.ndi_name.clone(),
            ndi: s.ndi_enabled,
            spout: s.spout_enabled,
            virtual_camera,
            transparent: s.out_transparent,
            record: recorder.is_some(),
            height: s.ndi_height,
            fps: s.ndi_fps,
        }));

        // --- Timeline: loader results, transport state, cue dispatch -------
        // Lock order note: the panel draws under the settings lock and takes
        // the timeline lock inside it, so here the timeline lock must never
        // be held while locking settings — collect, drop, then act.
        while let Ok((path, res)) = song_rx.try_recv() {
            pending_decodes = pending_decodes.saturating_sub(1);
            match res {
                Ok(s2) => {
                    let sg = Arc::new(s2);
                    songs.insert(path.clone(), sg.clone());
                    println!(
                        "Song: {} — {:.1} BPM, {:.1}s, first beat {:.2}s",
                        sg.name, sg.bpm, sg.duration, sg.first_beat
                    );
                    let mut tl = lock(&shared.timeline);
                    tl.busy = pending_decodes > 0;
                    if pending_adds.iter().any(|p| p == &path) {
                        // A bare audio file — append it as a clip region.
                        pending_adds.retain(|p| p != &path);
                        let doc = tl.doc.get_or_insert_with(timeline::Timeline::default);
                        doc.add_song(&sg);
                        tl.dirty = true;
                        tl.message = format!(
                            "{} — {:.0} BPM, {:.0} bars",
                            sg.name,
                            sg.bpm,
                            sg.bpm * sg.duration / 240.0
                        );
                    } else if let Some(doc) = tl.doc.as_mut() {
                        // Fill placeholder clips loaded from a .json — keep
                        // the saved offset, take the fresh analysis.
                        let mut filled = false;
                        for c in doc
                            .clips
                            .iter_mut()
                            .filter(|c| c.song == path && c.overview.is_empty())
                        {
                            *c = timeline::Clip::from_song(&sg, c.offset_s);
                            filled = true;
                        }
                        if filled {
                            tl.message = format!("decoded {}", sg.name);
                        }
                    }
                }
                Err(e) => {
                    pending_adds.retain(|p| p != &path);
                    let mut tl = lock(&shared.timeline);
                    tl.busy = pending_decodes > 0;
                    tl.message = format!("load failed: {e}");
                }
            }
        }

        // Track end → stop cleanly and hand audio back to the live input.
        if player.as_ref().is_some_and(|p| p.finished()) {
            {
                let mut tl = lock(&shared.timeline);
                tl.mode = PlayMode::Stopped;
                tl.pos_s = 0.0;
                tl.live_locked = false;
            }
            end_show(
                &mut player,
                &mut audio,
                &audio_cfg,
                &shared,
                &mut pre_show,
                &mut dir,
                &mut dancer,
                &mut text_slots,
                &mut blackout,
                started,
            );
            matcher.reset();
            was_locked = false;
            fired_past = f64::MIN;
        }

        // Pick a playhead: the player's clock while the file plays, else the
        // live-match estimate while follow-live is on. Fire the cues due.
        {
            let mut guard = lock(&shared.timeline);
            let tl = &mut *guard;
            let mut due: Vec<CueKind> = Vec::new();
            let mut new_fired = fired_past;
            // A fresh live-lock lands mid-song — apply the playhead state
            // (like a seek) so cues already behind it still took effect.
            let mut locked_state = None;
            show_no_dancers = false;
            let mut lost_lock = false;
            if let Some(doc) = tl.doc.as_ref() {
                // The playhead in global timeline seconds.
                let pos_t: Option<f64> = match tl.mode {
                    PlayMode::Playing => {
                        let t = player.as_ref().map(|p| p.position_s()).unwrap_or(0.0);
                        tl.pos_s = t;
                        Some(t)
                    }
                    PlayMode::Stopped if tl.autosync => {
                        // Follow-live: correlate the room's onset envelope
                        // against every clip's (2×/sec), coast between evals.
                        let live_pos = if matcher.due() {
                            let (env, fps) = {
                                let e = lock(&shared.env);
                                (e.env.iter().copied().collect::<Vec<f32>>(), e.fps as f64)
                            };
                            if fps > 0.0 {
                                matcher.update(&env, fps, doc)
                            } else {
                                matcher.coast()
                            }
                        } else {
                            matcher.coast()
                        };
                        tl.live_locked = matcher.locked;
                        tl.live_score = matcher.score;
                        // Losing the lock ends the borrowed state — a live
                        // lock still counts as "the show owns the rig".
                        lost_lock = was_locked && !matcher.locked;
                        if matcher.locked && !was_locked {
                            // Fresh lock: don't dump the backlog mid-bar —
                            // apply the implied state at the lock point.
                            if let Some(p) = live_pos {
                                new_fired = p;
                                locked_state = Some(doc.state_at(p));
                            }
                        }
                        was_locked = matcher.locked;
                        if let Some(p) = live_pos {
                            tl.pos_s = p;
                            Some(p)
                        } else {
                            None
                        }
                    }
                    // Follow-live switched off while locked: the arm above
                    // no longer runs, so hand the borrowed rig back here
                    // (else Manual mode, a blackout or a cue's palette stick).
                    PlayMode::Stopped if was_locked => {
                        lost_lock = true;
                        was_locked = false;
                        matcher.reset();
                        tl.live_locked = false;
                        None
                    }
                    _ => None,
                };
                if let Some(t) = pos_t {
                    if new_fired != f64::MIN && locked_state.is_none() {
                        (locked_state, due) = doc.playback_update(new_fired, t);
                    }
                    new_fired = t;
                    show_no_dancers = !doc.dancers;
                }
                let song = pos_t.and_then(|t| doc.clip_at(t)).map(|(_, c)| c.song.clone());
                if song != show_song {
                    show_track = song.as_deref().map(|p| {
                        let m = crate::lyrics::track_meta(p);
                        let title = if m.title.trim().is_empty() {
                            p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
                        } else {
                            m.title
                        };
                        nowplaying::Track { artist: m.artist, title, source: "Timeline".into(), duration: m.duration, ..Default::default() }
                    });
                    show_song = song;
                }
                show_fx = if pos_t.is_some() { doc.show_fx_at(tl.pos_s) } else { timeline::ShowFx::default() };
                show_sign = pos_t.and_then(|_| {
                    doc.sign_text_at(tl.pos_s, NEON_SIGN_SCENE)
                });
                fade_p = doc
                    .cues
                    .iter()
                    .find_map(|c| {
                        if !matches!(c.kind, CueKind::FadeOut) {
                            return None;
                        }
                        let (s, e) = (doc.cue_time(c)?, doc.cue_end_s(c)?);
                        (tl.pos_s >= s && tl.pos_s < e).then(|| {
                            ((tl.pos_s - s) / (e - s).max(0.05)).clamp(0.0, 1.0) as f32
                        })
                    })
                    .unwrap_or(-1.0);
            } else {
                show_song = None;
                show_track = None;
                show_sign = None;
            }
            drop(guard);
            fired_past = new_fired;
            if let Some(st) = locked_state {
                apply_playhead(
                    &st,
                    &mut r,
                    &mut dir,
                    &mut dancer,
                    &mut text_slots,
                    (now - started).as_secs_f32(),
                    &mut blackout,
                    &shared,
                    &usable,
                    &mut pre_show,
                );
            }
            for kind in &due {
                fire_cue(
                    kind,
                    &mut r,
                    &mut dir,
                    &mut dancer,
                    &mut text_slots,
                    (now - started).as_secs_f32(),
                    &mut blackout,
                    &shared,
                    &usable,
                    false,
                );
            }
            if lost_lock {
                end_show(
                    &mut player,
                    &mut audio,
                    &audio_cfg,
                    &shared,
                    &mut pre_show,
                    &mut dir,
                    &mut dancer,
                    &mut text_slots,
                    &mut blackout,
                    started,
                );
            }
        }

        if now - last_reload_check > Duration::from_millis(500) {
            last_reload_check = now;
            r.reload_shaders(false);
        }

        let mut f = audio.features.lock().map(|f| f.clone()).unwrap_or_default();
        // Audio watchdog: a stream can die outright (`dead`, or the
        // analyser starving — phase_at goes stale when the zero-feed is
        // the only thing keeping it warm) or keep delivering silence from
        // a stranded loopback (Windows doesn't move a live capture when
        // the default device changes). Only cure is a rebuild, which also
        // picks up the current default device. Shows own their engine —
        // a paused timeline's silence is legit and must not rebuild.
        rig.state.retry_secs = None;
        if player.is_none() {
            let stream_dead = audio.dead.load(Ordering::Relaxed);
            let ana_dead = f.phase_at.elapsed() > Duration::from_secs(3);
            if f.silent || stream_dead || ana_dead {
                let since = *silent_since.get_or_insert(now);
                let wait = audio::retry_wait(
                    audio_retry, stream_dead || ana_dead, last_audio_attempt.is_some(),
                    now.saturating_duration_since(last_audio_attempt.unwrap_or(since)),
                );
                rig.state.retry_secs = Some(wait.as_secs_f32().ceil() as u32);
                if wait.is_zero() {
                    // Retain a fatal signal until a new engine actually replaces this one.
                    last_audio_attempt = Some(now);
                    match AudioEngine::start(
                        audio_cfg.0.as_deref(),
                        audio_cfg.1,
                        Some(shared.env.clone()),
                    ) {
                        Ok(eng) => {
                            println!("Audio: {} (rebuilt after stream loss)", eng.device_name);
                            rig.state.recovery_count=rig.state.recovery_count.saturating_add(1);
                            audio = eng;
                        }
                        Err(e) => eprintln!("audio rebuild failed: {e:#}"),
                    }
                    audio_retry = (audio_retry * 4).min(Duration::from_secs(300));
                }
            } else {
                silent_since = None;
                last_audio_attempt = None;
                audio_retry = Duration::from_secs(15);
            }
        }
        // TRIPPIN_GROOVE_LOG=1: print the beats/breakdown detector once a
        // second (tuning aid for live audio).
        if groove_log && now - last_groove_log > Duration::from_secs(1) {
            last_groove_log = now;
            println!(
                "groove {:.2} calm {:.2} kick {:.2} bass {:.2} bpm {:.1}",
                f.groove, f.calm, f.kick, f.bass, f.bpm
            );
        }
        if !s.breakdown_mode {
            f.calm = 0.0;
        }
        // The Style pool: the calm pool while the breakdown lasts. Same 0.7/0.3
        // edges as the director's breakdown events, so when it flips the list
        // is rebuilt before dir.update: the entry cut must already see the calm
        // pool and the drop cut the main one (a one-frame-old list sent them
        // the wrong way round on the i9 test).
        let was_calm = style_calm;
        style_calm = s.style.is_some() && (if f.calm > 0.7 { true } else if f.calm < 0.3 { false } else { style_calm });
        if style_calm != was_calm {
            usable = director_scenes(&|i| r.scene_name(i).to_string(), &s, &allowed, style_calm, &dir);
        }
        // Positive latency shows the beat earlier (compensating capture delay).
        let pos = f.beat_position(now) + s.latency_ms as f64 / 1000.0 * f.bpm as f64 / 60.0;
        // Look glide: fix its beat window, then advance it. The routine
        // changes at the midpoint and the scene on the closing beat; a
        // wall clock backs up the beat in case the tempo stalls.
        if let Some(q) = glide_req.take() {
            let end = looks::glide_end(pos, f.beat_in_bar(pos) as f64, q.glide);
            let secs = ((end - pos) * 60.0 / f.bpm.max(60.0) as f64) as f32;
            glide = Some(GlideRun { req: q, start: pos, end, t0: now, secs, p: 0.0, mid_done: false });
        }
        if let Some(g) = glide.as_mut() {
            let by_beat = ((pos - g.start) / (g.end - g.start).max(1e-3)) as f32;
            let by_clock = now.duration_since(g.t0).as_secs_f32() / (g.secs * 2.0 + 0.5);
            g.p = by_beat.max(by_clock).clamp(0.0, 1.0);
            if g.p >= 0.5 && !g.mid_done {
                g.mid_done = true;
                if let Some(i) = g.req.clip {
                    dancer.pin(i);
                    dancer.showing = true;
                }
            }
            if g.p >= 1.0 {
                // Already on it: a cut would re-seed the scene, a jump at
                // the very end of a smooth glide.
                if let Some(i) = g.req.scene.filter(|&i| i != dir.scene) {
                    dir.cut_to(i);
                }
                glide = None;
            }
        }
        let in_show = player.is_some() || was_locked;
        let venue_bar = (!f.silent).then(|| ((pos - f.downbeat as f64) / 4.0).floor() as i64);
        countdown.tick(now, venue_bar, |slot, pixels| r.upload_countdown(slot, pixels));
        let takeover = countdown.status.live;
        let live = !in_show && check.is_none() && !takeover;
        let controls = if live && s.mode == Mode::Auto {
            desk::mix(&s)
        } else {
            Default::default()
        };
        controls.apply(&mut s);
        let operator_cut = rig.update(
            &mut dir,
            &s,
            &allowed,
            &usable,
            &shared.scene_names,
            pos,
            f.downbeat as f64,
            live,
            || {
                let st = lock(&shared.status);
                (
                    record_palette(&st.palette_now),
                    st.fx,
                    st.timed_fx.map_or(s.fx_amt, |p| p.wet),
                )
            },
            now,
        );
        if operator_cut && !usable.contains(&dir.scene) {
            usable.push(dir.scene);
        }
        if let Some(shot) = &rig.recall {
            s.palette = shot.palette.clone();
            s.fx_auto = false;
            s.fx = shot.fx;
            s.fx_amt = shot.amount;
            s.dancer_enabled = shot.dancer;
            s.dancer_style = Some(shot.style.min(dancer::STYLES.len() - 1));
            if let Some(i) = shot
                .clip
                .as_ref()
                .and_then(|id| shared.clip_names.iter().position(|n| n == id))
                && dancer.current() != Some(i)
            {
                dancer.request(i);
            }
            s.show_params.insert(shot.scene.clone(), shot.controls.clone());
        }
        if let Some(p) = &rig.palette {
            s.palette = p.clone();
        }
        if let Some((fx, amt)) = rig.effect {
            s.fx = fx;
            s.fx_amt = amt;
            s.fx_auto = false;
        }
        let clean_output = live && rig.state.clean;
        if clean_output {
            s.fx_auto = false;
            s.fx = Fx::Off;
            s.accent_auto = false;
            s.echo = Tristate::Off;
            s.dancer_enabled = false;
            s.camera_layer = config::CamLayer::Off;
        }
        if held && live {
            dir.resume_live(pos);
        }
        held = takeover && !in_show;
        if held {
            s.mode = Mode::Manual;
        }
        if live && s.mode == Mode::Auto && usable.is_empty() && r.scene_name(dir.scene) != "void" {
            if let Some(i) = r.usable_scenes().into_iter().find(|&i| r.scene_name(i) == "void") {
                dir.cut_to(i);
                dir.flash = 0.0;
            }
        }
        if live && s.auto_variations && s.random_order && s.mode == Mode::Auto && s.cut_on_drops
            && dir.confirmed_drop(&f, pos) && dir.landing(&f) && !dir.next_queued {
            rotation.reserve_drop(&lock(&shared.looks));
        }
        if !held {
            rotation.prepare(&mut dir, |i| r.scene_name(i), &usable, &f, &s, live);
        }
        // Only an unqueued cut initiated inside the director may borrow
        // native controls. A Look, direct scene click or show owns its shot.
        let before = dir.scene;
        let pinned = dir.next_queued || glide.is_some() || operator_cut;
        let actual_mode = s.mode;
        if live && (operator_cut || rig.holding()) {
            s.mode = Mode::Manual;
        }
        let ev = dir.update(&f, pos, dt, &usable, &s);
        s.mode = actual_mode;
        if dir.scene != before {
            rig.direct();
            rig.current = Some(dir.scene);
        }
        if !held {
            let arrival = (ev.cut && before != dir.scene && !pinned).then_some(if ev.drop {
                variations::Role::Drop
            } else {
                variations::Role::Rotation
            });
            let name = r.scene_name(dir.scene);
            variations.update(name, dir.scene_started, &s, live, arrival, || {
                lock(&shared.looks)
                    .iter()
                    .filter(|l| l.scene.as_deref() == Some(name) && l.variation.is_some())
                    .cloned()
                    .collect()
            });
        }
        if let Some(v) = &variations.active
            && rig.recall.is_none()
        {
            v.overlay(r.scene_name(dir.scene), &mut s);
        }
        if live && s.mode == Mode::Auto && dir.next.is_none() && usable.len() > 1 {
            rotation.prepare(&mut dir, |i| r.scene_name(i), &usable, &f, &s, true);
        }
        if live && s.mode == Mode::Auto {
            rotation.on_air(r.scene_name(dir.scene), dt);
        }
        rig.state.building=rotation.building;
        let scale=quality.step(live && s.desk.studio.adaptive, r.gpu_ms(),dt,ev.cut);
        // Rebuilt targets have no outgoing frame to dissolve from or freeze.
        let (render_scale, resized) = r.set_quality(scale);
        rig.state.render_scale = render_scale;
        if live && !r.scene_name(dir.scene).starts_with("video_") {
            let next=rig.state.preview.filter(|_|rig.state.due.is_some())
                .or(dir.next).or(rig.state.preview)
                .filter(|i|allowed.contains(i))
                .map(|i|r.scene_name(i)).filter(|n|n.starts_with("video_"));
            if let Some(id)=next {video.preload(id);}
            rig.state.warming=next.map(str::to_owned);
        } else {rig.state.warming=None;}
        // A drop schedules a clip once its payoff has played. Not while a
        // timeline show plays (a paused or scrubbed song fakes drops), nor
        // too soon after the last one, nor past the per-run cap.
        if ev.drop
            && s.auto_clip
            && s.rec_buffer
            && player.is_none()
            && drop_clip_at.is_none()
            && auto_clips < s.auto_clip_max
            && last_auto_clip.map_or(true, |t| now.duration_since(t).as_secs() >= 45)
        {
            // The buffer only keeps `rec_keep_s`. Trimming the clip's start to fit it cut
            // the drop itself out (10 s kept, 8 + 12 asked: the clip was all aftermath), so
            // shrink both sides instead: at most half the buffer before the drop.
            let keep = s.rec_keep_s.max(10);
            let before = s.auto_clip_before_s.min(keep / 2);
            let after = s.auto_clip_after_s.min(keep - before);
            drop_clip_at = Some((now + Duration::from_secs(after as u64), (before + after).max(5)));
            // Space drops 45 s apart from the drop itself, not from the save
            // `after` seconds later: from the save, a drop 33-45 s after the
            // last one was skipped (Windows test, D.O.D. – Set Me Free).
            last_auto_clip = Some(now);
        }
        // GPU baseline: pin the scene under test against the auto-pilot's
        // own cuts. Sample the frame time below.
        if let Some(chk) = check.as_mut() {
            if chk.cur.is_none() {
                chk.advance();
            }
            if let Some(i) = chk.cur {
                if dir.scene != i {
                    dir.cut_to(i);
                }
            }
        }
        // A Style change swaps the auto-palette families (and restarts the mood
        // picker so the new family shows within a couple of beats).
        {
            let want = s.style.as_deref();
            if style_pals.as_ref().map(|(id, _)| id.as_str()) != want {
                style_pals = want
                    .and_then(|id| styles::catalog().theme(id))
                    .map(|t| (t.id.clone(), styles::mood_palettes(t)));
                auto_pal = palettes::Auto::default();
                if let Some(first) = style_pals.as_ref().and_then(|(_, p)| p[1].first().copied()) {
                    auto_pal.start_with(first);
                }
            }
        }
        // `palette = "auto"`: pick the gradient to match the music's mood.
        // `"art"`: the cover's colours (auto while there's no cover), faded
        // in over a bar on each new cover.
        let is_art = s.palette == palettes::ART;
        let families = style_pals.as_ref().map(|(_, p)| p);
        // A scene cut or a fixed colour must take precedence over the
        // temporary move. A Look glide can take over the current blend.
        if moving_colour && (!live || ev.cut || s.palette != palettes::AUTO || gliding
            || !s.auto_colour_moves || !s.random_order || s.mode != Mode::Auto) {
            moving_colour = false;
            if !gliding && !is_art {
                pal_fade = None;
            }
        }
        let mut colour_move = false;
        let pal_key: String = if is_art {
            match palettes::art() {
                Some((n, _)) => format!("art#{n}"),
                None => auto_pal.pick_in(&f, pos, families).to_string(),
            }
        } else if s.palette == palettes::AUTO {
            // Rig formations and booth cameras already change on these lines.
            // Skip them, camera input, and operator queues or glides.
            let mut target = auto_pal.pick_in(&f, pos, families);
            let scene = r.scene_name(dir.scene);
            if ev.colour_boundary && live && !gliding && !pinned
                && pal_fade.is_none() && !ai::scene_meta(scene).clean
                && !matches!(scene, "cdj_3d" | "decks_3d" | "void")
                && !scene.starts_with("camera_")
                && auto_pal.move_within(&f, pos, families)
            {
                target = auto_pal.pick_in(&f, pos, families);
                colour_move = true;
                moving_colour = true;
                if rotation_log {
                    eprintln!("colour scene={scene} beat={pos:.2} palette={target}");
                }
            }
            target.to_string()
        } else {
            s.palette.clone()
        };
        // A Look glide blends to its palette over what's left of the glide.
        let glide_left = glide.as_ref().map(|g| ((g.end - pos).max(0.0) * 60.0 / f.bpm.max(60.0) as f64) as f32);
        let live_blend=live && s.desk.studio.blend && rig.palette.is_none() && !clean_output;
        if live_blend || colour_move || is_art || glide_left.is_some() || pal_fade.as_ref().is_some_and(|f| !f.done()) {
            let fade = pal_fade.get_or_insert_with(|| palettes::Fade::new(palettes::lut(r.palette_name())));
            let len = glide_left.unwrap_or_else(|| {
                let bar = 240.0 / f.bpm.max(60.0);
                if colour_move { bar } else { bar.clamp(1.5, 4.0) }
            });
            if let Some(l) = fade.step(&pal_key, || palettes::lut(&pal_key), (now - started).as_secs_f32(), len) {
                r.set_palette_lut("~art", l);
            }
        } else {
            moving_colour = false;
            pal_fade = None;
            r.set_palette(&pal_key);
        }
        let pal = pal_key.as_str();
        // Dancer follows the settings; auto-pilot changes it on cuts and phrases.
        // Not over scenes with their own figures (robots, a crowd): the
        // dancer fades out on the cut and back in on the next scene.
        dancer.enabled = s.dancer_enabled && !r.scene_no_dancer(dir.scene) && !show_no_dancers;
        if let Some(style) = s.dancer_style {
            dancer.style = style;
        }
        match s.canon {
            Tristate::On => dancer.canon = true,
            Tristate::Off => dancer.canon = false,
            Tristate::Auto => {}
        }
        for (slot, clip) in dancer.poll_loaded() {
            r.set_dancer_clip(slot, &clip);
        }
        dancer.bpm = f.bpm;
        // Breakdowns and drops re-pick the dancer too (graceful <-> driving).
        if (ev.cut || ev.phrase || ev.mode_change)
            && s.mode != Mode::Manual
            && dancer.enabled
            && !rig.state.dancer
            && rig.recall.is_none()
        {
            let intensity = dir.intensity;
            dancer.on_cut(intensity, || dir.rand(), s.dancer_style, s.canon, &s.disabled_clips);
        }
        // Disintegrate on a drop: the payoff of the breakdown. Not in Manual
        // (nothing moves by itself there) nor during a timeline show (a
        // scrubbed or paused song fakes drops).
        let burst = ev.drop && s.dancer_burst_drops && s.mode != Mode::Manual && live && dancer.enabled;
        if burst {
            dancer.disintegrate();
        }
        let mut dancer_u = dancer.uniforms(
            pos,
            f.downbeat,
            f.bpm,
            dir.intensity,
            dt,
            s.dancer_size,
            s.dancer_trails,
            &s.disabled_clips,
            s.mode != Mode::Manual && !rig.state.dancer && rig.recall.is_none(),
        );
        let base_meta = ai::scene_meta(r.scene_name(dir.scene));
        let clean = base_meta.clean;
        let can_play=live && !clean_output && !rig.state.rehearse && !rig.state.replay;
        // Keep Beat FX availability local to the buttons. A transient
        // block on the cut must never displace the transport countdown.
        rig.state.gesture_block = if !live {
            Some("Beat FX require live playback")
        } else if !can_play {
            Some("Leave Clean, rehearsal or replay to use Beat FX")
        } else if s.photo_safe {
            Some("Beat FX are disabled in photosensitive mode")
        } else if base_meta.flight || clean || r.scene_feedback(dir.scene)
            || r.scene_name(dir.scene).starts_with("camera_")
        {
            Some("Beat FX are disabled for flight, clean, camera and feedback scenes")
        } else if ev.cut || resized || trans_test.is_some() {
            Some("Wait for the scene change to finish")
        } else {
            None
        };
        let request = rig.gesture.take();
        let can_sample = rig.state.gesture_block.is_none();
        let treatment=beat_effects.step(
            pos,request,can_sample,
            rig.momentary.filter(|_|can_play).map(|(_,fx,_)|fx),dt*f.bpm/60.,
            s.desk.studio.attack.clamp(0.,4.), if can_play{s.desk.studio.release.clamp(0.,4.)}else{0.},
        );
        rig.state.gesture=treatment.active;
        r.set_beat_frame(treatment.still);
        if let Some((fx,_))=treatment.held {
            s.fx=fx;
            s.fx_auto=false;
        }
        let live_fx = live && s.mode == Mode::Auto && s.fx_auto;
        if !live_fx {
            fx_older = None;
            fx_visible = None;
        }
        if ev.cut && s.fx_auto {
            let seed = dir.rand();
            fx_current = if live_fx {
                let pick = Fx::pick(seed, fx_visible.unwrap_or(fx_current), &s.fx_auto_skip,
                    clean, fx_older, ev.drop && variations.active.is_some());
                fx_older = fx_visible;
                pick
            } else {
                Fx::random(seed, fx_current, &s.fx_auto_skip, clean)
            };
        }
        let selected_fx = (if s.fx_auto { fx_current } else { s.fx }).effective(clean);
        if live_fx {
            // Keep history across the dry opening and tail of a timed shot.
            fx_visible = Some(selected_fx);
        }
        let level = fx_envelope.tick(
            if live_fx { s.fx_timing } else { fx_timing::Timing::Hold },
            dir.scene_started, ev.cut.then_some(ev.drop), dt * f.bpm / 60.,
        );
        let envelope=treatment.held.and_then(|(_,level)| {
            (s.desk.studio.attack>0. || s.desk.studio.release>0.).then_some(level)
        }).or(level);
        let mix = fx_timing::Mix::new(selected_fx, s.fx_amt, envelope);
        let effective_fx = mix.fx;
        let timed_fx = fx_envelope.progress(selected_fx, s.fx_amt);
        // Reserve the shot even during a swell's opening so Auto can't
        // schedule an echo or another overlay underneath the incoming FX.
        let busy = burst || (effective_fx.distorts() && s.fx_amt > 0.)
            || timed_fx.is_some_and(|m| m.fx.distorts()) || s.echo == Tristate::On
            || HOLD_ECHO.load(Ordering::Relaxed);
        // Accent layer: decided on each cut; fades out in breakdowns, and
        // is off in Manual and with the setting off. Timeline shows have
        // their own switch (`accent_shows`) and roll on each scene change.
        // A show owns the rig while its file plays *or* follow-live holds a
        // lock on it (no player then): its transitions, accents and echo
        // must apply live as they do in the editor.
        // A show's transition style moves its scene changes.
        if dir.scene != trans_scene {
            if !resized && (in_show || trans_test.is_some()) && trans_scene != usize::MAX {
                let beat_s = 60.0 / f.bpm.max(60.0);
                match trans_test.unwrap_or(show_fx.transition) {
                    timeline::Transition::Flash => dir.flash = 1.0,
                    t => {
                        if let Some((kind, beats)) = t.render() {
                            r.start_transition(kind, beats * beat_s);
                            // The cut's own white lift would open the dissolve
                            // or wipe with a flash: the transition is the
                            // change's treatment.
                            dir.flash = 0.0;
                        }
                    }
                }
            } else if !resized && live && ev.cut && s.mode == Mode::Auto && s.random_order
                && f.calm > 0.7 && !ev.drop && dir.rand() < 0.4 {
                r.start_transition(1, 120.0 / f.bpm.max(60.0));
                dir.flash = 0.0;
            }
            trans_scene = dir.scene;
        }
        let accents_on = if in_show {
            s.accent_shows
        } else {
            s.accent_auto && s.mode != Mode::Manual
        };
        // A show can take over or end without switching the base scene.
        let shot_changed = accent_scene.replace((dir.scene, in_show)) != Some((dir.scene, in_show));
        let base = r.scene_name(dir.scene);
        let show_accent = show_fx
            .accent
            .as_deref()
            .filter(|_| in_show)
            .and_then(|n| r.accent_index(n));
        let base_ok = r.accents_available()
            && !r.is_heavy(dir.scene)
            && !base.starts_with("video_")
            && !base_meta.flight
            && !takeover
            && !clean_output;
        let acc_amt = if show_accent.is_some() {
            s.accent_amt.max(0.6)
        } else {
            s.accent_amt
        };
        if !base_ok {
            // A fade from the previous shot must never leak onto footage.
            accent_layer.reset();
        } else if let Some(i) = show_accent {
            accent_layer.force(i);
        } else if !accents_on || f.calm > 0.7 || (live && busy) {
            if shot_changed || ev.cut {
                accent_layer.reset();
            } else {
                accent_layer.clear();
            }
        } else if ev.cut || (in_show && shot_changed) {
            let (roll, pick) = (dir.rand(), dir.rand());
            accent_layer.on_cut(f.calm < 0.3 && acc_amt > 0.004, roll, || {
                if in_show {
                    // Timeline Auto has its own switch and independent pool.
                    let count = r.compiled_accents().count();
                    let k = ((pick * count as f32) as usize).min(count.saturating_sub(1));
                    r.compiled_accents().nth(k).map(|(i, _)| i)
                } else if live {
                    accent_deck.pick(base, &base_meta, r.compiled_accents(), &s.accent_auto_skip, pick)
                } else {
                    None
                }
            });
        } else if shot_changed {
            accent_layer.reset();
        } else if cue_accent || (live && accent_layer.active().is_some_and(|i| {
            r.accent_name(i).is_none_or(|n| s.accent_auto_skip.iter().any(|skip| skip == n))
        })) {
            accent_layer.clear();
        }
        cue_accent = show_accent.is_some();
        let accent = accent_layer.tick(dt, acc_amt.clamp(0.0, 1.0));
        r.set_accent(accent);
        // Echo trails: Auto rolls on each cut and holds through breakdowns.
        if ev.cut {
            echo_fx.on_cut(if busy || accent.is_some() { 1.0 } else { dir.rand() });
        }
        let echo_ok = !r.scene_feedback(dir.scene) && !base_meta.flight
            && (!live || (!busy && accent.is_none()));
        // A timeline show's look is the show's: Auto stays out of it.
        let mut echo_mode = if in_show && s.echo == Tristate::Auto { Tristate::Off } else { s.echo };
        // Echo (hold): on while the key/pad is down; a hold whose release
        // never comes (remote, OSC) lets go after 16 beats.
        if HOLD_ECHO.load(Ordering::Relaxed) {
            let held = HOLD_ECHO_BEATS.fetch_add((dt * f.bpm / 60.0 * 1000.0) as u32, Ordering::Relaxed);
            if held > 16_000 {
                HOLD_ECHO.store(false, Ordering::Relaxed);
            } else {
                echo_mode = Tristate::On;
            }
        }
        // A show's Echo cue: builds from a third to its amount across the block.
        let mut echo_amt = s.echo_amt;
        if let (Some((a, p)), true) = (show_fx.echo, in_show) {
            echo_mode = Tristate::On;
            echo_amt = a * (0.35 + 0.65 * p);
        }
        let echo_now = if clean_output {
            0.
        } else {
            echo_fx.tick(dt, echo_mode, echo_amt.clamp(0.0, 1.0), echo_ok, f.calm)
        };
        if live && (busy || accent.is_some() || echo_now > 0.01) && trans_test.is_none() {
            dir.flash = 0.0;
        }
        r.set_echo(echo_now);
        // The lens and film finish (glare, flare, rays, dispersion, film,
        // leaks, glitch): off in transparent mode by the shaders themselves.
        // The on-air scene's own finish if it has one, else the global one;
        // eased so a cut between two finishes cross-fades (~0.4 s) instead of
        // popping.
        {
            let show = *lock(&SHOW_FINISH);
            let target = show.unwrap_or_else(|| s.finish_for(r.scene_name(dir.scene)));
            finish_now = config::Finish::lerp(&finish_now, &target, (dt * 6.0).min(1.0));
            let (lens, post) = finish_now.uniforms();
            if clean_output {
                r.set_finish([0.; 4], [0.; 4]);
            } else {
                r.set_finish(lens, post);
            }
        }

        // Tempo changes ease in; position only ever moves forward smoothly.
        flow_bpm += (f.bpm - flow_bpm) * (dt * 1.5).min(1.0);
        // A show's Drive cue: scenes gather speed or ease off across the block,
        // easing back after it.
        let drive_target = match show_fx.drive {
            Some((x, p)) if in_show => 1.0 + (x.clamp(0.65, 1.8) - 1.0) * p * p * (3.0 - 2.0 * p),
            _ if treatment.slow => 0.28,
            _ => 0.65 + 0.7 * controls.energy.clamp(0., 1.),
        };
        drive_now += (drive_target - drive_now) * (dt * if drive_target < drive_now { 4.0 } else { 8.0 }).min(1.0);
        let speed_target = (1.0 - 0.45 * f.calm) * drive_now;
        flow_speed += (speed_target - flow_speed) * (dt * 0.8).min(1.0);
        flow = (flow + dt as f64 * flow_bpm as f64 / 60.0 * flow_speed as f64) % 4096.0;
        // Energy clocks: whole mix, bass, mid, high (mid-high folds into
        // high). Rate in beats/s = tempo x `audio::clock_rate` (0.3 + 2.4 x
        // level^1.6, soft-capped so loud/fast material can't race): about
        // 0.4x in a breakdown, ~1.1x on a drop (measured on real tracks).
        let whole = (f.lvl4[0] * 0.45 + f.lvl4[1] * 0.3 + f.lvl4[2] * 0.15 + f.lvl4[3] * 0.1).min(1.0);
        let src = [whole, f.lvl4[0], f.lvl4[1], f.lvl4[2].max(f.lvl4[3])];
        let k = (dt / 0.35).min(1.0);
        for i in 0..4 {
            let target = if f.silent { 0.0 } else { src[i] };
            clock_lvl[i] += (target - clock_lvl[i]) * k;
            // Drive pushes the clocks too, never past the race cap.
            let rate = (crate::audio::clock_rate(clock_lvl[i], flow_bpm) * drive_now).min(4.5 * 60.0 / flow_bpm.max(60.0));
            clock4[i] = (clock4[i] + dt as f64 * flow_bpm as f64 / 60.0 * rate as f64) % 4096.0;
        }
        let target = if blackout { 0.0 } else { 1.0 };
        master += (target - master) * (dt * 3.0).min(1.0);
        if fade_p >= 0.0 {
            // Fade-out cue: drive master down a smoothstep ramp across the
            // block — the eased blackout move is far too quick, and void
            // hard-cuts.
            master = 1.0 - fade_p * fade_p * (3.0 - 2.0 * fade_p);
        }
        // Strobe: black, with a hard cut to the picture on each drum hit the
        // analyser hears (`onset` jumps on a hit and decays over ~0.12 s, so
        // each flash lasts ~70 ms). It follows the actual fill — rolls that
        // start mid-bar or cross the bar line — not a grid, and no easing
        // (blackout's fade is far too slow for this). `dir.fill_strobe` is
        // the auto-pilot strobing a detected fill — suppressed on
        // tunnel/flight scenes, where it reads as jerky (AGENTS.md).
        let fill_strobe = dir.fill_strobe && !crate::ai::scene_meta(r.scene_name(dir.scene)).flight;
        // Photosensitive-safe turns every strobe off; fills still stutter
        // video scenes (`vbeat.fill`), which is motion, not light.
        if rotation_log && logged_scene != Some((dir.scene, takeover)) {
            logged_scene = Some((dir.scene, takeover));
            eprintln!(
                "rotation t={:.3} scene={} takeover={takeover} drop={} variation={} fx={effective_fx:?} fps={fps:.0}",
                now.duration_since(log_origin).as_secs_f32(),
                r.scene_name(dir.scene),
                ev.drop,
                variations.active.is_some()
            );
        }
        let strobe_live =
            !clean_output && !takeover && !s.photo_safe && (STROBE.load(Ordering::Relaxed) || fill_strobe);
        r.set_safe(s.photo_safe);
        let strobe_gate = if strobe_live && f.onset < 0.45 { 0.0 } else { 1.0 };

        // Video clip scenes: advance the play head (speed follows the
        // smoothed drive, or locked to the bar for `@video-lock` scenes,
        // with a stutter on fills and a scratch on drops) and upload the
        // frames around it.
        let vbeat = video::Beat {
            pos,
            bpm: f.bpm,
            beat_in_bar: f.beat_in_bar(pos),
            calm: f.calm,
            fill: dir.fill_strobe,
            drop: ev.drop,
        };
        for (slot, px) in video.tick(r.scene_name(dir.scene), dt, dir.intensity, &vbeat) {
            r.upload_video(slot, &px);
        }
        // The webcam: its newest frame into the camera texture while a
        // camera scene is on air or the camera layer is on.
        cam.set(&s.camera);
        let camera_scene = r.scene_name(dir.scene).starts_with("camera_");
        let cam_live = camera::LIVE.load(Ordering::Relaxed);
        let cam_layer = cam_live && !camera_scene && s.camera_layer != config::CamLayer::Off;
        // The dancer as you (Dancer page): slot 0 dances the camera's
        // person cut-out instead of a routine; no canon companions.
        let dancer_cam = cam_live && s.dancer_camera && !camera_scene;
        let repair = camera::needs_cutout(r.scene_name(dir.scene));
        camera::WANT_REPAIR.store(repair, Ordering::Relaxed);
        camera::WANT_CUTOUT.store(
            !s.camera.is_empty()
                && ((cam_layer && s.camera_key == config::CamKey::Person) || dancer_cam || repair),
            Ordering::Relaxed,
        );
        camera::WANT_FLOW.store(camera_scene && camera::needs_flow(r.scene_name(dir.scene)), Ordering::Relaxed);
        let wake = r.scene_name(dir.scene) == "camera_wake";
        camera::WANT_WAKE.store(wake, Ordering::Relaxed);
        if let (true, Some(d)) = (dancer_cam, dancer_u.as_mut()) {
            d.slots[0] = dancer::SlotUniforms {
                frame: 0.0,
                frames: 1.0,
                aspect: gfx::VID_W as f32 / gfx::VID_H as f32,
                camera: 1.0,
            };
            d.count = 1.0;
        }
        if cam_live && (camera_scene || cam_layer || dancer_cam) {
            if let Some((n, px)) = cam.newer(cam_seen) {
                cam_seen = n;
                if wake {
                    r.upload_cam_base(&px);
                } else {
                    r.upload_cam(&px);
                }
            }
        }

        let (w, h) = r.size();
        let mut spectrum = [0.0; audio::SPECTRUM_BINS];
        spectrum.copy_from_slice(&f.spectrum);
        let mut waveform = [[0.0f32; 4]; 16];
        for (i, &v) in f.waveform.iter().enumerate() {
            waveform[i / 4][i % 4] = v;
        }
        let beat_in_bar = f.beat_in_bar(pos);
        // Title scenes (night_press, drone_title): the track playing now, else the DJ name,
        // else TRIPPIN, rasterised into title_tex when it changes.
        {
            let np_track = show_track.clone().or_else(|| lock(&shared.np).track.clone());
            let now_line = np_track.as_ref().map(|t| t.line()).filter(|l| !l.trim().is_empty());
            let dj = || {
                let n = s.brand_name.trim();
                if n.is_empty() { "TRIPPIN".to_string() } else { n.to_string() }
            };
            let on_air = r.scene_name(dir.scene);
            let line = if on_air == "drone_title" {
                // Two lines: the title, then the artist (the drones spell
                // one, fly about, then spell the other).
                let track = np_track.clone();
                match track {
                    Some(t) if !t.title.trim().is_empty() => {
                        let artist = t.artist.trim();
                        let artist = if artist.is_empty() { dj() } else { artist.to_string() };
                        format!("{}\n{artist}", t.title.trim())
                    }
                    Some(t) if !t.line().trim().is_empty() => format!("{}\n{}", t.line().trim(), dj()),
                    _ => format!("{}\nLIVE", dj()),
                }
            } else if on_air == "drone_xmas" {
                let n = s.brand_name.trim();
                let second = if n.is_empty() { "HAPPY HOLIDAYS".to_string() } else { n.to_string() };
                format!("MERRY CHRISTMAS\n{second}")
            } else {
                now_line.unwrap_or_else(dj)
            };
            if line != title_line {
                title_line = line;
                title_frac = r.upload_title_text(&title_line);
            }
        }
        // Logo Trip and Harbour Lights share a pick, else the branding logo,
        // else the Trippin logo; loaded only when the choice changes.
        {
            let want = [s.logo_scene_image.trim(), s.brand_logo.trim()]
                .into_iter()
                .find(|p| !p.is_empty())
                .unwrap_or("");
            if want != logo_key {
                logo_key = want.to_string();
                let img = if want.is_empty() {
                    crate::gfx::app_logo()
                } else {
                    image::open(want).map(|i| i.to_rgba8()).unwrap_or_else(|e| {
                        eprintln!("logo scene: {want}: {e}");
                        crate::gfx::app_logo()
                    })
                };
                r.upload_logo(&img);
            }
        }
        // A scene with its own controls (camera scenes, Now Playing) puts
        // them in the rotoscope slots, so the camera layer's rotoscope
        // stands down while one is on air.
        let own_ctl = !camera::scene_params(r.scene_name(dir.scene)).is_empty();
        let cam_ctl = if own_ctl {
            camera::scene_uniforms(&s.show_params, r.scene_name(dir.scene))
        } else {
            (
                [s.roto_amt.clamp(0.0, 1.0), s.roto_ink.clamp(0.0, 1.0), s.roto_detail.clamp(0.0, 1.0), s.roto_bands.clamp(2, 8) as f32],
                [s.roto_pal.clamp(0.0, 1.0), 0.0, 0.0, 0.0],
            )
        };
        let u = Uniforms {
            time: (now - started).as_secs_f32(),
            dt,
            res_x: w as f32,
            res_y: h as f32,
            bass: f.bass,
            mid: f.mid,
            high: f.high,
            energy: f.energy,
            // Melodic onsets in a breakdown (piano, plucks) shouldn't fire the
            // drum-style flashes scenes hang off `onset`.
            onset: f.onset * (1.0 - 0.6 * f.calm),
            kick: f.kick,
            beat: (pos % 4096.0) as f32,
            beat_phase: pos.fract() as f32,
            bar_phase: (beat_in_bar as f32 + pos.fract() as f32) / 4.0,
            bpm: f.bpm,
            build: f.build,
            scene_time: (now - dir.scene_started).as_secs_f32(),
            intensity: (dir.intensity * (0.5 + controls.energy)).clamp(0., 1.),
            hue: dir.hue,
            seed: dir.seed,
            // The cut flash is a full-frame white: off in safe mode.
            // No cut flash on tunnels and flights (AGENTS §2: reads as jerky).
            flash: if clean_output || s.photo_safe || crate::ai::scene_meta(r.scene_name(dir.scene)).flight {
                0.0
            } else {
                dir.flash
            },
            flow: flow as f32,
            master: if takeover && blackout { 0.0 } else { master * strobe_gate },
            fx: if takeover { -1.0 } else { effective_fx.index() },
            fx_amt: mix.strength,
            spectrum,
            waveform,
            // The renderer fills these from the scene header.
            bloom: 0.0,
            tonemap: 0.0,
            frame: 0.0,
            calm: f.calm,
            lvl4: f.lvl4,
            hits4: f.hits4,
            pres4: f.pres4,
            clock4: clock4.map(|c| c as f32),
            // y: video frame blend (vid() in common.wgsl).
            misc4: [0.0, video.blend, 0.0, 0.0],
            look4: [1.0, 1.0, mix.dry, title_frac],
            // The rotoscope look, or a scene's own controls (camera_*, Now Playing).
            roto4: cam_ctl.0,
            roto5: cam_ctl.1,
            // The renderer fills these (set_finish).
            lens4: [0.0; 4],
            post4: [0.0; 4],
            rx4: [0.0; 4],
            rx5: [0.0; 4],
            spec_e: [[0.0; 4]; 8],
            wave_e: [[0.0; 4]; 16],
            cam4: if cam_layer {
                [
                    s.camera_layer.index() + if s.camera_roto && !own_ctl { 4.0 } else { 0.0 },
                    s.camera_amt.clamp(0.0, 1.0),
                    s.camera_key.index(),
                    s.camera_tol.clamp(0.0, 1.0),
                ]
            } else {
                [0.0; 4]
            },
        };
        // Lights follow the show (lights.rs). The palette LUT is rebuilt
        // only when the palette changes.
        if s.lights_on || !s.wled.is_empty() {
            if let Some(fade) = pal_fade.as_ref().filter(|f| !f.done()) {
                light_lut.0.clear();
                light_lut.1 = std::sync::Arc::new(*fade.current());
            } else if light_lut.0 != pal {
                light_lut = (pal.to_string(), std::sync::Arc::new(palettes::lut(pal)));
            }
            lights.update(
                lights::LightFrame {
                    at: now,
                    lut: light_lut.1.clone(),
                    hue: dir.hue,
                    pos,
                    bpm: f.bpm,
                    beat_in_bar,
                    calm: f.calm,
                    intensity: dir.intensity,
                    energy: f.energy,
                    hits4: f.hits4,
                    pres4: f.pres4,
                    master,
                    strobe_live,
                    strobe_open: strobe_gate > 0.5,
                    smooth: crate::ai::scene_meta(r.scene_name(dir.scene)).flight,
                },
                &s,
            );
        }
        // Live lyrics (no timeline show playing): the now-playing track's
        // lines as they're sung, on the second text lane (livelyrics.rs).
        {
            let (np_serial, pos, dur, since) = {
                let np = lock(&shared.np);
                let t = np.track.as_ref();
                (np.serial, t.and_then(|t| t.pos), t.map_or(0.0, |t| t.duration), np.since)
            };
            if np_serial != live_np.0 {
                let t = lock(&shared.np).track.clone();
                live_np = (np_serial, t);
            }
            if let Some(t) = live_np.1.as_mut() {
                t.pos = pos;
                t.duration = dur;
            }
            let mode = if player.is_none() { s.live_lyrics } else { livelyrics::LiveLyricsMode::Off };
            let now_t = (now - started).as_secs_f32();
            whisper::set_enabled(s.lyrics_by_ear);
            if let Some(show) = live_ly.tick(live_np.1.as_ref(), since, &f, mode, s.lyrics_online) {
                let words = show.text.split_whitespace().count();
                let size = if words <= 3 { 1.2 } else if words <= 6 { 0.9 } else { 0.7 };
                let spec = text::TextSpec {
                    text: show.text.clone(),
                    style: text::TextStyle::Neon,
                    pos: text::TextPos::Bottom,
                    lane: 1,
                    anim: text::TextAnim::Rise,
                    fx: text::TextFx::None,
                    size: Some(size),
                };
                fire_cue(&CueKind::Text(spec), &mut r, &mut dir, &mut dancer, &mut text_slots, now_t, &mut blackout, &shared, &[], false);
                live_text = Some((now_t + show.secs as f32, show.text));
            }
            if let Some((end, txt)) = &live_text {
                if now_t >= *end || !mode.on() {
                    if let Some(ts) = text_slots[1].as_mut().filter(|ts| ts.spec.text == *txt) {
                        ts.out_at.get_or_insert(now_t);
                    }
                    live_text = None;
                }
            }
        }
        // The neon sign (neon_wall_3d, src/native3d/neon_wall.rs) spells
        // the timeline's text instead of the overlay drawing it (no clash:
        // the overlay is held off below while it's on air). The words
        // outlive their cue by `SIGN_GRACE_S` only, enough to bridge sung
        // words without the sign flicking to the title between them; held
        // until the next text, "BUY TIME" stayed lit through a whole 8-bar
        // sign block where nothing was sung (owner). Then, and on a scene
        // change, it's the title line again.
        let sign_on = {
            let scene = r.scene_name(dir.scene);
            scene == NEON_SIGN_SCENE
        };
        if sign_on {
            if dir.scene != sign_scene {
                sign_scene = dir.scene;
                sign_text = None;
            }
            for (k, t) in text_slots.iter().enumerate() {
                if let Some(t) = t {
                    sign_born[k] = t.born;
                }
            }
            let live: Vec<&str> = text_slots
                .iter()
                .flatten()
                .filter(|t| t.out_at.is_none() && !t.spec.text.trim().is_empty())
                .map(|t| t.spec.text.as_str())
                .collect();
            if let Some(line) = &show_sign {
                // A show's sign block: its whole sung line, held.
                sign_text = line.clone();
            } else if !live.is_empty() {
                sign_text = Some(live.join(" "));
                sign_seen = u.time;
            } else if u.time - sign_seen > SIGN_GRACE_S {
                sign_text = None;
            }
        } else {
            sign_scene = usize::MAX;
            sign_text = None;
        }
        let sign_want = sign_text.clone().unwrap_or_else(|| title_line.clone());
        r.set_native_text(&sign_want);
        // Sample the pinned scene before advancing the GPU baseline.
        if let Some(mut chk) = check.take() {
            if let Some(i) = chk.cur {
                if let Some(ms) = chk.step_wgpu(dt * 1000.0) {
                    chk.rep.ms.insert(chk.names[i].clone(), ms);
                    chk.done += 1;
                    chk.cur = None;
                }
            }
            if chk.cur.is_none() && chk.queue.is_empty() {
                dir.cut_to(chk.home);
                finish_check(chk, r.size(), &shared);
            } else {
                check = Some(chk);
            }
        }
        // Text overlays: fade in over 0.35 s, out over 0.5 s; a faded-out
        // slot drops off (its texture stays bound but the shader skips it).
        let now_t = u.time;
        let mut text_u = text::TextUniforms::default();
        let mut any_text = false;
        // On the neon sign the words are the scene: no overlay on top.
        let on_sign = sign_on;
        for (slot, st) in text_slots.iter_mut().enumerate() {
            let Some(ts) = st else { continue };
            if !on_sign && ts.born == sign_born[slot] {
                *st = None;
                continue;
            }
            let mut opacity = ((now_t - ts.born) / 0.35).min(1.0);
            if let Some(o) = ts.out_at {
                opacity *= (1.0 - (now_t - o) / 0.5).max(0.0);
                if opacity <= 0.0 {
                    *st = None;
                    continue;
                }
            }
            if ts.neon { continue; }
            // 11% of screen height; squeeze wider text to fit the screen.
            let screen_asp = w as f32 / h.max(1) as f32;
            // Each line of a wrapped card a little smaller than a one-liner.
            let mut half_h = 0.11f32 * ts.spec.size.unwrap_or(1.0).clamp(0.4, 2.5) * ts.grow * (1.0 + (ts.lines - 1.0) * 0.82);
            let mut half_w = half_h * ts.aspect;
            // Fit at maximum beat expansion (see text.wgsl), including
            // when Pulse and Punch are used on the same line.
            let pulse = if ts.spec.style == text::TextStyle::Pulse { 1.14 } else { 1.0 };
            let punch = if ts.spec.fx == text::TextFx::Punch { 1.22 } else { 1.0 };
            let scale = pulse * punch;
            let max_w = screen_asp * 0.92 / (ts.fill_w * scale);
            if half_w > max_w {
                half_w = max_w;
                half_h = half_w / ts.aspect;
            }
            let y_room = (0.96 - half_h * scale).max(0.0);
            text_u.slots[slot] = text::TextSlotU {
                quad: [0.0, ts.spec.pos.y().clamp(-y_room, y_room), half_w, half_h],
                aspect: ts.aspect,
                style: ts.spec.style.index(),
                opacity,
                born: ts.born,
                life: 0.0,
                hue: (slot as f32) * 0.37 + ts.spec.style.index() * 0.11,
                anim: ts.spec.anim.index(),
                // Safe mode: the text strobe (on/off on the eighths) holds still.
                fx: if s.photo_safe && ts.spec.fx == text::TextFx::Strobe {
                    text::TextFx::None.index()
                } else {
                    ts.spec.fx.index()
                },
            };
            any_text = true;
        }
        // Resolve after live lyrics and sign cleanup. The newest active Neon
        // cue owns the tubes. Other styles still use their own SDF slots.
        let newest = text_slots
            .iter()
            .flatten()
            .filter(|ts| ts.neon && ts.out_at.is_none())
            .max_by(|a, b| a.born.total_cmp(&b.born));
        r.set_words(
            newest
                .filter(|_| !clean_output)
                .map(|ts| (ts.spec.text.as_str(), ts.spec.pos)),
            on_sign,
        );
        let text_arg = (any_text && !on_sign && !clean_output).then_some(&text_u);
        // Stream overlays: now-playing card, branding, ticker.
        if shared.np_replay.swap(false, Ordering::Relaxed) {
            overlays.replay_card(now_t);
        }
        // A song playing in the timeline (or matched by follow-live) is what
        // the room hears: the card and N show it, not the outside players
        // (which may be idle, or still report what played before).
        if show_track != show_np.track {
            show_np.track = show_track.clone();
            show_np.serial = (1u64 << 62) + show_np.serial.wrapping_add(1) % (1u64 << 61);
            show_np.since = Some(Instant::now());
        }
        let mut ov_u = {
            let live = lock(&shared.np);
            let in_show = show_np.track.is_some();
            let np = if in_show { &show_np } else { &*live };
            let art = lock(&shared.art);
            // The resolved cover belongs to the live track.
            let cover = art.art.as_ref().filter(|_| !in_show).map(|a| (art.serial, &*a.thumb));
            overlays.update(&s, np, cover, now_t, w as f32 / h.max(1) as f32, &mut |i, img| {
                r.set_overlay_image(i, img)
            })
        };
        // The logo bursts with the dancer (the same envelope and seed).
        if let (Some(o), true) = (ov_u.as_mut(), s.logo_burst) {
            o.burst = [dancer.burst.level(), dancer.burst.seed, 0.0, 0.0];
        }
        // A native 3D show's controls (Speed, Reactivity, its own knobs).
        let nt = showparams::tweak(&s.show_params, r.scene_name(dir.scene));
        r.set_native_tweak(nt);
        if clean_output {
            ov_u = None;
            dancer_u = None;
        }
        if let Err(e) = r.render(dir.scene, &u, dancer_u.as_ref(), text_arg, ov_u.as_ref()) {
            eprintln!("render error: {e}");
        }

        if now - last_status > Duration::from_millis(50) {
            last_status = now;
            let (np_track, np_status) = {
                let np = lock(&shared.np);
                (np.track.as_ref().map(|t| t.line()), np.status.clone())
            };
            let perf_slow = lock(&shared.perf).slow();
            let clip_now = dancer.loaded_name();
            let clip_title = clip_now
                .as_ref()
                .and_then(|n| shared.clip_names.iter().position(|c| c == n))
                .and_then(|i| shared.clip_titles.get(i).cloned());
            if live && !clean_output && !rig.state.replay {
                let id = r.scene_name(dir.scene);
                rig.observe(
                    now,
                    dir.scene,
                    &shared.scene_names,
                    desk::Shot {
                        scene: id.into(),
                        palette: record_palette(pal),
                        fx: selected_fx,
                        amount: s.fx_amt,
                        dancer: s.dancer_enabled,
                        style: dancer.style,
                        clip: clip_now.clone().filter(|_|s.dancer_enabled),
                        controls: s.show_params.get(id).cloned().unwrap_or_default(),
                    },
                );
            }
            rig.state.gpu_ms = r.gpu_ms();
            let (width, height) = r.size();
            rig.state.aspect = width as f32 / height.max(1) as f32;
            *lock(&shared.status) = Status {
                desk: rig.state.clone(),
                views: [None; 2],
                looks: Vec::new(), // filled by the event thread when the panel draws
                look_notice: None,
                bpm: f.bpm,
                confidence: f.tempo_confidence,
                beat_in_bar,
                silent: f.silent,
                fps,
                device: audio.device_name.clone(),
                scene: dir.scene,
                // The director picks the next scene when the current one
                // starts — the pick is known in every mode that can cut.
                next_scene: dir.next,
                next_reason: rotation.reason,
                variation: variations.active.clone(),
                bar_in_scene: if s.mode == Mode::Auto {
                    dir.bars_progress(s.phrase_bars).0
                } else {
                    0
                },
                bars_total: if s.mode == Mode::Auto {
                    dir.bars_progress(s.phrase_bars).1
                } else {
                    0
                },
                clip: clip_now,
                clip_title,
                blackout,
                strobe: strobe_live,
                palette_now: if is_art { palettes::ART.to_string() } else { pal.to_string() },
                // Published by the event thread — it owns the window state.
                fullscreen: FULLSCREEN.load(Ordering::Relaxed),
                fx: if takeover { Fx::Off } else { effective_fx },
                timed_fx,
                countdown: countdown.status.clone(),
                echo_now,
                accent_now: accent.filter(|(_, amount)| *amount > 0.004)
                    .and_then(|(i, amount)| Some((r.accent_name(i)?.to_owned(), amount))),
                output: r.output_status(),
                groove: f.groove,
                calm: f.calm,
                np_track,
                np_status,
                np_art: lock(&shared.art).art.as_ref().map(|a| a.from.clone()).unwrap_or_default(),
                rec: recorder.as_ref().map(|r| lock(&r.status).clone()),
                rec_err: rec_err.clone(),
                scene_titles: shared.scene_titles.clone(),
                clip_titles: shared.clip_titles.clone(),
                perf_prog: check.as_ref().map(|c| c.prog()),
                perf_slow,
            };
        }

        if let Some(interval) = frame_interval {
            next_frame += interval;
            if next_frame < now {
                // Long stall (heavy scene, window drag): don't play catch-up.
                next_frame = now;
            }
            std::thread::sleep(next_frame - now);
            // The window may have moved to a display with another refresh rate.
            if now - pace_recheck > Duration::from_secs(2) {
                pace_recheck = now;
                frame_interval = r.frame_interval();
            }
        }
    }
    rig.tape.stop(Instant::now());
}

/// Fold a finished GPU baseline into the rig: persist `perf.json`, publish
/// it for the panel's "slow" flags, and deselect the sub-30 fps stragglers.
/// Deselection lands in `disabled_scenes`, so anything the user wants back
/// is one toggle away in the picker.
fn finish_check(chk: perf::Check, size: (u32, u32), shared: &Shared) {
    let mut rep = chk.rep;
    rep.checked = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    rep.size = size;
    rep.save();
    let slow = rep.slow();
    *lock(&shared.perf) = rep;
    if !slow.is_empty() {
        {
            let mut s = lock(&shared.settings);
            for n in &slow {
                if !s.disabled_scenes.contains(n) {
                    s.disabled_scenes.push(n.clone());
                }
            }
        }
        shared.dirty.store(true, Ordering::Relaxed);
    }
    println!(
        "perf check: {} scenes measured, {} below 30 fps: {}",
        chk.total,
        slow.len(),
        slow.join(", ")
    );
}

/// An action that touches render-side state (scene, dancer, fx, sync).
/// Window/panel actions are handled on the event thread instead.
fn apply_render(
    r: &mut Renderer,
    dir: &mut Director,
    dancer: &mut DancerLayer,
    blackout: &mut bool,
    audio: &AudioEngine,
    shared: &Shared,
    action: Action,
) {
    let mut s = lock(&shared.settings);
    let mut usable = usable_scenes(r, &s);
    if action == Action::NextScene && dir.next_queued {
        if let Some(n) = dir.next.filter(|n| !usable.contains(n) && allowed_scenes(r, &s).contains(n)) {
            usable.push(n);
        }
    }
    match action {
        Action::NextScene => dir.next_scene(&usable, s.random_order),
        Action::PrevScene => dir.prev_scene(&usable),
        Action::ModeAuto => s.mode = Mode::Auto,
        Action::ModeStatic => s.mode = Mode::Static,
        Action::ModeManual => s.mode = Mode::Manual,
        Action::ToggleRandom => s.random_order = !s.random_order,
        Action::ToggleDancer => {
            s.dancer_enabled = !s.dancer_enabled;
            dancer.showing = true;
        }
        Action::NextClip => {
            dancer.next_clip(&s.disabled_clips);
            dancer.showing = true;
        }
        Action::NextStyle => s.dancer_style = Some((dancer.style + 1) % dancer::STYLES.len()),
        Action::CycleCanon => {
            s.canon = match s.canon {
                Tristate::Auto => Tristate::On,
                Tristate::On => Tristate::Off,
                Tristate::Off => Tristate::Auto,
            }
        }
        Action::Blackout => *blackout = !*blackout,
        // The same gate as the timeline's strobe cue: flashes ride the
        // live drum onsets while it's on.
        Action::Strobe => {
            let on = !STROBE.load(Ordering::Relaxed);
            STROBE.store(on, Ordering::Relaxed);
        }
        Action::MarkDownbeat => {
            let _ = audio.commands.send(Command::MarkDownbeat);
        }
        // A segment starts here: re-anchor the bar grid AND restart the
        // phrase clock so the next auto cut lands `phrase_bars` from now.
        Action::MarkPhrase => {
            let _ = audio.commands.send(Command::MarkDownbeat);
            dir.mark_phrase();
        }
        Action::ToggleLogo => {
            s.brand_logo_on = !s.brand_logo_on;
            // Showing a piece also enables the block, so the pad always has
            // a visible effect; hiding leaves the master as it was. With no
            // logo set there's nothing to show, so the block stays as it is.
            s.brand_on |= s.brand_logo_on && !s.brand_logo.trim().is_empty();
        }
        Action::ToggleName => {
            s.brand_name_on = !s.brand_name_on;
            s.brand_on |= s.brand_name_on && !s.brand_name.trim().is_empty();
        }
        Action::ToggleTicker => s.ticker_on = !s.ticker_on,
        Action::LatencyDown => s.latency_ms -= 5.0,
        Action::LatencyUp => s.latency_ms += 5.0,
        // Cycling the effect by hand turns auto off: the key always shows what it does.
        Action::CycleFx => {
            s.fx_auto = false;
            s.fx = s.fx.next();
        }
        Action::ReloadShaders => r.reload_shaders(true),
        Action::ShowNowPlaying => shared.np_replay.store(true, Ordering::Relaxed),
        Action::Disintegrate => dancer.disintegrate(),
        Action::HoldBurst => dancer.hold_burst(),
        Action::HoldEcho => {
            HOLD_ECHO.store(true, Ordering::Relaxed);
            HOLD_ECHO_BEATS.store(0, Ordering::Relaxed);
        }
        Action::Pad1
        | Action::Pad2
        | Action::Pad3
        | Action::Pad4
        | Action::Pad5
        | Action::Pad6
        | Action::Pad7
        | Action::Pad8
        | Action::TakeNow
        | Action::TakeBar
        | Action::TakePhrase
        | Action::CancelTake
        | Action::FreezeBeat
        | Action::ChopBar
        | Action::SlowBar => {}
        Action::ToggleCamera => {
            if s.camera_layer == config::CamLayer::Off {
                s.camera_layer = match s.camera_layer_last {
                    config::CamLayer::Off => config::CamLayer::Front,
                    l => l,
                };
            } else {
                s.camera_layer_last = s.camera_layer;
                s.camera_layer = config::CamLayer::Off;
            }
        }
        Action::CycleEcho => {
            s.echo = match s.echo {
                Tristate::Auto => Tristate::On,
                Tristate::On => Tristate::Off,
                Tristate::Off => Tristate::Auto,
            }
        }
        // Looks are recalled on the event thread (App::apply); never sent here.
        Action::Look1
        | Action::Look2
        | Action::Look3
        | Action::Look4
        | Action::Look5
        | Action::Look6
        | Action::Look7
        | Action::Look8
        | Action::NextTheme => {}
        Action::SaveClip => shared.rec_clip.store(true, Ordering::Relaxed),
        Action::RecordSet => {
            shared.rec_set.fetch_xor(true, Ordering::Relaxed);
        }
        // Handled on the event thread (windows / timeline transport).
        Action::Fullscreen
        | Action::LeaveFullscreen
        | Action::TogglePanel
        | Action::ToggleEditor
        | Action::TimelinePlay
        | Action::TimelineRecord => {}
    }
    shared.dirty.store(true, Ordering::Relaxed);
}

fn show_tool(window: &Window) {
    window.set_visible(true);
    if window.is_minimized() == Some(true) {
        window.set_minimized(false);
    }
    window.request_redraw();
    window.focus_window();
}

struct App {
    /// Moved into the render thread once the window exists.
    audio: Option<AudioEngine>,
    window: Option<Arc<Window>>,
    /// GPU handles for the panel, cloned out of the renderer before it moves.
    gpu: Option<Gpu>,
    panel: Option<Panel>,
    /// Dedicated timeline-editor window (separate from the small panel).
    editor: Option<editor::Editor>,
    /// Live modifier state — egui's staged input can lag a key event by a
    /// frame, which once made Ctrl+C fire C's binding instead of copy.
    mods: winit::keyboard::ModifiersState,
    /// Moved into the render thread once the window exists.
    director: Option<Director>,
    dancer: Option<DancerLayer>,
    /// The authoritative settings once `shared` exists; before that this copy
    /// holds the CLI-adjusted values the render thread starts from.
    settings: Settings,
    shared: Option<Arc<Shared>>,
    render_tx: Option<mpsc::Sender<Msg>>,
    /// Live-input args — kept so stopping song playback restores the engine.
    audio_cfg: (Option<String>, bool),
    /// `--song <path>` — a timeline for this file is opened on startup.
    start_song: Option<std::path::PathBuf>,
    /// Shared onset-envelope log — the same one the live audio engine taps.
    env: audio::SharedEnv,
    /// When settings last changed (saved a moment later).
    dirty_since: Option<Instant>,
    /// Command-line overrides are for this run only: don't write them to disk.
    no_save: bool,
    start_fullscreen: bool,
    start_scene: Option<String>,
    no_panel: bool,
    low_power: bool,
    render_scale: Option<f32>,
    vsync: bool,
    last_panel_draw: Instant,
    last_editor_draw: Instant,
    last_title: Instant,
    /// Debounce for the panel toggle — autorepeat and focus churn can both
    /// re-fire it within the same press.
    last_panel_toggle: Instant,
    /// Title-bar/taskbar icon, decoded once from the bundled PNG.
    icon: Option<Icon>,
    /// Posts MIDI notes from midir's callback thread into `user_event`.
    midi_proxy: EventLoopProxy<AppEvent>,
    /// Pointer over the visuals is hidden while fullscreen — synced to the
    /// window's real fullscreen state in `about_to_wait`.
    cursor_hidden: bool,
    /// The open MIDI input, if any — its port name tells when `midi_in`
    /// points somewhere new.
    midi: Option<midi::Midi>,
    /// Throttle for a failing/absent device retry, and for the port-list
    /// scan that notices an unplugged device (WinMM has no disconnect event).
    midi_retry: Instant,
    midi_scan: Instant,
    /// MIDI page mappings: remembers CC values (midimap::Router).
    midi_router: midimap::Router,
    /// The LAN remote (WebSocket server for the iOS app) and the OSC
    /// listener — respawned when their settings change, like `midi`.
    remote: Option<remote::Server>,
    osc: Option<osc::Osc>,
    /// Throttle for bind-failure retries (port already in use).
    remote_retry: Instant,
    /// Last client count shown in the remote status line.
    remote_clients: usize,
}

impl App {
    fn mark_dirty(&mut self) {
        if let Some(sh) = &self.shared {
            sh.dirty.store(true, Ordering::Relaxed);
        }
        self.dirty_since = Some(Instant::now());
    }

    fn send(&self, msg: Msg) {
        if let Some(tx) = &self.render_tx {
            let _ = tx.send(msg);
        }
    }

    /// Write an action into the timeline if recording is armed — the cue
    /// lands on the (snapped) beat at the current playhead.
    fn record_cue(&mut self, kind: CueKind) {
        let Some(sh) = &self.shared else { return };
        let mut guard = lock(&sh.timeline);
        let tl = &mut *guard;
        if !tl.recording || !(tl.mode == PlayMode::Playing || tl.live_locked) {
            return;
        }
        let Some(doc) = tl.doc.as_mut() else { return };
        // The cue pins to whichever clip the playhead is inside, on that
        // clip's beat grid — actions in a gap between songs aren't recorded.
        let pos = tl.pos_s;
        let Some((ci, clip)) = doc.clip_at(pos) else {
            return;
        };
        let mut beat = clip.beat_at(pos - clip.offset_s).max(0.0);
        if tl.snap {
            beat = (beat * 4.0).round() / 4.0;
        }
        doc.cues.push(Cue {
            clip: ci,
            beat,
            beats: 4.0,
            kind,
        });
        doc.sort_cues();
        tl.dirty = true;
    }

    fn record_action(&mut self, action: Action) {
        let Some(sh) = &self.shared else { return };
        // Order: settings/status cloned first, timeline lock after — same
        // order as the panel, never nested.
        let s = lock(&sh.settings).clone();
        let st = lock(&sh.status).clone();
        if let Some(kind) = timeline::cue_for_action(action, &s, &st) {
            self.record_cue(kind);
        }
    }

    fn apply(&mut self, action: Action, event_loop: &ActiveEventLoop) {
        if let Some(k) = desk::buttons().iter().position(|a| *a == action) {
            let Some(sh) = self.shared.clone() else { return };
            let pad = {
                let s = lock(&sh.settings);
                desk::pad(&s, 8 * s.desk.bank.min(5) + k)
            };
            let Some((kind, id)) = pad.target.split_once(':') else {
                return;
            };
            let rehearsal = lock(&sh.status).desk.rehearse;
            match kind {
                "scene" => {
                    if let Some(i) = sh.scene_names.iter().position(|n| n == id) {
                        let command = match (rehearsal, pad.trigger) {
                            (false, 1) => desk::Command::TakeScene(i, desk::Launch::Now),
                            (false, 2) => desk::Command::TakeScene(i, desk::Launch::Bar),
                            (false, 3) => desk::Command::TakeScene(i, desk::Launch::Phrase),
                            _ => desk::Command::Preview(i),
                        };
                        self.send(Msg::Desk(command));
                    }
                }
                "event" if !lock(&sh.status).countdown.busy => self.send(Msg::Countdown(nye::Command::Begin(
                    nye::Mode::Rehearse,
                    nye::next_midnight(),
                    0,
                    String::new(),
                    false,
                ))),
                "fx" => {
                    if let Some(f) = Fx::ALL.into_iter().find(|f| format!("{f:?}") == id) {
                        if rehearsal {
                            self.send(Msg::Desk(desk::Command::TestFx(f)))
                        } else if pad.trigger == 1 {
                            self.send(Msg::Desk(desk::Command::Momentary(Some((k, f)))))
                        } else {
                            self.remote_cmd(event_loop, remote::RemoteCmd::Set(remote::SetKey::Fx(f)))
                        }
                    }
                }
                _ if rehearsal => {}
                "look" => self.remote_cmd(event_loop, remote::RemoteCmd::Look(id.into())),
                "act" => {
                    if let Some(a) = Action::ALL.into_iter().find(|a| !a.is_hold() && format!("{a:?}") == id) {
                        self.apply(a, event_loop);
                    }
                }
                _ => {}
            }
            return;
        }
        match action {
            Action::TakeNow => self.send(Msg::Desk(desk::Command::Take(desk::Launch::Now))),
            Action::TakeBar => self.send(Msg::Desk(desk::Command::Take(desk::Launch::Bar))),
            Action::TakePhrase => self.send(Msg::Desk(desk::Command::Take(desk::Launch::Phrase))),
            Action::CancelTake => self.send(Msg::Desk(desk::Command::Cancel)),
            Action::FreezeBeat => self.send(Msg::Desk(desk::Command::Gesture(desk::performance::Gesture::Freeze))),
            Action::ChopBar => self.send(Msg::Desk(desk::Command::Gesture(desk::performance::Gesture::Chop))),
            Action::SlowBar => self.send(Msg::Desk(desk::Command::Gesture(desk::performance::Gesture::Slow))),
            Action::Fullscreen => {
                if let Some(w) = &self.window {
                    toggle_fullscreen(w);
                }
            }
            Action::LeaveFullscreen => {
                if let Some(w) = &self.window {
                    w.set_fullscreen(None);
                }
            }
            Action::TogglePanel => {
                // Debounce: whatever re-fires the key (autorepeat slips, a
                // focus bounce) can't toggle more than once per quarter
                // second — that's faster than any intentional double-tap.
                if self.last_panel_toggle.elapsed() < Duration::from_millis(250) {
                    return;
                }
                self.last_panel_toggle = Instant::now();
                match &mut self.panel {
                    // The panel is created once and hidden/shown — no window or
                    // surface churn per press, nothing can half-open.
                    Some(p) => {
                        // A visible panel can be behind the editor or visuals.
                        let show = !p.window.has_focus();
                        if show {
                            show_tool(&p.window);
                        } else {
                            p.window.set_visible(false);
                            // A pending learn behind a hidden window would
                            // eat the next pad press.
                            p.midi_learn = None;
                        }
                        if !show && let Some(w) = &self.window {
                            // Hand focus back to the visuals so hotkeys keep
                            // working after the panel disappears.
                            w.focus_window();
                        }
                        self.settings_mut().show_panel = show;
                    }
                    None => {
                        self.open_panel(event_loop);
                        self.settings_mut().show_panel = true;
                    }
                }
            }
            Action::ToggleEditor => self.open_editor(event_loop),
            Action::TimelinePlay => self.send(Msg::Transport(SongCtl::Toggle)),
            Action::TimelineRecord => {
                if let Some(sh) = &self.shared {
                    let mut tl = lock(&sh.timeline);
                    tl.recording = !tl.recording;
                }
            }
            Action::NextTheme => {
                let cat = styles::catalog();
                let next = {
                    let s = self.settings_mut();
                    styles::next_id(s.style.as_deref(), cat)
                };
                styles::select(&mut self.settings_mut(), next);
                self.mark_dirty();
            }
            a if a.look_slot().is_some() => {
                let slot = a.look_slot().unwrap_or(0);
                let look = self
                    .shared
                    .as_ref()
                    .and_then(|sh| looks::by_slot(&lock(&sh.looks), slot).cloned());
                if let Some(l) = look {
                    self.apply_look(&l);
                }
            }
            _ => self.send(Msg::Act(action)),
        }
        self.record_action(action);
        self.mark_dirty();
    }

    /// The live settings: the shared copy once rendering is running.
    /// Recall a Look: the settings half is written here; the scene and routine
    /// go through the render thread like any other pick, and are recorded as
    /// cues when a timeline is armed. A scene this machine lacks is skipped
    /// with a log line and the rest of the Look still applies.
    fn apply_look(&mut self, look: &looks::SavedLook) {
        let Some(sh) = self.shared.clone() else { return };
        if look.controls.is_some() && look.scene.as_ref() == sh.scene_names.get(lock(&sh.status).scene) {
            self.send(Msg::ClearVariation);
        }
        let mut glided_cues = Vec::new();
        let applied = {
            let mut s = self.settings_mut();
            let from = looks::GlideFrom::of(&s);
            let glide = s.look_glide;
            let mut applied = looks::apply(look, &mut s, &sh.scene_names, &sh.clip_names);
            if glide != looks::Glide::Cut {
                // Hand the scene and routine to the render loop's glide
                // (still under the settings lock: see `Shared::glide`).
                let scene = applied.scene.as_ref().and_then(|n| sh.scene_names.iter().position(|x| x == n));
                let clip = applied.clip.as_ref().and_then(|n| sh.clip_names.iter().position(|x| x == n));
                *lock(&sh.glide) = Some(looks::GlideReq { glide, from, scene, clip });
                for (name, cue) in [
                    (applied.scene.take(), CueKind::Scene as fn(String) -> CueKind),
                    (applied.clip.take(), CueKind::Clip as fn(String) -> CueKind),
                ] {
                    if let Some(n) = name {
                        glided_cues.push(cue(n));
                    }
                }
            }
            applied
        };
        for c in glided_cues {
            self.record_cue(c);
        }
        // The settings guard is gone before record_cue takes the timeline lock.
        if applied.changed {
            self.mark_dirty();
        }
        // Colours and effect record too, so a recorded Look replays whole.
        if let Some(p) = applied.palette {
            self.record_cue(CueKind::Palette(p));
        }
        if let Some((mode, auto)) = applied.fx {
            self.record_cue(CueKind::Fx(mode));
            self.record_cue(CueKind::FxAuto(auto));
        }
        if let Some(name) = applied.scene {
            if let Some(i) = config::scene_pos(&sh.scene_names, &name) {
                self.record_cue(CueKind::Scene(name));
                self.send(Msg::GoToScene(i));
            }
        }
        if let Some(name) = applied.clip {
            if let Some(i) = sh.clip_names.iter().position(|c| *c == name) {
                self.record_cue(CueKind::Clip(name));
                self.send(Msg::ShowClip(i));
            }
        }
        if let Some(missing) = applied.skipped_scene {
            let need = if look.requires.is_empty() {
                String::new()
            } else {
                format!(" (needs {})", look.requires.join(", "))
            };
            let msg = format!("Look \"{}\": scene {missing} isn't available here{need}; applied the rest", look.name);
            eprintln!("{msg}");
            *lock(&sh.look_notice) = Some((msg, Instant::now()));
        }
    }

    /// Save the live state as a new Look called `name` (never overwrites: a
    /// taken name gets `-2`, `-3`...).
    fn save_look(&mut self, name: &str, shared: &Shared) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let (scene, clip, palette_now, variation) = {
            let st = lock(&shared.status);
            (shared.scene_names.get(st.scene).cloned(), st.clip.clone(), st.palette_now.clone(), st.variation.clone())
        };
        let mut look = {
            let mut s = lock(&shared.settings).clone();
            if let (Some(v), Some(id)) = (variation, scene.as_deref()) {
                v.overlay(id, &mut s);
            }
            looks::capture(name, &s, scene.as_deref(), clip.as_deref(), Some(palette_now.as_str()))
        };
        let mut all = lock(&shared.looks);
        look.id = looks::unique_id(&all, name);
        look.name = looks::unique_name(name, &look.id);
        if looks::save(&looks::looks_dir(), &look).is_ok() {
            all.push(look);
            all.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.id.cmp(&b.id)));
        }
    }

    fn settings_mut(&mut self) -> std::sync::MutexGuard<'_, Settings> {
        lock(&self.shared.as_ref().unwrap().settings)
    }

    fn open_panel(&mut self, event_loop: &ActiveEventLoop) {
        let Some(gpu) = self.gpu.clone() else { return };
        match Panel::new(event_loop, gpu, self.icon.clone(), self.window.as_deref()) {
            Ok(p) => self.panel = Some(p),
            Err(e) => eprintln!("control panel failed to open: {e:#}"),
        }
    }

    /// Show the timeline editor, creating it on first use.
    fn open_editor(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(e) = &self.editor {
            show_tool(&e.window);
            return;
        }
        let Some(gpu) = self.gpu.clone() else { return };
        match editor::Editor::new(event_loop, gpu, self.icon.clone(), self.window.as_deref()) {
            Ok(e) => {
                show_tool(&e.window);
                self.editor = Some(e);
            }
            Err(e) => eprintln!("timeline editor failed to open: {e:#}"),
        }
    }

    /// A MIDI note-on from `midi_proxy`. While the Keys page is in learn mode
    /// the note becomes the binding instead of firing.
    fn midi_note(&mut self, event_loop: &ActiveEventLoop, note: u8) {
        if self.shared.is_none() {
            return;
        }
        if let Some(a) = self.panel.as_mut().and_then(|p| p.midi_learn.take()) {
            {
                let mut s = self.settings_mut();
                // One note, one action — steal it from whatever had it.
                s.midi_notes.retain(|_, n| *n != note);
                s.midi_notes.insert(a, note);
            }
            self.mark_dirty();
            if let Some(p) = &self.panel {
                p.window.request_redraw();
            }
            return;
        }
        let action = self
            .shared
            .as_ref()
            .and_then(|sh| lock(&sh.settings).midi_action_for(note));
        if let Some(a) = action {
            self.apply(a, event_loop);
        }
    }

    /// Any MIDI message: the MIDI page's learn and last-message readout,
    /// the Keys page's pad bindings, then the MIDI page's mappings.
    fn midi_msg(&mut self, event_loop: &ActiveEventLoop, m: midimap::Msg) {
        let Some(sh) = self.shared.clone() else { return };
        if let Some(p) = self.panel.as_mut() {
            p.midi_ui.last = Some((m, Instant::now()));
            p.window.request_redraw();
            // The MIDI page waiting to learn: this message's source.
            if let (Some(src), true) = (m.src(), p.midi_ui.learn.is_some()) {
                let target = p.midi_ui.learn.take().unwrap();
                midimap::learn(&mut lock(&sh.settings).midi_map, src, target);
                self.mark_dirty();
                return;
            }
        }
        match m {
            midimap::Msg::NoteOn { num, .. } => {
                // The Keys page learning a pad takes the press whole.
                if self.panel.as_ref().is_some_and(|p| p.midi_learn.is_some()) {
                    self.midi_note(event_loop, num);
                    return;
                }
                self.midi_note(event_loop, num);
            }
            midimap::Msg::NoteOff { num, .. } => self.midi_release(num),
            _ => {}
        }
        let scene = lock(&sh.status).scene;
        let (release, cmds) = {
            let s = lock(&sh.settings);
            let id = sh.scene_names.get(scene).map_or("", String::as_str);
            (
                self.midi_router.released(&s.midi_map, m),
                self.midi_router.route_live(&s, id, m),
            )
        };
        if let Some(a) = release {
            self.send(Msg::Release(a));
        }
        for c in cmds {
            self.remote_cmd(event_loop, c);
        }
    }

    /// A pad came up: ends a hold action bound to it (others ignore it).
    fn midi_release(&mut self, note: u8) {
        let action = self
            .shared
            .as_ref()
            .and_then(|sh| lock(&sh.settings).midi_action_for(note));
        if let Some(a) = action.filter(|a| a.is_hold()) {
            self.send(Msg::Release(a));
        }
    }

    /// A key came up: ends a hold action bound to it.
    fn key_release(&mut self, key: &Key) {
        let Some(name) = key_name(key) else { return };
        let action = self
            .shared
            .as_ref()
            .and_then(|sh| lock(&sh.settings).action_for(&name));
        if let Some(a) = action.filter(|a| a.is_hold()) {
            self.send(Msg::Release(a));
        }
    }

    /// A command from the LAN remote (iOS app) or an OSC controller — same
    /// dispatch as a hotkey, so presses record into an armed timeline too.
    fn remote_cmd(&mut self, event_loop: &ActiveEventLoop, cmd: remote::RemoteCmd) {
        use remote::{RemoteCmd as R, SetKey};
        let Some(sh) = self.shared.clone() else { return };
        match cmd {
            R::Act(a) => self.apply(a, event_loop),
            R::GoToScene(sel) => {
                if let Some(i) = sel.resolve(&sh.scene_names) {
                    self.record_cue(CueKind::Scene(sh.scene_names[i].clone()));
                    self.send(Msg::GoToScene(i));
                }
            }
            R::QueueNext(sel) => {
                if let Some(i) = sel.resolve(&sh.scene_names) {
                    self.send(Msg::QueueNext(i));
                }
            }
            R::ShowClip(name) => {
                let i = sh
                    .clip_names
                    .iter()
                    .position(|c| *c == name)
                    .or_else(|| {
                        sh.clip_names
                            .iter()
                            .position(|c| c.eq_ignore_ascii_case(&name))
                    });
                if let Some(i) = i {
                    self.record_cue(CueKind::Clip(sh.clip_names[i].clone()));
                    self.send(Msg::ShowClip(i));
                }
            }
            R::Look(sel) => {
                // An id wins; else digits are a slot (ids like "2" stay reachable).
                let look = {
                    let all = lock(&sh.looks);
                    all.iter()
                        .find(|l| l.id == sel)
                        .or_else(|| sel.parse::<u8>().ok().and_then(|n| looks::by_slot(&all, n)))
                        .cloned()
                };
                if let Some(l) = look {
                    self.apply_look(&l);
                }
            }
            R::Style(sel) => {
                // "", "off" or "none" clears; an unknown id is ignored (a typo must
                // not silently turn the current Style off).
                let cat = styles::catalog();
                let next = match sel.trim().to_lowercase().as_str() {
                    "" | "off" | "none" => Some(None),
                    id => cat.theme(id).map(|t| Some(t.id.clone())),
                };
                if let Some(n) = next {
                    styles::select(&mut self.settings_mut(), n);
                    self.mark_dirty();
                }
            }
            R::Transport(ctl) => self.send(Msg::Transport(ctl)),
            // A LAN agent's now-playing push; `None` retracts, but only
            // the pushing client's own track.
            R::NowPlaying { client, track } => {
                let mut inbox = lock(&sh.np_remote);
                match track {
                    Some(t) => *inbox = Some((client, t)),
                    None if inbox.as_ref().is_some_and(|(id, _)| *id == client) => {
                        *inbox = None;
                    }
                    None => {}
                }
            }
            // The remote's pusher thread ships the PNG once the render
            // thread produces it ("scene:<name>" in shared.thumbs).
            R::Thumb(name) => self.send(Msg::Thumb(format!("scene:{name}"))),
            R::Set(k) => {
                // The on-air scene, read before settings (lock order:
                // status, then settings, never nested).
                let on_air = {
                    let st = lock(&sh.status);
                    sh.scene_names.get(st.scene).cloned().unwrap_or_default()
                };
                {
                    let mut s = self.settings_mut();
                    match k {
                        // Unknown palettes fall back inside palettes::lut;
                        // validate anyway so a typo can't save a dead name.
                        SetKey::Palette(p) if palettes::is_valid(&p) => {
                            s.palette = p;
                        }
                        SetKey::Palette(_) => return,
                        SetKey::Fx(fx) => {
                            s.fx_auto = false;
                            s.fx = fx;
                        }
                        SetKey::Director(k, v) => {
                            let m = desk::mix_mut(&mut s);
                            match k {
                                0 => m.energy = v,
                                1 => m.variety = v,
                                2 => m.complexity = v,
                                3 => m.pace = v,
                                _ => return,
                            }
                        }
                        SetKey::FxAmt(v) => s.fx_amt = v,
                        SetKey::FxAuto(b) => s.fx_auto = b,
                        SetKey::DancerSize(v) => s.dancer_size = v,
                        SetKey::DancerTrails(b) => s.dancer_trails = b,
                        SetKey::PhraseBars(n) => s.phrase_bars = n,
                        SetKey::CutOnDrops(b) => s.cut_on_drops = b,
                        SetKey::LatencyMs(v) => s.latency_ms = v,
                        SetKey::NpSize(v) => s.np_size = v,
                        SetKey::BrandOpacity(v) => s.brand_opacity = v,
                        SetKey::TickerSpeed(v) => s.ticker_speed = v,
                        SetKey::TickerText(t) => s.ticker_text = t,
                        SetKey::ShowParam(id, v) => {
                            let defs = showparams::defs(&on_air);
                            let Some(d) = defs.into_iter().find(|d| d.id == id) else { return };
                            if !showparams::has_controls(&on_air) {
                                return;
                            }
                            s.show_params.entry(on_air).or_default().insert(id, v.clamp(d.min, d.max));
                        }
                        SetKey::ShowParamsReset => {
                            s.show_params.remove(&on_air);
                        }
                        SetKey::AccentAmt(v) => s.accent_amt = v,
                        SetKey::EchoAmt(v) => s.echo_amt = v,
                        SetKey::Finish(k, v) => s.finish_mut(&on_air).set(k as usize, v),
                        SetKey::CameraAmt(v) => s.camera_amt = v,
                        SetKey::CameraTol(v) => s.camera_tol = v,
                        SetKey::RotoAmt(v) => s.roto_amt = v,
                        SetKey::RotoDetail(v) => s.roto_detail = v,
                        SetKey::RotoInk(v) => s.roto_ink = v,
                        SetKey::RotoBands(n) => s.roto_bands = n.clamp(2, 8),
                        SetKey::RotoPal(v) => s.roto_pal = v,
                        SetKey::SceneCtl(k, v) => {
                            let k = k as usize;
                            let cam = camera::scene_params(&on_air);
                            if let Some(p) = cam.get(k) {
                                let mut x = p.min + (p.max - p.min) * v;
                                if p.whole {
                                    x = x.round();
                                }
                                s.show_params.entry(on_air).or_default().insert(p.id.to_string(), x);
                            } else if on_air == "camera_roto" || (s.camera_roto && s.camera_layer != config::CamLayer::Off) {
                                // The rotoscope look's five, in card order.
                                match k {
                                    0 => s.roto_amt = v,
                                    1 => s.roto_detail = v,
                                    2 => s.roto_ink = v,
                                    3 => s.roto_bands = (2.0 + 6.0 * v).round() as u32,
                                    4 => s.roto_pal = v,
                                    _ => return,
                                }
                            } else if showparams::has_controls(&on_air) {
                                let defs = showparams::defs(&on_air);
                                let Some(d) = defs.get(k) else { return };
                                let x = d.min + (d.max - d.min) * v;
                                s.show_params.entry(on_air).or_default().insert(d.id.clone(), x);
                            } else {
                                return;
                            }
                        }
                    }
                }
                self.mark_dirty();
            }
        }
    }

    /// The closures the remote server drives: commands go to the event
    /// loop via the proxy, state/meta/thumbs read the shared state.
    fn remote_hooks(&self) -> Option<remote::Hooks> {
        let sh = self.shared.clone()?;
        let proxy = self.midi_proxy.clone();
        let (meta_sh, state_sh, thumb_sh) = (sh.clone(), sh.clone(), sh);
        Some(remote::Hooks {
            cmd: Box::new(move |c| {
                let _ = proxy.send_event(AppEvent::Remote(c));
            }),
            meta: Box::new(move || {
                serde_json::json!({
                    "type": "hello",
                    "ok": true,
                    "version": env!("CARGO_PKG_VERSION"),
                    "scenes": meta_sh.scene_names,
                    "scene_titles": meta_sh.scene_titles.as_slice(),
                    "heavy": meta_sh.scene_heavy,
                    "clips": meta_sh.clip_names,
                    "styles": styles::catalog()
                        .themes
                        .iter()
                        .map(|t| serde_json::json!({ "id": t.id, "name": t.name, "about": t.about }))
                        .collect::<Vec<_>>(),
                    "looks": lock(&meta_sh.looks)
                        .iter()
                        .map(|l| serde_json::json!({ "id": l.id, "name": l.name, "slot": l.slot }))
                        .collect::<Vec<_>>(),
                    "clip_titles": meta_sh.clip_titles.as_slice(),
                    "palettes": palettes::all_names().collect::<Vec<_>>(),
                    "actions": Action::ALL
                        .iter()
                        .map(|a| serde_json::json!({
                            "id": serde_json::to_value(a).unwrap_or_default(),
                            "label": a.label(),
                        }))
                        .collect::<Vec<_>>(),
                    "addr": remote::local_ip(),
                })
            }),
            state: Box::new(move || {
                // Timeline first and released before settings is taken (the
                // lock-order rule), then status, then settings.
                let (song, tl_recording) = {
                    let tl = lock(&state_sh.timeline);
                    let song = tl.doc.as_ref().map(|d| {
                        serde_json::json!({
                            "playing": tl.mode == PlayMode::Playing,
                            "pos": tl.pos_s,
                            "len": d.end_s(),
                            "name": d.name,
                        })
                    });
                    (song, tl.recording)
                };
                // Status copy first, settings second — never nested, same
                // order the panel uses.
                let st = lock(&state_sh.status).clone();
                let mut s = lock(&state_sh.settings).clone();
                // The on-air native show's controls (showparams.rs).
                let on_air = state_sh.scene_names.get(st.scene).map(String::as_str).unwrap_or("");
                if let Some(v) = &st.variation { v.overlay(on_air, &mut s); }
                let show_controls: Vec<serde_json::Value> = if showparams::has_controls(on_air) {
                    showparams::defs(on_air)
                        .into_iter()
                        .map(|d| {
                            let v = showparams::value(&s.show_params, on_air, &d);
                            serde_json::json!({ "id": d.id, "label": d.label, "min": d.min, "max": d.max, "value": v })
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                let (scene_controls_title, scene_controls) = remote_scene_controls(&s, on_air);
                serde_json::json!({
                    "show_controls": show_controls,
                    "variation": st.variation.as_ref().map(|v| &v.label),
                    "next_reason": st.next_reason,
                    "scene_controls": scene_controls,
                    "scene_controls_title": scene_controls_title,
                    "accent_auto": s.accent_auto,
                    "accent_amt": s.accent_amt,
                    "echo": s.echo,
                    "echo_amt": s.echo_amt,
                    "finish": s.finish_for(on_air),
                    "finish_scene": s.scene_finish.contains_key(on_air),
                    "camera_set": !s.camera.is_empty(),
                    "camera_live": camera::LIVE.load(Ordering::Relaxed),
                    "camera_layer": s.camera_layer,
                    "camera_key": s.camera_key,
                    "camera_amt": s.camera_amt,
                    "camera_tol": s.camera_tol,
                    "camera_roto": s.camera_roto,
                    "type": "state",
                    "bpm": st.bpm,
                    "conf": st.confidence,
                    "beat_in_bar": st.beat_in_bar,
                    "fps": st.fps,
                    "silent": st.silent,
                    "device": st.device,
                    "scene": st.scene,
                    "scene_name": state_sh.scene_names.get(st.scene),
                    "scene_title": st.scene_titles.get(st.scene),
                    "next_scene": st.next_scene,
                    "next_scene_name": st.next_scene.and_then(|i| state_sh.scene_names.get(i)),
                    "next_scene_title": st.next_scene.and_then(|i| st.scene_titles.get(i)),
                    "bar_in_scene": st.bar_in_scene,
                    "song": song,
                    "timeline_recording": tl_recording,
                    "strobe": STROBE.load(Ordering::Relaxed),
                    "cut_on_drops": s.cut_on_drops,
                    "bars_total": st.bars_total,
                    "clip": st.clip,
                    "clip_title": st.clip_title,
                    "blackout": st.blackout,
                    "fullscreen": st.fullscreen,
                    "fx": st.fx,
                    "groove": st.groove,
                    "calm": st.calm,
                    "np": st.np_track,
                    "rec_on": st.rec.is_some(),
                    "mode": s.mode,
                    "dancer": s.dancer_enabled,
                    "dancer_style": s.dancer_style,
                    "palette": s.palette,
                    "style": s.style,
                    "palette_now": st.palette_now,
                    "random_order": s.random_order,
                    "phrase_bars": s.phrase_bars,
                    "director_mix": desk::mix(&s),
                    "fx_amt": s.fx_amt,
                    "fx_auto": s.fx_auto,
                    "dancer_size": s.dancer_size,
                    "dancer_trails": s.dancer_trails,
                    "latency_ms": s.latency_ms,
                    "np_size": s.np_size,
                    "canon": s.canon,
                    "brand_on": s.brand_on,
                    // The pieces and whether there's anything to show: the
                    // remote lit Logo from brand_on alone, which only ever
                    // goes on, so the pad stuck lit.
                    "brand_logo_on": s.brand_logo_on,
                    "brand_name_on": s.brand_name_on,
                    "has_logo": !s.brand_logo.trim().is_empty(),
                    "has_name": !s.brand_name.trim().is_empty(),
                    "brand_opacity": s.brand_opacity,
                    "ticker_on": s.ticker_on,
                    "ticker_speed": s.ticker_speed,
                    "ticker_text": s.ticker_text,
                })
            }),
            thumb: Box::new(move |name| {
                let got = lock(&thumb_sh.thumbs)
                    .get(&format!("scene:{name}"))
                    .cloned();
                let (w, h, px) = got?;
                use image::ImageEncoder;
                let mut out = Vec::new();
                image::codecs::png::PngEncoder::new(&mut out)
                    .write_image(&px, w, h, image::ExtendedColorType::Rgba8)
                    .ok()?;
                Some(out)
            }),
        })
    }

    /// Dispatch a key through the binding map. Returns false when no action
    /// is bound, letting callers offer the key a fallback meaning (the
    /// editor's unbound-Space transport toggle).
    fn key(&mut self, event_loop: &ActiveEventLoop, key: &Key) -> bool {
        let Some(name) = key_name(key) else { return false };
        // Esc also cancels a pending MIDI-learn — the cancel button isn't the
        // only way out.
        if name == "Escape" && self.panel.as_mut().is_some_and(|p| p.midi_learn.is_some()) {
            if let Some(p) = &mut self.panel {
                p.midi_learn = None;
                p.window.request_redraw();
            }
            return true;
        }
        // Rebinding: the next key press becomes the action's key (Esc cancels).
        if let Some(action) = self.panel.as_mut().and_then(|p| p.rebinding.take()) {
            if name != "Escape" {
                let mut s = self.settings_mut();
                for (_, k) in s.keys.iter_mut().filter(|(_, k)| **k == name) {
                    k.clear(); // one key, one action
                }
                s.keys.insert(action, name);
                drop(s);
                self.mark_dirty();
            }
            if let Some(p) = &self.panel {
                p.window.request_redraw();
            }
            return true;
        }
        let action = self
            .shared
            .as_ref()
            .and_then(|sh| lock(&sh.settings).action_for(&name));
        let Some(action) = action else { return false };
        self.apply(action, event_loop);
        true
    }

    fn draw_panel(&mut self, event_loop: &ActiveEventLoop) {
        let Some(shared) = self.shared.clone() else {
            return;
        };
        let mut status = lock(&shared.status).clone();
        if let Some(w) = &self.window {
            status.fullscreen = w.fullscreen().is_some();
        }
        status.look_notice = lock(&shared.look_notice)
            .as_ref()
            .filter(|(_, at)| at.elapsed() < Duration::from_secs(8))
            .map(|(m, _)| m.clone());
        status.looks = lock(&shared.looks)
            .iter()
            .map(|l| panel::LookRow {
                id: l.id.clone(), name: l.name.clone(), slot: l.slot,
                variation: l.variation,
                parts: l.parts(),
                has_controls: l.controls.is_some() && l.scene.is_some(),
                controls_here: l.controls.is_some() && l.scene.as_ref() == shared.scene_names.get(status.scene),
            })
            .collect();
        let midi_status = lock(&shared.midi_status).clone();
        let remote_status = lock(&shared.remote_status).clone();
        // The UI runs under the settings lock; the GPU acquire/present must
        // not — a blocked surface acquire would freeze the render thread
        // through the lock.
        let (commands, changed, frame) = {
            let mut s = lock(&shared.settings);
            let Some(p) = self.panel.as_mut() else { return };
            if p.window.is_visible() == Some(false) {
                return;
            }
            p.run_ui(
                &mut s,
                &status,
                &shared.scene_names,
                &shared.scene_heavy,
                shared.heavy_ok,
                &shared.clip_names,
                &shared.timeline,
                &shared.thumbs,
                &midi_status,
                &remote_status,
            )
        };
        if let Some(p) = self.panel.as_mut() {
            p.present(frame);
        }
        if changed {
            self.mark_dirty();
        }
        for c in commands {
            self.ui_command(c, &shared, event_loop);
        }
    }

    /// A command from the panel or the editor window.
    fn ui_command(&mut self, c: UiCommand, shared: &Shared, event_loop: &ActiveEventLoop) {
        match c {
            UiCommand::DeskScreen => {
                if let Some(p)=&self.panel { toggle_fullscreen(&p.window); }
            }
            UiCommand::ReleasePad => self.send(Msg::Desk(desk::Command::Momentary(None))),
            UiCommand::Desk(c) => self.send(Msg::Desk(c)),
            UiCommand::Countdown(c) => self.send(Msg::Countdown(c)),
            UiCommand::Do(a) => self.apply(a, event_loop),
            UiCommand::GoToScene(i) => {
                if let Some(name) = shared.scene_names.get(i) {
                    self.record_cue(CueKind::Scene(name.clone()));
                }
                self.send(Msg::GoToScene(i));
            }
            UiCommand::QueueNext(i) => self.send(Msg::QueueNext(i)),
            UiCommand::ShowClip(i) => {
                if let Some(name) = shared.clip_names.get(i) {
                    self.record_cue(CueKind::Clip(name.clone()));
                }
                self.send(Msg::ShowClip(i));
            }
            UiCommand::AddSong(p) => self.send(Msg::LoadSong(p, false)),
            UiCommand::OpenSong(p) => self.send(Msg::LoadSong(p, true)),
            UiCommand::LoadTimeline(p) => self.send(Msg::LoadTimeline(p)),
            UiCommand::OpenEditor => self.open_editor(event_loop),
            // A preview that's also a live action gets recorded like a hotkey.
            UiCommand::FireCue(kind) => {
                self.record_cue(kind.clone());
                self.send(Msg::FireCue(kind));
            }
            UiCommand::PreviewCue(kind) => self.send(Msg::FireCue(kind)),
            UiCommand::Song(ctl) => self.send(Msg::Transport(ctl)),
            UiCommand::Thumb(name) => self.send(Msg::Thumb(name)),
            UiCommand::EndVariation => self.send(Msg::ClearVariation),
            UiCommand::LookVariation(id, role) => {
                let mut all = lock(&shared.looks);
                if let Some(l) = all.iter_mut().find(|l| l.id == id && l.controls.is_some()) {
                    let mut edited = l.clone();
                    edited.variation = role;
                    match looks::save(&looks::looks_dir(), &edited) {
                        Ok(()) => *l = edited,
                        Err(e) => *lock(&shared.look_notice) = Some((format!("Could not save variation · {e}"), Instant::now())),
                    }
                }
            }
            UiCommand::LookControls(id) => {
                self.send(Msg::ClearVariation);
                let scene = lock(&shared.status).scene;
                let look = lock(&shared.looks).iter().find(|l| l.id == id).cloned();
                if let (Some(l), Some(name)) = (look, shared.scene_names.get(scene)) {
                    if looks::controls(&l, &mut lock(&shared.settings), name) {
                        self.mark_dirty();
                    }
                }
            }
            UiCommand::LookPart(id, part) => {
                let look = lock(&shared.looks).iter().find(|l| l.id == id).map(|l| l.only(part));
                if let Some(l) = look {
                    self.apply_look(&l);
                }
            }
            UiCommand::ApplyLook(id) => {
                let look = lock(&shared.looks).iter().find(|l| l.id == id).cloned();
                if let Some(l) = look {
                    self.apply_look(&l);
                }
            }
            UiCommand::SaveLook(name) => self.save_look(&name, shared),
            UiCommand::DeleteLook(id) => {
                let _ = looks::delete(&looks::looks_dir(), &id);
                lock(&shared.looks).retain(|l| l.id != id);
            }
            UiCommand::LookSlot(id, slot) => {
                let mut all = lock(&shared.looks);
                looks::assign_slot(&mut all, &id, slot);
                // Persist every Look whose slot changed (the old owner loses it too).
                for l in all.iter() {
                    let _ = looks::save(&looks::looks_dir(), l);
                }
            }
            UiCommand::PerfCheck => self.send(Msg::PerfCheck),
            UiCommand::AiChoices(choices) => {
                lock(&shared.settings).ai_choices = choices;
                self.mark_dirty();
            }
            UiCommand::AccentShows(on) => {
                lock(&shared.settings).accent_shows = on;
                self.mark_dirty();
            }
            UiCommand::SaveTimeline => {
                let mut tl = lock(&shared.timeline);
                if let Some(doc) = tl.doc.as_mut() {
                    doc.sort_cues();
                    tl.message = match doc.save(&config::timelines_dir()) {
                        Ok(f) => {
                            tl.dirty = false;
                            format!("saved {}", f.display())
                        }
                        Err(e) => format!("save failed: {e:#}"),
                    };
                }
            }
        }
    }

    /// Draw one editor frame — the timeline doc is read under its own lock;
    /// the GPU present happens after it drops, like the panel.
    fn draw_editor(&mut self, event_loop: &ActiveEventLoop) {
        let Some(shared) = self.shared.clone() else {
            return;
        };
        let (commands, frame) = {
            let Some(e) = self.editor.as_mut() else {
                return;
            };
            if e.window.is_visible() == Some(false) {
                return;
            }
            e.run_ui(
                &shared.scene_names,
                shared.scene_titles.as_slice(),
                &shared.clip_names,
                shared.clip_titles.as_slice(),
                &shared.timeline,
                &shared.settings,
                &shared.thumbs,
            )
        };
        if let Some(e) = self.editor.as_mut() {
            e.present(frame);
        }
        for c in commands {
            self.ui_command(c, &shared, event_loop);
        }
    }
}

fn toggle_fullscreen(w: &Window) {
    if w.fullscreen().is_some() {
        w.set_fullscreen(None);
    } else {
        w.set_fullscreen(Some(Fullscreen::Borderless(w.current_monitor())));
    }
}

/// The Settings card status line: "192.168.1.20:9138 · 2 clients".
fn remote_line(srv: &remote::Server) -> String {
    let ip = remote::local_ip().unwrap_or_else(|| "?".into());
    let n = srv.client_count();
    format!(
        "{ip}:{} · {n} client{}",
        srv.port,
        if n == 1 { "" } else { "s" }
    )
}

impl ApplicationHandler<AppEvent> for App {
    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: AppEvent) {
        match event {
            AppEvent::Midi(m) => self.midi_msg(event_loop, m),
            AppEvent::Remote(cmd) => self.remote_cmd(event_loop, cmd),
        }
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        // Hand a streaming Hue area back to the bridge (lights.rs's worker
        // dies with the process and would leave it "in use" for ~10 s).
        // Short timeouts: an unreachable bridge mustn't hold up quitting.
        hue::QUITTING.store(true, Ordering::Relaxed);
        if let Some(sh) = &self.shared {
            let bridge = {
                let s = lock(&sh.settings);
                (s.lights_on && s.hue_on).then(|| s.hue.clone())
            };
            if let Some(b) = bridge {
                hue::stop(&b);
            }
        }
        lights::restore_on_quit();
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.shared.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("Trippin")
            .with_inner_size(winit::dpi::LogicalSize::new(1280, 720))
            .with_window_icon(self.icon.clone());
        let window = Arc::new(event_loop.create_window(attrs).expect("create window"));
        if self.start_fullscreen {
            toggle_fullscreen(&window);
        }
        let r = match pollster::block_on(Renderer::new(
            window.clone(),
            self.low_power,
            self.render_scale,
            self.vsync,
        )) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("renderer init failed: {e:#}");
                event_loop.exit();
                return;
            }
        };
        println!("Scenes: {}", r.scene_names().join(", "));
        if let Some(name) = &self.start_scene {
            match config::scene_pos(&r.scene_names(), name) {
                Some(i) => {
                    self.director.as_mut().unwrap().cut_to(i);
                    self.settings.mode = Mode::Manual;
                }
                None => eprintln!("no scene named {name:?}"),
            }
        }

        self.gpu = Some(r.gpu());
        let np_cfg = Arc::new(Mutex::new(nowplaying::NpConfig {
            source: self.settings.np_source,
            delay_s: self.settings.np_delay_s,
            file: self.settings.np_file.clone(),
        }));
        let np_remote: nowplaying::RemoteNp = Default::default();
        let np = nowplaying::start(
            np_cfg.clone(),
            config::data_dir().join("nowplaying.txt"),
            np_remote.clone(),
        );
        let art_online = Arc::new(AtomicBool::new(self.settings.np_art_online));
        let art = albumart::start(np.clone(), art_online.clone(), config::data_dir().join("artcache"));
        let shared = Arc::new(Shared {
            np,
            np_cfg,
            art,
            art_online,
            glide: Mutex::new(None),
            np_remote,
            np_replay: AtomicBool::new(false),
            rec_clip: AtomicBool::new(false),
            rec_set: AtomicBool::new(false),
            settings: Mutex::new(self.settings.clone()),
            show_baseline: Mutex::new(None),
            status: Mutex::new(Status::default()),
            timeline: timeline::TimelineState::new(),
            env: self.env.clone(),
            dirty: AtomicBool::new(false),
            quit: AtomicBool::new(false),
            scene_names: r.scene_names(),
            scene_heavy: r.scene_heavy(),
            heavy_ok: r.heavy_ok(),
            clip_names: self
                .dancer
                .as_ref()
                .map(|d| d.clip_names())
                .unwrap_or_default(),
            scene_titles: Arc::new(r.scene_titles()),
            clip_titles: Arc::new(
                self.dancer
                    .as_ref()
                    .map(|d| d.clip_titles())
                    .unwrap_or_default(),
            ),
            perf: Mutex::new(perf::Report::load()),
            thumbs: Mutex::new(std::collections::HashMap::new()),
            midi_status: Mutex::new((false, "off".into())),
            remote_status: Mutex::new((false, "off".into())),
            looks: Mutex::new(looks::load_all(&looks::looks_dir())),
            look_notice: Mutex::new(None),
        });
        self.shared = Some(shared.clone());
        let (tx, rx) = mpsc::channel();
        self.render_tx = Some(tx);
        let audio = self.audio.take().unwrap();
        let dir = self.director.take().unwrap();
        let dancer = self.dancer.take().unwrap();
        let audio_cfg = self.audio_cfg.clone();
        let sh = shared.clone();
        std::thread::Builder::new()
            .name("render".into())
            .spawn(move || {
                // A render panic must not leave a zombie: dead visuals with a
                // live UI is the worst failure mode mid-set. Log it (the panic
                // hook prints details) and tell the event loop to exit.
                if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    render_loop(r, dir, dancer, audio, audio_cfg, sh.clone(), rx)
                }))
                .is_err()
                {
                    sh.quit.store(true, Ordering::Relaxed);
                }
            })
            .expect("spawn render thread");

        self.window = Some(window);
        if let Ok(v) = std::env::var("TRIPPIN_TEXT_TEST") {
            // "WORDS|fx|style|size|pos", the tail optional.
            let mut it = v.split('|');
            let w = it.next().unwrap_or("");
            let fx = it.next().unwrap_or("none");
            let style = it.next().unwrap_or("chrome");
            let size: f32 = it.next().and_then(|x| x.parse().ok()).unwrap_or(1.6);
            let pos = it.next().unwrap_or("center");
            let spec: text::TextSpec = serde_json::from_value(serde_json::json!({
                "text": w, "style": style, "anim": "zoom", "fx": fx, "size": size, "pos": pos
            }))
            .unwrap();
            self.send(Msg::FireCue(timeline::CueKind::Text(spec)));
        }
        // Dev aid: inject MIDI messages ~3 s after startup, as a controller
        // would send them: hex bytes, messages split by ';', a bare number
        // pauses that many ms, e.g. TRIPPIN_MIDI_TEST='b0 15 7f;500;c0 02'.
        if let Ok(v) = std::env::var("TRIPPIN_MIDI_TEST") {
            let proxy = self.midi_proxy.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(3));
                for part in v.split(';').map(str::trim) {
                    if let Ok(ms) = part.parse::<u64>() {
                        std::thread::sleep(std::time::Duration::from_millis(ms));
                        continue;
                    }
                    let bytes: Vec<u8> = part.split_whitespace().filter_map(|b| u8::from_str_radix(b, 16).ok()).collect();
                    match midimap::Msg::parse(&bytes) {
                        Some(m) => {
                            let _ = proxy.send_event(AppEvent::Midi(m));
                        }
                        None => eprintln!("TRIPPIN_MIDI_TEST: can't read {part:?}"),
                    }
                    std::thread::sleep(std::time::Duration::from_millis(80));
                }
            });
        }
        // Dev aid: fire any cue ~3 s after startup (once the render loop has
        // settled), e.g. TRIPPIN_CUE_TEST='{"Strobe":true}'.
        if let Ok(v) = std::env::var("TRIPPIN_CUE_TEST") {
            match (serde_json::from_str::<timeline::CueKind>(&v), self.render_tx.clone()) {
                (Ok(k), Some(tx)) => {
                    std::thread::spawn(move || {
                        std::thread::sleep(std::time::Duration::from_secs(3));
                        let _ = tx.send(Msg::FireCue(k));
                    });
                }
                (Err(e), _) => eprintln!("TRIPPIN_CUE_TEST: {e}"),
                _ => {}
            }
        }
        if let Some(p) = self.start_song.take() {
            if p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("json"))
            {
                self.send(Msg::LoadTimeline(p));
            } else {
                self.send(Msg::LoadSong(p, true));
            }
        }
        if self.settings.show_panel && !self.no_panel {
            self.open_panel(event_loop);
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if let WindowEvent::ModifiersChanged(m) = &event {
            self.mods = m.state();
        }
        let is_editor = self.editor.as_ref().is_some_and(|e| e.window.id() == id);
        if is_editor {
            match &event {
                WindowEvent::CloseRequested => {
                    if let Some(e) = &self.editor {
                        e.window.set_visible(false);
                    }
                    if let Some(w) = &self.window {
                        w.focus_window();
                    }
                    if let Some(sh) = &self.shared {
                        // Exiting the editor ends the show. A hidden player
                        // would keep the audio engine swapped (features
                        // frozen → every scene looks stuck), borrowed show
                        // state would stay latched, and preview text never
                        // fades on its own. Stop is cheap even while Stopped —
                        // it also restores state a plain scrub borrowed.
                        lock(&sh.timeline).autosync = false;
                        self.send(Msg::Transport(SongCtl::Stop));
                    }
                    self.send(Msg::FadeText);
                    return;
                }
                WindowEvent::RedrawRequested => {
                    self.draw_editor(event_loop);
                    return;
                }
                WindowEvent::DroppedFile(path) => {
                    if song::is_audio_file(path) {
                        self.send(Msg::LoadSong(path.clone(), false));
                    } else if path.extension().and_then(|e| e.to_str()) == Some("json") {
                        self.send(Msg::LoadTimeline(path.clone()));
                    }
                }
                WindowEvent::KeyboardInput { event, .. } => {
                    if event.state == ElementState::Pressed && !event.repeat {
                        let typing = self.editor.as_ref().is_some_and(|e| e.wants_keyboard());
                        // Ctrl/Cmd combos belong to the editor — its
                        // copy/paste keys and a focused field's own editing.
                        // The hotkey map keys on the letter alone, so Ctrl+C
                        // would otherwise fire C's binding (next routine).
                        let ctrl_char = matches!(event.logical_key, Key::Character(_))
                            && (self.mods.control_key()
                                || (cfg!(target_os = "macos") && self.mods.super_key()));
                        // Text-producing keys plus the editing keys belong to a
                        // focused field; arrows stay global (scene next/prev).
                        let text_like = matches!(event.logical_key, Key::Character(_))
                            || matches!(
                                event.logical_key,
                                Key::Named(
                                    winit::keyboard::NamedKey::Space
                                        | winit::keyboard::NamedKey::Backspace
                                        | winit::keyboard::NamedKey::Delete
                                        | winit::keyboard::NamedKey::Home
                                        | winit::keyboard::NamedKey::End
                                        | winit::keyboard::NamedKey::Tab
                                )
                            );
                        let clear_selection = matches!(event.logical_key, Key::Named(winit::keyboard::NamedKey::Escape))
                            && self.editor.as_ref().is_some_and(|ed| ed.has_selection());
                        if (typing && text_like) || ctrl_char || clear_selection {
                            // The queued op and the Copy/Cut/Paste event
                            // egui-winit generates for the same press merge
                            // into one action in the editor's run_ui.
                            if ctrl_char
                                && !typing
                                && let Some(ed) = self.editor.as_mut()
                                && let winit::keyboard::PhysicalKey::Code(code) =
                                    event.physical_key
                            {
                                let op = match code {
                                    winit::keyboard::KeyCode::KeyC => 'c',
                                    winit::keyboard::KeyCode::KeyX => 'x',
                                    winit::keyboard::KeyCode::KeyV => 'v',
                                    _ => '\0',
                                };
                                if op != '\0' {
                                    ed.queue_edit(op);
                                }
                            }
                            // fall through to egui
                        } else if matches!(
                            event.logical_key,
                            Key::Named(winit::keyboard::NamedKey::Space)
                        ) {
                            // Space is the transport key in a timeline
                            // editor — its default MarkDownbeat binding
                            // would otherwise win over play/pause.
                            self.send(Msg::Transport(SongCtl::Toggle));
                            return;
                        } else {
                            let key = event.logical_key.clone();
                            // Bound keys fire their action; unbound ones
                            // (Delete, …) fall through to the editor UI.
                            if self.key(event_loop, &key) {
                                return;
                            }
                        }
                    }
                }
                _ => {}
            }
            if let Some(e) = self.editor.as_mut() {
                e.on_event(&event);
            }
            return;
        }
        let is_panel = self.panel.as_ref().is_some_and(|p| p.window.id() == id);
        if is_panel {
            match &event {
                WindowEvent::CloseRequested => {
                    // Hide rather than destroy — reopening is then instant and
                    // can't fail partway through.
                    if let Some(p) = &mut self.panel {
                        p.window.set_visible(false);
                        p.midi_learn = None;
                    }
                    if let Some(w) = &self.window {
                        w.focus_window();
                    }
                    self.settings_mut().show_panel = false;
                    self.mark_dirty();
                    return;
                }
                WindowEvent::RedrawRequested => {
                    self.draw_panel(event_loop);
                    return;
                }
                WindowEvent::KeyboardInput { event, .. } => {
                    // Ignore autorepeat — a still-held key would re-fire the
                    // action (F1 opens the panel, focus moves to it, the next
                    // repeat instantly toggles it closed again).
                    if event.state == ElementState::Pressed && !event.repeat {
                        if matches!(event.logical_key, Key::Named(winit::keyboard::NamedKey::Escape))
                            && let Some(p)=self.panel.as_ref().filter(|p|p.window.fullscreen().is_some()) {
                            p.window.set_fullscreen(None);
                            return;
                        }
                        let rebinding = self.panel.as_ref().is_some_and(|p| p.rebinding.is_some());
                        let typing = self.panel.as_ref().is_some_and(|p| p.wants_keyboard());
                        // Only text-producing + editing keys belong to a
                        // focused text field; function/arrow keys stay global
                        // hotkeys, so F1 toggles even while typing in the
                        // scene filter. Space counts as text too — names
                        // need it — and Enter submits a field (Save look).
                        let text_like = matches!(event.logical_key, Key::Character(_))
                            || matches!(
                                event.logical_key,
                                Key::Named(
                                    winit::keyboard::NamedKey::Space
                                        | winit::keyboard::NamedKey::Enter
                                        | winit::keyboard::NamedKey::Backspace
                                        | winit::keyboard::NamedKey::Delete
                                        | winit::keyboard::NamedKey::Home
                                        | winit::keyboard::NamedKey::End
                                        | winit::keyboard::NamedKey::Tab
                                )
                            );
                        if rebinding || !(typing && text_like) {
                            let key = event.logical_key.clone();
                            self.key(event_loop, &key);
                            return;
                        }
                    } else if event.state == ElementState::Released {
                        // Ends a hold action (Echo / Burst while held);
                        // harmless for every other key.
                        let key = event.logical_key.clone();
                        self.key_release(&key);
                    }
                }
                _ => {}
            }
            if let Some(p) = self.panel.as_mut() {
                p.on_event(&event);
            }
            return;
        }
        match event {
            WindowEvent::CloseRequested => {
                if let Some(sh) = &self.shared {
                    sh.quit.store(true, Ordering::Relaxed);
                }
                event_loop.exit();
            }
            WindowEvent::Resized(size) => self.send(Msg::Resize(size.width, size.height)),
            WindowEvent::DroppedFile(path) => {
                // Drop an audio file or a timeline .json anywhere on the
                // visuals to load it.
                if song::is_audio_file(&path) {
                    self.send(Msg::LoadSong(path, false));
                } else if path.extension().and_then(|e| e.to_str()) == Some("json") {
                    self.send(Msg::LoadTimeline(path));
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed && !event.repeat {
                    self.key(event_loop, &event.logical_key);
                } else if event.state == ElementState::Released {
                    self.key_release(&event.logical_key);
                }
            }
            // The render thread draws continuously; nothing to do here.
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // If the render thread died, don't sit here ignoring input — exit.
        if self
            .shared
            .as_ref()
            .is_some_and(|sh| sh.quit.load(Ordering::Relaxed))
        {
            event_loop.exit();
            return;
        }
        // Title refresh — Win32 window calls stay on the thread that owns the
        // window; the render thread only writes status.
        if self.last_title.elapsed() > Duration::from_millis(500) {
            self.last_title = Instant::now();
            if let (Some(w), Some(sh)) = (&self.window, &self.shared) {
                let st = lock(&sh.status);
                let name = sh
                    .scene_names
                    .get(st.scene)
                    .map(String::as_str)
                    .unwrap_or("?");
                let mode = lock(&sh.settings).mode;
                w.set_title(&format!("Trippin — {name} — {:.1} BPM — {mode:?}", st.bpm));
            }
        }
        // The visuals render on their own thread; the panel needs ~10 fps,
        // the editor ~30 fps so its playhead and meters move smoothly.
        if let Some(p) = &self.panel {
            if p.window.is_visible() != Some(false)
                && self.last_panel_draw.elapsed() > Duration::from_millis(100)
            {
                self.last_panel_draw = Instant::now();
                p.window.request_redraw();
            }
        }
        if let Some(e) = &self.editor {
            if e.window.is_visible() != Some(false)
                && self.last_editor_draw.elapsed() > Duration::from_millis(33)
            {
                self.last_editor_draw = Instant::now();
                e.window.request_redraw();
            }
        }
        // MIDI input: (re)connect when the chosen port changes. WinMM gives
        // no unplug callback, so every few seconds the port list is scanned —
        // a vanished port means a dead connection; drop it and the retry
        // below picks the device back up the moment it's plugged in again.
        if let Some(sh) = &self.shared {
            let want = lock(&sh.settings).midi_in.clone();
            if self.midi_scan.elapsed() > Duration::from_secs(3) {
                self.midi_scan = Instant::now();
                if self.midi.is_some() && !midi::ports().iter().any(|p| *p == want) {
                    self.midi = None;
                }
            }
            let have = self.midi.as_ref().map(|m| m.name.as_str()).unwrap_or("");
            if want != have && (want.is_empty() || self.midi_retry.elapsed() > Duration::from_secs(3))
            {
                // Drop the old connection before opening a new one — a port
                // can't be held twice.
                self.midi = None;
                self.midi_retry = Instant::now();
                let status = if want.is_empty() {
                    (false, "off".to_string())
                } else {
                    let proxy = self.midi_proxy.clone();
                    match midi::connect(&want, move |m| {
                        let _ = proxy.send_event(AppEvent::Midi(m));
                    }) {
                        Ok(m) => {
                            let status = (true, m.name.clone());
                            self.midi = Some(m);
                            status
                        }
                        Err(e) => (false, format!("{want}: {e:#}")),
                    }
                };
                *lock(&sh.midi_status) = status;
            }
        }
        // LAN remote + OSC: (re)start when the toggles/ports/PIN change —
        // same lifecycle shape as MIDI above, retries throttled on a busy
        // port.
        if let Some(sh) = &self.shared {
            let (want_on, want_port, want_pin, want_osc, want_osc_port) = {
                let s = lock(&sh.settings);
                (
                    s.remote_on,
                    s.remote_port,
                    s.remote_pin.clone(),
                    s.osc_on,
                    s.osc_port,
                )
            };
            let want = want_on.then_some((want_port, want_pin));
            let have = self.remote.as_ref().map(|r| (r.port, r.pin.clone()));
            if want != have
                && (want.is_none() || self.remote_retry.elapsed() > Duration::from_secs(2))
            {
                self.remote_retry = Instant::now();
                self.remote = None;
                let status = match want.and_then(|(port, pin)| {
                    self.remote_hooks()
                        .map(|h| (port, remote::Server::start(port, &pin, h)))
                }) {
                    Some((_, Ok(srv))) => {
                        let line = remote_line(&srv);
                        self.remote = Some(srv);
                        self.remote_clients = 0;
                        (true, line)
                    }
                    Some((port, Err(e))) => (false, format!("port {port}: {e:#}")),
                    None => (false, "off".into()),
                };
                *lock(&sh.remote_status) = status;
            }
            // Refresh the status line when the client count moves.
            if let Some(srv) = &self.remote {
                let n = srv.client_count();
                if n != self.remote_clients {
                    self.remote_clients = n;
                    *lock(&sh.remote_status) = (true, remote_line(srv));
                }
            }
            // OSC: keyed on (on, port). Shares the remote command path —
            // OSC presses act exactly like remote-app presses.
            let want_osc_p = want_osc.then_some(want_osc_port);
            let have_osc = self.osc.as_ref().map(|o| o.port);
            if want_osc_p != have_osc
                && (want_osc_p.is_none()
                    || self.remote_retry.elapsed() > Duration::from_secs(2))
            {
                self.osc = None;
                if let Some(port) = want_osc_p {
                    let proxy = self.midi_proxy.clone();
                    self.osc = osc::Osc::start(port, move |c| {
                        let _ = proxy.send_event(AppEvent::Remote(c));
                    })
                    .map_err(|e| eprintln!("OSC listener: {e:#}"))
                    .ok();
                }
            }
        }
        // Settings changed on the render thread also need flushing to disk.
        if let Some(sh) = &self.shared {
            if sh.dirty.load(Ordering::Relaxed) && self.dirty_since.is_none() {
                self.dirty_since = Some(Instant::now());
            }
        }
        // Fullscreen visuals get no pointer; the panel/editor keep theirs
        // (cursor visibility is per hovered window).
        let fs = self
            .window
            .as_ref()
            .is_some_and(|w| w.fullscreen().is_some());
        FULLSCREEN.store(fs, Ordering::Relaxed);
        if fs != self.cursor_hidden {
            self.cursor_hidden = fs;
            if let Some(w) = &self.window {
                w.set_cursor_visible(!fs);
            }
        }
        if let Some(t) = self.dirty_since {
            if t.elapsed() > Duration::from_secs(1) {
                self.dirty_since = None;
                if !self.no_save {
                    if let Some(sh) = &self.shared {
                        let mut s = lock(&sh.settings).clone();
                        if let Some(b) = lock(&sh.show_baseline).as_ref() {
                            b.restore_into(&mut s);
                        }
                        s.save();
                    }
                }
                if let Some(sh) = &self.shared {
                    sh.dirty.store(false, Ordering::Relaxed);
                }
            }
        }
    }
}

fn arg_value<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    args.iter()
        .position(|a| a == flag)
        .and_then(|i| args.get(i + 1))
        .map(String::as_str)
}

/// Window/taskbar icon, decoded once from the PNG embedded in the exe.
fn load_icon() -> Option<Icon> {
    let img = image::load_from_memory(include_bytes!("../logo.png"))
        .ok()?
        .into_rgba8();
    let (w, h) = img.dimensions();
    Icon::from_rgba(img.into_raw(), w, h).ok()
}

/// Validate every shader with naga and exit — no window or GPU needed.
fn check_shaders() -> Result<()> {
    let dir = render::find_shader_dir()?;
    let common = std::fs::read_to_string(dir.join("common.wgsl"))?;
    let mut paths = packs::scene_files_all(&dir);
    paths.push(dir.join("present.wgsl"));
    paths.push(dir.join("dancer.wgsl"));
    paths.push(dir.join("text.wgsl"));
    paths.push(dir.join("overlay.wgsl"));
    paths.push(dir.join("accent.wgsl"));
    paths.push(dir.join("echo.wgsl"));
    paths.push(dir.join("trans.wgsl"));
    paths.push(dir.join("lens.wgsl"));
    paths.extend(render::accent_files(&dir));
    // Native 3D show shaders stand alone (no common.wgsl).
    let mut native: Vec<_> = std::fs::read_dir(dir.join("native3d"))
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "wgsl")).collect())
        .unwrap_or_default();
    native.sort();
    let n_scenes = paths.len();
    paths.extend(native);
    let mut bad = 0;
    for (i, p) in paths.iter().enumerate() {
        let body = std::fs::read_to_string(p)?;
        let src = if i < n_scenes { sim::scene_src(&common, &body) } else { body };
        let name = p.file_name().unwrap().to_string_lossy();
        let valid = wgpu::naga::front::wgsl::parse_str(&src)
            .map_err(|e| e.emit_to_string(&src))
            .and_then(|m| {
                wgpu::naga::valid::Validator::new(
                    wgpu::naga::valid::ValidationFlags::all(),
                    wgpu::naga::valid::Capabilities::all(),
                )
                .validate(&m)
                .map_err(|e| e.emit_to_string(&src))
            });
        match valid {
            Ok(_) => println!("ok   {name}"),
            Err(e) => {
                bad += 1;
                eprintln!("FAIL {name}:\n{e}");
            }
        }
    }
    if bad > 0 {
        anyhow::bail!("{bad} shader(s) failed validation");
    }
    println!("All shaders valid.");
    Ok(())
}

/// `trippin --ai-build track.mp3`: analyse + ask the configured provider for
/// a block plan, expand it, and print every cue. The editor equivalent of
/// "Build cues" without opening a window.
fn ai_build(path: &std::path::Path) -> Result<()> {
    // Lyrics by ear as in the app (it sets this each frame from settings):
    // without it the CLI placed sung text by the vocal curve alone.
    whisper::set_enabled(Settings::load().lyrics_by_ear || std::env::var_os("TRIPPIN_WHISPER").is_some());
    // A saved timeline carries the editor's phrase corrections, lyric
    // offset and dancer switch. Build a separate review copy when replaying.
    let mut doc = if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")) {
        let mut doc = timeline::Timeline::load(path)?;
        doc.name.push_str(" - AI review");
        doc
    } else {
        let song = song::load(path)?;
        let mut doc = timeline::Timeline::default();
        doc.name = song.name.clone();
        doc.clips.push(timeline::Clip::from_song(&song, 0.0));
        doc
    };
    let scenes = packs::scene_names(&render::find_shader_dir()?);
    let routines: Vec<String> = dancer::find_dancer_dir()
        .map(|d| dancer::list_clips(&d).into_iter().map(|c| c.name).collect())
        .unwrap_or_default();
    let mut conf = ai::AiConf::from_settings(&Settings::load());
    conf.dancers = doc.dancers;
    for clip in &doc.clips {
        println!("{} ({}) — {} at {:.1} BPM, {:.0} beats", conf.provider.label(),
            conf.model, clip.name, clip.bpm, clip.beat_at(clip.duration_s));
    }
    let ai::ShowBuild { cues, note, grids, phrases } = ai::build_show(&doc.clips, &scenes, &routines, &conf)?;
    println!("{note}");
    for cue in &cues {
        println!("  {:>6.1} bt  clip {}  {:?}", cue.beat, cue.clip, cue.kind);
    }
    // TRIPPIN_AI_OUT=<dir>: save it as a show there too (open it with
    // `--song <dir>/<name>.json`), on the re-detected grid the cues use.
    if let Some(dir) = std::env::var_os("TRIPPIN_AI_OUT") {
        for (i, bpm, fb, map) in grids {
            let clip = &mut doc.clips[i];
            clip.bpm = bpm;
            clip.first_beat = fb;
            clip.beat_times = map;
        }
        for (i, marks) in phrases {
            doc.clips[i].phrases = marks;
        }
        doc.cues = cues;
        doc.sort_cues();
        println!("saved {}", doc.save(std::path::Path::new(&dir))?.display());
    }
    Ok(())
}

/// The native show that spells timeline text on its own sign.
const NEON_SIGN_SCENE: &str = ai::NEON_SIGN;
/// Seconds the sign keeps words after their cue ends (gaps between sung words).
const SIGN_GRACE_S: f32 = 1.5;

fn main() -> Result<()> {
    // Panics on the render thread must be visible — a silent death leaves the
    // app looking alive while ignoring every command.
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        eprintln!("panic on thread {:?}: {info}", thread.name());
        hook(info);
    }));
    // Beat This! inference (rten) defaults to every physical core; two keep
    // the live downbeat check (~0.8 s per 5 s window) clear of the render
    // and audio threads. Beyond 4 threads it barely speeds up anyway.
    if std::env::var_os("RTEN_NUM_THREADS").is_none() {
        // SAFETY: first thing in main, before any other thread exists.
        unsafe { std::env::set_var("RTEN_NUM_THREADS", "2") };
    }
    let args: Vec<String> = std::env::args().collect();
    // The packs folder first: snaps, --check-shaders and --list-packs list
    // pack scenes too.
    packs::set_root(&Settings::load().packs_dir);
    if args.iter().any(|a| a == "--list-devices") {
        return audio::list_devices();
    }
    // `--seg-test <image> <out.png>`: the camera cut-out on a still: prints
    // the model's input/output and the time per frame, writes the mask
    // beside the image (person white).
    // `--ear <audio> [out.json]`: listen to a song in-process (Demucs +
    // Whisper), as lyrics by ear does. `--ear-vocals <audio> <out.f32>`
    // writes the separated mono vocal (raw f32 LE at 44.1 kHz) to check it
    // against demucs.
    if let Some(i) = args.iter().position(|a| a == "--ear") {
        let inp = std::path::PathBuf::from(anyhow::Context::context(args.get(i + 1), "--ear <audio> [out.json]")?);
        let (demucs, model) = ear::ensure_models(|p| eprint!("\rdownloading {:5.1}%", p * 100.0))?;
        let ear = ear::listen(&inp, &demucs, &model, |p| eprint!("\r{:5.1}%", p * 100.0))?;
        eprintln!();
        for w in &ear.words {
            println!("{:8.2} {:8.2} {:.2} {}", w.t0, w.t1, w.p, w.text);
        }
        if let Some(out) = args.get(i + 2) {
            std::fs::write(out, serde_json::to_vec(&ear)?)?;
        }
        return Ok(());
    }
    if let Some(i) = args.iter().position(|a| a == "--ear-vocals") {
        let usage = "--ear-vocals <audio> <out.f32>";
        let (inp, out) = (anyhow::Context::context(args.get(i + 1), usage)?, anyhow::Context::context(args.get(i + 2), usage)?);
        let (x, sr) = song::decode_stereo(std::path::Path::new(inp))?;
        let x = [ear::resample(&x[0], sr, separate::SR), ear::resample(&x[1], sr, separate::SR)];
        let model = anyhow::Context::context(separate::model_path(), "no vocal model (TRIPPIN_DEMUCS)")?;
        let t = std::time::Instant::now();
        let v = separate::Separator::load(&model)?.vocals(&x, |p| eprint!("\r{:5.1}%", p * 100.0))?;
        eprintln!("\nseparated in {:.1} s", t.elapsed().as_secs_f64());
        let bytes: Vec<u8> = (0..v[0].len()).flat_map(|i| (0.5 * (v[0][i] + v[1][i])).to_le_bytes()).collect();
        std::fs::write(out, bytes)?;
        return Ok(());
    }
    if let Some(i) = args.iter().position(|a| a == "--seg-test") {
        let (inp, out) = (anyhow::Context::context(args.get(i + 1), "--seg-test <image> <out.png>")?, anyhow::Context::context(args.get(i + 2), "--seg-test <image> <out.png>")?);
        // `--seg-selfie` checks the bundled fallback model instead of MODNet.
        let mut seg = if args.iter().any(|a| a == "--seg-selfie") {
            segment::Segmenter::selfie()?
        } else {
            segment::Segmenter::modnet()?
        };
        println!("{}", seg.describe());
        let img = image::open(inp)?.to_rgba8();
        let (w, h) = (img.width() as usize, img.height() as usize);
        let (sw, sh) = seg.size();
        let rgb = segment::downscale_rgb(img.as_raw(), w, h, sw, sh);
        let _ = seg.run(&rgb)?;
        let t0 = std::time::Instant::now();
        let mut m = seg.run(&rgb)?;
        for _ in 0..9 {
            m = seg.run(&rgb)?;
        }
        println!("{:.1} ms a frame", t0.elapsed().as_secs_f64() * 1000.0 / 10.0);
        let mut px = img.into_raw();
        segment::mask_into_alpha(&m, &mut px, w, h);
        let mask: Vec<u8> = px.chunks(4).map(|p| p[3]).collect();
        anyhow::Context::context(image::GrayImage::from_raw(w as u32, h as u32, mask), "mask")?.save(out)?;
        println!("mask -> {out}");
        return Ok(());
    }
    // `--list-cameras`: the webcams (names for Settings > Camera). Lists
    // them only; no camera is opened.
    if args.iter().any(|a| a == "--list-cameras") {
        camera::refresh_names();
        for _ in 0..50 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            if !camera::names().is_empty() {
                break;
            }
        }
        let n = camera::names();
        if n.is_empty() {
            println!("no cameras found");
        }
        for c in n {
            println!("{c}");
        }
        return Ok(());
    }
    // `--probe-camera [name]` opens a camera (default: the first found) for
    // ~6 s (after up to 30 s for permission) and counts the frames that arrive.
    // Opens the camera: ask first.
    if let Some(i) = args.iter().position(|a| a == "--probe-camera") {
        let name = match args.get(i + 1).filter(|a| !a.starts_with("--")) {
            Some(n) => n.clone(),
            None => {
                camera::refresh_names();
                for _ in 0..50 {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                    if !camera::names().is_empty() {
                        break;
                    }
                }
                camera::names().first().cloned().unwrap_or_default()
            }
        };
        if name.is_empty() {
            anyhow::bail!("no cameras found");
        }
        let cap = camera::Capture::start();
        cap.set(&name);
        // Up to 30 s for the first frame (a permission prompt may be up),
        // then count for 6 s.
        let wait = std::time::Instant::now();
        while !camera::LIVE.load(std::sync::atomic::Ordering::Relaxed)
            && wait.elapsed() < std::time::Duration::from_secs(30)
        {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        if camera::refused() {
            println!("camera access refused (System Settings > Privacy & Security > Camera)");
        }
        let (mut seen, mut frames) = (0u64, 0u32);
        let t0 = std::time::Instant::now();
        while t0.elapsed() < std::time::Duration::from_secs(6) {
            if let Some((s, _)) = cap.newer(seen) {
                seen = s;
                frames += 1;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        cap.set("");
        println!("camera {name:?}: {frames} frames in 6 s");
        if frames == 0 {
            anyhow::bail!("no frames");
        }
        return Ok(());
    }
    // `--probe-audio [name]` captures ~6 s on a device (or the default tap)
    // and prints the analysed level — verifies a source carries signal
    // without opening the window.
    if args.iter().any(|a| a == "--probe-audio") {
        let name = arg_value(&args, "--probe-audio").filter(|s| !s.is_empty());
        let eng = AudioEngine::start(name, false, None)?;
        println!("Listening on {} …", eng.device_name);
        let mut peak = [0f32; 4];
        let mut silent = true;
        let end = Instant::now() + Duration::from_secs(6);
        while Instant::now() < end {
            std::thread::sleep(Duration::from_millis(200));
            let f = eng.features.lock().unwrap_or_else(|e| e.into_inner()).clone();
            for (i, v) in f.lvl4.iter().enumerate() {
                peak[i] = peak[i].max(*v);
            }
            silent &= f.silent;
        }
        let f = eng.features.lock().unwrap_or_else(|e| e.into_inner()).clone();
        println!(
            "signal: {}  peak bands [{:.2} {:.2} {:.2} {:.2}]  bpm {:.1}",
            if silent { "none (silent)" } else { "OK" },
            peak[0], peak[1], peak[2], peak[3], f.bpm,
        );
        return if silent {
            Err(anyhow::anyhow!("no signal on {}", eng.device_name))
        } else {
            Ok(())
        };
    }
    // `--record-audio <device|""> <secs> out.wav`: capture the analyser's
    // mono input to a WAV (replay it with `--beat-eval`).
    if let Some(i) = args.iter().position(|a| a == "--record-audio") {
        let (Some(dev), Some(secs), Some(out)) = (args.get(i + 1), args.get(i + 2), args.get(i + 3)) else {
            anyhow::bail!("usage: --record-audio <device|\"\"> <secs> out.wav");
        };
        let dev = Some(dev.as_str()).filter(|d| !d.is_empty());
        return AudioEngine::record(dev, secs.parse()?, std::path::Path::new(out));
    }
    // `--list-midi`: print MIDI input port names (what the Keys page lists).
    if args.iter().any(|a| a == "--list-midi") {
        let ports = midi::ports();
        if ports.is_empty() {
            println!("No MIDI inputs found.");
        }
        for p in ports {
            println!("{p}");
        }
        return Ok(());
    }
    // `--snap <scenes|all>` renders scenes headless to PNG and times them.
    if args.iter().any(|a| a == "--snap") {
        return snap::run(&args);
    }
    // `--nowplaying`: watch what each track source (Spotify, Serato, …) sees.
    #[cfg(windows)]
    if let Some(name) = arg_value(&args, "--spout-grab") {
        let (w, h, px) = spout::grab(name)?;
        let out = args.last().filter(|a| a.ends_with(".png")).cloned().unwrap_or("spout.png".into());
        image::save_buffer(&out, &px, w, h, image::ColorType::Rgba8)?;
        println!("{w}x{h} → {out}");
        return Ok(());
    }
    #[cfg(windows)]
    if args.iter().any(|a| a == "--spout-test") {
        return spout::test();
    }
    if args.iter().any(|a| a == "--nowplaying") {
        return nowplaying::monitor();
    }
    // `--dump-feed track.flac out.jsonl [palette]` exports offline analysis frames.
    if let Some(i) = args.iter().position(|a| a == "--dump-feed") {
        let (Some(track), Some(out)) = (args.get(i + 1), args.get(i + 2)) else {
            anyhow::bail!("usage: --dump-feed track.flac out.jsonl [palette]");
        };
        let pal = args.get(i + 3).filter(|p| !p.starts_with("--")).map(String::as_str).unwrap_or("sunset");
        return audio::dump_feed(std::path::Path::new(track), std::path::Path::new(out), pal);
    }
    // `--beat-eval rec.wav [from-to]`: score the live tracker against Beat
    // This! on a recording (see audio::beat_eval).
    // `--beat-eval-live <device|""> <secs> out.wav`: the same on live
    // capture, with the neural windows async as in the app.
    if let Some(i) = args.iter().position(|a| a == "--beat-eval-live") {
        let (Some(dev), Some(secs), Some(out)) = (args.get(i + 1), args.get(i + 2), args.get(i + 3)) else {
            anyhow::bail!("usage: --beat-eval-live <device|\"\"> <secs> out.wav");
        };
        let dev = Some(dev.as_str()).filter(|d| !d.is_empty());
        return audio::beat_eval_live(dev, secs.parse()?, std::path::Path::new(out));
    }
    if let Some(p) = arg_value(&args, "--beat-eval") {
        let span = args
            .iter()
            .skip_while(|a| *a != "--beat-eval")
            .nth(2)
            .and_then(|v| v.split_once('-'))
            .and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)));
        return audio::beat_eval(std::path::Path::new(&p), span);
    }
    if let Some(p) = arg_value(&args, "--groove-test") {
        return audio::groove_test(std::path::Path::new(&p));
    }
    if args.iter().any(|a| a == "--check-shaders") {
        return check_shaders();
    }
    // `--install-pack x.trippinpack`: install an effects pack (packs.rs),
    // as Settings > Add pack from file does; a catalog id (`night-city`)
    // downloads it, as the Install button does.
    if let Some(p) = arg_value(&args, "--install-pack") {
        let path = std::path::Path::new(&p);
        let name = if path.is_file() {
            packs::install_file(path)?
        } else {
            packs::install_catalog(&p, &|s| eprintln!("{s}"))?
        };
        println!("{name} installed in {}", packs::root().display());
        return Ok(());
    }
    // `--list-packs`: every pack found and the scenes it adds.
    if args.iter().any(|a| a == "--list-packs") {
        let dir = render::find_shader_dir()?;
        for p in packs::all() {
            let n = packs::scene_names(&dir).iter().filter(|s| packs::owner(s).is_some_and(|o| o.id == p.id)).count();
            println!(
                "{:<14} {:<12} v{:<4} {:>2} scenes  {}{}",
                p.id,
                p.name,
                p.version,
                n,
                p.dir.display(),
                p.problem.as_deref().map(|w| format!("  (not loaded: {w})")).unwrap_or_default()
            );
        }
        return Ok(());
    }
    // `--hue-test <ip> <user> <client key>`: stream 8 s to a Hue area.
    if let Some(i) = args.iter().position(|a| a == "--hue-test") {
        let get = |k: usize| args.get(i + k).cloned().unwrap_or_default();
        return hue::cli_test(&get(1), &get(2), &get(3));
    }
    if let Some(i) = args.iter().position(|a| a == "--hue-slow-test") {
        let get = |k: usize| args.get(i + k).cloned().unwrap_or_default();
        return hue::cli_slow_test(&get(1), &get(2), &get(3), &get(4), get(5).parse().unwrap_or(20.0));
    }
    // `--lights-demo <host> [seconds]`: a synthetic groove on one WLED strip.
    if let Some(h) = arg_value(&args, "--lights-demo") {
        let secs = args
            .iter()
            .position(|a| a == "--lights-demo")
            .and_then(|i| args.get(i + 2))
            .and_then(|v| v.parse().ok())
            .unwrap_or(12.0);
        return lights::demo(&h, secs);
    }
    // `--analyze track.mp3` prints the per-bar feature summary the AI show
    // builder sends to the model — the prompt-tuning / sanity-check path.
    if let Some(p) = arg_value(&args, "--analyze") {
        println!("{}", ai::analyze_file(std::path::Path::new(&p))?);
        return Ok(());
    }
    // `--ai-learn show.json`: save a hand-made timeline show as an example
    // the AI show builder learns from (teach.rs), and print what it saw.
    if let Some(p) = arg_value(&args, "--ai-learn") {
        let tl = timeline::Timeline::load(std::path::Path::new(&p))?;
        let path = teach::learn(&tl, Settings::load().lyrics_online)?;
        println!("{}", std::fs::read_to_string(&path)?);
        println!("saved {}", path.display());
        return Ok(());
    }
    // `--lyrics track.mp3`: find the track's lyrics (tags, then LRCLIB),
    // place them on the file and print the lines with their bars.
    // `--stutters track.mp3`: the stutter detector's per-beat score.
    if let Some(p) = arg_value(&args, "--stutters") {
        let song = song::load(std::path::Path::new(&p))?;
        let time_of = |b: f64| timeline::grid_time(song.bpm, song.first_beat, &song.beat_times, b);
        let beats = timeline::grid_beat(song.bpm, song.first_beat, &song.beat_times, song.duration);
        let c = ai::stutter_curve(&song, &time_of, beats);
        let mut v: Vec<f32> = c.iter().map(|x| x.1).filter(|&x| x > 0.0).collect();
        v.sort_by(|a, b| a.total_cmp(b));
        let med = v.get(v.len() / 2).copied().unwrap_or(0.0);
        let p90 = v.get(v.len() * 9 / 10).copied().unwrap_or(0.0);
        println!("median {med:.2} p90 {p90:.2}");
        for (b, sc, div) in &c {
            let t = time_of(*b);
            let bar = "#".repeat(((sc / med.max(1e-3) - 1.0).max(0.0) * 20.0) as usize);
            println!("{t:7.2}s beat {b:5.0} x{div:<2} {sc:5.2} {bar}");
        }
        return Ok(());
    }
    if let Some(p) = arg_value(&args, "--lyrics") {
        return lyrics_test(std::path::Path::new(&p));
    }
    // `--beats track.mp3`: compare the autocorrelation grid with Beat This!
    // (downloads the model on first use) and time the inference.
    if let Some(p) = arg_value(&args, "--beats") {
        return beats::beat_test(std::path::Path::new(&p));
    }
    // `--ai-build track.mp3` runs the whole pipeline end-to-end (analysis,
    // provider call, cue expansion) and prints the cue list — a preview of
    // what "Build cues" in the editor would generate.
    if let Some(p) = arg_value(&args, "--ai-build") {
        return ai_build(std::path::Path::new(&p));
    }
    // `--ndi-monitor [name]` lists discoverable NDI sources and counts frames
    // from the first match — checks the send path end-to-end with no NDI
    // Tools install needed.
    if args.iter().any(|a| a == "--ndi-monitor") {
        let name = arg_value(&args, "--ndi-monitor");
        return ndi::Ndi::load().and_then(|n| n.monitor(name.as_deref(), 12));
    }
    let cli_device = arg_value(&args, "--device");
    let mic = args.iter().any(|a| a == "--mic");
    let env = audio::EnvLog::new();

    let mut settings = Settings::load();
    if settings.update_check {
        update::check();
    }
    // Effects packs: the scene list is fixed for the run, so which packs
    // load is decided here, before anything lists scenes.
    packs::init(&settings.disabled_packs, &settings.packs_dir);
    packs::tidy();
    // Neural beat tracking: fetch the model in the background on first run.
    beats::set_enabled(settings.beat_model);
    if settings.beat_model {
        beats::ensure_models();
    }
    // Audio source: --device/--mic win for this run; otherwise the saved
    // panel choice ("" = the platform default tap).
    let device: Option<String> = cli_device.map(str::to_string).or_else(|| {
        (!mic && !settings.audio_in.is_empty()).then(|| settings.audio_in.clone())
    });
    let audio = match AudioEngine::start(device.as_deref(), mic, Some(env.clone())) {
        Ok(a) => a,
        // A saved device that's gone (controller unplugged) falls back to
        // the default tap rather than blocking startup.
        Err(e) if cli_device.is_none() && device.is_some() => {
            eprintln!("saved audio input {device:?} unavailable: {e:#} — using the default");
            AudioEngine::start(None, mic, Some(env.clone()))?
        }
        Err(e) => return Err(e),
    };
    println!("Audio: {}", audio.device_name);
    let start_song = arg_value(&args, "--song").map(std::path::PathBuf::from);

    let mut no_save = false;
    if args.iter().any(|a| a == "--no-dancer") {
        settings.dancer_enabled = false;
        no_save = true;
    }
    if let Some(i) = args.iter().position(|a| a == "--dancer") {
        settings.dancer_enabled = true;
        if let Some(style) = args
            .get(i + 1)
            .and_then(|s| dancer::STYLES.iter().position(|n| n == s))
        {
            settings.dancer_style = Some(style);
        }
        no_save = true;
    }
    if args.iter().any(|a| a == "--canon") {
        settings.canon = Tristate::On;
        no_save = true;
    }
    let start_scene = arg_value(&args, "--scene").map(str::to_string);
    if start_scene.is_some() {
        no_save = true;
    }
    if no_save {
        println!("Command-line overrides active: settings won't be saved this run.");
    }

    let mut dancer = DancerLayer::new();
    if dancer.clips.is_empty() {
        println!("Dancers: none found (run tools/build_dancer_library.py)");
    } else {
        let first = dancer
            .clips
            .iter()
            .position(|c| !dancer::unticked(&c.name, &settings.disabled_clips))
            .unwrap_or(0);
        dancer.request(first);
    }

    let event_loop = EventLoop::<AppEvent>::with_user_event().build()?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let midi_proxy = event_loop.create_proxy();
    let mut app = App {
        audio: Some(audio),
        window: None,
        gpu: None,
        panel: None,
        editor: None,
        mods: winit::keyboard::ModifiersState::empty(),
        director: Some(Director::new()),
        dancer: Some(dancer),
        settings,
        shared: None,
        render_tx: None,
        audio_cfg: (device, mic),
        start_song,
        env,
        dirty_since: None,
        no_save,
        start_fullscreen: args.iter().any(|a| a == "--fullscreen"),
        start_scene,
        no_panel: args.iter().any(|a| a == "--no-panel"),
        low_power: arg_value(&args, "--gpu") == Some("low"),
        render_scale: arg_value(&args, "--scale").and_then(|s| s.parse().ok()),
        vsync: args.iter().any(|a| a == "--vsync"),
        last_panel_draw: Instant::now(),
        last_editor_draw: Instant::now(),
        last_title: Instant::now(),
        last_panel_toggle: Instant::now() - Duration::from_secs(1),
        icon: load_icon(),
        cursor_hidden: false,
        midi_proxy,
        midi: None,
        // Backdated so a configured device connects immediately at startup
        // rather than after one retry interval.
        midi_retry: Instant::now()
            .checked_sub(Duration::from_secs(4))
            .unwrap_or_else(Instant::now),
        midi_scan: Instant::now(),
        midi_router: midimap::Router::default(),
        remote: None,
        osc: None,
        // Backdated like midi_retry so a saved `remote_on` starts the
        // server immediately at launch.
        remote_retry: Instant::now()
            .checked_sub(Duration::from_secs(4))
            .unwrap_or_else(Instant::now),
        remote_clients: 0,
    };
    event_loop.run_app(&mut app)?;
    Ok(())
}

fn record_palette(id: &str) -> String {
    if id.starts_with("art#") {
        palettes::ART.into()
    } else {
        id.into()
    }
}

/// The on-air scene's controls for the remote (`state.scene_controls`), in
/// the order `SetKey::SceneCtl` indexes them: a camera scene's own, else the
/// rotoscope look (the camera_roto scene or a rotoscoped camera layer), else
/// the native show's. The remote sends `scene_ctl:<k>` as 0..1 of the range.
fn remote_scene_controls(s: &config::Settings, on_air: &str) -> (String, Vec<serde_json::Value>) {
    let row = |label: &str, min: f32, max: f32, value: f32, whole: bool| {
        serde_json::json!({ "label": label, "min": min, "max": max, "value": value, "whole": whole })
    };
    let cam = camera::scene_params(on_air);
    if !cam.is_empty() {
        let rows = cam
            .iter()
            .map(|p| row(p.label, p.min, p.max, camera::param_value(&s.show_params, on_air, p), p.whole))
            .collect();
        return (config::titleize(on_air), rows);
    }
    if on_air == "camera_roto" || (s.camera_roto && s.camera_layer != config::CamLayer::Off) {
        let rows = vec![
            row("Amount", 0.0, 1.0, s.roto_amt, false),
            row("Detail", 0.0, 1.0, s.roto_detail, false),
            row("Ink", 0.0, 1.0, s.roto_ink, false),
            row("Bands", 2.0, 8.0, s.roto_bands as f32, true),
            row("Palette", 0.0, 1.0, s.roto_pal, false),
        ];
        return ("Rotoscope".to_string(), rows);
    }
    if showparams::has_controls(on_air) {
        let rows = showparams::defs(on_air)
            .into_iter()
            .map(|d| row(&d.label, d.min, d.max, showparams::value(&s.show_params, on_air, &d), false))
            .collect();
        return (config::titleize(on_air), rows);
    }
    (String::new(), Vec::new())
}

/// `--lyrics <track>`: what the AI show builder would get for this song.
fn lyrics_test(path: &std::path::Path) -> Result<()> {
    let meta = lyrics::track_meta(path);
    println!("track: {} - {} [{}] {:.1} s", meta.artist, meta.title, meta.album, meta.duration);
    let song = song::load(path)?;
    let (env, fps) = ai::vocal_curve(&song);
    let t0 = std::time::Instant::now();
    // TRIPPIN_LYRICS_REMOVE=1: take Trippin's saved lyrics out of the file first.
    if std::env::var_os("TRIPPIN_LYRICS_REMOVE").is_some() {
        lyrics::remove_from_song(path)?;
        println!("removed saved lyrics from {}", path.display());
    }
    // By ear when the setting is on (or TRIPPIN_WHISPER=1) and the helper is here.
    whisper::set_enabled(Settings::load().lyrics_by_ear || std::env::var_os("TRIPPIN_WHISPER").is_some());
    if whisper::enabled() && whisper::cached(path).is_none() && !lyrics::track_meta(path).tag_lyrics.is_some_and(|t| t.trim_start().starts_with(lyrics::SAVED_MARK)) {
        println!("listening (Whisper on the separated vocal)…");
    }
    let Some(ly) = lyrics::for_song(path, &env, fps, true)? else {
        println!("no lyrics found");
        return Ok(());
    };
    // TRIPPIN_LYRICS_SAVE=1: write them into the file's lyrics tag (as the editor's menu does).
    if std::env::var_os("TRIPPIN_LYRICS_SAVE").is_some() && !ly.saved() && ly.placed {
        lyrics::save_to_song(path, &ly)?;
        println!("saved into {}", path.display());
    }
    println!(
        "source: {}  instrumental: {}  placed: {}  offset: {:+.2} s  prominence: {:.1}  ({} lines, {:.0} ms)",
        ly.source,
        ly.instrumental,
        ly.placed,
        ly.offset_s,
        ly.fit,
        ly.lines.len(),
        t0.elapsed().as_secs_f64() * 1000.0
    );
    let bar = |t: f64| timeline::grid_beat(song.bpm, song.first_beat, &song.beat_times, t) / 4.0;
    // The fine timing after it's applied: should be about 0 (`lyrics::refine`).
    if !ly.lines.is_empty() {
        println!("left over after the fine timing: {:?} s", lyrics::refine(&ly.lines, &env, fps, 0.0, 0.0));
    }
    if ly.lines.is_empty() {
        println!("{}", ly.plain);
    }
    for l in &ly.lines {
        let words: Vec<String> = l
            .words
            .iter()
            .map(|w| format!("{}@{:.2}{}", w.text, w.t, if w.timed { "" } else { "~" }))
            .collect();
        println!("{:7.2}-{:7.2}  bar {:6.2}  {:<40}  {}", l.t0, l.t1, bar(l.t0), l.text, words.join(" "));
    }
    Ok(())
}
