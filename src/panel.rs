//! Control panel: a second window (egui) for modes, scene playlist, dancer
//! options, sync and hotkey bindings. It shares the renderer's GPU device.
//!
//! Layout (Docs/mockups.html): a top bar holding the page tabs and live
//! status (1b arrangement — the 1a console is styling reference only), then
//! one page at a time. Perform is the default: a thumbnail scene library
//! with a live inspector on the right (1b), or the Pads perform view (1c).
//! Dancer, FX, Stream, Timeline, MIDI and Keys are the settings pages.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::window::{Icon, Window};

use crate::config::{Action, Fx, Mode, Seasonal, Settings, Tristate, in_season, today};
use crate::dancer::STYLES;
use crate::render::Gpu;
use crate::timeline::{CueKind, PlayMode, SongCtl, Timeline};

/// A fully-tessellated egui frame, ready to be drawn without the settings lock.
pub type PanelFrame = crate::egui_win::Frame;

/// A saved-timeline row's metadata — parsed from the `.json` lazily (the
/// full doc carries per-beat analysis, too heavy to read every frame).
struct SavedMeta {
    name: String,
    song: String,
    length_s: f64,
    edited: String,
    mtime: Option<std::time::SystemTime>,
}

/// The saved-timelines list cache: rescan the directory every second, but
/// only re-parse files whose mtime moved.
#[derive(Default)]
struct SavedCache {
    rows: Vec<(PathBuf, SavedMeta)>,
    scanned: Option<Instant>,
}

impl SavedCache {
    fn refresh(&mut self) {
        let stale = self
            .scanned
            .is_none_or(|t| t.elapsed() > Duration::from_secs(1));
        if !stale {
            return;
        }
        self.scanned = Some(Instant::now());
        let paths = Timeline::list(&crate::config::timelines_dir());
        let mut rows: Vec<(PathBuf, SavedMeta)> = Vec::new();
        for p in &paths {
            let mtime = std::fs::metadata(p).and_then(|m| m.modified()).ok();
            if let Some((_, meta)) = self
                .rows
                .iter()
                .find(|(old, m)| old == p && m.mtime == mtime)
            {
                rows.push((p.clone(), SavedMeta {
                    name: meta.name.clone(),
                    song: meta.song.clone(),
                    length_s: meta.length_s,
                    edited: meta.edited.clone(),
                    mtime,
                }));
                continue;
            }
            rows.push((p.clone(), SavedMeta::parse(p, mtime)));
        }
        self.rows = rows;
    }
}

#[derive(serde::Deserialize)]
struct TlMetaClip {
    #[serde(default)]
    name: String,
    #[serde(default)]
    offset_s: f64,
    #[serde(default)]
    duration_s: f64,
}

#[derive(serde::Deserialize)]
struct TlMeta {
    #[serde(default)]
    name: String,
    #[serde(default)]
    clips: Vec<TlMetaClip>,
}

impl SavedMeta {
    fn parse(p: &PathBuf, mtime: Option<std::time::SystemTime>) -> Self {
        let meta = std::fs::read_to_string(p)
            .ok()
            .and_then(|j| serde_json::from_str::<TlMeta>(&j).ok());
        let (name, song, length_s) = match meta {
            Some(m) => {
                let end = m
                    .clips
                    .iter()
                    .map(|c| c.offset_s + c.duration_s)
                    .fold(0.0f64, f64::max);
                let song = match m.clips.len() {
                    0 => "—".to_string(),
                    1 => m.clips[0].name.clone(),
                    n => format!("{} songs", n),
                };
                let name = if m.name.is_empty() {
                    p.file_stem().unwrap_or_default().to_string_lossy().to_string()
                } else {
                    m.name
                };
                (name, song, end)
            }
            None => (
                p.file_stem().unwrap_or_default().to_string_lossy().to_string(),
                "—".to_string(),
                0.0,
            ),
        };
        let edited = mtime.map(ago_str).unwrap_or_default();
        SavedMeta {
            name,
            song,
            length_s,
            edited,
            mtime,
        }
    }
}

/// "5 m ago" / "3 h ago" / a date for anything older.
fn ago_str(t: std::time::SystemTime) -> String {
    let age = t.elapsed().unwrap_or_default().as_secs();
    if age < 90 {
        "just now".into()
    } else if age < 3600 {
        format!("{} m ago", age / 60)
    } else if age < 86_400 {
        format!("{} h ago", age / 3600)
    } else {
        format!("{} d ago", age / 86_400)
    }
}

/// Things the panel asks the app to do (beyond editing settings directly).
pub enum UiCommand {
    Desk(crate::desk::Command),
    ReleasePad,
    DeskScreen,
    Countdown(crate::nye::Command),
    Do(Action),
    GoToScene(usize),
    /// Queue a scene to play at the next cut (right-click / shift-click).
    QueueNext(usize),
    ShowClip(usize),
    /// Decode an audio file and append it as a clip region on the timeline.
    AddSong(PathBuf),
    /// File > Open… on an audio file: a new set with just this song.
    OpenSong(PathBuf),
    /// Open a saved timeline `.json`.
    LoadTimeline(PathBuf),
    /// Open the dedicated timeline editor window.
    OpenEditor,
    /// Save the current timeline under `timelines/<name>.json`.
    SaveTimeline,
    /// Fire a cue's effect immediately (editor preview).
    FireCue(CueKind),
    /// Same, without recording — hovering a timeline block previews it.
    PreviewCue(CueKind),
    /// Transport control for the song player.
    Song(SongCtl),
    /// Ask the render thread to produce a scene thumbnail.
    Thumb(String),
    /// Recall a saved Look by id.
    ApplyLook(String),
    LookControls(String),
    LookPart(String, crate::looks::Part),
    EndVariation,
    LookVariation(String, Option<crate::variations::Role>),
    /// Accents in timeline shows on/off (the editor's toggle).
    AccentShows(bool),
    AiChoices(crate::ai::choices::Choices),
    /// Save the live state as a new Look with this name.
    SaveLook(String),
    DeleteLook(String),
    /// Put a Look on pad/key slot 1..=8, or clear it.
    LookSlot(String, Option<u8>),
    /// Start (or cancel) the GPU baseline — heavy scenes are
    /// stepped through and sub-30 fps ones deselected.
    PerfCheck,
}

/// One saved Look as the panel lists it.
#[derive(Clone, Debug, Default)]
pub struct LookRow {
    pub controls_here: bool,
    pub parts: Vec<crate::looks::Part>,
    pub has_controls: bool,
    pub variation: Option<crate::variations::Role>,
    pub id: String,
    pub name: String,
    pub slot: Option<u8>,
}

/// Live state shown in the panel's status area, written by the render thread.
#[derive(Clone, Default)]
pub struct Status {
    pub desk: crate::desk::Status,
    pub views: [Option<(egui::TextureId, usize)>; 2],
    pub countdown: crate::nye::Status,
    pub bpm: f32,
    pub confidence: f32,
    pub beat_in_bar: u64,
    pub silent: bool,
    pub fps: f32,
    pub device: String,
    pub scene: usize,
    /// Predicted next scene in ordered mode (None = random or unknown).
    pub next_scene: Option<usize>,
    pub next_reason: &'static str,
    pub variation: Option<std::sync::Arc<crate::variations::Active>>,
    /// "bar N of M" toward the next auto cut (0/0 outside Auto).
    pub bar_in_scene: u32,
    pub bars_total: u32,
    pub clip: Option<String>,
    /// Saved Looks, filled in by the event thread before the panel draws.
    pub looks: Vec<LookRow>,
    /// A short-lived line for the Looks row (a Look skipped a missing scene).
    pub look_notice: Option<String>,
    /// Display title for `clip` (same index-space as `clip_titles`).
    pub clip_title: Option<String>,
    pub blackout: bool,
    /// Live strobe gate (the Z key / timeline cue share it).
    pub strobe: bool,
    pub fullscreen: bool,
    /// The post effect actually on screen (the auto-pilot's pick in auto mode).
    pub fx: Fx,
    /// Selected Auto effect and current mix, including its clear opening.
    pub timed_fx: Option<crate::fx_timing::Progress>,
    /// The echo amount on screen now (0 = off).
    pub echo_now: f32,
    /// The overlay currently drawn, including its fade.
    pub accent_now: Option<(String, f32)>,
    /// The palette actually on screen — the mood pick when `palette = "auto"`.
    pub palette_now: String,
    /// External output status line (NDI receiver count / error) — Some while
    /// output is enabled.
    pub output: Option<String>,
    /// Groove 0..1 and breakdown state 0..1 (see audio.rs `Features`).
    pub groove: f32,
    pub calm: f32,
    /// Now playing: the track on screen, and one status line per source.
    pub np_track: Option<String>,
    pub np_status: Vec<(String, String)>,
    /// Where the playing track's cover came from ("" = none found).
    pub np_art: String,
    /// Clip recorder state (None = not running) / why it can't run.
    pub rec: Option<crate::rec::Status>,
    pub rec_err: Option<String>,
    /// Display titles parallel with the shared scene/clip lists (Arc so the
    /// ~20 Hz status rebuild is a refcount bump). Ids stay the keys.
    pub scene_titles: std::sync::Arc<Vec<String>>,
    pub clip_titles: std::sync::Arc<Vec<String>>,
    /// GPU baseline progress: (done, total, scene under test) while it runs.
    pub perf_prog: Option<(u32, u32, String)>,
    /// Scenes the last baseline measured under 30 fps — the picker flags
    /// them and the check deselects them.
    pub perf_slow: Vec<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    /// Scene library + inspector — the old Show and Scenes tabs merged
    /// (mockup 1b).
    Perform,
    /// The dancer layer and its routines.
    Dancer,
    /// Whole-frame effects, the accent and echo layers, and the camera layer.
    Fx,
    /// MIDI mapping: anything to a pad, key, knob, fader or program change.
    Midi,
    Stream,
    Timeline,
    Keys,
    /// App-wide preferences: audio source & sync, auto-pilot rules, and
    /// the AI show builder's provider/key.
    Settings,
}

/// Scene-library filter chip (mockup 1b toolbar).
#[derive(Clone, Copy, PartialEq)]
enum LibChip {
    All,
    Flat,
    Heavy,
    Seasonal,
    /// Starred scenes only (Settings.favourite_scenes).
    Fav,
    /// Video clip scenes (`video_*`, Settings > Video clips).
    Video,
}

impl Tab {
    const ALL: [Tab; 8] = [
        Tab::Perform,
        Tab::Dancer,
        Tab::Fx,
        Tab::Stream,
        Tab::Timeline,
        Tab::Midi,
        Tab::Keys,
        Tab::Settings,
    ];

    fn label(self) -> &'static str {
        match self {
            Tab::Perform => "Perform",
            Tab::Dancer => "Dancer",
            Tab::Fx => "FX",
            Tab::Midi => "MIDI",
            Tab::Stream => "Stream",
            Tab::Timeline => "Timeline",
            Tab::Keys => "Keys",
            Tab::Settings => "Settings",
        }
    }
}

mod live;
pub struct Panel {
    monitor: Arc<crate::render::monitor::Monitor>,
    views: [egui::TextureId; 2],
    /// Clone of `win.window` — kept as a field so `p.window` keeps working.
    pub window: Arc<Window>,
    win: crate::egui_win::EguiWin,
    /// Waiting for a key press to bind to this action.
    pub rebinding: Option<Action>,
    /// Waiting for a MIDI pad press (note-on) to bind to this action —
    /// captured globally by `App::midi_note`, whichever window is focused.
    pub midi_learn: Option<Action>,
    /// The MIDI page: what it's learning, the last message heard, and the
    /// "add a mapping" picker.
    pub midi_ui: MidiUi,
    tab: Tab,
    /// Text filter for the scene list.
    scene_filter: String,
    /// Library filter chip (All / 2D / 3D / Seasonal).
    chip: LibChip,
    /// Uploaded scene thumbnails, keyed "scene:<name>".
    thumbs: HashMap<String, egui::TextureHandle>,
    /// Thumbnails we've asked the render thread for (Instant = last request,
    /// for re-requesting a thumb that never came back).
    want_thumbs: HashMap<String, Instant>,
    /// Dancer mid-frame thumbs, keyed by clip name — decoded straight from
    /// the clip's frames on disk (no render thread involved).
    clip_thumbs: HashMap<String, Option<egui::TextureHandle>>,
    /// Text filter on the Keys page.
    keys_filter: String,
    /// Name being typed for "Save look".
    look_name: String,
    /// Saved-timeline metadata for the Timeline tab's list — parsed lazily
    /// and refreshed only when the file list or mtimes change.
    saved: SavedCache,
}

impl Panel {
    pub fn new(
        event_loop: &ActiveEventLoop,
        gpu: Gpu,
        icon: Option<Icon>,
        anchor: Option<&Window>,
    ) -> anyhow::Result<Self> {
        let monitor = gpu.monitor.clone();
        let mut win = crate::egui_win::EguiWin::new(
            event_loop,
            gpu,
            icon,
            "Trippin — control",
            winit::dpi::LogicalSize::new(980, 640),
            anchor,
        )?;
        // Library grid + inspector need room; below this it gets cramped.
        win.window
            .set_min_inner_size(Some(winit::dpi::LogicalSize::new(720, 520)));
        let window = win.window.clone();
        Ok(Self {
            window,
            monitor,
            views: win.monitors(),
            win,
            rebinding: None,
            midi_learn: None,
            midi_ui: MidiUi::default(),
            // Dev aid: TRIPPIN_PANEL_TAB=<page label> opens on that page
            // (screenshots of a page without clicking).
            tab: std::env::var("TRIPPIN_PANEL_TAB")
                .ok()
                .and_then(|t| Tab::ALL.into_iter().find(|x| x.label().eq_ignore_ascii_case(t.trim())))
                .unwrap_or(Tab::Perform),
            // Dev aid, as TRIPPIN_PANEL_TAB: pre-fill the scene filter.
            scene_filter: std::env::var("TRIPPIN_PANEL_FILTER").unwrap_or_default(),
            chip: LibChip::All,
            thumbs: HashMap::new(),
            want_thumbs: HashMap::new(),
            clip_thumbs: HashMap::new(),
            keys_filter: String::new(),
            look_name: String::new(),
            saved: SavedCache::default(),
        })
    }

    /// Feed a window event to egui. Returns true if egui used it.
    pub fn on_event(&mut self, event: &WindowEvent) -> bool {
        self.win.on_event(event)
    }

    pub fn wants_keyboard(&self) -> bool {
        self.win.wants_keyboard()
    }

    /// Run the egui UI. Called while the settings lock is held — must not do
    /// any GPU work that can block (a stalled surface acquire here would
    /// freeze the render thread via the lock).
    pub fn run_ui(
        &mut self,
        settings: &mut Settings,
        status: &Status,
        scenes: &[String],
        scene_heavy: &[bool],
        heavy_ok: bool,
        clips: &[String],
        tl_shared: &crate::timeline::Shared,
        thumb_store: &Mutex<HashMap<String, (u32, u32, Vec<u8>)>>,
        midi_status: &(bool, String),
        remote_status: &(bool, String),
    ) -> (Vec<UiCommand>, bool, PanelFrame) {
        let mut state = status.clone();
        if let Some((_, cue)) =
            crate::lock(&self.monitor.ready).filter(|(t, _)| t.elapsed() < Duration::from_millis(500))
        {
            state.views = [Some((self.views[0], state.scene)), cue.map(|i| (self.views[1], i))];
        }
        let status = &state;
        let mut commands = Vec::new();
        let mut changed = false;

        // Collect finished thumbs we asked the render thread for. The store
        // is shared with the editor window — we only take keys we requested.
        let mut got: Vec<(String, u32, u32, Vec<u8>)> = Vec::new();
        {
            let store = thumb_store.lock().unwrap_or_else(|e| e.into_inner());
            for k in self.want_thumbs.keys() {
                let Some((w, h, px)) = store.get(k) else { continue };
                if self.thumbs.contains_key(k) {
                    continue;
                }
                got.push((k.clone(), *w, *h, px.clone()));
            }
        }

        let rebinding = &mut self.rebinding;
        let midi_learn = &mut self.midi_learn;
        let midi_ui = &mut self.midi_ui;
        let tab = &mut self.tab;
        let scene_filter = &mut self.scene_filter;
        let chip = &mut self.chip;
        let look_name = &mut self.look_name;
        let thumbs = &mut self.thumbs;
        let want_thumbs = &mut self.want_thumbs;
        let clip_thumbs = &mut self.clip_thumbs;
        let keys_filter = &mut self.keys_filter;
        let saved = &mut self.saved;
        let frame = self.win.frame(|ui| {
            ui.add_space(6.0);
            for (key, w, h, px) in &got {
                let img = egui::ColorImage::from_rgba_unmultiplied(
                    [*w as usize, *h as usize],
                    px,
                );
                let tex = ui.ctx().load_texture(
                    format!("panel_thumb:{key}"),
                    img,
                    egui::TextureOptions::LINEAR,
                );
                thumbs.insert(key.clone(), tex);
                cache_thumb_png(key, *w, *h, px);
            }
            changed |= build_ui(
                ui,
                settings,
                status,
                scenes,
                scene_heavy,
                heavy_ok,
                clips,
                tl_shared,
                rebinding,
                midi_learn,
                midi_status,
                midi_ui,
                remote_status,
                tab,
                scene_filter,
                chip,
                look_name,
                thumbs,
                want_thumbs,
                clip_thumbs,
                keys_filter,
                saved,
                &mut commands,
            );
        });
        if self.tab == Tab::Perform {
            let hover = self
                .win
                .ctx
                .data_mut(|d| d.remove_temp::<usize>(egui::Id::unique("preview_hover")));
            let cue = if settings.desk.live || settings.desk.cue_library || status.desk.rehearse {
                status.desk.preview.or(status.next_scene)
            } else if settings.perform_pads {
                status.next_scene
            } else {
                None
            };
            *crate::lock(&self.monitor.request) =
                Some((Instant::now(), hover.or(cue), status.desk.preview_fx.unwrap_or(Fx::Off)));
        }
        (commands, changed, frame)
    }

    /// Upload textures, acquire a surface frame and present — all without
    /// holding the settings lock.
    pub fn present(&mut self, frame: PanelFrame) {
        self.win.present(frame);
    }
}

/// The panel layout. Returns true when settings changed (so they get saved).
fn build_ui(
    ui: &mut egui::Ui,
    s: &mut Settings,
    st: &Status,
    scenes: &[String],
    scene_heavy: &[bool],
    heavy_ok: bool,
    clips: &[String],
    tl_shared: &crate::timeline::Shared,
    rebinding: &mut Option<Action>,
    midi_learn: &mut Option<Action>,
    midi_status: &(bool, String),
    midi_ui: &mut MidiUi,
    remote_status: &(bool, String),
    tab: &mut Tab,
    scene_filter: &mut String,
    chip: &mut LibChip,
    look_name: &mut String,
    thumbs: &mut HashMap<String, egui::TextureHandle>,
    want_thumbs: &mut HashMap<String, Instant>,
    clip_thumbs: &mut HashMap<String, Option<egui::TextureHandle>>,
    keys_filter: &mut String,
    saved: &mut SavedCache,
    cmd: &mut Vec<UiCommand>,
) -> bool {
    let before = serde_json::to_string(s).unwrap_or_default();

    // --- Top bar: tabs on the left, live status on the right (1b) --------
    // The beat pips animate, so repaint every frame while we're up.
    ui.ctx().request_repaint();
    egui::Panel::top("topbar")
        .frame(
            egui::Frame::NONE
                .fill(crate::ui_theme::PANEL)
                .inner_margin(egui::Margin::symmetric(10, 6))
                .stroke(egui::Stroke::new(1.0, crate::ui_theme::BORDER)),
        )
        .show(ui, |ui| topbar(ui, tab, s, st));
    // A newer release (update.rs): one line under the tabs until it's
    // downloaded or put off.
    if let Some((ver, url)) = crate::update::available().filter(|(v, _)| s.update_skip != *v) {
        egui::Panel::top("update")
            .frame(
                egui::Frame::NONE
                    .fill(crate::ui_theme::ACCENT_SEL)
                    .inner_margin(egui::Margin::symmetric(12, 5))
                    .stroke(egui::Stroke::new(1.0, crate::ui_theme::BORDER)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(format!("Trippin {ver} is out (you have {}).", env!("CARGO_PKG_VERSION")))
                            .color(crate::ui_theme::TEXT),
                    );
                    if ui.button("Download").on_hover_text("opens the release page; run the installer from there").clicked() {
                        crate::update::open(&url);
                    }
                    if ui.button("Not now").on_hover_text("no reminder until a newer version than this one").clicked() {
                        s.update_skip = ver.clone();
                    }
                });
            });
    }

    if *tab == Tab::Perform || st.countdown.busy {
        egui::Panel::top("venue")
            .frame(egui::Frame::NONE
                .fill(crate::ui_theme::PANEL)
                .inner_margin(egui::Margin::symmetric(12, 5)))
            .show(ui, |ui| crate::nye::panel(ui, &st.countdown, cmd));
    }

    // One outer margin for every page (review rule): nothing may touch the
    // window edge, so nothing can clip against it either.
    egui::Frame::NONE
        .inner_margin(egui::Margin {
            left: 12,
            right: 12,
            top: 6,
            bottom: 10,
        })
        .show(ui, |ui| match *tab {
            Tab::Perform => {
                if s.desk.live {
                    live::page(ui, s, st, scenes, thumbs, want_thumbs, cmd);
                } else if s.perform_pads {
                    pads_view(ui, s, st, scenes, look_name, thumbs, want_thumbs, cmd);
                } else {
                    // Native controls can widen the panel response beyond
                    // its fixed frame. Reserve its actual painted width first.
                    const INSPECTOR: f32 = 292.0;
                    let mut area = ui.available_rect_before_wrap();
                    area.max.x -= INSPECTOR;
                    egui::Panel::right("inspector")
                        .resizable(false)
                        .exact_size(INSPECTOR)
                        .frame(
                            egui::Frame::NONE
                                .fill(crate::ui_theme::PANEL)
                                .inner_margin(egui::Margin::symmetric(12, 10))
                                .stroke(egui::Stroke::new(1.0, crate::ui_theme::BORDER)),
                        )
                        .show(ui, |ui| {
                            inspector(ui, s, st, scenes, tab, cmd);
                        });
                    // A wrapped row can grow the parent cursor back under
                    // the inspector. Bound the entire library to the space
                    // that remains after the right panel, including its scroll bar.
                    let mut library = ui.new_child(egui::UiBuilder::new().max_rect(area));
                    library.shrink_clip_rect(area);
                    perform_tab(
                        &mut library,
                        s,
                        st,
                        scenes,
                        scene_heavy,
                        heavy_ok,
                        scene_filter,
                        chip,
                        look_name,
                        thumbs,
                        want_thumbs,
                        cmd,
                    );
                }
            }
            _ => {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, true])
                    .horizontal_scroll_offset(0.0)
                    .show(ui, |ui| match *tab {
                        Tab::Dancer => dancer_tab(ui, s, st, clips, clip_thumbs, cmd),
                        Tab::Fx => fx_tab(ui, s, st, scenes),
                        Tab::Midi => midi_tab(ui, s, st, scenes, clips, midi_status, midi_ui),
                        Tab::Stream => stream_tab(ui, s, st, cmd),
                        Tab::Timeline => timeline_tab(ui, tl_shared, saved, cmd),
                        Tab::Keys => keys_tab(ui, s, rebinding, midi_learn, midi_status, keys_filter),
                        Tab::Settings => settings_tab(ui, s, st, remote_status, cmd),
                        Tab::Perform => unreachable!(),
                    });
            }
        });

    serde_json::to_string(s).unwrap_or_default() != before
}

/// The top bar (mockup 1b): page tabs on the left — with the Perform
/// Library/Pads toggle beside them when Perform is active — and live
/// status on the right: fps · BPM · beat pips · pills.
fn topbar(ui: &mut egui::Ui, tab: &mut Tab, s: &mut Settings, st: &Status) {
    use crate::ui_theme::*;
    ui.horizontal(|ui| {
        for t in Tab::ALL {
            if s.performance_lock && t != Tab::Perform {
                continue;
            }
            let sel = *tab == t;
            let b = egui::Button::new(
                egui::RichText::new(t.label())
                    .size(12.5)
                    .color(if sel { TEXT } else { MUTED }),
            )
            .fill(if sel { ACCENT_SEL } else { egui::Color32::TRANSPARENT })
            .stroke(if sel {
                egui::Stroke::new(1.0, ACCENT)
            } else {
                egui::Stroke::NONE
            })
            .corner_radius(egui::CornerRadius::same(5));
            if ui.add(b).clicked() {
                *tab = t;
            }
        }
        // Budget the right cluster against what the tabs left over — items
        // that don't fit are dropped (fps first, then pills) instead of
        // clipping the tab strip (A1).
        let room = ui.available_width();
        let pads_on = *tab == Tab::Perform && s.perform_pads;
        let mut need = 0.0;
        if *tab == Tab::Perform {
            need += 178.0; // Library/Pads segmented
        }
        if !pads_on {
            need += 118.0; // BPM + beat pips
        }
        let show_fps = room > need + 72.0;
        let mut pill_room = room - need - if show_fps { 72.0 } else { 0.0 };
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // Rightmost first: the Library/Pads toggle is pinned to the
            // right edge so variable-width readouts (BPM digits, pills
            // appearing) can't push the buttons out from under the cursor.
            if *tab == Tab::Perform {
                let mut layout = if s.desk.live {
                    2
                } else if s.perform_pads {
                    1
                } else {
                    0
                };
                if !s.performance_lock && segmented(ui, &mut layout, &[(0, "Library"), (1, "Pads"), (2, "Live")]) {
                    s.desk.live = layout == 2;
                    s.perform_pads = layout == 1;
                }
                ui.add_space(6.0);
            }
            // The Pads view has the big BPM readout — one readout per
            // screen, so the header's BPM + pips hide while Pads is up (B3).
            if !pads_on {
                // Four beat pips: the live one is accent.
                let (r, _) =
                    ui.allocate_exact_size(egui::vec2(42.0, 10.0), egui::Sense::hover());
                for i in 0..4u64 {
                    let c = egui::pos2(r.min.x + 5.0 + i as f32 * 11.0, r.center().y);
                    ui.painter().circle_filled(
                        c,
                        4.0,
                        if i == st.beat_in_bar % 4 { ACCENT } else { BORDER },
                    );
                }
                ui.label(
                    egui::RichText::new(format!("{:>5}", format!("{:.1}", st.bpm)))
                        .monospace()
                        .size(16.0)
                        .strong(),
                );
                ui.label(egui::RichText::new("BPM").size(10.0).color(FAINT));
            }
            if show_fps {
                ui.label(
                    egui::RichText::new(format!("{:>3.0} fps", st.fps))
                        .color(MUTED)
                        .size(11.0),
                );
            }
            // Pills come last (cluster's left edge) — appearing/disappearing
            // extends into empty space instead of moving the readouts.
            if st.calm > 0.5 && pill_room > 96.0 {
                pill(ui, "breakdown", BREAKDOWN, BREAKDOWN_BG);
                pill_room -= 96.0;
            }
            if st.silent && pill_room > 88.0 {
                pill(ui, "no signal", WARN, WARN_BG);
                pill_room -= 88.0;
            }
            // Privacy: always say when the webcam is capturing.
            if crate::camera::LIVE.load(std::sync::atomic::Ordering::Relaxed) && pill_room > 88.0 {
                pill(ui, "camera on", DANGER, DANGER_BG);
            }
        });
    });
}

/// "bar N of M · cut in K" — reads "cut now" on the phrase's last bar.
fn bar_progress_line(st: &Status) -> String {
    if st.next_scene.is_none() && st.bars_total > 0 {
        return "holding scene".into();
    }
    let rem = st.bars_total.saturating_sub(st.bar_in_scene);
    if rem == 0 {
        format!("bar {} of {} · cut now", st.bar_in_scene, st.bars_total)
    } else {
        format!("bar {} of {} · cut in {}", st.bar_in_scene, st.bars_total, rem)
    }
}

/// One row inside an `egui::Grid` form: muted left-aligned label, then the
/// control(s). Keeps every card's label column the same width (review A4).
fn grow(ui: &mut egui::Ui, label: &str, body: impl FnOnce(&mut egui::Ui)) {
    if label.is_empty() {
        ui.label("");
    } else {
        ui.label(
            egui::RichText::new(label)
                .size(12.0)
                .color(crate::ui_theme::MUTED),
        );
    }
    // The body is ONE cell: a horizontal child ui so multi-widget rows
    // (field + button) don't each claim their own grid column and push
    // the grid wider than the card (the 720px overflow, A1).
    ui.scope_builder(
        egui::UiBuilder::new().layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| body(ui),
    );
    ui.end_row();
}


/// One palette swatch — a small gradient chip that selects the palette.
fn palette_swatch(ui: &mut egui::Ui, s: &mut Settings, name: &str, w: f32, h: f32) {
    use crate::ui_theme::*;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::click());
    let lut = crate::palettes::lut(name);
    let n = 24usize;
    for i in 0..n {
        let c = &lut[i * (crate::palettes::LUT_SIZE / n) * 4..];
        ui.painter().rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(rect.min.x + w * i as f32 / n as f32, rect.min.y),
                egui::pos2(rect.min.x + w * (i + 1) as f32 / n as f32 + 1.0, rect.max.y),
            ),
            0.0,
            egui::Color32::from_rgb(c[0], c[1], c[2]),
        );
    }
    let sel = s.palette == name;
    // The name on a dark tab at the left: `auto` and `art` aren't fixed
    // gradients, so without it they read as two more unnamed swatches.
    let font = egui::FontId::proportional(10.5);
    let galley = ui.painter().layout_no_wrap(name.to_string(), font, TEXT);
    let tab = egui::Rect::from_min_size(rect.min, egui::vec2(galley.size().x + 10.0, h));
    ui.painter().rect_filled(tab, 3.0, egui::Color32::from_black_alpha(150));
    ui.painter().galley(
        egui::pos2(tab.min.x + 5.0, rect.center().y - galley.size().y * 0.5),
        galley,
        TEXT,
    );
    ui.painter().rect_stroke(
        rect,
        3.0,
        egui::Stroke::new(if sel { 2.0 } else { 1.0 }, if sel { TEXT } else { BORDER }),
        egui::StrokeKind::Inside,
    );
    if resp.clicked() {
        s.palette = name.to_string();
    }
    resp.on_hover_text(name);
}

// ---------------------------------------------------------------------------
// Perform tab (mockup 1b): scene library grid left, inspector on the right.
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
/// The Looks and Style controls: a one-row strip of Look buttons that scrolls
/// sideways (twelve Looks must not push the scene grid down), then the name
/// field with its Save button, the Style menu, and any notice. Shared by the
/// Library and Pads views: Looks are a performance control.
/// What a selected Style is setting right now, for the controls it overrides:
/// those show the saved value, which is not what is in effect. `None` when
/// no Style is on.
fn style_override_note(s: &Settings) -> Option<String> {
    let cat = crate::styles::catalog();
    let t = crate::styles::active(s, cat)?;
    let mut parts = Vec::new();
    if let Some(b) = t.director.phrase_bars {
        parts.push(format!("{b} bars"));
    }
    if let Some(d) = t.director.cut_on_drops {
        parts.push(format!("cut on drops {}", if d { "on" } else { "off" }));
    }
    if let Some(a) = t.director.fx_auto {
        parts.push(format!("auto effects {}", if a { "on" } else { "off" }));
    }
    if parts.is_empty() {
        return None;
    }
    Some(format!("Style {} sets: {} (turn the Style off to use your own)", t.name, parts.join(", ")))
}

fn looks_strip(ui: &mut egui::Ui, s: &mut Settings, st: &Status, look_name: &mut String, cmd: &mut Vec<UiCommand>) {
    use crate::ui_theme::*;
    // `horizontal` children see the parent's max_rect, so pin the row width up
    // front (AGENTS.md egui rules): nothing here may widen under the inspector.
    let row_w = ui.available_width();
    ui.horizontal(|ui| {
        ui.set_max_width(row_w);
        ui.add_space(2.0);
        ui.label(egui::RichText::new("Looks").size(11.5).color(MUTED));
        if st.looks.is_empty() {
            ui.label(
                egui::RichText::new("none yet: name the current look below and press Save look")
                    .size(11.0)
                    .color(FAINT),
            );
            return;
        }
        // The plain wheel scrolls the strip (median: only shift+wheel did);
        // at either end the wheel passes on to the page.
        ui.style_mut().always_scroll_the_only_direction = true;
        let out = egui::ScrollArea::horizontal()
            .id_salt("looks_scroll")
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for l in &st.looks {
                        let full = match l.slot {
                            Some(n) => format!("{n} · {}", l.name),
                            None => l.name.clone(),
                        };
                        let full = match l.variation {
                            Some(crate::variations::Role::Rotation) => format!("Auto · {full}"),
                            Some(crate::variations::Role::Drop) => format!("Drop · {full}"),
                            None => full,
                        };
                        let shown = if full.chars().count() > 22 {
                            format!("{}…", full.chars().take(21).collect::<String>())
                        } else {
                            full.clone()
                        };
                        let r = ui.add(
                            egui::Button::new(egui::RichText::new(shown).size(11.5).color(TEXT))
                                .fill(RAISED)
                                .corner_radius(egui::CornerRadius::same(9)),
                        );
                        r.clone().on_hover_text(format!("{full}\nClick to recall · right-click for Auto, key/pad slot or delete"));
                        if r.clicked() {
                            cmd.push(UiCommand::ApplyLook(l.id.clone()));
                        }
                        r.context_menu(|ui| {
                            if l.controls_here && ui.button("Recall scene controls only").clicked() {
                                cmd.push(UiCommand::LookControls(l.id.clone()));
                                ui.close();
                            }
                            if !l.parts.is_empty() {
                                ui.menu_button("Recall one layer", |ui| {
                                    for &part in &l.parts {
                                        if ui.button(part.label()).clicked() {
                                            cmd.push(UiCommand::LookPart(l.id.clone(), part));
                                            ui.close();
                                        }
                                    }
                                }).response.on_hover_text("Leave the scene and all other layers in place.");
                            }
                            if l.has_controls {
                                use crate::variations::Role;
                                ui.menu_button("Use controls in Auto", |ui| {
                                    for (role, label) in [
                                        (None, "Never"),
                                        (Some(Role::Rotation), "Regular cuts"),
                                        (Some(Role::Drop), "Confirmed drops only"),
                                    ] {
                                        if ui.selectable_label(l.variation == role, label).clicked() {
                                            cmd.push(UiCommand::LookVariation(l.id.clone(), role));
                                            ui.close();
                                        }
                                    }
                                }).response.on_hover_text("Only when Random Auto picks this scene. The other layers stay as they are.");
                                ui.separator();
                            }
                            for n in 1..=crate::looks::SLOTS {
                                let taken = st.looks.iter().find(|o| o.slot == Some(n) && o.id != l.id);
                                let label = match taken {
                                    Some(o) => format!("Put on slot {n} (replaces {})", o.name),
                                    None => format!("Put on slot {n}"),
                                };
                                if ui.button(label).clicked() {
                                    cmd.push(UiCommand::LookSlot(l.id.clone(), Some(n)));
                                    ui.close();
                                }
                            }
                            if l.slot.is_some() && ui.button("Clear slot").clicked() {
                                cmd.push(UiCommand::LookSlot(l.id.clone(), None));
                                ui.close();
                            }
                            ui.separator();
                            if ui.button("Delete").clicked() {
                                cmd.push(UiCommand::DeleteLook(l.id.clone()));
                                ui.close();
                            }
                        });
                    }
                });
            });
        scroll_edges(ui, &out);
    });
    ui.horizontal_wrapped(|ui| {
        ui.set_max_width(row_w);
        ui.add_space(2.0);
        let field = ui.add(
            egui::TextEdit::singleline(look_name)
                .desired_width(140.0)
                .hint_text("name this look…"),
        );
        let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let can = !look_name.trim().is_empty();
        let save = ui
            .add_enabled(can, egui::Button::new(egui::RichText::new("Save look").size(11.5)))
            .on_hover_text("Saves the scene, palette, effect and dancer as they are now")
            .clicked();
        if can && (save || enter) {
            cmd.push(UiCommand::SaveLook(std::mem::take(look_name)));
        }
        // Glide: how a recalled Look arrives. One wrap-aware allocation for
        // the label and combo (see the Style picker below).
        ui.add_space(6.0);
        ui.allocate_ui(egui::vec2(130.0, 22.0), |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Glide").size(11.5).color(MUTED));
                egui::ComboBox::from_id_salt("look_glide")
                    .selected_text(egui::RichText::new(s.look_glide.label()).size(11.5))
                    .width(72.0)
                    .show_ui(ui, |ui| {
                        for g in crate::looks::Glide::ALL {
                            ui.selectable_value(&mut s.look_glide, g, g.label());
                        }
                    })
                    .response
                    .on_hover_text(
                        "How a Look arrives: Cut changes everything at once. A glide blends the palette \
                         and effect amount over a beat or bar(s), swaps the dancer halfway, and changes \
                         the scene on the closing beat.",
                    );
            });
        });
        // Style: steers the auto-pilot's scene pool, palettes and pacing.
        let cat = crate::styles::catalog();
        if !cat.themes.is_empty() {
            // Space, not a separator: when Style wraps to its own line a
            // separator was left dangling at the end of the first (720 pt).
            ui.add_space(10.0);
            // ComboBox::show_ui is a ui.horizontal inside, which never wraps: in
            // this wrapped row it spilled under the inspector at 720 pt (i9 test).
            // One wrap-aware allocation keeps the label and the combo together.
            ui.allocate_ui(egui::vec2(190.0, 22.0), |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Style").size(11.5).color(MUTED));
                    let now = s
                        .style
                        .as_deref()
                        .and_then(|id| cat.theme(id))
                        .map(|t| t.name.as_str())
                        .unwrap_or("Off");
                    egui::ComboBox::from_id_salt("style_pick")
                        .selected_text(egui::RichText::new(now).size(11.5))
                        .width(130.0)
                        .show_ui(ui, |ui| {
                            if ui.selectable_label(s.style.is_none(), "Off").clicked() {
                                crate::styles::select(s, None);
                            }
                            for t in &cat.themes {
                                let on = s.style.as_deref() == Some(t.id.as_str());
                                if ui.selectable_label(on, &t.name).on_hover_text(&t.about).clicked() {
                                    crate::styles::select(s, Some(t.id.clone()));
                                }
                            }
                        })
                        .response
                        .on_hover_text("Steers which scenes and colours Auto picks, and how fast it cuts. Choosing one puts the palette on Auto, unless Follow artwork is ticked.");
                });
            });
            // Follow artwork: the `art` palette (the now-playing cover's
            // colours). It is the palette setting itself, so the popover,
            // Looks and the remote all agree with it.
            let mut art = s.palette == crate::palettes::ART;
            if ui
                .checkbox(&mut art, egui::RichText::new("Follow artwork").size(11.5))
                .on_hover_text(
                    "Colours from the cover of the track now playing, fading to each new cover over a bar. \
                     With no cover, the Style's colours (or Auto) are used. Unticking goes back to Auto.",
                )
                .changed()
            {
                s.palette = if art { crate::palettes::ART } else { crate::palettes::AUTO }.to_string();
            }
        }
        if let Some(n) = &st.look_notice {
            ui.label(egui::RichText::new(n).size(10.5).color(egui::Color32::from_rgb(230, 170, 70)));
        }
    });
}

/// More Looks off either end of the strip: fade the edge into the panel
/// and paint a small arrow (no font glyphs, see AGENTS.md), so a clipped
/// button reads as "scrolls" rather than a layout bug (median, 12 Looks).
fn scroll_edges<R>(ui: &egui::Ui, out: &egui::scroll_area::ScrollAreaOutput<R>) {
    use crate::ui_theme::*;
    let r = out.inner_rect;
    let max = (out.content_size.x - r.width()).max(0.0);
    let x = out.state.clamped_offset().x;
    let p = ui.painter_at(r);
    let bg = ui.visuals().panel_fill;
    let w = 28.0;
    for (show, left) in [(x > 1.0, true), (x < max - 1.0, false)] {
        if !show {
            continue;
        }
        // Fade: thin opaque-to-clear slices toward the content.
        for i in 0..14 {
            let t = i as f32 / 14.0;
            let a = ((1.0 - t) * 230.0) as u8;
            let x0 = if left { r.left() + t * w } else { r.right() - (t + 1.0 / 14.0) * w };
            let slice = egui::Rect::from_min_size(egui::pos2(x0, r.top()), egui::vec2(w / 14.0 + 0.5, r.height()));
            p.rect_filled(slice, 0.0, egui::Color32::from_rgba_unmultiplied(bg.r(), bg.g(), bg.b(), a));
        }
        let cy = r.center().y;
        let tip = if left { r.left() + 4.0 } else { r.right() - 4.0 };
        let back = if left { tip + 5.0 } else { tip - 5.0 };
        p.add(egui::Shape::convex_polygon(
            vec![egui::pos2(tip, cy), egui::pos2(back, cy - 5.0), egui::pos2(back, cy + 5.0)],
            MUTED,
            egui::Stroke::NONE,
        ));
    }
}

fn perform_tab(
    ui: &mut egui::Ui,
    s: &mut Settings,
    st: &Status,
    scenes: &[String],
    heavy: &[bool],
    heavy_ok: bool,
    filter: &mut String,
    chip: &mut LibChip,
    look_name: &mut String,
    thumbs: &mut HashMap<String, egui::TextureHandle>,
    want: &mut HashMap<String, Instant>,
    cmd: &mut Vec<UiCommand>,
) {
    use crate::ui_theme::*;
    let date = today();
    let heavy_on = match s.heavy_scenes {
        Tristate::Auto => heavy_ok,
        Tristate::On => true,
        Tristate::Off => false,
    };
    let facets=live::studio::filters(ui,s);
    let q = filter.to_lowercase();
    let camera_enabled = !s.camera.trim().is_empty();
    let available = (0..scenes.len()).filter(|&i| crate::camera::scene_visible(&scenes[i], camera_enabled));
    let total = available.clone().count();
    let shown: Vec<usize> = available.clone()
        .filter(|&i| {
            let n = &scenes[i];
            if !facets.matches(n,s.desk.studio.ratings.get(n).copied().unwrap_or(0),st.desk.recent.contains(&i)) {return false}
            if !q.is_empty() {
                let t = st.scene_titles.get(i).map(String::as_str).unwrap_or(n);
                if !n.to_lowercase().contains(&q) && !t.to_lowercase().contains(&q) {
                    return false;
                }
            }
            let is_heavy = heavy.get(i).copied().unwrap_or(false);
            match *chip {
                LibChip::All => true,
                LibChip::Flat => !is_heavy,
                LibChip::Heavy => is_heavy,
                LibChip::Seasonal => in_season(n, date).is_some(),
                LibChip::Fav => s.favourite_scenes.iter().any(|f| f == n),
                LibChip::Video => n.starts_with("video_"),
            }
        })
        .collect();
    let camera_live = crate::camera::LIVE.load(std::sync::atomic::Ordering::Relaxed);
    let rotating: Vec<usize> = available
        .filter(|&i| {
            // Video scenes rotate only with their clip on disk (the same
            // gate as the auto-pilot's).
            crate::camera::scene_visible(&scenes[i], camera_live)
                && crate::video::scene_ready(&scenes[i])
                && !s.disabled_scenes.contains(&scenes[i])
                && if heavy.get(i).copied().unwrap_or(false) {
                    heavy_on
                } else {
                    s.flat_scenes
                }
        })
        .collect();
    let in_rotation = rotating.len();
    // With a Style on, say how many of those Auto may actually pick from.
    let style_note = {
        let cat = crate::styles::catalog();
        match crate::styles::active(s, cat) {
            Some(t) if s.mode != crate::config::Mode::Manual => {
                let n = rotating.iter().filter(|&&i| t.scenes.matches(&scenes[i], &cat.tags)).count();
                format!(" · {} Style: Auto picks from {n}", t.name)
            }
            _ => String::new(),
        }
    };

    looks_strip(ui, s, st, look_name, cmd);

    // Toolbar: search field, filter pills (active one is bright, like the
    // mockup), then the stats line with all on/off at its right edge.
    // horizontal_wrapped: a non-wrapping row that overflows its allocation
    // re-expands the parent's cursor and the grid would slide back under
    // the inspector at narrow widths.
    ui.horizontal_wrapped(|ui| {
        ui.add_space(2.0);
        ui.add(
            egui::TextEdit::singleline(filter)
                .desired_width((ui.available_width() * 0.5).min(320.0))
                .hint_text(format!("filter {total} scenes…")),
        );
        for (c, l) in [
            (LibChip::All, "All"),
            (LibChip::Flat, "2D"),
            (LibChip::Heavy, "3D"),
            (LibChip::Seasonal, "Seasonal"),
            (LibChip::Fav, "fav"),
            (LibChip::Video, "Video"),
        ] {
            let on = *chip == c;
            let b = egui::Button::new(
                egui::RichText::new(l)
                    .size(11.5)
                    .color(if on { INSET } else { MUTED }),
            )
            .fill(if on { TEXT } else { RAISED })
            .corner_radius(egui::CornerRadius::same(9));
            if ui.add(b).clicked() {
                *chip = c;
            }
        }
        // Rotation rules live beside the filters they affect (mockup 1b).
        let rules = ui.add(
            egui::Button::new(egui::RichText::new("rules").size(11.5).color(MUTED))
                .fill(RAISED)
                .corner_radius(egui::CornerRadius::same(9)),
        );
        rules.clone().on_hover_text("Which scene sets may rotate in");
        egui::Popup::menu(&rules).show(|ui| {
            ui.set_min_width(230.0);
            ui.label(
                egui::RichText::new("rotation rules")
                    .size(10.0)
                    .color(crate::ui_theme::FAINT),
            );
            ui.add_space(4.0);
            ui.label(egui::RichText::new("Seasonal").size(11.5).color(MUTED));
            segmented_wide(
                ui,
                &mut s.seasonal,
                &[
                    (Seasonal::Auto, "auto"),
                    (Seasonal::Always, "always"),
                    (Seasonal::Off, "off"),
                ],
            );
            ui.label(egui::RichText::new("3D (raymarched)").size(11.5).color(MUTED));
            segmented_wide(
                ui,
                &mut s.heavy_scenes,
                &[
                    (Tristate::Auto, "auto"),
                    (Tristate::On, "on"),
                    (Tristate::Off, "off"),
                ],
            );
            ui.label(egui::RichText::new("2D").size(11.5).color(MUTED));
            segmented_wide(ui, &mut s.flat_scenes, &[(true, "on"), (false, "off")]);
            ui.label(
                egui::RichText::new(if heavy_ok {
                    "GPU is fine with 3D scenes"
                } else {
                    "auto: 3D scenes are off — weak GPU"
                })
                .size(10.0)
                .color(crate::ui_theme::FAINT),
            );
        });
    });
    // Stats line: counts left, all on/off at the library's right edge.
    // They act on the scenes shown (the chip and the search), so "all off",
    // then Video, then "all on" leaves only the video scenes rotating.
    let scope = if shown.len() == total { "all" } else { "shown" };
    let stats = format!(
        "{} shown · {} of {} in rotation{} · click to preview · toggle to add/remove from rotation",
        shown.len(), in_rotation, total, style_note
    );
    let width = ui.available_width();
    let actions = if scope == "all" { 102.0 } else { 136.0 };
    ui.horizontal(|ui| {
        let label = ellipsize(ui.painter(), &stats, &egui::FontId::proportional(10.5),
            (width - actions - ui.spacing().item_spacing.x).max(0.0));
        ui.label(egui::RichText::new(label).size(10.5).color(FAINT)).on_hover_text(stats);
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), 20.0),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                if ui
                    .add(egui::Button::new(
                        egui::RichText::new(format!("{scope} off")).size(11.0).color(ACCENT),
                    ).fill(egui::Color32::TRANSPARENT).frame(false))
                    .clicked()
                {
                    for &i in &shown {
                        if !s.disabled_scenes.contains(&scenes[i]) {
                            s.disabled_scenes.push(scenes[i].clone());
                        }
                    }
                }
                ui.label(egui::RichText::new("·").size(11.0).color(FAINT));
                if ui
                    .add(egui::Button::new(
                        egui::RichText::new(format!("{scope} on")).size(11.0).color(ACCENT),
                    ).fill(egui::Color32::TRANSPARENT).frame(false))
                    .clicked()
                {
                    s.disabled_scenes.retain(|n| !shown.iter().any(|&i| &scenes[i] == n));
                }
            },
        );
    });
    ui.add_space(2.0);

    // Thumbnail grid — fluid: columns fill the available width, tiles
    // stretch to fit. The scrollbar appears when needed; the x-offset is
    // pinned because a stray horizontal offset has no bar to undo it.
    const GAP: f32 = 10.0;
    const MIN_TILE: f32 = 140.0;
    // Non-floating bar so it reserves width instead of overlaying the last
    // column; a small outer margin keeps it off the inspector edge. (Set on
    // the parent — inside the closure it's too late for the ScrollArea.)
    ui.spacing_mut().scroll.floating = false;
    ui.spacing_mut().scroll.bar_outer_margin = 4.0;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .horizontal_scroll_offset(0.0)
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(GAP, GAP);
            let avail = ui.available_width();
            let cols = ((avail + GAP) / MIN_TILE).floor().max(2.0) as usize;
            let tile_w = (avail - GAP * (cols - 1) as f32) / cols as f32;
            for chunk in shown.chunks(cols) {
                ui.horizontal(|ui| {
                    for &i in chunk {
                        scene_tile(
                            ui,
                            s,
                            st,
                            i,
                            scenes[i].as_str(),
                            st.scene_titles
                                .get(i)
                                .map(String::as_str)
                                .unwrap_or(&scenes[i]),
                            heavy.get(i).copied().unwrap_or(false),
                            heavy_on,
                            date,
                            tile_w,
                            thumbs,
                            want,
                            cmd,
                        );
                    }
                });
            }
            ui.add_space(4.0);
        });
}

/// A 16:9 scene thumbnail (or striped placeholder) painted through a
/// rect-clipped painter so nothing bleeds past the frame. Shared by the
/// library tiles, inspector preview, and Pads now/next cards.
fn scene_thumb(
    ui: &egui::Ui,
    rect: egui::Rect,
    key: &str,
    dim: f32,
    thumbs: &mut HashMap<String, egui::TextureHandle>,
    want: &mut HashMap<String, Instant>,
    cmd: &mut Vec<UiCommand>,
) {
    use crate::ui_theme::*;
    let p = ui.painter_at(rect);
    if let Some(tex) = thumb_tex(ui, thumbs, want, key, cmd) {
        p.image(
            tex,
            rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE.gamma_multiply(dim),
        );
    } else {
        // Diagonal stripes as a stand-in until the thumbnail lands.
        p.rect_filled(rect, 4.0, RAISED);
        let mut x = rect.min.x - rect.height();
        while x < rect.max.x {
            p.line_segment(
                [
                    egui::pos2(x, rect.max.y),
                    egui::pos2(x + rect.height(), rect.min.y),
                ],
                egui::Stroke::new(10.0, HOVER.gamma_multiply(0.6 * dim)),
            );
            x += 26.0;
        }
    }
    p.rect_stroke(
        rect,
        4.0,
        egui::Stroke::new(1.0, BORDER),
        egui::StrokeKind::Inside,
    );
}

/// Truncate `text` to `max_w` with an ellipsis, measured with real
/// galleys and safe for multi-byte characters (never slices mid-char).
fn ellipsize(p: &egui::Painter, text: &str, font: &egui::FontId, max_w: f32) -> String {
    let measure = |s: String| {
        p.layout_no_wrap(s, font.clone(), egui::Color32::WHITE)
            .size()
            .x
    };
    if measure(text.to_string()) <= max_w {
        return text.to_string();
    }
    let mut out = String::new();
    for ch in text.chars() {
        if measure(format!("{out}{ch}…")) > max_w {
            break;
        }
        out.push(ch);
    }
    format!("{out}…")
}

/// Elide `text` from the middle — head and tail both survive, so a
/// meaningful suffix (e.g. `_mir`) isn't the part that gets lost.
/// At most `n` characters of `t`, with an ellipsis if cut (for labels in a
/// fixed-width card, where no painter is at hand).
fn clip_chars(t: &str, n: usize) -> String {
    if t.chars().count() <= n {
        t.to_string()
    } else {
        format!("{}…", t.chars().take(n.saturating_sub(1)).collect::<String>())
    }
}

fn elide_mid(p: &egui::Painter, text: &str, font: &egui::FontId, max_w: f32) -> String {
    let measure = |s: &str| {
        p.layout_no_wrap(s.to_string(), font.clone(), egui::Color32::WHITE)
            .size()
            .x
    };
    if measure(text) <= max_w {
        return text.to_string();
    }
    let mut head = String::new();
    for ch in text.chars() {
        if measure(&format!("{head}{ch}…")) > max_w {
            break;
        }
        head.push(ch);
    }
    let mut tail = String::new();
    for ch in text.chars().rev() {
        if measure(&format!("{head}…{ch}{tail}")) > max_w {
            break;
        }
        tail.insert(0, ch);
    }
    format!("{head}…{tail}")
}

/// Elide `text` from the left — keeps the tail (filename) visible, drops
/// leading directories behind a leading ellipsis.
fn elide_left(p: &egui::Painter, text: &str, font: &egui::FontId, max_w: f32) -> String {
    let measure = |s: &str| {
        p.layout_no_wrap(s.to_string(), font.clone(), egui::Color32::WHITE)
            .size()
            .x
    };
    if measure(text) <= max_w {
        return text.to_string();
    }
    let mut tail = String::new();
    for ch in text.chars().rev() {
        if measure(&format!("…{ch}{tail}")) > max_w {
            break;
        }
        tail.insert(0, ch);
    }
    format!("…{tail}")
}

/// Width of `text` in `font`, measured with a real galley.
fn text_w(p: &egui::Painter, text: &str, font: &egui::FontId) -> f32 {
    p.layout_no_wrap(text.to_string(), font.clone(), egui::Color32::WHITE)
        .size()
        .x
}

/// One scene-library tile: thumbnail, type tag, rotation checkbox, name.
/// Click cuts to the scene; right-click or shift-click queues it as the
/// next scene (mockup 1b).
#[allow(clippy::too_many_arguments)]
fn scene_tile(
    ui: &mut egui::Ui,
    s: &mut Settings,
    st: &Status,
    i: usize,
    name: &str,
    title: &str,
    is_heavy: bool,
    heavy_on: bool,
    date: (u32, u32),
    w: f32,
    thumbs: &mut HashMap<String, egui::TextureHandle>,
    want: &mut HashMap<String, Instant>,
    cmd: &mut Vec<UiCommand>,
) {
    use crate::ui_theme::*;
    let img_h = (w - 10.0) * 9.0 / 16.0;
    let h = 5.0 + img_h + 5.0 + 15.0 + 4.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::click());
    let p = ui.painter();
    let live = i == st.scene;
    let queued = st.next_scene == Some(i);
    let on = !s.disabled_scenes.iter().any(|d| d == name);
    let seasonal = in_season(name, date).is_some();
    // Can't join rotation at all — dimmed and click does nothing.
    let blocked = (is_heavy && !heavy_on) || (!is_heavy && !s.flat_scenes);
    let dim = if blocked || !on { 0.45 } else { 1.0 };

    p.rect_filled(rect, 6.0, CARD);
    let img_r = egui::Rect::from_min_size(rect.min + egui::vec2(5.0, 5.0), egui::vec2(w - 10.0, img_h));
    let key = format!("scene:{name}");
    if s.desk.animated
        && resp.hovered()
        && !blocked
        && !s.desk.cue_library
        && !st.desk.rehearse
        && !name.starts_with("camera_")
    {
        ui.ctx().data_mut(|d| {
            let dwell = egui::Id::unique("hover_dwell");
            let (j, start, last) =
                d.get_temp::<(usize, Instant, Instant)>(dwell)
                    .unwrap_or((i, Instant::now(), Instant::now()));
            let start = if i != j || last.elapsed() > Duration::from_millis(150) {
                Instant::now()
            } else {
                start
            };
            d.insert_temp(dwell, (i, start, Instant::now()));
            if start.elapsed() >= Duration::from_millis(220) {
                d.insert_temp(egui::Id::unique("preview_hover"), i);
            }
        });
    }
    if s.desk.animated
        && resp.hovered()
        && let Some((id, _)) = st.views[1].filter(|(_, j)| *j == i)
    {
        live::image(ui, img_r, id);
    } else {
        scene_thumb(ui, img_r, &key, dim, thumbs, want, cmd);
    }

    // Type tag, top-left over the thumbnail. Plain ASCII-ish labels — the
    // bundled font has no ❄ glyph.
    let tag = if seasonal {
        "season"
    } else if name.starts_with("video_") {
        "video"
    } else if is_heavy {
        "3D"
    } else {
        "2D"
    };
    let tag_font = egui::FontId::monospace(9.0);
    let tag_w = text_w(p, tag, &tag_font) + 8.0;
    let tag_r =
        egui::Rect::from_min_size(img_r.min + egui::vec2(4.0, 4.0), egui::vec2(tag_w, 13.0));
    p.rect_filled(tag_r, 3.0, INSET.gamma_multiply(0.85));
    p.text(
        tag_r.center(),
        egui::Align2::CENTER_CENTER,
        tag,
        tag_font.clone(),
        if seasonal { LANE_FX } else { MUTED },
    );
    // The GPU baseline measured this one under 30 fps on this machine —
    // say so on the tile (the check already switched it out of rotation).
    let slow = st.perf_slow.iter().any(|n| n == name);
    if slow {
        let sw = text_w(p, "slow", &tag_font) + 8.0;
        let slow_r = egui::Rect::from_min_size(
            egui::pos2(tag_r.max.x + 4.0, tag_r.min.y),
            egui::vec2(sw, 13.0),
        );
        p.rect_filled(slow_r, 3.0, WARN.gamma_multiply(0.25));
        p.text(
            slow_r.center(),
            egui::Align2::CENTER_CENTER,
            "slow",
            tag_font,
            WARN,
        );
    }

    // Favourite star, left of the checkbox — drawn, not a glyph (the
    // bundled font has no ★). Filled amber when starred.
    let fav = s.favourite_scenes.iter().any(|f| f == name);
    let star_r = egui::Rect::from_center_size(
        egui::pos2(img_r.max.x - 32.0, img_r.min.y + 12.0),
        egui::vec2(15.0, 15.0),
    );
    let star = ui.interact(star_r, resp.id.with("fav"), egui::Sense::click());
    let star_clicked = star.clicked();
    let pts: Vec<egui::Pos2> = (0..10)
        .map(|i| {
            let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
            let r = if i % 2 == 0 { 6.5 } else { 2.9 };
            star_r.center() + egui::vec2(a.cos() * r, a.sin() * r)
        })
        .collect();
    if fav {
        p.add(egui::Shape::convex_polygon(pts, WARN, egui::Stroke::NONE));
    } else {
        p.add(egui::Shape::closed_line(
            pts,
            egui::Stroke::new(
                1.0,
                if star.hovered() { MUTED } else { FAINT.gamma_multiply(0.7) },
            ),
        ));
    }
    if star_clicked {
        if fav {
            s.favourite_scenes.retain(|f| f != name);
        } else {
            s.favourite_scenes.push(name.to_string());
        }
    }
    star.on_hover_text(if fav {
        "Starred — click to unfavourite"
    } else {
        "Favourite — shows under the fav filter"
    });

    // Rotation checkbox, top-right — register the interact after the tile so
    // it wins the click inside its rect.
    let cb_r = egui::Rect::from_min_size(
        egui::pos2(img_r.max.x - 20.0, img_r.min.y + 4.0),
        egui::vec2(16.0, 16.0),
    );
    let cb = ui.interact(cb_r, resp.id.with("rot"), egui::Sense::click());
    let cb_clicked = cb.clicked();
    paint_check(p, cb_r, on);
    if cb_clicked {
        if on {
            s.disabled_scenes.push(name.to_string());
        } else {
            s.disabled_scenes.retain(|d| d != name);
        }
    }
    cb.on_hover_text(if on {
        "In rotation — click to leave it out"
    } else {
        "Out of rotation — click to include it"
    });

    // Name row under the thumbnail — ellipsized with real galley metrics.
    let name_font = egui::FontId::monospace(11.0);
    let live_w = if live || queued {
        text_w(p, "LIVE", &egui::FontId::proportional(9.0)) + 10.0
    } else {
        0.0
    };
    let shown = ellipsize(p, title, &name_font, w - 12.0 - live_w);
    p.text(
        egui::pos2(rect.min.x + 6.0, img_r.max.y + 9.0),
        egui::Align2::LEFT_TOP,
        shown,
        name_font,
        if live {
            ACCENT
        } else {
            TEXT.gamma_multiply(dim)
        },
    );
    if live {
        p.text(
            egui::pos2(rect.max.x - 6.0, img_r.max.y + 9.0),
            egui::Align2::RIGHT_TOP,
            "LIVE",
            egui::FontId::proportional(9.0),
            ACCENT,
        );
    } else if queued {
        p.text(
            egui::pos2(rect.max.x - 6.0, img_r.max.y + 9.0),
            egui::Align2::RIGHT_TOP,
            "NEXT",
            egui::FontId::proportional(9.0),
            BREAKDOWN,
        );
    }
    p.rect_stroke(
        rect,
        6.0,
        egui::Stroke::new(
            if live { 1.5 } else { 1.0 },
            if live {
                ACCENT
            } else if queued {
                BREAKDOWN
            } else {
                BORDER
            },
        ),
        egui::StrokeKind::Inside,
    );
    let stars=s.desk.studio.ratings.get(name).copied().unwrap_or(0);
    let recent=st.desk.recent.contains(&i) && !live;
    let rate_box=egui::Rect::from_min_size(img_r.left_bottom()+egui::vec2(3.,-22.), egui::vec2(46.,19.));
    let rating=ui.interact(rate_box,resp.id.with("rate"),egui::Sense::click());
    if stars>0 || recent || resp.hovered() || rating.hovered() {
        p.rect_filled(rate_box,3.,INSET);
        let label=if stars>0 {format!("{stars} / 5")} else if recent {"Recent".into()} else {"Rate".into()};
        p.text(rate_box.center(),egui::Align2::CENTER_CENTER,label,egui::FontId::proportional(10.),if stars>0{WARN}else{MUTED});
    }
    egui::Popup::menu(&rating).show(|ui|live::studio::rating(ui,s,name));
    let queued_click = resp.secondary_clicked() || (resp.clicked() && ui.input(|i| i.modifiers.shift));
    let audition = s.desk.cue_library || st.desk.rehearse;
    if audition && (resp.clicked() || queued_click) && !cb_clicked && !star_clicked && !blocked {
        cmd.push(UiCommand::Desk(crate::desk::Command::Preview(i)));
    } else if queued_click && !blocked {
        cmd.push(UiCommand::QueueNext(i));
    } else if resp.clicked() && !cb_clicked && !star_clicked && !blocked {
        cmd.push(UiCommand::GoToScene(i));
    }
    resp.on_hover_text(if blocked {
        format!("{title} ({name}) — out of rotation (scene set off)")
    } else if audition {
        format!("{title} · click to preview privately")
    } else if slow {
        format!("{title} ({name}) — under 30 fps in the GPU check · click to cut anyway")
    } else {
        format!("{title} ({name}) — click to cut · right-click to play next")
    });
}

/// Mockup 1b right column: live preview, transport, summary rows that
/// navigate to the owning settings tab, and a collapsible director &amp;
/// sync section — Blackout / Fullscreen pinned to the foot.
#[allow(clippy::too_many_arguments)]
fn inspector(
    ui: &mut egui::Ui,
    s: &mut Settings,
    st: &Status,
    scenes: &[String],
    tab: &mut Tab,
    cmd: &mut Vec<UiCommand>,
) {
    use crate::ui_theme::*;
    // Pinned foot: reserve the button row, scroll the rest above it.
    let foot_h = 38.0;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .max_height(ui.available_height() - foot_h)
        .horizontal_scroll_offset(0.0)
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
        .show(ui, |ui| {
            ui.spacing_mut().scroll.floating = false;
            inspector_body(ui, s, st, scenes, tab, cmd);
        });

    // Blackout + Fullscreen, always reachable (1b foot).
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let bw = ((ui.available_width() - ui.spacing().item_spacing.x) / 2.0).max(40.0);
        let bo = egui::Button::new(
            egui::RichText::new("Blackout").size(12.0).color(if st.blackout {
                DANGER
            } else {
                TEXT
            }),
        )
        .fill(if st.blackout { DANGER_BG } else { RAISED })
        .corner_radius(egui::CornerRadius::same(5));
        if ui.add_sized([bw, 30.0], bo).clicked() {
            cmd.push(UiCommand::Do(Action::Blackout));
        }
        let fs = egui::Button::new(egui::RichText::new("Fullscreen").size(12.0).color(TEXT))
            .fill(RAISED)
            .corner_radius(egui::CornerRadius::same(5));
        if ui.add_sized([bw, 30.0], fs).clicked() {
            cmd.push(UiCommand::Do(Action::Fullscreen));
        }
    });
}

/// Everything in the inspector above the pinned foot buttons.
#[allow(clippy::too_many_arguments)]
fn inspector_body(
    ui: &mut egui::Ui,
    s: &mut Settings,
    st: &Status,
    scenes: &[String],
    tab: &mut Tab,
    cmd: &mut Vec<UiCommand>,
) {
    use crate::ui_theme::*;
    // Live preview with the accent frame + a "live output" caption baked
    // into its lower-left corner (mockup 1b).
    let name = scenes.get(st.scene).cloned().unwrap_or_default();
    let title = st.scene_titles.get(st.scene).cloned().unwrap_or_else(|| name.clone());
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, w * 9.0 / 16.0), egui::Sense::hover());
    if let Some((id, _)) = st.views[0] {
        live::image(ui, live::fit(rect, st.desk.aspect), id);
    } else {
        ui.painter().rect_filled(rect, 6., INSET);
    }
    ui.painter()
        .rect_stroke(rect, 6.0, egui::Stroke::new(1.5, ACCENT), egui::StrokeKind::Inside);
    let p = ui.painter();
    let cap = if st.views[0].is_some() {
        "ON AIR"
    } else {
        "Waiting for output"
    };
    let cap_font = egui::FontId::monospace(10.0);
    let cap_w = text_w(p, cap, &cap_font) + 14.0;
    let cap_r = egui::Rect::from_min_max(
        egui::pos2(rect.min.x + 6.0, rect.max.y - 22.0),
        egui::pos2(rect.min.x + 6.0 + cap_w, rect.max.y - 6.0),
    );
    p.rect_filled(cap_r, 4.0, INSET.gamma_multiply(0.85));
    p.text(cap_r.center(), egui::Align2::CENTER_CENTER, cap, cap_font, MUTED);

    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut s.desk.cue_library, "Preview first");
        ui.checkbox(&mut s.desk.animated, "Animate hover");
    });
    if s.desk.cue_library || st.desk.rehearse || st.desk.due.is_some() {
        if let Some(i) = st.desk.preview.or(st.next_scene) {
            let (r, _) = ui.allocate_exact_size(egui::vec2(w, w * 0.36), egui::Sense::hover());
            live::cue_image(ui, r, st, i);
            ui.small(format!(
                "Preview · {}",
                st.scene_titles.get(i).map_or("", String::as_str)
            ));
        }
        live::transport(ui, st, cmd);
    }
    // Name left, "bar N of M" right — then the thin cut-progress bar.
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(&title).monospace().size(16.0).strong())
            .on_hover_text(&name);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if st.bars_total > 0 {
                ui.label(
                    egui::RichText::new(format!("bar {} of {}", st.bar_in_scene, st.bars_total))
                        .monospace()
                        .size(11.0)
                        .color(MUTED),
                );
            }
        });
    });
    if st.bars_total > 0 {
        let frac = (st.bar_in_scene as f32 / st.bars_total.max(1) as f32).clamp(0.0, 1.0);
        let (br, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), 4.0),
            egui::Sense::hover(),
        );
        let pp = ui.painter();
        pp.rect_filled(br, 2.0, INSET);
        pp.rect_filled(
            egui::Rect::from_min_size(br.min, egui::vec2(br.width() * frac, br.height())),
            2.0,
            ACCENT,
        );
    } else {
        ui.label(
            egui::RichText::new(match s.mode {
                Mode::Static => "static — held until you change it",
                Mode::Manual => "manual — nothing changes by itself",
                Mode::Auto => "",
            })
            .size(11.0)
            .color(MUTED),
        );
    }

    // Next-scene line left; a breakdown pill sits at the right edge.
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        if let Some(nx) = st.next_scene {
            let nx_title = st
                .scene_titles
                .get(nx)
                .map(String::as_str)
                .or_else(|| scenes.get(nx).map(String::as_str))
                .unwrap_or("?");
            let mut raw = format!("next → {nx_title}");
            // The pill already explains a breakdown. Leave space for the scene name.
            if !st.next_reason.is_empty() && !(st.calm > 0.5 && st.next_reason == "breakdown") {
                raw.push_str(&format!(" · {}", st.next_reason));
            }
            let font = egui::FontId::monospace(11.0);
            let reserve = if st.calm > 0.5 { 80.0 } else { 0.0 };
            let shown = ellipsize(ui.painter(), &raw, &font, ui.available_width() - reserve);
            ui.label(egui::RichText::new(shown).size(11.0).color(ACCENT).monospace())
                .on_hover_text(raw);
        } else {
            ui.label(
                egui::RichText::new(bar_progress_line(st)).size(11.0).color(FAINT),
            );
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if st.calm > 0.5 {
                pill(ui, "breakdown", BREAKDOWN, BREAKDOWN_BG);
            }
        });
    });
    ui.add_space(4.0);

    if !name.is_empty() && name != "void" {
        // A cut closes the old scene's menu rather than applying an edit
        // to the next scene under a stationary pointer.
        ui.push_id(&name, |ui| {
            ui.horizontal(|ui| {
                let bars = s.bars_for(&name);
                let label = bars.map_or_else(|| "Timing · Auto".to_owned(), |n| format!("Timing · {n} bars"));
                ui.menu_button(label, |ui| {
                    ui.strong("This scene in Random Auto");
                    if ui.selectable_label(bars.is_none(), "Follow normal pacing").clicked() {
                        s.scene_bars.remove(&name);
                        ui.close();
                    }
                    for n in [2, 4, 8, 16, 32] {
                        if ui.selectable_label(bars == Some(n), format!("{n} bars")).clicked() {
                            s.scene_bars.insert(name.clone(), n);
                            ui.close();
                        }
                    }
                    ui.small("Drops and queued cuts can land earlier.");
                }).response.on_hover_text("Set the normal hold for this scene. Other scenes keep their Style timing.");
                let info = if let Some(v) = &st.variation {
                    format!("Auto · {}", v.label)
                } else if s.palette == crate::palettes::AUTO {
                    format!("Palette · {}", st.palette_now)
                } else {
                    String::new()
                };
                if !info.is_empty() {
                    let shown = ellipsize(ui.painter(), &info, &egui::FontId::proportional(11.0), ui.available_width());
                    ui.label(egui::RichText::new(shown).size(11.0).color(MUTED)).on_hover_text(info);
                }
            });
        });
        ui.add_space(3.);
    }

    // Prev / Next — Next carries the accent like the mockup.
    ui.horizontal(|ui| {
        let bw = ((ui.available_width() - ui.spacing().item_spacing.x) / 2.0).max(40.0);
        if ui
            .add_sized([bw, 28.0], egui::Button::new("< Prev"))
            .clicked()
        {
            cmd.push(UiCommand::Do(Action::PrevScene));
        }
        if ui
            .add_sized([bw, 28.0], egui::Button::new("Next >").fill(ACCENT_SEL))
            .clicked()
        {
            cmd.push(UiCommand::Do(Action::NextScene));
        }
    });

    ui.add_space(8.0);
    // The rotoscope look, on the scene: while Camera Rotoscope is on air,
    // or the camera layer is rotoscoped over whatever is.
    let on_air = scenes.get(st.scene).map(String::as_str).unwrap_or("");
    // (The layer is off on camera scenes: they show their own controls.)
    let layer_roto = s.camera_roto
        && s.camera_layer != crate::config::CamLayer::Off
        && !s.camera.is_empty()
        && !on_air.starts_with("camera_")
        && crate::camera::scene_params(on_air).is_empty();
    if (on_air == "camera_roto" && !s.camera.is_empty()) || layer_roto {
        roto_controls(ui, s, if on_air == "camera_roto" { "Camera Rotoscope" } else { "camera layer · rotoscope" });
        ui.add_space(8.0);
    } else if !s.camera.is_empty() && !crate::camera::scene_params(on_air).is_empty() {
        let title = st.scene_titles.get(st.scene).map(String::as_str).unwrap_or(on_air);
        camera_scene_controls(ui, s, on_air, title);
        ui.add_space(8.0);
    }
    section_label(ui, "controls");
    card().show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        // Quick switches first, so they're in view without scrolling (the
        // Accents box sat below the fold at the card's foot). In a bounded
        // box: a bare `ui.horizontal` here widened the column and pushed the
        // scene grid's scrollbar under it (AGENTS §7, egui layout rules).
        let qw = ui.available_width();
        ui.allocate_ui_with_layout(egui::vec2(qw, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.checkbox(&mut s.accent_auto, egui::RichText::new("Accents").size(12.0)).on_hover_text(
                "Auto picks an overlay that suits the scene. Choose overlays and strength on FX. Timeline shows have their own switch.",
            );
            ui.checkbox(&mut s.fx_auto, egui::RichText::new("Auto effects").size(12.0))
                .on_hover_text("A fresh post effect on every scene cut. Which ones: the FX page.");
        });
        ui.label(egui::RichText::new("Mode").size(12.0).color(MUTED));
        segmented_wide(
            ui,
            &mut s.mode,
            &[
                (Mode::Auto, "Auto"),
                (Mode::Static, "Static"),
                (Mode::Manual, "Manual"),
            ],
        );
        // The bar grid is the backstop pace — event cuts can land sooner.
        ui.label(egui::RichText::new("Default bars").size(12.0).color(MUTED))
            .on_hover_text("The Style and this scene's Timing can override the grid. Musical events can cut sooner.");
        segmented_wide(
            ui,
            &mut s.phrase_bars,
            &[(2u32, "2"), (4, "4"), (8, "8"), (16, "16"), (32, "32")],
        );
        if let Some(n) = style_override_note(s) {
            ui.label(egui::RichText::new(n).size(10.0).color(crate::ui_theme::FAINT));
        }
        ctl_row(ui, "Dancer", |ui| {
            // Button first via right-to-left so a long clip name can't push
            // it past the panel edge; the value gets the leftover width.
            let bw = 44.0;
            let vw = (ui.available_width() - bw - 8.0).max(40.0);
            ui.allocate_ui_with_layout(
                egui::vec2(vw, 20.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    let look = s.dancer_style.map(|i| STYLES[i]).unwrap_or("auto");
                    let clip_disp = st.clip_title.as_deref().or(st.clip.as_deref()).unwrap_or("off");
                    let val = format!(
                        "{clip_disp} · {look} · {:.0}%",
                        st.confidence * 100.0
                    );
                    let shown = ellipsize(
                        ui.painter(),
                        &val,
                        &egui::FontId::monospace(12.0),
                        vw - 4.0,
                    );
                    ui.label(egui::RichText::new(shown).monospace().size(12.0))
                        .on_hover_text(format!("{val} — routine · look · beat confidence"));
                },
            );
            if ui.button("next").clicked() {
                cmd.push(UiCommand::Do(Action::NextClip));
            }
        });
        // Look / Effect / Palette summarise and navigate to the owning
        // settings page — the inspector isn't a second settings panel.
        nav_row(
            ui,
            "Dancer look",
            s.dancer_style.map(|i| STYLES[i]).unwrap_or("auto").to_string(),
            || {
                *tab = Tab::Dancer;
            },
        );
        nav_row(
            ui,
            "Effect",
            if let Some((accent, _)) = &st.accent_now {
                let name = crate::config::titleize(accent);
                if st.fx == Fx::Off { name } else { format!("{} + {name}", st.fx.label()) }
            } else if let Some(m) = st.timed_fx {
                format!("{} · {:.0}%", m.fx.label(), m.wet * 100.)
            } else if s.fx_auto {
                format!("{} (auto)", st.fx.label())
            } else {
                st.fx.label().to_string()
            },
            || {
                *tab = Tab::Fx;
            },
        );
        // Palette row: a clickable gradient strip opening a swatch popover.
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Palette").size(12.0).color(MUTED));
            let w = ui.available_width();
            let (rect, resp) =
                ui.allocate_exact_size(egui::vec2(w, 18.0), egui::Sense::click());
            palette_fill(ui.painter_at(rect), rect, &s.palette);
            ui.painter().rect_stroke(
                rect,
                4.0,
                egui::Stroke::new(1.0, BORDER_HI),
                egui::StrokeKind::Inside,
            );
            let popup = egui::Popup::menu(&resp);
            resp.on_hover_text(format!("{} — click to pick a palette", s.palette));
            popup.show(|ui| {
                ui.set_min_width(280.0);
                let names: Vec<_> = crate::palettes::all_names().collect();
                for chunk in names.chunks(2) {
                    ui.horizontal(|ui| {
                        for name in chunk {
                            palette_swatch(ui, s, name, 132.0, 20.0);
                        }
                    });
                }
            });
        });
    });

    // Show controls (showparams.rs) while a native show is on air.
    if let Some(name) = scenes.get(st.scene).filter(|n| crate::showparams::has_controls(n)) {
        let title = st.scene_titles.get(st.scene).map(String::as_str).unwrap_or(name);
        ui.add_space(8.0);
        show_controls(ui, s, name, title, st.variation.as_deref(), cmd);
    }}

/// A camera scene's own controls (camera::scene_params), saved per scene.
fn camera_scene_controls(ui: &mut egui::Ui, s: &mut Settings, scene: &str, title: &str) {
    use crate::ui_theme::*;
    section_label(ui, "scene controls");
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        let slider_w = (ui.available_width() - 60.0 - 70.0).max(60.0);
        ui.label(egui::RichText::new(title).size(12.0).color(MUTED));
        for p in crate::camera::scene_params(scene) {
            let mut v = crate::camera::param_value(&s.show_params, scene, p);
            ctl_row(ui, p.label, |ui| {
                ui.spacing_mut().slider_width = slider_w;
                let sl = egui::Slider::new(&mut v, p.min..=p.max);
                let sl = if p.whole { sl.step_by(1.0).max_decimals(0) } else { sl.max_decimals(2) };
                if ui.add(sl).on_hover_text(p.tip).changed() {
                    s.show_params.entry(scene.to_string()).or_default().insert(p.id.to_string(), v);
                }
            });
        }
        let custom = s.show_params.get(scene).is_some_and(|m| !m.is_empty());
        if ui.add_enabled(custom, egui::Button::new("Reset")).clicked() {
            s.show_params.remove(scene);
        }
    });
}

/// The rotoscope look (`cam_roto`): one set for the Camera Rotoscope scene
/// and the rotoscoped camera layer, shown under the Perform preview.
fn roto_controls(ui: &mut egui::Ui, s: &mut Settings, title: &str) {
    use crate::ui_theme::*;
    section_label(ui, "scene controls");
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        // Width captured here, not inside the rows (layout rule, AGENTS.md).
        let slider_w = (ui.available_width() - 60.0 - 70.0).max(60.0);
        ui.label(egui::RichText::new(title).size(12.0).color(MUTED));
        let row = |ui: &mut egui::Ui, label: &str, tip: &str, body: &mut dyn FnMut(&mut egui::Ui) -> egui::Response| {
            ctl_row(ui, label, |ui| {
                ui.spacing_mut().slider_width = slider_w;
                body(ui).on_hover_text(tip);
            });
        };
        row(ui, "Amount", "How much of the cartoon look over the plain camera", &mut |ui| {
            ui.add(egui::Slider::new(&mut s.roto_amt, 0.0..=1.0))
        });
        row(ui, "Detail", "Low: only the big outlines and flat shapes. High: finer lines and shading", &mut |ui| {
            ui.add(egui::Slider::new(&mut s.roto_detail, 0.0..=1.0))
        });
        row(ui, "Ink", "How thick and dark the outlines are", &mut |ui| {
            ui.add(egui::Slider::new(&mut s.roto_ink, 0.0..=1.0))
        });
        row(ui, "Bands", "How many flat shades the colours are stepped into", &mut |ui| {
            ui.add(egui::Slider::new(&mut s.roto_bands, 2..=8))
        });
        row(ui, "Palette", "0: the camera's own colours. 1: the show's palette", &mut |ui| {
            ui.add(egui::Slider::new(&mut s.roto_pal, 0.0..=1.0))
        });
        if ui.button("Reset").clicked() {
            let d = Settings::default();
            (s.roto_amt, s.roto_ink, s.roto_detail, s.roto_bands, s.roto_pal) =
                (d.roto_amt, d.roto_ink, d.roto_detail, d.roto_bands, d.roto_pal);
        }
    });
}

/// A summary row — label left, monospaced value right, chevron — that
/// navigates to the tab owning the setting.
fn nav_row(ui: &mut egui::Ui, label: &str, value: String, go: impl FnOnce()) {
    use crate::ui_theme::*;
    let h = 24.0;
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, 4.0, HOVER.gamma_multiply(0.5));
    }
    let p = ui.painter();
    p.text(
        egui::pos2(rect.min.x + 2.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(12.0),
        MUTED,
    );
    let val_font = egui::FontId::monospace(12.0);
    let label_w = text_w(p, label, &egui::FontId::proportional(12.0));
    let value = ellipsize(p, &value, &val_font, (w - label_w - 26.0).max(0.0));
    let vw = text_w(p, &value, &val_font);
    p.text(
        egui::pos2(rect.max.x - 18.0 - vw, rect.center().y),
        egui::Align2::LEFT_CENTER,
        &value,
        val_font,
        TEXT,
    );
    p.text(
        egui::pos2(rect.max.x - 6.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        ">",
        egui::FontId::monospace(12.0),
        ACCENT,
    );
    if resp.clicked() {
        go();
    }
}

/// Paint a palette's gradient into `rect` through a clipped painter.
fn palette_fill(p: egui::Painter, rect: egui::Rect, palette: &str) {
    let lut = crate::palettes::lut(palette);
    let n = 32usize;
    for i in 0..n {
        let c = &lut[i * (crate::palettes::LUT_SIZE / n) * 4..];
        p.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(rect.min.x + rect.width() * i as f32 / n as f32, rect.min.y),
                egui::pos2(
                    rect.min.x + rect.width() * (i + 1) as f32 / n as f32 + 1.0,
                    rect.max.y,
                ),
            ),
            0.0,
            egui::Color32::from_rgb(c[0], c[1], c[2]),
        );
    }
}

// ---------------------------------------------------------------------------
// Pads view (mockup 1c): big BPM + beat blocks, NOW / UP NEXT, action pads,
// palette column on the right.
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn pads_view(
    ui: &mut egui::Ui,
    s: &mut Settings,
    st: &Status,
    scenes: &[String],
    look_name: &mut String,
    thumbs: &mut HashMap<String, egui::TextureHandle>,
    want: &mut HashMap<String, Instant>,
    cmd: &mut Vec<UiCommand>,
) {
    use crate::ui_theme::*;
    // Palette column on the right — fixed width; resizable panels draw a
    // grab pill on the border.
    egui::Panel::right("palettes")
        .resizable(false)
        .exact_size(174.0)
        .frame(
            egui::Frame::NONE
                .fill(PANEL)
                .inner_margin(egui::Margin::symmetric(12, 10))
                .stroke(egui::Stroke::new(1.0, BORDER)),
        )
        .show(ui, |ui| palette_column(ui, s));

    // BPM at ~40px mono, four beat blocks stretched across the row, then
    // pills + "cut in N" at the right end (review B4 — no void). The
    // pills/blocks are painted inside a rect bounded by the shrunk cursor:
    // a nested right_to_left would re-anchor to the window's full max_rect
    // and overflow under the palette panel (the A1 cursor bug).
    looks_strip(ui, s, st, look_name, cmd);
    ui.add_space(2.0);
    let beat_right = ui.cursor().min.x + ui.available_width();
    ui.horizontal(|ui| {
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(format!("{:.0}", st.bpm))
                .monospace()
                .size(40.0)
                .strong(),
        );
        ui.label(egui::RichText::new("BPM").size(11.0).color(FAINT));
        ui.add_space(10.0);

        let (r, _) = ui.allocate_exact_size(
            egui::vec2((beat_right - ui.cursor().min.x).max(40.0), 30.0),
            egui::Sense::hover(),
        );
        let p = ui.painter().clone();
        let cy = r.center().y;
        // Right-aligned cluster: "cut in N" text then pills, measured.
        let mut x = r.max.x;
        if st.bars_total > 0 {
            let rem = st.bars_total.saturating_sub(st.bar_in_scene);
            let txt = if st.next_scene.is_none() {
                "holding scene".to_string()
            } else if rem == 0 {
                "cut now".to_string()
            } else {
                format!("cut in {rem} bar{}", if rem == 1 { "" } else { "s" })
            };
            let g = p.layout_no_wrap(txt, egui::FontId::monospace(11.0), MUTED);
            x -= g.size().x;
            p.galley(egui::pos2(x, cy - g.size().y * 0.5), g, MUTED);
            x -= 8.0;
        }
        for (txt, fg, bg) in [
            (st.calm > 0.5, "breakdown", BREAKDOWN, BREAKDOWN_BG),
            (st.silent, "no signal", WARN, WARN_BG),
        ]
        .into_iter()
        .filter_map(|(on, t, f, b)| on.then_some((t, f, b)))
        {
            let g = p.layout_no_wrap(txt.to_string(), egui::FontId::proportional(10.5), fg);
            let pw = g.size().x + 14.0;
            p.rect_filled(
                egui::Rect::from_min_max(egui::pos2(x - pw, r.min.y + 3.0), egui::pos2(x, r.max.y - 3.0)),
                10.0,
                bg,
            );
            p.galley(
                egui::pos2(x - pw + 7.0, cy - g.size().y * 0.5),
                g,
                fg,
            );
            x -= pw + 6.0;
        }
        // Beat blocks fill what remains.
        let bw = ((x - 6.0 - (r.min.x + 4.0)) - 3.0 * 8.0) / 4.0;
        if bw > 4.0 {
            for i in 0..4u64 {
                let c = egui::Rect::from_min_size(
                    egui::pos2(r.min.x + 4.0 + i as f32 * (bw + 8.0), r.min.y + 1.0),
                    egui::vec2(bw, 28.0),
                );
                p.rect_filled(c, 5.0, if i == st.beat_in_bar % 4 { ACCENT } else { BORDER });
            }
        }
    });
    ui.add_space(6.0);

    // NOW / UP NEXT — thumbnails fill their cards at 16:9, ~40% of the
    // content height so they read across the room (review B2). Width is
    // captured at parent scope — inside ui.horizontal the child's
    // max_rect is the window's, not the shrunk cursor's.
    let preview_h = (ui.available_height() * 0.40).max(120.0);
    let preview_w = (ui.available_width() - 10.0) / 2.0;
    ui.horizontal(|ui| {
        let w = preview_w;
        pad_preview(
            ui,
            thumbs,
            want,
            cmd,
            w,
            preview_h,
            "ON AIR",
            st.desk.aspect,
            st.views[0].map(|x| x.0),
            scenes.get(st.scene),
            st.scene_titles.get(st.scene).map(String::as_str),
            {
                if st.bars_total > 0 {
                    bar_progress_line(st)
                } else {
                    String::new()
                }
            },
        );
        pad_preview(
            ui,
            thumbs,
            want,
            cmd,
            w,
            preview_h,
            "UP NEXT",
            16. / 9.,
            st.views[1].filter(|(_, i)| Some(*i) == st.next_scene).map(|x| x.0),
            st.next_scene.and_then(|i| scenes.get(i)),
            st.next_scene.and_then(|i| st.scene_titles.get(i)).map(String::as_str),
            st.next_reason.to_owned(),
        );
    });
    ui.add_space(8.0);

    // Action pads — the same Actions the hotkeys fire, with the current
    // binding badged top-right and a live sub-state under the label (1c).
    section_label(ui, "pads");
    let canon_now = match s.canon {
        Tristate::Auto => "auto",
        Tristate::On => "on",
        Tristate::Off => "off",
    };
    let holding = s.mode == Mode::Static;
    // Lit states for the overlay pads mirror what the render thread
    // actually shows (master switch + piece flag + content present).
    let logo_live =
        s.brand_on && s.brand_logo_on && !s.brand_logo.trim().is_empty();
    let name_live = s.brand_on
        && s.brand_name_on
        && !(s.brand_name.trim().is_empty() && s.brand_handles.trim().is_empty());
    let ticker_live = s.ticker_on && !s.ticker_text.trim().is_empty();
    let manual = s.mode == Mode::Manual;
    let pads: [(Action, &str, String, PadKind, bool); 16] = [
        (
            Action::NextScene,
            "next scene",
            st.next_scene
                .and_then(|i| st.scene_titles.get(i).or_else(|| scenes.get(i)))
                .map_or("cut now".to_string(), |n| n.clone()),
            PadKind::Go,
            false,
        ),
        (
            Action::PrevScene,
            "prev scene",
            "back one".to_string(),
            PadKind::Neutral,
            false,
        ),
        // Hold is a toggle: lit while static, tap again to release to Auto.
        (
            if holding { Action::ModeAuto } else { Action::ModeStatic },
            "hold / static",
            if holding {
                "on — tap to release".into()
            } else {
                match s.mode {
                    Mode::Auto => "mode: auto".into(),
                    Mode::Static => unreachable!(),
                    Mode::Manual => "mode: manual".into(),
                }
            },
            PadKind::Hold,
            holding,
        ),
        (
            Action::Blackout,
            "blackout",
            if st.blackout { "on — tap to lift" } else { "off" }.to_string(),
            PadKind::Danger,
            st.blackout,
        ),
        (
            Action::MarkDownbeat,
            "mark downbeat",
            "this beat = beat 1".into(),
            PadKind::Warn,
            false,
        ),
        (
            Action::CycleFx,
            "next fx",
            st.fx.label().to_string(),
            PadKind::Neutral,
            false,
        ),
        (
            Action::NextStyle,
            "dancer look",
            s.dancer_style.map(|i| STYLES[i]).unwrap_or("auto").to_string(),
            PadKind::Dancer,
            false,
        ),
        (
            Action::CycleCanon,
            "canon",
            canon_now.to_string(),
            PadKind::Dancer,
            false,
        ),
        (
            Action::ToggleDancer,
            "dancer",
            if s.dancer_enabled { "on" } else { "off" }.to_string(),
            PadKind::Dancer,
            s.dancer_enabled,
        ),
        (
            Action::ToggleLogo,
            "logo",
            if s.brand_logo.trim().is_empty() {
                "no image set".to_string()
            } else if logo_live {
                "on".to_string()
            } else {
                "off".to_string()
            },
            PadKind::Neutral,
            logo_live,
        ),
        (
            Action::ToggleName,
            "dj name",
            if s.brand_name.trim().is_empty() && s.brand_handles.trim().is_empty() {
                "no name set".to_string()
            } else if name_live {
                "on".to_string()
            } else {
                "off".to_string()
            },
            PadKind::Neutral,
            name_live,
        ),
        (
            Action::ToggleTicker,
            "scroll text",
            if s.ticker_text.trim().is_empty() {
                "no text set".to_string()
            } else if ticker_live {
                "on".to_string()
            } else {
                "off".to_string()
            },
            PadKind::Neutral,
            ticker_live,
        ),
        (
            Action::Strobe,
            "strobe",
            if st.strobe {
                "on — tap to kill".to_string()
            } else {
                "flashes on drum hits".to_string()
            },
            PadKind::Warn,
            st.strobe,
        ),
        (
            Action::ToggleRandom,
            "scene order",
            if s.random_order { "random" } else { "in order" }.to_string(),
            PadKind::Neutral,
            s.random_order,
        ),
        // Manual is a toggle like hold: lit while manual, tap again to
        // release back to Auto.
        (
            if manual { Action::ModeAuto } else { Action::ModeManual },
            "manual mode",
            if manual {
                "on — tap for auto".into()
            } else {
                "tap: nothing auto-cuts".into()
            },
            PadKind::Hold,
            manual,
        ),
        (
            Action::MarkPhrase,
            "phrase start",
            format!("this beat = bar 1 of {}", s.phrase_bars),
            PadKind::Warn,
            false,
        ),
    ];
    let pad_w = ((ui.available_width() - 3.0 * 10.0) / 4.0).max(100.0);
    // Pads fill what's left under the previews, up to 88px; on a short
    // window they shrink rather than letting the last row clip (B1).
    let pad_h = ((ui.available_height() - 3.0 * 6.0) / 4.0).clamp(56.0, 88.0);
    for row in pads.chunks(4) {
        ui.horizontal(|ui| {
            for (a, label, sub, kind, active) in row {
                // Toggle pads fire ModeAuto to release, but their badges
                // stay the enter key (hold → H, manual → M). The two states
                // are disjoint, so `manual` tells them apart.
                let key_of = if *a == Action::ModeAuto {
                    if manual {
                        &Action::ModeManual
                    } else {
                        &Action::ModeStatic
                    }
                } else {
                    a
                };
                let key = key_short(s.keys.get(key_of).map_or("", String::as_str));
                // No key bound? Show the MIDI note instead ("n36").
                let key = if key.is_empty() {
                    s.midi_notes
                        .get(key_of)
                        .map(|n| format!("n{n}"))
                        .unwrap_or_default()
                } else {
                    key
                };
                if pad_button(ui, pad_w, pad_h, label, sub, &key, *kind, *active) {
                    cmd.push(UiCommand::Do(*a));
                }
            }
        });
    }
}

/// Pad colour by meaning. Only three are coloured (review B5): Go = the
/// primary accent fill, Danger = blackout red, everything else is CARD —
/// Hold/Warn/Dancer/Neutral differ only in what they do, not in colour.
#[derive(Clone, Copy)]
enum PadKind {
    Go,
    Neutral,
    Hold,
    Danger,
    Warn,
    Dancer,
}

/// One big action pad: label + sub-state bottom-left, key badge top-right.
/// `active` lights the pad — brighter fill, colour-keyed border, status dot.
fn pad_button(
    ui: &mut egui::Ui,
    w: f32,
    h: f32,
    label: &str,
    sub: &str,
    key: &str,
    kind: PadKind,
    active: bool,
) -> bool {
    use crate::ui_theme::*;
    // Three colours only (review B5): Go = ACCENT_SEL, Danger = DANGER_BG,
    // everything else CARD — active state is always the one accent.
    let (fill, fg, act) = match kind {
        PadKind::Go => (ACCENT_SEL, TEXT, ACCENT),
        PadKind::Danger => (DANGER_BG, DANGER, DANGER),
        _ => (CARD, TEXT, ACCENT),
    };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::click());
    let p = ui.painter();
    let fill = if active {
        fill.gamma_multiply(1.6)
    } else if resp.hovered() {
        fill.gamma_multiply(1.35)
    } else {
        fill
    };
    p.rect_filled(rect, 8.0, fill);
    p.rect_stroke(
        rect,
        8.0,
        if active {
            egui::Stroke::new(1.5, act)
        } else {
            egui::Stroke::new(1.0, if resp.hovered() { BORDER_HI } else { BORDER })
        },
        egui::StrokeKind::Inside,
    );
    if active {
        // Live-status dot, top-left — same language as the tab pills.
        p.circle_filled(egui::pos2(rect.min.x + 13.0, rect.min.y + 13.0), 4.0, act);
    }
    // Label + sub-line vertically centred on the left (B1).
    p.text(
        egui::pos2(rect.min.x + 12.0, rect.center().y - 16.0),
        egui::Align2::LEFT_TOP,
        label,
        egui::FontId::proportional(14.0),
        fg,
    );
    p.text(
        egui::pos2(rect.min.x + 12.0, rect.center().y + 1.0),
        egui::Align2::LEFT_TOP,
        ellipsize(p, sub, &egui::FontId::monospace(10.5), w - 24.0),
        egui::FontId::monospace(10.5),
        MUTED,
    );
    // Key badge, top-right (same chips as ui_theme::key_badge).
    if !key.is_empty() {
        let kf = egui::FontId::monospace(11.0);
        let kw = text_w(p, key, &kf) + 12.0;
        let kr = egui::Rect::from_min_max(
            egui::pos2(rect.max.x - 8.0 - kw, rect.min.y + 8.0),
            egui::pos2(rect.max.x - 8.0, rect.min.y + 8.0 + 18.0),
        );
        p.rect_filled(kr, 4.0, INSET);
        p.rect_stroke(kr, 4.0, egui::Stroke::new(1.0, BORDER_HI), egui::StrokeKind::Inside);
        p.text(kr.center(), egui::Align2::CENTER_CENTER, key, kf, MUTED);
    }
    resp.clicked()
}

/// A NOW / UP NEXT card (review B2): the label sits in a left gutter
/// inside the card; the thumbnail fills the rest at 16:9, with the scene
/// name baked into its lower-left corner.
#[allow(clippy::too_many_arguments)]
fn pad_preview(
    ui: &mut egui::Ui,
    thumbs: &mut HashMap<String, egui::TextureHandle>,
    want: &mut HashMap<String, Instant>,
    cmd: &mut Vec<UiCommand>,
    w: f32,
    h: f32,
    title: &str,
    aspect: f32,
    feed: Option<egui::TextureId>,
    scene: Option<&String>,
    disp: Option<&str>,
    line: String,
) {
    use crate::ui_theme::*;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 8.0, CARD);
    p.rect_stroke(
        rect,
        8.0,
        egui::Stroke::new(1.0, BORDER),
        egui::StrokeKind::Inside,
    );

    // Left gutter: the label reads bottom-to-top (rotated 90°).
    let gut = 22.0;
    let galley = p.layout_no_wrap(title.to_string(), egui::FontId::monospace(10.0), MUTED);
    let gc = egui::pos2(rect.min.x + gut / 2.0, rect.center().y);
    let mut ts = egui::epaint::TextShape::new(gc, galley, MUTED);
    ts.angle = std::f32::consts::FRAC_PI_2;
    p.add(egui::Shape::Text(ts));
    p.line_segment(
        [
            egui::pos2(rect.min.x + gut, rect.min.y + 6.0),
            egui::pos2(rect.min.x + gut, rect.max.y - 6.0),
        ],
        egui::Stroke::new(1.0, BORDER),
    );

    // Thumbnail fills the card (minus gutter) at 16:9.
    let avail = egui::vec2(rect.width() - gut - 12.0, rect.height() - 12.0);
    let ih = avail.y.min(avail.x * 9.0 / 16.0);
    let iw = avail.x.min(ih * 16.0 / 9.0);
    let tr = egui::Rect::from_center_size(
        egui::pos2(rect.min.x + gut + 6.0 + avail.x / 2.0, rect.center().y),
        egui::vec2(iw, ih),
    );
    if let Some(id) = feed {
        live::image(ui, live::fit(tr, aspect), id);
    } else if let Some(name) = scene.filter(|_| title != "ON AIR") {
        let key = format!("scene:{name}");
        scene_thumb(ui, tr, &key, 1.0, thumbs, want, cmd);
    } else {
        p.rect_filled(tr, 4.0, RAISED);
        p.rect_stroke(tr, 4.0, egui::Stroke::new(1.0, BORDER), egui::StrokeKind::Inside);
    }
    // Name + timing caption inside the frame, lower-left — the display
    // title, while `scene` (the id) stays the thumbnail key.
    let caption = match (scene, disp) {
        (Some(n), _) if line.is_empty() => disp.unwrap_or(n).to_string(),
        (Some(n), _) => format!("{} · {line}", disp.unwrap_or(n)),
        (None, _) => "—".to_string(),
    };
    let cf = egui::FontId::monospace(11.0);
    let cw = text_w(p, &caption, &cf) + 14.0;
    let cr = egui::Rect::from_min_max(
        egui::pos2(tr.min.x + 6.0, tr.max.y - 24.0),
        egui::pos2(tr.min.x + 6.0 + cw.min(tr.width() - 12.0), tr.max.y - 6.0),
    );
    p.rect_filled(cr, 4.0, INSET.gamma_multiply(0.85));
    p.text(
        cr.center(),
        egui::Align2::CENTER_CENTER,
        ellipsize(p, &caption, &cf, cr.width() - 10.0),
        cf,
        if title == "NOW" { TEXT } else { MUTED },
    );
}

/// The scrollable palette column on the pads view's right edge — a plain
/// list, not cards (review B6): name over a gradient strip, 6px gaps.
fn palette_column(ui: &mut egui::Ui, s: &mut Settings) {
    use crate::ui_theme::*;
    section_label(ui, "palette");
    ui.add_space(2.0);
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .horizontal_scroll_offset(0.0)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            for name in crate::palettes::all_names() {
                let sel = s.palette == name;
                let w = ui.available_width();
                let (rect, resp) = ui.allocate_exact_size(
                    egui::vec2(w, 30.0),
                    egui::Sense::click(),
                );
                let p = ui.painter();
                p.text(
                    rect.min,
                    egui::Align2::LEFT_TOP,
                    name,
                    egui::FontId::monospace(11.0),
                    if sel { TEXT } else { MUTED },
                );
                // Gradient strip under the name — the swatch itself.
                let lut = crate::palettes::lut(name);
                let strip = egui::Rect::from_min_size(
                    egui::pos2(rect.min.x, rect.min.y + 15.0),
                    egui::vec2(w, 14.0),
                );
                let n = 48usize;
                for i in 0..n {
                    let c = &lut[i * (crate::palettes::LUT_SIZE / n) * 4..];
                    p.rect_filled(
                        egui::Rect::from_min_max(
                            egui::pos2(
                                strip.min.x + strip.width() * i as f32 / n as f32,
                                strip.min.y,
                            ),
                            egui::pos2(
                                strip.min.x
                                    + strip.width() * (i + 1) as f32 / n as f32
                                    + 1.0,
                                strip.max.y,
                            ),
                        ),
                        0.0,
                        egui::Color32::from_rgb(c[0], c[1], c[2]),
                    );
                }
                // Selected: 2px accent outline on the strip.
                if sel {
                    p.rect_stroke(
                        strip,
                        2.0,
                        egui::Stroke::new(2.0, ACCENT),
                        egui::StrokeKind::Inside,
                    );
                }
                if resp.clicked() {
                    s.palette = name.to_string();
                }
            }
        });
}

/// A labelled control row for the inspector — tighter than `row`.
/// Speed, reactivity and the controls registered by the native show.
fn show_controls(ui: &mut egui::Ui, s: &mut Settings, scene: &str, title: &str, active: Option<&crate::variations::Active>, cmd: &mut Vec<UiCommand>) {
    use crate::showparams as sp;
    use crate::ui_theme::*;
    section_label(ui, "show controls");
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        // Width captured here, not inside the rows (layout rule, AGENTS.md).
        let slider_w = (ui.available_width() - 60.0 - 70.0).max(60.0);
        let shown = ellipsize(ui.painter(), title, &egui::FontId::proportional(12.0), ui.available_width());
        ui.label(egui::RichText::new(shown).size(12.0).color(MUTED));
        let active = active.filter(|v| v.applies(scene, s));
        if let Some(v) = active {
            ui.label(egui::RichText::new(format!("Auto · {}", v.label)).size(12.0).color(ACCENT))
                .on_hover_text("Editing a slider returns control to your settings for this scene.");
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("Keep controls").on_hover_text("Save these values as the scene settings").clicked() {
                    s.show_params.insert(scene.to_string(), v.values.clone());
                    cmd.push(UiCommand::EndVariation);
                }
                if ui.small_button("Use my settings").clicked() {
                    cmd.push(UiCommand::EndVariation);
                }
            });
        }
        let defs = sp::defs(scene);
        for d in &defs {
            let mut v = active.map_or_else(|| sp::value(&s.show_params, scene, d),
                |a| a.values.get(&d.id).copied().unwrap_or(d.default));
            ctl_row(ui, &d.label, |ui| {
                ui.spacing_mut().slider_width = slider_w;
                let slider = egui::Slider::new(&mut v, d.min..=d.max).max_decimals(2);
                let slider = if d.id == "detail" && matches!(scene, "cdj_3d" | "decks_3d") {
                    slider.step_by(1.0)
                } else { slider };
                if ui.add(slider).changed() {
                    if active.is_some() { cmd.push(UiCommand::EndVariation); }
                    s.show_params.entry(scene.to_string()).or_default().insert(d.id.clone(), v);
                }
            });
        }
        let custom = s.show_params.get(scene).is_some_and(|m| !m.is_empty());
        if ui.add_enabled(custom, egui::Button::new("Reset")).clicked() {
            s.show_params.remove(scene);
        }
    });
}

fn ctl_row(ui: &mut egui::Ui, label: &str, body: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.add_sized(
            [60.0, 26.0],
            egui::Label::new(
                egui::RichText::new(label)
                    .size(12.0)
                    .color(crate::ui_theme::MUTED),
            ),
        );
        body(ui);
    });
}

/// Texture id for a "scene:<name>" thumbnail — serves the memory map, then
/// the disk cache, and finally queues a render (re-requesting every few
/// seconds while it stays missing).
fn thumb_tex(
    ui: &egui::Ui,
    thumbs: &mut HashMap<String, egui::TextureHandle>,
    want: &mut HashMap<String, Instant>,
    key: &str,
    cmd: &mut Vec<UiCommand>,
) -> Option<egui::TextureId> {
    if let Some(t) = thumbs.get(key) {
        return Some(t.id());
    }
    if !want.contains_key(key) {
        // First time we've seen this key this run — try the disk cache
        // before paying for a GPU render.
        if let Some(t) = cached_thumb(ui.ctx(), key) {
            let id = t.id();
            thumbs.insert(key.to_string(), t);
            return Some(id);
        }
    }
    let stale = match want.get(key) {
        None => true,
        Some(t) => t.elapsed() > Duration::from_secs(3),
    };
    if stale {
        want.insert(key.to_string(), Instant::now());
        cmd.push(UiCommand::Thumb(key.to_string()));
    }
    None
}

/// On-disk thumbnail cache — scene looks barely change, so render once.
fn thumbs_dir() -> PathBuf {
    crate::config::data_dir().join("thumbs")
}

fn thumb_file(key: &str) -> PathBuf {
    // Camera scenes' tiles were cached black (rendered with no camera
    // frame); the "_v2" name leaves those behind.
    let v = if key.starts_with("scene:camera_") { "_v2" } else { "" };
    thumbs_dir().join(format!("{}{v}.png", key.replace(':', "_")))
}

fn cached_thumb(ctx: &egui::Context, key: &str) -> Option<egui::TextureHandle> {
    let img = image::open(thumb_file(key)).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some(ctx.load_texture(
        format!("panel_thumb:{key}"),
        egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &img),
        egui::TextureOptions::LINEAR,
    ))
}

fn cache_thumb_png(key: &str, w: u32, h: u32, px: &[u8]) {
    let dir = thumbs_dir();
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let _ = image::save_buffer(thumb_file(key), px, w, h, image::ColorType::Rgba8);
}

/// Compact key name for the badges under buttons — plain words only; the
/// bundled fonts lack the arrow/space glyphs (review: no tofu).
fn key_short(k: &str) -> String {
    match k {
        "ArrowRight" => "Right".into(),
        "ArrowLeft" => "Left".into(),
        "ArrowUp" => "Up".into(),
        "ArrowDown" => "Down".into(),
        "Space" => "Space".into(),
        other => other.to_string(),
    }
}

/// Paint a rotation checkbox: filled rounded rect + a two-segment tick.
/// No font glyphs — the bundled fonts lack "✓" (review rule).
fn paint_check(p: &egui::Painter, r: egui::Rect, on: bool) {
    use crate::ui_theme::*;
    p.rect_filled(r, 3.0, if on { ACCENT } else { INSET.gamma_multiply(0.9) });
    p.rect_stroke(
        r,
        3.0,
        egui::Stroke::new(1.0, BORDER_HI),
        egui::StrokeKind::Inside,
    );
    if on {
        let tick = egui::Stroke::new(1.8, egui::Color32::from_rgb(0x0B, 0x0D, 0x10));
        let pt = |fx: f32, fy: f32| {
            egui::pos2(
                r.min.x + r.width() * fx,
                r.min.y + r.height() * fy,
            )
        };
        p.line_segment([pt(0.24, 0.52), pt(0.44, 0.74)], tick);
        p.line_segment([pt(0.44, 0.74), pt(0.78, 0.28)], tick);
    }
}

/// Coloured status dot + line at the top of a Stream card. The text is
/// elided — a long track name can't wrap inside a horizontal row and
/// would push the card wider than its column.
fn status_dot(ui: &mut egui::Ui, ok: bool, text: &str) {
    // Measure before entering the horizontal — inside it, available_width
    // can read the unshrunk child max_rect.
    let outer_w = ui.available_width();
    ui.horizontal(|ui| {
        let (r, _) =
            ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
        ui.painter().circle_filled(
            r.center(),
            3.5,
            if ok { crate::ui_theme::GOOD } else { crate::ui_theme::FAINT },
        );
        let f = egui::FontId::proportional(11.0);
        let shown = ellipsize(ui.painter(), text, &f, (outer_w - 18.0).max(60.0));
        ui.label(
            egui::RichText::new(shown)
                .size(11.0)
                .color(crate::ui_theme::MUTED),
        )
        .on_hover_text(text);
    });
}

/// The Photosensitive-safe switch (Settings > director and Stream > video
/// output share it).
fn photo_safe_check(ui: &mut egui::Ui, s: &mut Settings) {
    ui.checkbox(&mut s.photo_safe, "Photosensitive-safe").on_hover_text(
        "Nothing flashes more than three times a second: strobes, cut flashes and the text strobe are off,          and the picture's brightness can only rise so fast, which also tames scenes' own flashes          (WCAG 2.3.1, the limit streaming platforms point to).",
    );
}

fn stream_tab(ui: &mut egui::Ui, s: &mut Settings, st: &Status, cmd: &mut Vec<UiCommand>) {
    use crate::nowplaying::NpSource;
    use crate::ui_theme::*;
    // 12px between cards on both axes (review D4).
    ui.spacing_mut().item_spacing = egui::vec2(12.0, 12.0);
    // Two bounded column uis — `ui.columns` inside a ScrollArea lets card
    // content bleed under the neighbour card at narrow widths (A1). Each
    // column gets an explicit rect so nothing can overflow.
    let row_w = ui.available_width();
    let col_w = ((row_w - 12.0) / 2.0).max(220.0);
    let top = ui.cursor().min;
    let mut mk_col = |x: f32, w: f32| {
        ui.new_child(
            egui::UiBuilder::new()
                .max_rect(egui::Rect::from_min_size(
                    egui::pos2(top.x + x, top.y),
                    egui::vec2(w, 4000.0),
                ))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        )
    };
    // Right column first — its height is what the Now Playing card
    // stretches to, so the column bottoms line up.
    let right_h = {
        let ui = &mut mk_col(col_w + 12.0, col_w);
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_label(ui, "branding");
            let brand_live = s.brand_on
                && ((s.brand_logo_on && !s.brand_logo.trim().is_empty())
                    || (s.brand_name_on
                        && !(s.brand_name.trim().is_empty()
                            && s.brand_handles.trim().is_empty())));
            status_dot(ui, brand_live, if brand_live { "showing" } else { "off" });
        ui.horizontal(|ui| {
            ui.checkbox(&mut s.brand_on, "Show");
            ui.checkbox(&mut s.brand_logo_on, "logo");
            ui.checkbox(&mut s.brand_name_on, "name");
        });
        ui.checkbox(&mut s.logo_burst, "Logo bursts into particles with the dancer")
            .on_hover_text("On drops (and P), the logo turns to dust and re-forms with her.");
        egui::Grid::new("brand_grid")
            .num_columns(2)
            .min_col_width(96.0)
            .spacing(egui::vec2(8.0, 8.0))
            .show(ui, |ui| {
            grow(ui, "DJ name", |ui| {
                ui.add(egui::TextEdit::singleline(&mut s.brand_name).desired_width(180.0));
            });
            grow(ui, "Handles", |ui| {
                ui.add(egui::TextEdit::singleline(&mut s.brand_handles).desired_width(180.0).hint_text("@you · twitch.tv/you"));
            });
            grow(ui, "Logo", |ui| {
                ui.add(egui::TextEdit::singleline(&mut s.brand_logo).desired_width(150.0).hint_text("PNG, optional"));
                if ui.button("…").clicked() {
                    if let Some(p) = rfd::FileDialog::new().add_filter("PNG", &["png"]).pick_file() {
                        s.brand_logo = p.display().to_string();
                    }
                }
            });
            grow(ui, "Logo scene", |ui| {
                ui.add(egui::TextEdit::singleline(&mut s.logo_scene_image).desired_width(150.0).hint_text("the logo above"))
                    .on_hover_text(
                        "Logo Trip animates this image. Harbour Lights displays it on the waterfront sign. \
                         Leave empty to use your logo above or the Trippin logo.",
                    );
                if ui.button("…").clicked() {
                    if let Some(p) = rfd::FileDialog::new().add_filter("image", &["png", "jpg", "jpeg"]).pick_file() {
                        s.logo_scene_image = p.display().to_string();
                    }
                }
            });
            grow(ui, "Corner", |ui| {
                // Corner arrows are tofu in the bundled fonts — words,
                // wrapped 2x2 so BR never clips the card edge.
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
                    for (i, l) in ["TL", "TR", "BL", "BR"].iter().enumerate() {
                        ui.selectable_value(&mut s.brand_corner, i as u8, *l);
                    }
                });
            });
            grow(ui, "Size", |ui| {
                ui.add(egui::Slider::new(&mut s.brand_size, 0.5..=2.0));
            });
            grow(ui, "Opacity", |ui| {
                ui.add(egui::Slider::new(&mut s.brand_opacity, 0.1..=1.0));
            });
            grow(ui, "Accent", |ui| {
                let mut c = crate::overlay::parse_hex(&s.brand_color, [0.25, 0.85, 1.0]);
                if ui.color_edit_button_rgb(&mut c).changed() {
                    s.brand_color = format!(
                        "#{:02x}{:02x}{:02x}",
                        (c[0] * 255.0) as u8,
                        (c[1] * 255.0) as u8,
                        (c[2] * 255.0) as u8
                    );
                }
            });
            });
        });
        ui.add_space(12.0);
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_label(ui, "ticker");
            status_dot(ui, s.ticker_on, if s.ticker_on { "scrolling" } else { "off" });
        ui.checkbox(&mut s.ticker_on, "Scroll a message along the bottom");
        ui.add(
            egui::TextEdit::multiline(&mut s.ticker_text)
                .desired_rows(2)
                .desired_width(280.0)
                .hint_text("Requests in chat · follow for the next set"),
        );
        egui::Grid::new("ticker_grid")
            .num_columns(2)
            .min_col_width(96.0)
            .spacing(egui::vec2(8.0, 8.0))
            .show(ui, |ui| {
            grow(ui, "Speed", |ui| {
                ui.add(egui::Slider::new(&mut s.ticker_speed, 0.3..=3.0));
            });
            });
        });
        ui.min_rect().height()
    };
    let left_h = {
        let ui = &mut mk_col(0.0, col_w);
        card().show(ui, |ui| {
            // Stretch to the right column's height so the bottoms align.
            ui.set_min_height((right_h - 30.0).max(60.0));
            ui.set_width(ui.available_width());
            section_label(ui, "now playing");
            status_dot(
                ui,
                st.np_track.is_some(),
                &st.np_track.clone().unwrap_or_else(|| "no track".into()),
            );
        ui.small("Auto follows whichever source changed last — media players, Serato, VirtualDJ, rekordbox, Mixxx, or a text file.");
        if st.np_track.is_some() {
            ui.small(if st.np_art.is_empty() {
                "Cover: none found".to_string()
            } else {
                format!("Cover: {}", st.np_art)
            });
        }
        egui::Grid::new("np_grid")
            .num_columns(2)
            .min_col_width(96.0)
            .spacing(egui::vec2(8.0, 8.0))
            .show(ui, |ui| {
            grow(ui, "Source", |ui| {
                egui::ComboBox::from_id_salt("np_src")
                    .width(130.0)
                    .selected_text(s.np_source.label())
                    .show_ui(ui, |ui| {
                        for src in NpSource::ALL {
                            ui.selectable_value(&mut s.np_source, src, src.label());
                        }
                    });
            });
            if s.np_source == NpSource::File || s.np_source == NpSource::Auto {
                grow(ui, "Text file", |ui| {
                    ui.add(egui::TextEdit::singleline(&mut s.np_file).desired_width(150.0).hint_text("optional"));
                    if ui.button("…").clicked() {
                        if let Some(p) = rfd::FileDialog::new().add_filter("text", &["txt"]).pick_file() {
                            s.np_file = p.display().to_string();
                        }
                    }
                });
            }
            grow(ui, "Delay", |ui| {
                ui.add(egui::Slider::new(&mut s.np_delay_s, 0.0..=60.0).step_by(1.0).suffix(" s"));
            });
            grow(ui, "Card", |ui| {
                ui.checkbox(&mut s.np_card, "Show on screen");
                if ui.button("Show again").clicked() {
                    cmd.push(UiCommand::Do(Action::ShowNowPlaying));
                }
            });
            grow(ui, "Cover art", |ui| {
                ui.checkbox(&mut s.np_card_art, "On the card");
                ui.checkbox(&mut s.np_art_online, "Look up online")
                    .on_hover_text("For tracks no local source has a cover for, ask the iTunes Search API. This sends the artist and title to Apple.");
            });
            grow(ui, "Card time", |ui| {
                ui.add(egui::Slider::new(&mut s.np_hold_s, 0.0..=60.0).step_by(1.0).suffix(" s"));
            });
            grow(ui, "Card size", |ui| {
                ui.add(egui::Slider::new(&mut s.np_size, 0.5..=2.0));
            });
            grow(ui, "Lyrics", |ui| {
                egui::ComboBox::from_id_salt("live_lyrics")
                    .width(110.0)
                    .selected_text(s.live_lyrics.label())
                    .show_ui(ui, |ui| {
                        for m in crate::livelyrics::LiveLyricsMode::ALL {
                            ui.selectable_value(&mut s.live_lyrics, m, m.label());
                        }
                    })
                    .response
                    .on_hover_text(
                        "Put the playing track's lyrics on screen as they're sung (outside timeline shows). \
                         Looks the artist and title up on LRCLIB. Spotify, browsers and Music say where they are \
                         in the track; with DJ software Trippin places the lyrics by matching the singing it hears, \
                         and shows nothing until it's sure.",
                    );
                ui.checkbox(&mut s.lyrics_online, "Look up online").on_hover_text(
                    "Ask LRCLIB for lyrics (sends the artist and title). Also used by the timeline editor and the AI show builder.",
                );
                {
                    let was = s.lyrics_by_ear;
                    ui.checkbox(&mut s.lyrics_by_ear, "Place by ear").on_hover_text(
                        "Timeline songs: listen to each song once (vocals separated, then Whisper) and put every lyric \
                         line where it's actually sung, so club and extended mixes line up. Songs with no lyrics online \
                         get the words heard. Each song is listened to once (a few minutes) and remembered after. \
                         The first listen downloads the models (about 1 GB).",
                    );
                    if s.lyrics_by_ear != was {
                        crate::lyrics::forget_editor();
                    }
                }
                let st = crate::livelyrics::STATUS.lock().map(|g| g.clone()).unwrap_or_default();
                if s.live_lyrics.on() && !st.is_empty() {
                    let short: String = if st.chars().count() > 42 { st.chars().take(40).chain("…".chars()).collect() } else { st };
                    ui.small(egui::RichText::new(short).color(MUTED));
                }
            });
            });
        // Per-source status: compact dot + text grid under a collapse
        // (review D2). Green = has a track, grey = idle / not found.
        if !st.np_status.is_empty() {
            egui::CollapsingHeader::new(
                egui::RichText::new("Sources").size(11.0).color(MUTED),
            )
            .id_salt("np_sources")
            .default_open(false)
            .show(ui, |ui| {
                egui::Grid::new("np_src_grid")
                    .num_columns(2)
                    .min_col_width(90.0)
                    .spacing(egui::vec2(8.0, 4.0))
                    .show(ui, |ui| {
                        for (name, line) in &st.np_status {
                            let live_src = !(line == "idle"
                                || line.starts_with("no ")
                                || line.starts_with("not ")
                                || line.contains("found"));
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(
                                    egui::vec2(10.0, 10.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter().circle_filled(
                                    r.center(),
                                    3.0,
                                    if live_src { GOOD } else { FAINT },
                                );
                                ui.label(
                                    egui::RichText::new(name).size(11.0).color(MUTED),
                                );
                            });
                            ui.label(
                                egui::RichText::new(ellipsize(
                                    ui.painter(),
                                    line,
                                    &egui::FontId::monospace(10.5),
                                    160.0,
                                ))
                                .monospace()
                                .size(10.5)
                                .color(if live_src { TEXT } else { FAINT }),
                            );
                            ui.end_row();
                        }
                    });
            });
        }
        // The OBS path: a normal left-aligned label + mono path + Copy —
        // justified text was rendering as letter-spaced mush (review D1).
        ui.label(
            egui::RichText::new("Add a Text source in OBS reading:")
                .size(11.0)
                .color(FAINT),
        );
        // Elide the LEFT of the path against the card's inner width — a
        // long path otherwise pushes the card wider than its column (A1).
        let path_outer_w = ui.available_width();
        ui.horizontal(|ui| {
            let path = crate::config::data_dir()
                .join("nowplaying.txt")
                .display()
                .to_string();
            let mono = egui::FontId::monospace(10.5);
            // frame margins (14) + spacing + Copy button (~46)
            let max_w = (path_outer_w - 72.0).max(80.0);
            let shown = elide_left(ui.painter(), &path, &mono, max_w);
            egui::Frame::NONE
                .fill(INSET)
                .stroke(egui::Stroke::new(1.0, BORDER_HI))
                .corner_radius(egui::CornerRadius::same(4))
                .inner_margin(egui::Margin::symmetric(6, 3))
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(shown).font(mono).color(MUTED),
                        )
                        .truncate(),
                    )
                    .on_hover_text(&path);
                });
            if ui.small_button("Copy").clicked() {
                ui.ctx().copy_text(path);
            }
        });
        });
        ui.min_rect().height()
    };
    // The child uis painted without touching the parent's cursor — claim
    // the row's height so the next row starts below both columns.
    ui.add_space(right_h.max(left_h));
    ui.add_space(12.0);
    let top2 = ui.cursor().min;
    let mut mk_col2 = |x: f32, w: f32| {
        ui.new_child(
            egui::UiBuilder::new()
                .max_rect(egui::Rect::from_min_size(
                    egui::pos2(top2.x + x, top2.y),
                    egui::vec2(w, 4000.0),
                ))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        )
    };
    let rec_h = {
        let ui = &mut mk_col2(0.0, col_w);
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_label(ui, "recording");
            status_dot(
                ui,
                st.rec.is_some() && st.rec_err.is_none(),
                &match (&st.rec_err, &st.rec) {
                    (Some(e), _) => format!("{e}"),
                    (None, Some(r)) => format!("{} · {} s buffered", r.encoder, r.buffered_s),
                    (None, None) => "recorder off".to_string(),
                },
            );
        egui::Grid::new("rec_grid")
            .num_columns(2)
            .min_col_width(96.0)
            .spacing(egui::vec2(8.0, 8.0))
            .show(ui, |ui| {
            grow(ui, "Replay", |ui| {
                ui.checkbox(&mut s.rec_buffer, "Keep the last");
                ui.add(egui::DragValue::new(&mut s.rec_keep_s).range(10..=600).suffix(" s"));
            });
            grow(ui, "Format", |ui| {
                for l in crate::rec::Layout::ALL {
                    ui.selectable_value(&mut s.rec_layout, l, l.label());
                }
            });
            // Two rows: on one, the checkbox and the three values overflowed the card at
            // the default 980 pt window (the card widened under Video output, AGENTS.md).
            grow(ui, "Drop clips", |ui| {
                ui.checkbox(&mut s.auto_clip, "Save one at every drop")
                    .on_hover_text("Needs the replay buffer. At most one every 45 s, and the cap below per run.");
            });
            grow(ui, "", |ui| {
                ui.add_enabled_ui(s.auto_clip, |ui| {
                    ui.add(egui::DragValue::new(&mut s.auto_clip_before_s).range(2..=60).suffix(" s before"));
                    ui.add(egui::DragValue::new(&mut s.auto_clip_after_s).range(2..=60).suffix(" s after"));
                    ui.add(egui::DragValue::new(&mut s.auto_clip_max).range(1..=100).suffix(" max"));
                });
            });
            grow(ui, "", |ui| {
                let can = st.rec.is_some();
                if ui.add_enabled(can, egui::Button::new("Save clip")).on_hover_text("Hotkey K").clicked() {
                    cmd.push(UiCommand::Do(Action::SaveClip));
                }
                let rolling = st.rec.as_ref().and_then(|r| r.set_since);
                let label = match rolling {
                    Some(t) => {
                        let e = t.elapsed().as_secs();
                        format!("Stop set ({}:{:02}:{:02})", e / 3600, e / 60 % 60, e % 60)
                    }
                    None => "Record set".into(),
                };
                if ui.button(label).on_hover_text("Hotkey J — records until you stop it").clicked() {
                    cmd.push(UiCommand::Do(Action::RecordSet));
                }
            });
            grow(ui, "Folder", |ui| {
                ui.add(egui::TextEdit::singleline(&mut s.rec_dir).desired_width(150.0).hint_text("Videos/Trippin"));
                if ui.button("…").clicked() {
                    if let Some(p) = rfd::FileDialog::new().pick_folder() {
                        s.rec_dir = p.display().to_string();
                    }
                }
            });
            grow(ui, "ffmpeg", |ui| {
                ui.add(egui::TextEdit::singleline(&mut s.ffmpeg_path).desired_width(150.0).hint_text("auto"));
                if ui.button("…").clicked() {
                    if let Some(p) = rfd::FileDialog::new().pick_file() {
                        s.ffmpeg_path = p.display().to_string();
                    }
                }
            });
            });
        if let Some(e) = &st.rec_err {
            ui.colored_label(WARN, e);
        }
        if let Some(r) = &st.rec {
            let mut line = format!("{} · {} s buffered", r.encoder, r.buffered_s);
            if r.saving {
                line.push_str(" · saving…");
            }
            ui.small(line);
            if let Some(e) = &r.err {
                ui.colored_label(DANGER, e);
            } else if let Some(p) = &r.last {
                ui.small(format!("Saved {p}"));
            }
        }
        ui.small("Clips include the overlays and the audio. Size/fps follow the video output settings.");

        });
        ui.min_rect().height()
    };
    let out_h = {
        let ui = &mut mk_col2(col_w + 12.0, col_w);
        card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        section_label(ui, "video output");
        for line in st.output.as_deref().unwrap_or("Video output off").lines() {
            #[cfg(windows)]
            if let Some((crate::virtualcam::LABEL, state)) = line.split_once(" — ") {
                if state != crate::virtualcam::LIVE {
                    ui.small(egui::RichText::new(line).color(MUTED));
                    continue;
                }
            }
            status_dot(ui, st.output.is_some(), line);
        }
        photo_safe_check(ui, s);
        egui::Grid::new("out_grid")
            .num_columns(2)
            .min_col_width(96.0)
            .spacing(egui::vec2(8.0, 8.0))
            .show(ui, |ui| {
            grow(ui, "Name", |ui| {
                ui.add(egui::TextEdit::singleline(&mut s.ndi_name).desired_width(140.0));
            });
            grow(ui, "Send", |ui| {
                if cfg!(windows) {
                    ui.checkbox(&mut s.spout_enabled, "Spout")
                        .on_hover_text("Same PC: OBS → Add source → Spout2 Capture (needs the free Spout2 OBS plugin).");
                }
                ui.checkbox(&mut s.ndi_enabled, "NDI")
                    .on_hover_text("Over the network: OBS → NDI Source (needs the free NDI runtime / DistroAV plugin).");
            });
            #[cfg(windows)]
            grow(ui, "Webcam", |ui| {
                let feedback = crate::camera::is_obs_input(&s.camera);
                ui.add_enabled(!feedback, egui::Checkbox::new(&mut s.virtual_camera, crate::virtualcam::LABEL))
                    .on_hover_text("Share the finished picture as OBS Virtual Camera for this session. Video only.")
                    .on_disabled_hover_text("Choose a different camera input or turn it off in Settings first.");
            });
            grow(ui, "Background", |ui| {
                ui.selectable_value(&mut s.out_transparent, false, "Scenes");
                ui.selectable_value(&mut s.out_transparent, true, "Transparent");
            });
            grow(ui, "Size", |ui| {
                for h in [720u32, 1080, 2160] {
                    ui.selectable_value(&mut s.ndi_height, h, format!("{h}p"));
                }
                ui.label("at");
                for f in [30u32, 60] {
                    ui.selectable_value(&mut s.ndi_fps, f, format!("{f} fps"));
                }
            });
            });
        #[cfg(windows)]
        if s.virtual_camera {
            ui.small("In your video app, select OBS Virtual Camera. OBS can stay closed.");
            if s.out_transparent {
                ui.small("The virtual camera shows transparent areas as black.");
            }
        }
        if s.out_transparent {
            ui.small("Scenes off: only the dancer, glow, overlays and text go out, with alpha — layer them over your camera in OBS.");
        }
        if st.output.is_none() {
            ui.small(
                "Send the finished picture, including overlays and text. The output name applies to Spout and NDI.",
            );
        }
        });
        ui.min_rect().height()
    };
    ui.add_space(rec_h.max(out_h));
}


/// Dancer page (mockup 1a styling): the dancer card,
/// then the routine thumbnail library underneath.
fn dancer_tab(
    ui: &mut egui::Ui,
    s: &mut Settings,
    st: &Status,
    clips: &[String],
    clip_thumbs: &mut HashMap<String, Option<egui::TextureHandle>>,
    cmd: &mut Vec<UiCommand>,
) {
    use crate::ui_theme::*;
    // Bounded column uis — `ui.columns` lets card content bleed under the
    // neighbour card inside a ScrollArea at narrow widths (A1).
    let row_w = ui.available_width();
    let col_w = row_w.min(560.0).max(220.0);
    let top = ui.cursor().min;
    let mut mk_col = |x: f32| {
        ui.new_child(
            egui::UiBuilder::new()
                .max_rect(egui::Rect::from_min_size(
                    egui::pos2(top.x + x, top.y),
                    egui::vec2(col_w, 4000.0),
                ))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        )
    };
    let h1 = {
        let ui = &mut mk_col(0.0);
        let r1 = card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_label(ui, "dancer");
            ui.small("Silhouette layer, look and movement — one line only.");
            ui.add_space(4.0);
            ui.checkbox(&mut s.dancer_enabled, "Dancer layer on");
            if !s.camera.trim().is_empty() {
                ui.checkbox(&mut s.dancer_camera, "Dance as me: my camera cut-out instead of a routine")
                    .on_hover_text("Use your camera cut-out in the current dancer look. No green screen needed.");
            }
            ctl_row(ui, "Dancer look", |ui| {
                // A dropdown: six segmented buttons overflow the card.
                egui::ComboBox::from_id_salt("dancer_look")
                    .width(110.0)
                    .selected_text(s.dancer_style.map(|i| STYLES[i.min(STYLES.len() - 1)]).unwrap_or("auto"))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut s.dancer_style, None, "auto");
                        for (i, name) in STYLES.iter().enumerate() {
                            ui.selectable_value(&mut s.dancer_style, Some(i), *name);
                        }
                    });
            });
            ctl_row(ui, "Canon", |ui| {
                segmented(
                    ui,
                    &mut s.canon,
                    &[
                        (Tristate::Auto, "auto"),
                        (Tristate::On, "on"),
                        (Tristate::Off, "off"),
                    ],
                );
            });
            ctl_row(ui, "Size", |ui| {
                ui.add(egui::Slider::new(&mut s.dancer_size, 0.4..=1.0));
            });
            ui.checkbox(&mut s.dancer_trails, "Motion trails");
            ui.checkbox(&mut s.dancer_burst_drops, "Burst into particles on drops")
                .on_hover_text("The dancer turns to glowing dust when the drums come back after a breakdown, and re-forms over two bars. P does it by hand.");
        });
        r1.response.rect.height()
    };
    ui.add_space(h1);
    ui.add_space(6.0);

    // Routine library: one tile per routine — `_mir` twins ride on their
    // base tile as a "mir" badge, tick to keep in rotation, click to preview.
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        section_label(ui, "routines");
        ui.small("Auto-pilot picks among the ticked routines — click a tile to preview it live.");
        ui.add_space(4.0);
        let avail = ui.available_width();
        let cols = ((avail + 8.0) / 108.0).floor().max(3.0) as usize;
        let bases: Vec<usize> = (0..clips.len())
            .filter(|&i| !clips[i].ends_with("_mir"))
            .collect();
        for chunk in bases.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                for &i in chunk {
                    let name = &clips[i];
                    let has_mir = clips.iter().any(|c| c == &format!("{name}_mir"));
                    let title = st.clip_titles.get(i).map(String::as_str).unwrap_or(name);
                    clip_tile(ui, s, st, i, name, title, has_mir, clip_thumbs, cmd);
                }
            });
        }
    });
}

fn accent_controls(ui: &mut egui::Ui, s: &mut Settings, st: &Status) {
    ui.checkbox(&mut s.accent_auto, "Auto accents")
        .on_hover_text("Adds a light overlay on some driving cuts. Skips heavy scenes, footage, live cameras and flights.");
    ctl_row(ui, "Accent", |ui| {
        ui.add_enabled(s.accent_auto, egui::Slider::new(&mut s.accent_amt, 0.0..=1.0));
    });
    if let Some((name, amt)) = &st.accent_now {
        ui.small(format!("On screen · {} · {:.0}%", crate::config::titleize(name), amt * 100.0));
    }
    let overlays = crate::accent::layers();
    let count = overlays.iter().filter(|(n, _)| !s.accent_auto_skip.contains(n)).count();
    egui::CollapsingHeader::new(format!("Accent choices · {count}/{}", overlays.len()))
        .id_salt("live_accent_choices").show(ui, |ui| {
        ui.small("Live Auto rotates the ticked overlays that fit the scene. Timeline cues stay independent.");
        ui.horizontal(|ui| {
            if ui.small_button("All").clicked() {
                s.accent_auto_skip.clear();
            }
            if ui.small_button("None").clicked() {
                s.accent_auto_skip = overlays.iter().map(|(n, _)| n.clone()).collect();
            }
        });
        egui::Grid::new("accent_choices").num_columns(2).spacing(egui::vec2(8., 2.)).show(ui, |ui| {
            for (i, (name, about)) in overlays.iter().enumerate() {
                let mut on = !s.accent_auto_skip.contains(name);
                if ui.checkbox(&mut on, crate::config::titleize(name)).on_hover_text(about).changed() {
                    if on {
                        s.accent_auto_skip.retain(|n| n != name);
                    } else {
                        s.accent_auto_skip.push(name.clone());
                    }
                }
                if i % 2 == 1 { ui.end_row(); }
            }
        });
    });
}

#[test]
fn live_fx_timing_and_accent_choices_stay_independent_of_show_settings() {
    use crate::fx_timing::{Progress, Timing};
    let ctx = egui::Context::default();
    let mut s = Settings { fx_auto: true, accent_shows: true, ..Default::default() };
    let st = Status {
        timed_fx: Some(Progress { fx: Fx::MirrorX, curve: Timing::Swell, beat: 5., wet: 0.5 }),
        accent_now: Some(("diffraction".into(), 0.6)),
        ..Default::default()
    };
    let frame = |s: &mut Settings, events| {
        ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| {
            ui.set_width(720.);
            fx_tab(ui, s, &st, &[]);
        })
    };
    let locate = |out: &egui::FullOutput, text: &str| {
        out.shapes.iter().find_map(|shape| match &shape.shape {
            egui::Shape::Text(t) if t.galley.text().starts_with(text) =>
                Some(t.pos + t.galley.size() * 0.5),
            _ => None,
        }).unwrap_or_else(|| panic!("missing {text}"))
    };
    let click = |s: &mut Settings, label: &str| {
        let pos = locate(&frame(s, vec![]), label);
        for pressed in [true, false] {
            frame(s, vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton {
                pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default(),
            }]);
        }
    };
    assert_eq!(s.fx_timing, Timing::Hold);
    for (label, timing) in [("Music", Timing::Music), ("Hit", Timing::Hit), ("Swell", Timing::Swell)] {
        click(&mut s, label);
        assert_eq!(s.fx_timing, timing);
        locate(&frame(&mut s, vec![]), "Mirror X · 50% mix");
    }
    assert!(s.fx_auto);
    assert_eq!(s.fx_amt, 1.);
    locate(&frame(&mut s, vec![]), "On screen · Diffraction · 60%");
    click(&mut s, "Auto accents");
    click(&mut s, "Accent choices");
    for _ in 0..16 { frame(&mut s, vec![]); }
    click(&mut s, "None");
    assert_eq!(s.accent_auto_skip.len(), crate::accent::layers().len());
    click(&mut s, "Diffraction");
    assert!(!s.accent_auto_skip.iter().any(|n| n == "diffraction"));
    assert_eq!(s.accent_auto_skip.len(), crate::accent::layers().len() - 1);
    click(&mut s, "All");
    assert!(s.accent_auto_skip.is_empty());
    assert!(s.accent_auto && s.accent_shows);
}

/// One division per bar. Music previews both curves until a cut picks one.
fn timing_plot(ui: &mut egui::Ui, timing: crate::fx_timing::Timing, live: Option<crate::fx_timing::Progress>, peak: f32) {
    use crate::{fx_timing::Timing, ui_theme::*};
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 42.), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 4., INSET);
    let plot = rect.shrink(6.);
    let point = |beat: f32, amount: f32| {
        egui::pos2(plot.left() + plot.width() * beat / 16., plot.bottom() - amount * plot.height())
    };
    for bar in 1..4 {
        let beat = bar as f32 * 4.;
        p.line_segment([point(beat, 0.), point(beat, 1.)], (1., ACCENT_SEL));
    }
    let curve = |kind: Timing, colour| {
        let points = (0..=96).map(|i| {
            let beat = i as f32 / 6.;
            point(beat, peak * kind.level(beat))
        }).collect();
        p.add(egui::Shape::line(points, (1.6, colour)));
    };
    if let Some(m) = live {
        curve(m.curve, ACCENT);
        p.circle_filled(point(m.beat, m.wet), 3.5, TEXT);
    } else {
        if timing == Timing::Music { curve(Timing::Hit, MUTED); }
        curve(timing.resolve(false), ACCENT);
    }
}

/// The FX page: whole-frame effects (left); the accent and echo layers and
/// the camera layer (right).
fn fx_tab(ui: &mut egui::Ui, s: &mut Settings, st: &Status, scenes: &[String]) {
    use crate::ui_theme::*;
    // Bounded column uis, as on the Dancer page (A1).
    let row_w = ui.available_width();
    let col_w = ((row_w - 12.0) / 2.0).max(220.0);
    let top = ui.cursor().min;
    let mut mk_col = |x: f32| {
        ui.new_child(
            egui::UiBuilder::new()
                .max_rect(egui::Rect::from_min_size(egui::pos2(top.x + x, top.y), egui::vec2(col_w, 4000.0)))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        )
    };
    let h1 = {
        let ui = &mut mk_col(0.0);
        let r = card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_label(ui, "fx");
            ui.small("Whole-frame transforms — your pick is the live preview.");
            ui.add_space(4.0);
            // 3x2 segmented grid — fixed cells, nothing wraps (review C1).
            egui::Grid::new("fx_grid")
                .num_columns(3)
                .spacing(egui::vec2(6.0, 6.0))
                .show(ui, |ui| {
                    let cw = ((ui.available_width() - 12.0) / 3.0).max(60.0);
                    for (i, f) in Fx::ALL.iter().enumerate() {
                        let on = s.fx == *f && !s.fx_auto;
                        let r = ui.add_sized(
                            [cw, 28.0],
                            egui::Button::new(f.label()).selected(on),
                        );
                        if r.clicked() {
                            s.fx = *f;
                            s.fx_auto = false;
                        }
                        if i % 3 == 2 {
                            ui.end_row();
                        }
                    }
                });
            ui.add_space(4.0);
            ctl_row(ui, "Strength", |ui| {
                ui.add_enabled(
                    s.fx_auto || s.fx != Fx::Off,
                    egui::Slider::new(&mut s.fx_amt, 0.0..=1.0),
                );
            });
            ui.checkbox(&mut s.fx_auto, "Auto — a fresh effect on every scene cut");
            if s.fx_auto {
                use crate::fx_timing::Timing::*;
                ui.small("Live timing · choose how the next effect plays");
                segmented(ui, &mut s.fx_timing, &[
                    (Hold, "Hold"), (Hit, "Hit"), (Swell, "Swell"), (Music, "Music"),
                ]);
                ui.small(match s.fx_timing {
                    Hold => "Keep the effect for the full shot.",
                    Hit => "Start strong and fade out by the end of bar one.",
                    Swell => "Show the scene first. Fade in on bar two and out by the end of bar three.",
                    Music => "Hit on drops. Swell on other cuts.",
                });
                if let Some(m) = st.timed_fx.filter(|_| s.fx_timing != Hold) {
                    ui.small(format!("{} · {:.0}% mix", m.fx.label(), m.wet * 100.));
                } else {
                    ui.small(format!("On screen now · {}", st.fx.label()));
                }
                if s.fx_timing != Hold {
                    timing_plot(ui, s.fx_timing, st.timed_fx, s.fx_amt);
                }
                ui.small("Auto picks from the ticked effects. Include Off or Anamorphic to rest after two distortions.");
                egui::Grid::new("fx_auto_grid")
                    .num_columns(3)
                    .spacing(egui::vec2(6.0, 2.0))
                    .show(ui, |ui| {
                        for (i, f) in Fx::ALL.iter().enumerate() {
                            let mut on = !s.fx_auto_skip.contains(f);
                            if ui.checkbox(&mut on, egui::RichText::new(f.label()).size(11.5)).changed() {
                                if on {
                                    s.fx_auto_skip.retain(|x| x != f);
                                } else {
                                    s.fx_auto_skip.push(*f);
                                }
                            }
                            if i % 3 == 2 {
                                ui.end_row();
                            }
                        }
                    });
            }
        });
        ui.add_space(8.0);
        let r2 = card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_label(ui, "lens & film");
            ui.small("Light the frame's own highlights throw, and a film finish. Works over every scene and effect; 0 is off.");
            ui.add_space(4.0);
            // Global, or the on-air scene's own (which wins while it plays).
            let on_air = scenes.get(st.scene).map(String::as_str).unwrap_or("");
            let title = st.scene_titles.get(st.scene).map(String::as_str).unwrap_or(on_air);
            if !on_air.is_empty() {
                let mut own = s.scene_finish.contains_key(on_air);
                if ui
                    .checkbox(&mut own, format!("Own settings for {}", clip_chars(title, 28)))
                    .on_hover_text("Give the scene on air its own lens & film settings. They replace the global ones whenever it plays; untick to go back to the global ones.")
                    .changed()
                {
                    if own {
                        let g = s.finish;
                        s.scene_finish.insert(on_air.to_string(), g);
                    } else {
                        s.scene_finish.remove(on_air);
                    }
                }
                ui.small(if own {
                    format!("Editing {} only.", clip_chars(title, 32))
                } else {
                    "Editing the global settings (every scene without its own).".to_string()
                });
            }
            let own_n = s.scene_finish.len();
            ui.add_space(2.0);
            let tips = [
                ("Glare", "A six-point star filter and glow off the lights. The star turns over 16 bars; its points reach further with the bass and stretch on kicks."),
                ("Flare", "Lens ghosts and a halo ring mirrored through the centre, from the brightest lights only. The ghosts spread with the bass; the halo swells on kicks."),
                ("Rays", "Light shafts streaming out of the lights, away from a source drifting over 16 bars. Their reach swings with the phrase."),
                ("Dispersion", "The spectrum fanned out toward the edges, as through a prism. The fan widens with the bass and on kicks."),
                ("Film", "A film print: richer curve, grain in the mid-tones, a hair of gate weave and red halation round highlights."),
                ("Leaks", "Warm light leaking in from the edges, sliding round the frame over 8 and 12 bars."),
                ("Glitch", "Digital tears: slices of the frame shoved sideways with a colour split, at the end of every two bars and on big fills."),
            ];
            for (k, (label, tip)) in tips.iter().enumerate() {
                let mut v = s.finish_mut(on_air).get(k);
                ctl_row(ui, label, |ui| {
                    if ui.add(egui::Slider::new(&mut v, 0.0..=1.0)).on_hover_text(*tip).changed() {
                        s.finish_mut(on_air).set(k, v);
                    }
                });
            }
            ui.horizontal(|ui| {
                if *s.finish_mut(on_air) != crate::config::Finish::default() && ui.small_button("All off").clicked() {
                    *s.finish_mut(on_air) = crate::config::Finish::default();
                }
                if own_n > 0 {
                    ui.small(format!("{own_n} scene{} with their own", if own_n == 1 { "" } else { "s" }));
                    if ui.small_button("Clear them").on_hover_text("Every scene goes back to the global settings.").clicked() {
                        s.scene_finish.clear();
                    }
                }
            });
        });
        r.response.rect.height() + 8.0 + r2.response.rect.height()
    };
    let h2 = {
        let ui = &mut mk_col(col_w + 12.0);
        let r1 = card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_label(ui, "layers");
            ui.add_space(4.0);
            accent_controls(ui, s, st);
            ui.add_space(4.0);
            ctl_row(ui, "Echo", |ui| {
                segmented(
                    ui,
                    &mut s.echo,
                    &[
                        (Tristate::Auto, "auto"),
                        (Tristate::On, "on"),
                        (Tristate::Off, "off"),
                    ],
                );
            });
            ui.small(if st.echo_now > 0.01 {
                "Echo is on screen now: moving lights and the dancer leave trails."
            } else if s.echo == Tristate::Auto {
                "Echo is off right now. Auto runs it through breakdowns and on some cuts (not on flight scenes or ones with their own trails). E cycles it."
            } else {
                "Echo: light trails of the whole frame. E cycles auto / on / off."
            });
            ctl_row(ui, "Echo amount", |ui| {
                ui.add_enabled(s.echo != Tristate::Off, egui::Slider::new(&mut s.echo_amt, 0.0..=1.0));
            });
        });
        let camera_height = if s.camera.trim().is_empty() {
            0.0
        } else {
            ui.add_space(8.0);
            let r2 = card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                section_label(ui, "camera layer");
                // The webcam over every scene: behind it, or keyed in front.
                ui.add_space(6.0);
                {
                    use crate::config::{CamKey, CamLayer};
                    ctl_row(ui, "Camera", |ui| {
                        segmented(
                            ui,
                            &mut s.camera_layer,
                            &[(CamLayer::Off, "off"), (CamLayer::Behind, "behind"), (CamLayer::Front, "in front")],
                        );
                    });
                    ui.small(if s.camera_layer == CamLayer::Front {
                        "You over every scene, cut out by the key: Person needs no screen; or a green or blue screen, or a dark room."
                    } else {
                        "Behind: the camera shows through the scene's dark parts; lights and the dancer pass in front."
                    });
                    if s.camera_layer != CamLayer::Off {
                        ctl_row(ui, "Key", |ui| {
                            egui::ComboBox::from_id_salt("camera_key")
                                .selected_text(s.camera_key.label())
                                .show_ui(ui, |ui| {
                                    for k in CamKey::ALL {
                                        ui.selectable_value(&mut s.camera_key, k, k.label());
                                    }
                                });
                        });
                        ctl_row(ui, "Key tolerance", |ui| {
                            ui.add_enabled(s.camera_key != CamKey::None, egui::Slider::new(&mut s.camera_tol, 0.0..=1.0));
                        });
                    }
                    ctl_row(ui, "Camera amount", |ui| {
                        ui.add_enabled(s.camera_layer != CamLayer::Off, egui::Slider::new(&mut s.camera_amt, 0.0..=1.0));
                    });
                    ui.add_enabled(
                        s.camera_layer != CamLayer::Off,
                        egui::Checkbox::new(&mut s.camera_roto, "Rotoscope: cartoon bands and ink outlines"),
                    );
                    if s.camera_roto {
                        ui.small("The rotoscope look's controls are on the Perform page, under the scene name.");
                    }
                }
            });
            8.0 + r2.response.rect.height()
        };
        r1.response.rect.height() + camera_height
    };
    // The child uis didn't move the parent cursor — claim the row height.
    ui.add_space(h1.max(h2));
}

/// One routine tile in the Dancer page library. `_mir` twins are folded
/// into their base clip: a small "mir" badge toggles the twin's rotation
/// membership (review — 22 tiles, not 44).
fn clip_tile(
    ui: &mut egui::Ui,
    s: &mut Settings,
    st: &Status,
    i: usize,
    name: &str,
    title: &str,
    has_mir: bool,
    clip_thumbs: &mut HashMap<String, Option<egui::TextureHandle>>,
    cmd: &mut Vec<UiCommand>,
) {
    use crate::ui_theme::*;
    const TW: f32 = 100.0;
    const TH: f32 = 116.0;
    let twin = format!("{name}_mir");
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(TW, TH), egui::Sense::click());
    let p = ui.painter();
    let live = st.clip.as_deref() == Some(name) || st.clip.as_deref() == Some(twin.as_str());
    let on = !s.disabled_clips.iter().any(|d| d == name);
    // The twin is out with its base (dancer::unticked), whatever its own entry says.
    let mir_on = on && !s.disabled_clips.iter().any(|d| d == &twin);
    let dim = if on { 1.0 } else { 0.45 };

    p.rect_filled(rect, 6.0, CARD);
    let img_r = egui::Rect::from_min_size(
        rect.min + egui::vec2(5.0, 5.0),
        egui::vec2(TW - 10.0, 84.0),
    );
    match clip_tex(ui, clip_thumbs, name) {
        Some((tex, sz)) => {
            // Letterbox: clips are portrait, the box isn't. The thumb is a
            // white silhouette with luminance alpha — no black box.
            let sc = (img_r.width() / sz.x).min(img_r.height() / sz.y);
            let fit = egui::vec2(sz.x * sc, sz.y * sc);
            let fr = egui::Rect::from_center_size(img_r.center(), fit);
            p.rect_filled(img_r, 4.0, INSET);
            p.image(
                tex,
                fr,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE.gamma_multiply(dim),
            );
        }
        None => {
            p.rect_filled(img_r, 4.0, INSET);
            p.text(
                img_r.center(),
                egui::Align2::CENTER_CENTER,
                name.get(..2).unwrap_or(name),
                egui::FontId::monospace(13.0),
                FAINT,
            );
        }
    }
    p.rect_stroke(
        img_r,
        4.0,
        egui::Stroke::new(1.0, BORDER),
        egui::StrokeKind::Inside,
    );

    // Mirror badge, top-left: whether the _mir twin is in rotation.
    if has_mir {
        let mb_r = egui::Rect::from_min_size(
            egui::pos2(img_r.min.x + 3.0, img_r.min.y + 3.0),
            egui::vec2(24.0, 15.0),
        );
        let mb = ui.interact(mb_r, resp.id.with("mir"), egui::Sense::click());
        p.rect_filled(
            mb_r,
            3.0,
            if mir_on { ACCENT_SEL } else { INSET.gamma_multiply(0.9) },
        );
        p.rect_stroke(
            mb_r,
            3.0,
            egui::Stroke::new(1.0, if mir_on { ACCENT } else { BORDER_HI }),
            egui::StrokeKind::Inside,
        );
        p.text(
            mb_r.center(),
            egui::Align2::CENTER_CENTER,
            "mir",
            egui::FontId::monospace(8.5),
            if mir_on { ACCENT } else { FAINT },
        );
        if mb.clicked() {
            if mir_on {
                s.disabled_clips.push(twin.clone());
            } else {
                s.disabled_clips.retain(|d| d != &twin);
            }
        }
        mb.on_hover_text(format!("mirror variant {}", if mir_on { "in rotation" } else { "off" }));
    }

    // Rotation checkbox top-right (registered last so it wins its clicks).
    let cb_r = egui::Rect::from_min_size(
        egui::pos2(img_r.max.x - 18.0, img_r.min.y + 3.0),
        egui::vec2(15.0, 15.0),
    );
    let cb = ui.interact(cb_r, resp.id.with("rot"), egui::Sense::click());
    let cb_clicked = cb.clicked();
    paint_check(p, cb_r, on);
    if cb_clicked {
        if on {
            s.disabled_clips.push(name.to_string());
        } else {
            s.disabled_clips.retain(|d| d != name);
        }
    }

    // Middle-elide: suffixes (like _mir) carry meaning, don't truncate them.
    let shown = elide_mid(
        p,
        title,
        &egui::FontId::monospace(10.0),
        TW - 12.0,
    );
    p.text(
        egui::pos2(rect.min.x + 6.0, img_r.max.y + 5.0),
        egui::Align2::LEFT_TOP,
        shown,
        egui::FontId::monospace(10.0),
        if live { ACCENT } else { TEXT.gamma_multiply(dim) },
    );
    p.rect_stroke(
        rect,
        6.0,
        egui::Stroke::new(
            if live { 1.5 } else { 1.0 },
            if live { ACCENT } else { BORDER },
        ),
        egui::StrokeKind::Inside,
    );
    if resp.clicked() && !cb_clicked {
        cmd.push(UiCommand::ShowClip(i));
    }
    resp.on_hover_text(format!("{title} ({name})"));
}

/// Mid-frame texture for a dancer clip, decoded once and cached.
fn clip_tex(
    ui: &egui::Ui,
    clip_thumbs: &mut HashMap<String, Option<egui::TextureHandle>>,
    name: &str,
) -> Option<(egui::TextureId, egui::Vec2)> {
    match clip_thumbs.entry(name.to_string()).or_insert_with(|| {
        crate::editor::load_clip_thumb(ui.ctx(), name)
    }) {
        Some(t) => Some((t.id(), t.resolution_vec2())),
        None => None,
    }
}

/// One `action | key badge | rebind | midi` row inside a keys-page Grid
/// (must emit exactly four cells + `end_row`).
fn key_row(
    ui: &mut egui::Ui,
    s: &mut Settings,
    rebinding: &mut Option<Action>,
    midi_learn: &mut Option<Action>,
    bound: &HashMap<String, u32>,
    a: Action,
) {
    use crate::ui_theme::*;
    let key = s.keys.get(&a).cloned().unwrap_or_default();
    let conflict = !key.is_empty() && bound.get(key.as_str()).copied().unwrap_or(0) > 1;
    // Column 1: action label, left-aligned — fixed generous width so
    // full names show (truncate() alone let the grid squeeze the column).
    ui.add_sized(
        [200.0, 18.0],
        egui::Label::new(egui::RichText::new(a.label()).size(12.0).color(TEXT)).truncate(),
    );
    // Column 2: key badge, fixed 90px.
    ui.scope(|ui| {
        let (r, _) = ui.allocate_exact_size(egui::vec2(90.0, 20.0), egui::Sense::hover());
        let p = ui.painter();
        p.rect_filled(r, 4.0, INSET);
        p.rect_stroke(
            r,
            4.0,
            egui::Stroke::new(1.0, if conflict { WARN } else { BORDER_HI }),
            egui::StrokeKind::Inside,
        );
        let shown = key_short(&key);
        p.text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            if shown.is_empty() { "—".to_string() } else { shown },
            egui::FontId::monospace(11.0),
            if conflict { WARN } else { MUTED },
        );
    });
    // Column 3: rebind, fixed 70px.
    ui.scope(|ui| {
        if *rebinding == Some(a) {
            ui.label(
                egui::RichText::new("press a key…")
                    .size(11.0)
                    .color(WARN),
            );
            if ui.small_button("cancel").clicked() {
                *rebinding = None;
            }
        } else {
            let r = ui.add_sized(
                [70.0, 24.0],
                egui::Button::new(egui::RichText::new("rebind").size(12.0)),
            );
            if r.clicked() {
                *rebinding = Some(a);
            }
        }
    });
    // Column 4: MIDI pad binding — click to learn the next note-on,
    // right-click a bound note to clear it.
    ui.scope(|ui| {
        if *midi_learn == Some(a) {
            ui.label(
                egui::RichText::new("hit a pad…")
                    .size(11.0)
                    .color(WARN),
            );
            if ui.small_button("cancel").clicked() {
                *midi_learn = None;
            }
        } else {
            let note = s.midi_notes.get(&a).copied();
            let txt = note.map_or_else(|| "midi".to_string(), |n| n.to_string());
            let mut b = ui.add_sized(
                [56.0, 24.0],
                egui::Button::new(egui::RichText::new(txt).size(11.0)),
            );
            if let Some(n) = note {
                b = b.on_hover_text(format!("note {n} = {}", crate::midi::note_name(n)));
            }
            if b.clicked() {
                *midi_learn = Some(a);
            } else if b.secondary_clicked() {
                s.midi_notes.remove(&a);
            }
        }
    });
    ui.end_row();
    if conflict {
        ui.label("");
        ui.label(
            egui::RichText::new("conflict — this key fires two actions")
                .size(10.0)
                .color(WARN),
        );
        ui.label("");
        ui.label("");
        ui.end_row();
    }
}

/// Keys page: filter, grouped action/key/rebind rows across columns.
fn keys_tab(
    ui: &mut egui::Ui,
    s: &mut Settings,
    rebinding: &mut Option<Action>,
    midi_learn: &mut Option<Action>,
    midi_status: &(bool, String),
    filter: &mut String,
) {
    use crate::ui_theme::*;
    // MIDI input: pick the controller port, then the per-action "midi"
    // buttons learn whatever pad is hit next. Ports are listed only while
    // the dropdown is open — enumeration creates a fresh client each call.
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("midi input")
                .size(11.0)
                .color(MUTED),
        );
        egui::ComboBox::from_id_salt("midi_in")
            .width(200.0)
            .selected_text(if s.midi_in.is_empty() {
                "off".to_string()
            } else {
                s.midi_in.clone()
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut s.midi_in, String::new(), "off");
                for name in crate::midi::ports() {
                    ui.selectable_value(&mut s.midi_in, name.clone(), name);
                }
            });
        status_dot(
            ui,
            midi_status.0,
            if s.midi_in.is_empty() {
                "off"
            } else {
                midi_status.1.as_str()
            },
        );
    });
    // Filter styled like the library search, aligned with the card's edge.
    egui::Frame::NONE
        .fill(INSET)
        .stroke(egui::Stroke::new(1.0, BORDER_HI))
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(filter)
                    .desired_width(220.0)
                    .frame(egui::Frame::NONE)
                    .hint_text("Filter actions…"),
            );
        });
    ui.label(
        egui::RichText::new("keys work in both windows — rebind, then press the key")
            .size(11.0)
            .color(FAINT),
    );
    ui.add_space(4.0);

    // A key bound to two actions fires both — flag it. Owned strings: a
    // &str map would borrow s.keys for the rest of the function and block
    // the &mut s the rebind buttons need.
    let mut bound: HashMap<String, u32> = HashMap::new();
    for k in s.keys.values() {
        if !k.is_empty() {
            *bound.entry(k.clone()).or_default() += 1;
        }
    }
    let q = filter.to_lowercase();

    // Grouped sections (review F) — far easier to scan than 25 flat rows.
    const GROUPS: &[(&str, &[Action])] = &[
        ("scenes", &[Action::NextScene, Action::PrevScene, Action::ToggleRandom]),
        (
            "looks",
            &[
                Action::Look1,
                Action::Look2,
                Action::Look3,
                Action::Look4,
                Action::Look5,
                Action::Look6,
                Action::Look7,
                Action::Look8,
                Action::NextTheme,
            ],
        ),
        ("mode", &[Action::ModeAuto, Action::ModeStatic, Action::ModeManual]),
        (
            "dancer",
            &[
                Action::ToggleDancer,
                Action::NextClip,
                Action::NextStyle,
                Action::CycleCanon,
                Action::Disintegrate,
                Action::HoldBurst,
            ],
        ),
        (
            "sync",
            &[
                Action::MarkPhrase,
                Action::MarkDownbeat,
                Action::LatencyDown,
                Action::LatencyUp,
            ],
        ),
        (
            "output",
            &[
                Action::CycleFx,
                Action::CycleEcho,
                Action::HoldEcho,
                Action::ToggleCamera,
                Action::Blackout,
                Action::Fullscreen,
                Action::LeaveFullscreen,
                Action::TogglePanel,
                Action::ShowNowPlaying,
                Action::ReloadShaders,
                Action::ToggleLogo,
                Action::ToggleName,
                Action::ToggleTicker,
            ],
        ),
        (
            "timeline",
            &[
                Action::ToggleEditor,
                Action::TimelinePlay,
                Action::TimelineRecord,
            ],
        ),
        ("recording", &[Action::SaveClip, Action::RecordSet]),
    ];

    // Filter groups, then split them across columns — one card each — so
    // the list uses the page width instead of scrolling as one tall
    // column. Bounded child uis, not ui.columns (that bleeds under
    // neighbours inside a ScrollArea — A1).
    let groups: Vec<(&str, Vec<Action>)> = GROUPS
        .iter()
        .filter_map(|(g, acts)| {
            let acts: Vec<Action> = acts
                .iter()
                .copied()
                .filter(|a| q.is_empty() || a.label().to_lowercase().contains(&q))
                .collect();
            (!acts.is_empty()).then_some((*g, acts))
        })
        .collect();
    let avail = ui.available_width();
    // A row needs ~470px: label 200 + badge 90 + rebind 70 + midi 56 +
    // grid spacing + card margin. Two columns fit a 980px window.
    let ncol = ((avail / 470.0) as usize).clamp(1, 3).min(groups.len().max(1));
    // Greedy balance by row count — a group is never split across columns.
    let total: usize = groups.iter().map(|(_, a)| a.len() + 1).sum();
    let target = total.div_ceil(ncol);
    let mut buckets: Vec<Vec<(&str, Vec<Action>)>> = vec![Vec::new(); ncol];
    let (mut bi, mut rows) = (0usize, 0usize);
    for g in groups {
        let n = g.1.len() + 1;
        if rows > 0 && rows + n > target && bi + 1 < ncol {
            bi += 1;
            rows = 0;
        }
        rows += n;
        buckets[bi].push(g);
    }
    let col_w = (avail - 16.0 * (ncol - 1) as f32) / ncol as f32;
    let top = ui.cursor().min;
    let mut max_h = 0.0_f32;
    for (i, bucket) in buckets.iter().enumerate() {
        let mut col = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(egui::Rect::from_min_size(
                    egui::pos2(top.x + i as f32 * (col_w + 16.0), top.y),
                    egui::vec2(col_w, 4000.0),
                ))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        card().show(&mut col, |ui| {
            ui.set_width(ui.available_width());
            for (group, acts) in bucket {
                section_label(ui, group);
                egui::Grid::new(egui::Id::unique("keys_grid").with(group))
                    .num_columns(4)
                    .spacing(egui::vec2(8.0, 6.0))
                    .show(ui, |ui| {
                        for &a in acts {
                            key_row(ui, s, rebinding, midi_learn, &bound, a);
                        }
                    });
                ui.add_space(6.0);
            }
        });
        max_h = max_h.max(col.min_rect().height());
    }
    // The child uis painted without touching the parent's cursor — claim
    // the columns' height so the footer starts below them.
    ui.add_space(max_h);
    ui.add_space(8.0);

    // Footer: reset, right-aligned, danger text style (review F).
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(
                    egui::Button::new(
                        egui::RichText::new("Reset all keys to defaults")
                            .size(12.0)
                            .color(DANGER),
                    )
                    .frame(false),
                )
                .clicked()
            {
                s.keys = Settings::default().keys;
            }
        });
    });
}

// ---------------------------------------------------------------------------
// Timeline tab — load a track, drop cues on its beat grid, play or follow.

/// Hover text for the "follow live" toggles (panel and editor).
pub const FOLLOW_HINT: &str = "Recognise this timeline's songs when they play live and fire their cues at the matched spot. While locked, the cues run the visuals instead of Auto.";
// ---------------------------------------------------------------------------

pub(crate) fn fmt_time(t: f64) -> String {
    let t = t.max(0.0);
    format!("{}:{:04.1}", (t / 60.0) as u64, t % 60.0)
}

pub(crate) fn cue_color(k: &CueKind) -> egui::Color32 {
    use crate::ui_theme as t;
    // Colour = the lane the block lives on, so the strip reads at a glance.
    match k {
        CueKind::Scene(_) | CueKind::NextScene | CueKind::PrevScene => t::LANE_SCENE,
        CueKind::Fx(_) | CueKind::FxAuto(_) | CueKind::Echo(_) | CueKind::Accent(_) | CueKind::Drive(_) => {
            t::LANE_FX
        }
        CueKind::Transition(_) => t::LANE_SHOW,
        CueKind::Dancer(_)
        | CueKind::Clip(_)
        | CueKind::NextClip
        | CueKind::NextLook
        | CueKind::Look(_)
        | CueKind::Trails(_)
        | CueKind::Canon(_) => t::LANE_DANCER,
        CueKind::Blackout(_) | CueKind::Strobe(_) | CueKind::FadeOut => t::DANGER,
        CueKind::Mode(_) | CueKind::Palette(_) | CueKind::Finish(_) => t::LANE_SHOW,
        CueKind::Text(_) | CueKind::TextOff(_) => t::LANE_TEXT,
    }
}

/// Like `pick_str` but the menu shows display titles — `cur` and the
/// stored cue value stay the stable id.
fn pick_named(
    ui: &mut egui::Ui,
    id: egui::Id,
    cur: &mut String,
    ids: &[String],
    titles: &[String],
    visible: impl Fn(&str) -> bool,
) -> bool {
    let mut changed = false;
    let cur_disp = ids
        .iter()
        .position(|n| n == cur)
        .and_then(|i| titles.get(i))
        .map(String::as_str)
        .unwrap_or(cur.as_str());
    egui::ComboBox::from_id_salt(id)
        .width(110.0)
        .selected_text(if cur.is_empty() { "pick…" } else { cur_disp })
        .show_ui(ui, |ui| {
            for (i, o) in ids.iter().enumerate().filter(|(_, name)| visible(name)) {
                let label = titles.get(i).map(String::as_str).unwrap_or(o);
                changed |= ui.selectable_value(cur, o.clone(), label).changed();
            }
        });
    changed
}

/// Pick a string from `opts` — returns true when the value changed.
fn pick_str(ui: &mut egui::Ui, id: egui::Id, cur: &mut String, opts: &[String]) -> bool {
    let mut changed = false;
    egui::ComboBox::from_id_salt(id)
        .width(110.0)
        .selected_text(if cur.is_empty() {
            "pick…"
        } else {
            cur.as_str()
        })
        .show_ui(ui, |ui| {
            for o in opts {
                changed |= ui.selectable_value(cur, o.clone(), o).changed();
            }
        });
    changed
}

/// Param editors for a cue kind. Returns true when it changed.
pub(crate) fn cue_param_ui(
    ui: &mut egui::Ui,
    kind: &mut CueKind,
    scenes: &[String],
    scene_titles: &[String],
    camera_enabled: bool,
    clips: &[String],
    clip_titles: &[String],
    id: egui::Id,
) -> bool {
    match kind {
        CueKind::Scene(n) => pick_named(ui, id.with("sc"), n, scenes, scene_titles, |name| crate::camera::scene_visible(name, camera_enabled)),
        CueKind::Clip(n) => pick_named(ui, id.with("cl"), n, clips, clip_titles, |_| true),
        CueKind::Mode(m) => {
            ui.selectable_value(m, Mode::Auto, "auto").changed()
                | ui.selectable_value(m, Mode::Static, "static").changed()
                | ui.selectable_value(m, Mode::Manual, "manual").changed()
        }
        CueKind::Dancer(b) | CueKind::Blackout(b) | CueKind::Strobe(b) | CueKind::FxAuto(b) => {
            ui.checkbox(b, "on").changed()
        }
        CueKind::Look(l) => {
            let mut changed = false;
            egui::ComboBox::from_id_salt(id.with("lk"))
                .width(90.0)
                .selected_text((*l).map(|i| STYLES[i]).unwrap_or("auto"))
                .show_ui(ui, |ui| {
                    changed |= ui.selectable_value(l, None, "auto").changed();
                    for (i, name) in STYLES.iter().enumerate() {
                        changed |= ui.selectable_value(l, Some(i), *name).changed();
                    }
                });
            changed
        }
        CueKind::Canon(t) => {
            ui.selectable_value(t, Tristate::Auto, "auto").changed()
                | ui.selectable_value(t, Tristate::On, "on").changed()
                | ui.selectable_value(t, Tristate::Off, "off").changed()
        }
        CueKind::Fx(f) => {
            let mut changed = false;
            egui::ComboBox::from_id_salt(id.with("fx"))
                .width(100.0)
                .selected_text(f.label())
                .show_ui(ui, |ui| {
                    for v in Fx::ALL {
                        changed |= ui.selectable_value(f, v, v.label()).changed();
                    }
                });
            changed
        }
        CueKind::Palette(n) => {
            let opts: Vec<String> = crate::palettes::all_names().map(String::from).collect();
            pick_str(ui, id.with("pal"), n, &opts)
        }
        CueKind::Finish(f) => {
            let mut changed = false;
            egui::ComboBox::from_id_salt(id.with("fin"))
                .width(100.0)
                .selected_text(f.describe())
                .show_ui(ui, |ui| {
                    for (n, p) in crate::config::Finish::PRESETS {
                        if ui.selectable_label(*f == p, n).clicked() {
                            *f = p;
                            changed = true;
                        }
                    }
                });
            for k in 0..crate::config::Finish::KEYS.len() {
                let mut v = f.get(k);
                if ui
                    .add(egui::Slider::new(&mut v, 0.0..=1.0).text(crate::config::Finish::KEYS[k]))
                    .changed()
                {
                    f.set(k, v);
                    changed = true;
                }
            }
            changed
        }
        CueKind::Transition(tr) => {
            let mut changed = false;
            for v in crate::timeline::Transition::ALL {
                changed |= ui.selectable_value(tr, v, v.name()).changed();
            }
            changed
        }
        CueKind::Echo(a) => ui.add(egui::Slider::new(a, 0.1..=1.0).text("amount")).changed(),
        CueKind::Drive(x) => ui.add(egui::Slider::new(x, 0.65..=1.8).text("speed at the end")).changed(),
        CueKind::Accent(n) => {
            let opts: Vec<String> = crate::accent::catalogue().into_iter().map(|(n, _)| n).collect();
            pick_str(ui, id.with("acc"), n, &opts)
        }
        CueKind::Text(spec) => {
            use crate::text::{TextAnim, TextPos, TextStyle};
            let mut changed = ui
                .add(
                    egui::TextEdit::singleline(&mut spec.text)
                        .desired_width(140.0)
                        .hint_text("text…"),
                )
                .changed();
            egui::ComboBox::from_id_salt(id.with("ts"))
                .width(80.0)
                .selected_text(spec.style.label())
                .show_ui(ui, |ui| {
                    for v in TextStyle::ALL {
                        changed |= ui.selectable_value(&mut spec.style, v, v.label()).changed();
                    }
                });
            egui::ComboBox::from_id_salt(id.with("tp"))
                .width(70.0)
                .selected_text(spec.pos.label())
                .show_ui(ui, |ui| {
                    for v in TextPos::ALL {
                        changed |= ui.selectable_value(&mut spec.pos, v, v.label()).changed();
                    }
                });
            egui::ComboBox::from_id_salt(id.with("ta"))
                .width(70.0)
                .selected_text(spec.anim.label())
                .show_ui(ui, |ui| {
                    for v in TextAnim::ALL {
                        changed |= ui.selectable_value(&mut spec.anim, v, v.label()).changed();
                    }
                });
            egui::ComboBox::from_id_salt(id.with("tf"))
                .width(70.0)
                .selected_text(spec.fx.label())
                .show_ui(ui, |ui| {
                    for v in crate::text::TextFx::ALL {
                        changed |= ui.selectable_value(&mut spec.fx, v, v.label()).changed();
                    }
                });
            changed |= ui.selectable_value(&mut spec.lane, 0, "lane 1").changed();
            changed |= ui.selectable_value(&mut spec.lane, 1, "lane 2").changed();
            changed
        }
        _ => false,
    }
}

/// Effects packs (packs.rs): what's installed, switch on/off, remove, the
/// catalog, and "Add pack from file" for packs bought or shared elsewhere.
/// The scene list is fixed for the run, so every change says "restart".
fn effects_packs(ui: &mut egui::Ui, s: &mut Settings) {
    use crate::packs;
    use crate::ui_theme::*;
    section_label(ui, "effects packs");
    ui.small("Extra scenes that install apart from the app, such as the video clip scenes.");
    ui.add_space(4.0);
    let mut restart = packs::CHANGED.load(std::sync::atomic::Ordering::Acquire);
    // Label widths from the card: `available_width` inside a `horizontal`
    // sees the parent's max_rect and can overflow (AGENTS.md).
    let card_w = ui.available_width();
    for p in packs::all() {
        let font = egui::FontId::proportional(12.5);
        ui.horizontal(|ui| {
            let mut on = !s.disabled_packs.contains(&p.id);
            if ui.checkbox(&mut on, "").on_hover_text("Load this pack's scenes (after a restart)").changed() {
                if on {
                    s.disabled_packs.retain(|d| d != &p.id);
                } else {
                    s.disabled_packs.push(p.id.clone());
                }
            }
            restart |= on == p.disabled;
            let w = (card_w - 100.0).max(60.0);
            let label = format!("{} · v{}{}", p.name, p.version, if p.installed { "" } else { " · dev" });
            ui.label(egui::RichText::new(ellipsize(ui.painter(), &label, &font, w)).font(font.clone()))
                .on_hover_text(&p.about);
            if p.installed && ui.small_button("Remove").clicked() {
                if let Err(e) = packs::remove(&p.id) {
                    *packs::STATUS.lock().unwrap_or_else(|e| e.into_inner()) = format!("{e:#}");
                }
            }
        });
        if let Some(why) = &p.problem {
            ui.small(format!("  not loaded: {why}"));
        }
        // Clips gone missing (a download cut short, files deleted): say so,
        // and offer to fetch the pack again.
        let missing = p.missing_clips();
        if !missing.is_empty() && p.active() {
            ui.horizontal(|ui| {
                ui.small(format!("  {} video clip(s) missing", missing.len()))
                    .on_hover_text(missing.join(", "));
                if packs::in_catalog(&p.id)
                    && ui
                        .add_enabled(!packs::busy(), egui::Button::new("Re-download").small())
                        .on_hover_text("Download the pack again and reinstall it (after a restart)")
                        .clicked()
                {
                    packs::install_catalog_bg(&p.id);
                }
            });
        }
    }
    // Where packs install: they're big, so it can be another drive. A move
    // finishes in the background, then the setting follows.
    let custom = packs::custom_root();
    if !packs::busy() && s.packs_dir != custom {
        s.packs_dir = custom;
    }
    ui.add_space(4.0);
    let font = egui::FontId::proportional(12.0);
    let shown = format!("Folder: {}", packs::root().display());
    ui.label(egui::RichText::new(elide_mid(ui.painter(), &shown, &font, card_w - 8.0)).font(font))
        .on_hover_text(format!("{shown}\nWhere packs download and install. Changing it moves the installed packs."));
    ui.horizontal(|ui| {
        if ui
            .add_enabled(!packs::busy(), egui::Button::new("Change…").small())
            .on_hover_text("Pick a folder (another drive, say); the packs go in a \"Trippin Packs\" folder inside it")
            .clicked()
        {
            if let Some(p) = rfd::FileDialog::new().set_title("Folder for effects packs").pick_folder() {
                packs::move_packs_bg(Some(packs::folder_for(&p)));
            }
        }
        if !s.packs_dir.is_empty()
            && ui
                .add_enabled(!packs::busy(), egui::Button::new("Default").small())
                .on_hover_text(format!("Move the packs back to {}", packs::default_root().display()))
                .clicked()
        {
            packs::move_packs_bg(None);
        }
    });
    let have = |id: &str| packs::all().iter().any(|p| p.id == id) || packs::on_disk(id);
    let missing: Vec<&packs::CatalogEntry> = packs::CATALOG.iter().filter(|c| !have(c.id)).collect();
    if !missing.is_empty() {
        ui.add_space(4.0);
        ui.small("Available:");
        for c in missing {
            ui.horizontal(|ui| {
                let font = egui::FontId::proportional(12.5);
                let w = (card_w - 90.0).max(60.0);
                let label = format!("{} · {} MB", c.name, c.size_mb);
                ui.label(egui::RichText::new(ellipsize(ui.painter(), &label, &font, w)).font(font))
                    .on_hover_text(c.about);
                let published = !c.asset.1.is_empty();
                let b = ui.add_enabled(published && !packs::busy(), egui::Button::new("Install").small());
                if !published {
                    b.on_hover_text("Not published yet");
                } else if b.clicked() {
                    packs::install_catalog_bg(c.id);
                }
            });
        }
    }
    ui.add_space(4.0);
    if ui
        .add_enabled(!packs::busy(), egui::Button::new("Add pack from file…"))
        .on_hover_text("Install a .trippinpack file")
        .clicked()
    {
        if let Some(p) = rfd::FileDialog::new().add_filter("Trippin pack", &["trippinpack", "zip"]).pick_file() {
            packs::install_file_bg(p);
        }
    }
    let st = packs::STATUS.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if !st.is_empty() {
        ui.small(st);
    }
    if restart {
        ui.small(egui::RichText::new("Restart Trippin to apply pack changes.").color(ACCENT));
    }
}

/// Settings page: app-wide preferences that aren't part of performing —
/// audio source & sync, what the auto-pilot may do, and the AI show
/// builder's provider. Two bounded columns, like the Stream page (A1).
/// Lights (lights.rs): WLED strips that follow the show. Find adds the
/// strips on the network (off until ticked); Test runs a rainbow on one for
/// 3 s, even with the lights off.
fn lights_card(ui: &mut egui::Ui, s: &mut Settings) {
    use crate::lights;
    use crate::ui_theme::*;
    section_label(ui, "lights");
    ui.checkbox(&mut s.lights_on, "Lights follow the show")
        .on_hover_text("WLED strips pulse on the beat in the palette, chase the bar and breathe through breakdowns.");
    ui.horizontal(|ui| {
        ui.label("Brightness");
        ui.add(egui::Slider::new(&mut s.light_level, 0.0..=1.0).show_value(false));
    });
    ui.checkbox(&mut s.light_flashes, "Allow white flashes")
        .on_hover_text("Strobe cues and drum fills flash the strips white, at most 3 times a second. Never on tunnel or flight scenes.");
    ui.add_space(4.0);
    let status = lights::STATUS.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let mut remove = None;
    // Widths from the card, not inside the rows: `available_width` in a
    // `horizontal` sees the parent's max_rect and can overflow (AGENTS.md).
    let label_w = (ui.available_width() - 150.0).max(60.0);
    for (i, w) in s.wled.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.checkbox(&mut w.on, "");
            let font = egui::FontId::proportional(12.5);
            let label = format!("{} · {} LEDs", w.name, w.leds);
            let width = label_w;
            ui.label(egui::RichText::new(ellipsize(ui.painter(), &label, &font, width)).font(font))
                .on_hover_text(&w.host);
            if ui.small_button("Test").clicked() {
                *lights::TEST.lock().unwrap_or_else(|e| e.into_inner()) = Some(w.host.clone());
            }
            if ui.small_button("Remove").clicked() {
                remove = Some(i);
            }
        });
        if w.on {
            ui.horizontal(|ui| {
                ui.add_space(24.0);
                ui.label(egui::RichText::new("lead").size(11.0).color(MUTED));
                ui.add(egui::DragValue::new(&mut w.lead_ms).range(0.0..=300.0).speed(1.0).suffix(" ms"))
                    .on_hover_text("Send the beat this far early, so the strip lights on the kick (network and LED delay)");
                ui.checkbox(&mut w.reverse, "reverse");
                if let Some(st) = status.iter().find(|st| st.host == w.host) {
                    if !st.error.is_empty() {
                        ui.label(egui::RichText::new(&st.error).size(11.0).color(ACCENT));
                    }
                }
            });
        }
    }
    if let Some(i) = remove {
        s.wled.remove(i);
    }
    ui.horizontal(|ui| {
        let searching = lights::SEARCHING.load(std::sync::atomic::Ordering::Acquire);
        if ui.add_enabled(!searching, egui::Button::new("Find WLED")).clicked() {
            lights::find_wled();
        }
        if searching {
            ui.spinner();
        }
    });
    // Add what the search found (off until ticked); refresh names and LED
    // counts of strips already listed.
    let found = std::mem::take(&mut *lights::FOUND.lock().unwrap_or_else(|e| e.into_inner()));
    for f in found {
        match s.wled.iter_mut().find(|w| w.host == f.host) {
            Some(w) => {
                w.name = f.name;
                w.leds = f.leds;
            }
            None => s.wled.push(crate::config::WledLight {
                name: f.name,
                host: f.host,
                leds: f.leds,
                on: false,
                lead_ms: 60.0,
                reverse: false,
            }),
        }
    }
    hue_section(ui, s, label_w);
}

/// Philips Hue: find and pair a bridge, pick an entertainment area, stream.
fn hue_section(ui: &mut egui::Ui, s: &mut Settings, label_w: f32) {
    use crate::hue;
    use crate::ui_theme::*;
    ui.add_space(8.0);
    ui.label(egui::RichText::new("Philips Hue").strong());
    let (busy, msg, found, areas) = {
        let mut u = hue::UI.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(b) = u.paired.take() {
            s.hue = b;
        }
        (u.busy, u.msg.clone(), u.found.clone(), u.areas.clone())
    };
    let font = egui::FontId::proportional(12.5);
    if s.hue.user.is_empty() {
        ui.small("Pair a Hue bridge, then pick an entertainment area (made in the Hue app).");
        ui.horizontal(|ui| {
            if ui.add_enabled(!busy, egui::Button::new("Find bridge")).clicked() {
                hue::find_bg();
            }
            if busy {
                ui.spinner();
            }
        });
        for (ip, name) in &found {
            ui.horizontal(|ui| {
                let label = format!("{name} · {ip}");
                ui.label(egui::RichText::new(ellipsize(ui.painter(), &label, &font, label_w)).font(font.clone()));
                if ui.add_enabled(!busy, egui::Button::new("Pair").small()).on_hover_text("Then press the link button on the bridge").clicked() {
                    hue::pair_bg(ip.clone(), name.clone());
                }
            });
        }
    } else {
        ui.horizontal(|ui| {
            ui.checkbox(&mut s.hue_on, "");
            let label = format!("{} · {}", s.hue.name, if s.hue.area_name.is_empty() { "no area" } else { &s.hue.area_name });
            ui.label(egui::RichText::new(ellipsize(ui.painter(), &label, &font, label_w)).font(font.clone()));
            if ui.small_button("Forget").on_hover_text("Unpair this bridge").clicked() {
                s.hue = Default::default();
                s.hue_on = false;
            }
        });
        ui.horizontal(|ui| {
            ui.add_space(24.0);
            let mut pick = None;
            egui::ComboBox::from_id_salt("hue_area")
                .selected_text(if s.hue.area_name.is_empty() { "choose area" } else { &s.hue.area_name })
                .show_ui(ui, |ui| {
                    for (id, name, n) in &areas {
                        if ui.selectable_label(*id == s.hue.area, format!("{name} ({n})")).clicked() {
                            pick = Some((id.clone(), name.clone()));
                        }
                    }
                });
            if let Some((id, name)) = pick {
                s.hue.area = id;
                s.hue.area_name = name;
            }
            if ui.add_enabled(!busy, egui::Button::new("reload").small()).on_hover_text("Reload the areas").clicked()
                || (areas.is_empty() && !busy && msg.is_empty())
            {
                hue::areas_bg(s.hue.clone());
            }
            ui.label(egui::RichText::new("lead").size(11.0).color(MUTED));
            ui.add(egui::DragValue::new(&mut s.hue_lead_ms).range(0.0..=400.0).speed(1.0).suffix(" ms"))
                .on_hover_text("Send the beat this far early: Hue bulbs lag more than LED strips");
        });
        let st = crate::lights::HUE_STATUS.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if s.hue_on && !st.is_empty() {
            ui.small(st);
        }
        // Bulbs that can't join an entertainment area (non-Hue makes): a
        // colour change each bar, one light at a time (hue.rs).
        let all = hue::LIGHTS.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let slow: Vec<&hue::BridgeLight> = all.iter().filter(|l| l.colour && !l.streams).collect();
        egui::CollapsingHeader::new(format!("Other colour lights on the bridge ({})", slow.len()))
            .id_salt("hue_slow")
            .show(ui, |ui| {
                ui.small("These can't stream, so they change colour once a bar instead of on every beat.");
                if all.is_empty() && !busy {
                    hue::lights_bg(s.hue.clone());
                }
                for l in slow {
                    let mut on = s.hue_slow.contains(&l.id);
                    let label = format!("{} · {}", l.name, l.maker);
                    if ui
                        .checkbox(&mut on, egui::RichText::new(ellipsize(ui.painter(), &label, &font, label_w)).font(font.clone()))
                        .changed()
                    {
                        if on {
                            s.hue_slow.push(l.id.clone());
                        } else {
                            s.hue_slow.retain(|x| x != &l.id);
                        }
                    }
                }
            });
    }
    if !msg.is_empty() {
        ui.small(egui::RichText::new(msg).color(MUTED));
    }
}

fn settings_tab(
    ui: &mut egui::Ui,
    s: &mut Settings,
    st: &Status,
    remote_status: &(bool, String),
    cmd: &mut Vec<UiCommand>,
) {
    use crate::ui_theme::*;
    ui.spacing_mut().item_spacing = egui::vec2(12.0, 12.0);
    let row_w = ui.available_width();
    let col_w = ((row_w - 12.0) / 2.0).max(220.0);
    let top = ui.cursor().min;
    let mut mk_col = |x: f32, w: f32| {
        ui.new_child(
            egui::UiBuilder::new()
                .max_rect(egui::Rect::from_min_size(
                    egui::pos2(top.x + x, top.y),
                    egui::vec2(w, 4000.0),
                ))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        )
    };
    let left_h = {
        let ui = &mut mk_col(0.0, col_w);
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_label(ui, "audio & sync");
            status_dot(
                ui,
                !st.silent,
                &if st.silent {
                    format!("{} · no signal", st.device)
                } else {
                    st.device.clone()
                },
            );
            ui.small(
                "Pick your controller's input if the DJ software sends audio straight \
                 to it (Serato into a Rane's USB card never reaches the system mix).",
            );
            // Measured outside the grid: inside a cell available_width
            // reads the unshrunk max_rect (A1).
            let combo_w = (ui.available_width() - 112.0).max(80.0);
            egui::Grid::new("set_audio_grid")
                .num_columns(2)
                .min_col_width(96.0)
                .spacing(egui::vec2(8.0, 8.0))
                .show(ui, |ui| {
                    // Audio source — saved, restarts capture live.
                    grow(ui, "Audio in", |ui| {
                        let sel = if s.audio_in.is_empty() {
                            crate::audio::system_audio_label()
                        } else {
                            s.audio_in.as_str()
                        };
                        let shown = ellipsize(
                            ui.painter(),
                            sel,
                            &egui::FontId::proportional(12.0),
                            combo_w - 24.0,
                        );
                        egui::ComboBox::from_id_salt("audio_in")
                            .width(combo_w)
                            .selected_text(shown)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut s.audio_in,
                                    String::new(),
                                    crate::audio::system_audio_label(),
                                );
                                // Only built while the popup is open.
                                for n in crate::audio::capture_device_names() {
                                    ui.selectable_value(&mut s.audio_in, n.clone(), n);
                                }
                            });
                    });
                    // Webcam for the camera scenes: off until one is picked.
                    grow(ui, "Camera", |ui| {
                        let sel = if s.camera.is_empty() { "Off" } else { s.camera.as_str() };
                        let shown = ellipsize(ui.painter(), sel, &egui::FontId::proportional(12.0), combo_w - 24.0);
                        let r = egui::ComboBox::from_id_salt("camera")
                            .width(combo_w)
                            .selected_text(shown)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut s.camera, String::new(), "Off");
                                let names = crate::camera::names();
                                if names.is_empty() {
                                    ui.label(egui::RichText::new("looking for cameras…").size(11.0));
                                }
                                for n in names {
                                    if s.virtual_camera && crate::camera::is_obs_input(&n) {
                                        ui.add_enabled(false, egui::Button::new(n))
                                            .on_disabled_hover_text("Turn off Trippin Virtual Camera on Stream first.");
                                    } else {
                                        ui.selectable_value(&mut s.camera, n.clone(), n);
                                    }
                                }
                            });
                        // List the cameras while the picker is open and
                        // has none (on a thread, throttled). A click alone
                        // missed on macOS: the list never filled.
                        if r.response.clicked() || (r.inner.is_some() && crate::camera::names().is_empty()) {
                            crate::camera::refresh_names();
                        }
                        r.response.on_hover_text(
                            "A webcam for the camera scenes (your outline traced in light, a \
                             kaleidoscope, a slit-scan smear). Nothing is opened until you pick one; \
                             \"camera on\" shows at the top while it's capturing.",
                        );
                    });
                    if !s.camera.is_empty() && crate::camera::refused() {
                        grow(ui, "", |ui| {
                            ui.small(
                                egui::RichText::new("Camera access is off: System Settings > Privacy & Security > Camera, then restart Trippin.")
                                    .color(DANGER),
                            );
                        });
                    }
                    grow(ui, "Latency", |ui| {
                        ui.add(
                            egui::Slider::new(&mut s.latency_ms, 0.0..=200.0)
                                .suffix(" ms")
                                .fixed_decimals(0),
                        )
                        .on_hover_text("Delay the visuals to line up with what the crowd hears");
                    });
                    // How steadily kicks are landing (sustained low groove =
                    // the show's in a breakdown).
                    grow(ui, "Groove", |ui| {
                        let (r, _) = ui
                            .allocate_exact_size(egui::vec2(120.0, 6.0), egui::Sense::hover());
                        let pp = ui.painter();
                        pp.rect_filled(r, 3.0, INSET);
                        pp.rect_filled(
                            egui::Rect::from_min_size(
                                r.min,
                                egui::vec2(r.width() * st.groove.clamp(0.0, 1.0), r.height()),
                            ),
                            3.0,
                            BREAKDOWN,
                        );
                    });
                });
            if ui
                .button("Mark this beat as the downbeat (the \"one\")")
                .clicked()
            {
                cmd.push(UiCommand::Do(Action::MarkDownbeat));
            }
            // Neural beat tracking (Beat This!): song grids for timelines
            // and the AI builder, plus the live downbeat check.
            if ui
                .checkbox(&mut s.beat_model, "Neural beat tracking")
                .on_hover_text(
                    "Finds the tempo and the bar's \"one\" with the Beat This! model \
                     (as in BeatDis) instead of guessing from the bass — fixes bars \
                     landing early or late after drum-roll intros. Downloads ~80 MB once.",
                )
                .changed()
                && s.beat_model
            {
                crate::beats::ensure_models();
            }
            crate::beats::set_enabled(s.beat_model);
            if s.beat_model {
                use crate::beats::ModelState;
                match crate::beats::state() {
                    ModelState::Ready => {
                        ui.small("Model ready.");
                    }
                    ModelState::Downloading { received, total, .. } => {
                        ui.small(if total > 0 {
                            format!("Downloading the model… {} of {} MB", received >> 20, total >> 20)
                        } else {
                            "Downloading the model…".to_string()
                        });
                    }
                    ModelState::Failed(e) => {
                        ui.horizontal(|ui| {
                            ui.small(egui::RichText::new("Model download failed.").color(WARN))
                                .on_hover_text(e);
                            if ui.small_button("Retry").clicked() {
                                crate::beats::ensure_models();
                            }
                        });
                    }
                    ModelState::Missing | ModelState::Unknown => {
                        if ui.small_button("Download the model").clicked() {
                            crate::beats::ensure_models();
                        }
                    }
                }
            }
        });
        ui.add_space(12.0);
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            section_label(ui, "director");
            ui.small("What the auto-pilot is allowed to do when it cuts scenes.");
            ui.checkbox(&mut s.breakdown_mode, "Detect breakdowns")
                .on_hover_text("Quiet sections switch the show into calm mode");
            ui.checkbox(&mut s.cut_on_drops, "Cut early on a drop")
                .on_hover_text("A drop lands early — cut to the next scene with it");
            photo_safe_check(ui, s);
            if let Some(n) = style_override_note(s) {
                ui.small(n);
            }
            ui.checkbox(&mut s.random_order, "Random order")
                .on_hover_text("Shuffle the rotation instead of playing it in order");
            ui.checkbox(&mut s.auto_colour_moves, "Blend Auto colours during longer shots")
                .on_hover_text("Random Auto can ease into a new colour in the same Style over one bar, without changing the scene.");
            ui.checkbox(&mut s.auto_variations, "Vary native scenes in Random Auto")
                .on_hover_text("Alternate camera and material settings on automatic cuts. Right-click a saved Look to use its controls.");
            ui.checkbox(&mut s.update_check, "Check for updates at startup").on_hover_text(
                "Asks GitHub whether a newer Trippin is out and shows a download link at the top                  if so. Nothing installs by itself, and nothing about you is sent.",
            );
        });
        ui.add_space(12.0);
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            effects_packs(ui, s);
        });
        ui.add_space(12.0);
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_label(ui, "gpu baseline");
            if let Some((done, total, cur)) = &st.perf_prog {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(format!("checking {cur} — {done} of {total}"));
                });
                let frac = *done as f32 / (*total).max(1) as f32;
                let (r, _) =
                    ui.allocate_exact_size(egui::vec2(ui.available_width(), 6.0), egui::Sense::hover());
                let pp = ui.painter();
                pp.rect_filled(r, 3.0, INSET);
                pp.rect_filled(
                    egui::Rect::from_min_size(r.min, egui::vec2(r.width() * frac, r.height())),
                    3.0,
                    ACCENT,
                );
                if ui.button("Cancel").clicked() {
                    cmd.push(UiCommand::PerfCheck);
                }
            } else {
                ui.small(
                    "Steps through the 3D scenes on the live output, \
                     and switches any that can't hold 30 fps out of rotation \
                     (they get a \"slow\" tag — re-tick them to force them back in).",
                );
                if ui.button("Run the performance check").clicked() {
                    cmd.push(UiCommand::PerfCheck);
                }
                if !st.perf_slow.is_empty() {
                    ui.small(
                        egui::RichText::new(format!(
                            "Last check: {} scene{} measured too slow.",
                            st.perf_slow.len(),
                            if st.perf_slow.len() == 1 { "" } else { "s" }
                        ))
                        .color(WARN),
                    )
                    .on_hover_text(st.perf_slow.join(", "));
                }
            }
        });
        ui.min_rect().height()
    };
    let right_h = {
        let ui = &mut mk_col(col_w + 12.0, col_w);
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_label(ui, "ai show builder");
            let saved = !s.ai_key.trim().is_empty();
            let env = s
                .ai_provider
                .env_keys()
                .iter()
                .any(|k| std::env::var(k).is_ok_and(|v| !v.trim().is_empty()));
            status_dot(
                ui,
                saved || env,
                if saved {
                    "key saved"
                } else if env {
                    "key from environment"
                } else {
                    "no key"
                },
            );
            ui.small("Used by the timeline editor's AI build (F2) to design cues for a show.");
            let field_w = (ui.available_width() - 112.0).max(80.0);
            egui::Grid::new("set_ai_grid")
                .num_columns(2)
                .min_col_width(96.0)
                .spacing(egui::vec2(8.0, 8.0))
                .show(ui, |ui| {
                    grow(ui, "Provider", |ui| {
                        egui::ComboBox::from_id_salt("ai_prov")
                            .width(field_w)
                            .selected_text(s.ai_provider.label())
                            .show_ui(ui, |ui| {
                                for p in crate::ai::AiProvider::ALL {
                                    if ui
                                        .selectable_label(s.ai_provider == p, p.label())
                                        .clicked()
                                    {
                                        crate::ai::set_provider(s, p);
                                    }
                                }
                            });
                    });
                    let def_ep = s.ai_provider.default_endpoint();
                    grow(ui, "Endpoint", |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut s.ai_endpoint)
                                .hint_text(def_ep)
                                .desired_width(field_w),
                        );
                    });
                    let def_model = s.ai_provider.default_model();
                    grow(ui, "Model", |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut s.ai_model)
                                .hint_text(def_model)
                                .desired_width(field_w),
                        );
                    });
                    grow(ui, "API key", |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut s.ai_key)
                                .password(true)
                                .hint_text("or env var")
                                .desired_width(field_w),
                        );
                    });
                });
            ui.small(format!(
                "A blank key tries {}. A saved key lives in trippin.json.",
                s.ai_provider.env_keys().join(" / ")
            ));
            ui.add_enabled_ui(s.ai_provider == crate::ai::AiProvider::Anthropic, |ui| {
                ui.checkbox(&mut s.ai_web_search, "Look up each track online first")
                    .on_hover_text(
                        "The model searches the web for each track's genre, mood and \
                         hook words before planning. Anthropic only; up to 4 searches \
                         (about a cent each) per build.",
                    );
            });
        });
        ui.add_space(12.0);
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            lights_card(ui, s);
        });
        ui.add_space(12.0);
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            section_label(ui, "remote control");
            ui.small(
                "Drive the show from the iPad/iPhone app or a TouchOSC-style \
                 controller on the same network.",
            );
            if ui
                .checkbox(&mut s.remote_on, "iOS app remote (WebSocket)")
                .changed()
                && s.remote_on
                && s.remote_pin.is_empty()
            {
                s.remote_pin = crate::remote::new_pin();
            }
            if s.remote_on {
                status_dot(ui, remote_status.0, &remote_status.1);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format!("PIN {}", s.remote_pin)).monospace());
                    if ui
                        .small_button("new")
                        .on_hover_text("Regenerate — paired apps need the new PIN")
                        .clicked()
                    {
                        s.remote_pin = crate::remote::new_pin();
                    }
                });
                ui.small(
                    "Finds the rig over Bonjour (_trippin._tcp) — or type the \
                     address above into the app.",
                );
            }
            ui.checkbox(&mut s.osc_on, "OSC input (TouchOSC / Lemur)")
                .on_hover_text("UDP port 9139 — address map in AGENTS.md");
            if s.osc_on {
                ui.small(format!("listening on UDP :{}", s.osc_port));
            }
        });
        ui.min_rect().height()
    };
    // Claim the taller column so the ScrollArea knows the page height.
    ui.add_space(left_h.max(right_h));
}

#[allow(clippy::too_many_arguments)]
fn timeline_tab(
    ui: &mut egui::Ui,
    tl_shared: &crate::timeline::Shared,
    saved: &mut SavedCache,
    cmd: &mut Vec<UiCommand>,
) {
    use crate::ui_theme as t;
    let mut guard = tl_shared.lock().unwrap_or_else(|e| e.into_inner());
    let crate::timeline::TimelineState {
        doc: doc_opt,
        mode,
        pos_s,
        recording,
        autosync,
        live_locked,
        live_score,
        dirty,
        message,
        busy,
        ..
    } = &mut *guard;

    saved.refresh();

    // One card (review E): open-editor primary, transport, then saved list.
    t::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        t::section_label(ui, "timeline");

        // Primary: full-width Open button, 36px.
        let open = egui::Button::new(
            egui::RichText::new("Open timeline editor").size(13.0),
        )
        .fill(t::ACCENT_SEL)
        .stroke(egui::Stroke::new(1.0, t::ACCENT))
        .corner_radius(egui::CornerRadius::same(6))
        .min_size(egui::vec2(ui.available_width(), 36.0));
        if ui.add(open).clicked() {
            cmd.push(UiCommand::OpenEditor);
        }
        ui.add_space(4.0);

        if let Some(doc) = doc_opt.as_ref() {
            ui.label(
                egui::RichText::new(format!(
                    "{} — {} song{} · {} · {} cues{}",
                    doc.name,
                    doc.clips.len(),
                    if doc.clips.len() == 1 { "" } else { "s" },
                    fmt_time(doc.end_s()),
                    doc.cues.len(),
                    if *dirty { " · unsaved" } else { "" }
                ))
                .size(11.0)
                .color(t::MUTED),
            );
        } else {
            ui.label(
                egui::RichText::new("no timeline loaded")
                    .size(11.0)
                    .color(t::FAINT),
            );
        }
        ui.add_space(6.0);

        // Transport — painted round buttons (no font glyphs, review A2).
        ui.horizontal(|ui| {
            let playing = *mode == PlayMode::Playing;
            let can_play = doc_opt.is_some() && !*busy;
            if t::tr_btn(
                ui,
                if playing {
                    t::TrIcon::Pause
                } else {
                    t::TrIcon::Play
                },
                can_play,
            ) {
                cmd.push(UiCommand::Song(SongCtl::Toggle));
            }
            if t::tr_btn(ui, t::TrIcon::Stop, *mode != PlayMode::Stopped) {
                cmd.push(UiCommand::Song(SongCtl::Stop));
            }
            ui.label(
                egui::RichText::new(format!("{} {}", fmt_time(*pos_s), mode_str(*mode, *autosync && *live_locked)))
                    .monospace()
                    .size(13.0)
                    .color(t::TEXT),
            );
            if *recording {
                let (r, _) = ui
                    .allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                ui.painter().circle_filled(r.center(), 4.0, t::DANGER);
                ui.label(egui::RichText::new("REC").size(11.0).color(t::DANGER));
            }
            // Follow-live is opt-in: while it's locked the timeline's cues
            // run the rig instead of Auto (i9mac: a loaded timeline took
            // over a live set the moment its track came on).
            let follow_btn = egui::Button::new(
                egui::RichText::new("follow live")
                    .size(11.0)
                    .color(if *autosync { t::ACCENT } else { t::MUTED }),
            )
            .fill(if *autosync { t::ACCENT_SEL } else { t::RAISED })
            .corner_radius(egui::CornerRadius::same(10));
            if ui
                .add_enabled(doc_opt.is_some(), follow_btn)
                .on_hover_text(FOLLOW_HINT)
                .clicked()
            {
                *autosync = !*autosync;
            }
            if *autosync {
                ui.label(
                    egui::RichText::new(if *live_locked {
                        "live: LOCKED"
                    } else {
                        "live: listening…"
                    })
                    .size(11.0)
                    .color(if *live_locked { t::GOOD } else { t::MUTED }),
                );
                ui.label(
                    egui::RichText::new(format!("{:.2}", *live_score))
                        .monospace()
                        .size(10.0)
                        .color(t::FAINT),
                );
            }
            if *busy {
                ui.spinner();
            }
        });
        if !message.is_empty() {
            ui.label(egui::RichText::new(message.as_str()).size(11.0).color(t::MUTED));
        }

        // Saved timelines: name · song · length · last edited. Click loads,
        // double-click loads + opens the editor.
        ui.add_space(8.0);
        t::section_label(ui, "saved");
        if saved.rows.is_empty() {
            ui.label(
                egui::RichText::new(
                    "nothing saved yet — add tracks and lay out cues in the editor",
                )
                .size(11.0)
                .color(t::FAINT),
            );
        }
        let rows: Vec<(PathBuf, String, String, f64, String)> = saved
            .rows
            .iter()
            .map(|(p, m)| {
                (
                    p.clone(),
                    m.name.clone(),
                    m.song.clone(),
                    m.length_s,
                    m.edited.clone(),
                )
            })
            .collect();
        for (path, name, song, len, edited) in rows {
            let w = ui.available_width();
            let (r, resp) = ui.allocate_exact_size(egui::vec2(w, 24.0), egui::Sense::click());
            let p = ui.painter();
            if resp.hovered() {
                p.rect_filled(r, 4.0, t::RAISED);
            }
            let cy = r.center().y;
            p.text(
                egui::pos2(r.min.x + 4.0, cy),
                egui::Align2::LEFT_CENTER,
                ellipsize(p, &name, &egui::FontId::monospace(12.0), w * 0.34),
                egui::FontId::monospace(12.0),
                t::TEXT,
            );
            p.text(
                egui::pos2(r.min.x + w * 0.38, cy),
                egui::Align2::LEFT_CENTER,
                ellipsize(p, &song, &egui::FontId::proportional(11.0), w * 0.26),
                egui::FontId::proportional(11.0),
                t::MUTED,
            );
            p.text(
                egui::pos2(r.min.x + w * 0.70, cy),
                egui::Align2::LEFT_CENTER,
                fmt_time(len),
                egui::FontId::monospace(10.5),
                t::FAINT,
            );
            p.text(
                egui::pos2(r.max.x - 6.0, cy),
                egui::Align2::RIGHT_CENTER,
                edited,
                egui::FontId::proportional(10.5),
                t::FAINT,
            );
            if resp.double_clicked() {
                cmd.push(UiCommand::LoadTimeline(path.clone()));
                cmd.push(UiCommand::OpenEditor);
            } else if resp.clicked() {
                cmd.push(UiCommand::LoadTimeline(path.clone()));
            }
            // Right-click: delete. The file goes to timelines/deleted, not
            // the bin, so a slip is a move back away.
            resp.on_hover_text("click: load · double-click: load and edit · right-click: delete")
                .context_menu(|ui| {
                    if ui
                        .button("delete this show")
                        .on_hover_text("moves it to the \"deleted\" folder next to the saved shows;\nthe songs and their lyrics are left alone")
                        .clicked()
                    {
                        match delete_timeline(&path) {
                            Ok(()) => saved.scanned = None,
                            Err(e) => eprintln!("couldn't delete {}: {e:#}", path.display()),
                        }
                        ui.close();
                    }
                });
        }
    });
}

/// A saved show out of the list: moved into `timelines/deleted` (a name
/// already there gets a number), so it can be put back by hand.
fn delete_timeline(path: &std::path::Path) -> anyhow::Result<()> {
    let dir = path.parent().unwrap_or(std::path::Path::new(".")).join("deleted");
    std::fs::create_dir_all(&dir)?;
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("show");
    let mut to = dir.join(format!("{stem}.json"));
    let mut n = 2;
    while to.exists() {
        to = dir.join(format!("{stem} ({n}).json"));
        n += 1;
    }
    std::fs::rename(path, &to)?;
    Ok(())
}

/// The transport's state word. A live lock drives the playhead with the
/// player stopped, so it reads "following", not "stopped" (median).
fn mode_str(m: PlayMode, following: bool) -> &'static str {
    match m {
        PlayMode::Playing => "playing",
        PlayMode::Paused => "paused",
        PlayMode::Stopped if following => "following",
        PlayMode::Stopped => "stopped",
    }
}


/// The MIDI page's state (kept on the panel between frames).
#[derive(Default)]
pub struct MidiUi {
    /// Learning: the next note, CC or program change maps to this
    /// (taken by `App::midi_msg`).
    pub learn: Option<crate::midimap::Target>,
    /// The last message heard, and when.
    pub last: Option<(crate::midimap::Msg, Instant)>,
    /// The picker: which kind of target, and the one chosen.
    kind: usize,
    pick: Option<crate::midimap::Target>,
    filter: String,
}

const MIDI_KINDS: [&str; 8] = ["Action", "Scene", "Queue scene", "Effect", "Palette", "Routine", "Look", "Control"];

/// MIDI page: the input port, "add a mapping" (pick what it does, press
/// Learn, move the control), and the list of mappings.
fn midi_tab(
    ui: &mut egui::Ui,
    s: &mut Settings,
    st: &Status,
    scenes: &[String],
    clips: &[String],
    midi_status: &(bool, String),
    mu: &mut MidiUi,
) {
    use crate::midimap::{Control, Target};
    use crate::ui_theme::*;
    let title = |id: &str| -> String {
        scenes
            .iter()
            .position(|n| n == id)
            .and_then(|i| st.scene_titles.get(i).cloned())
            .unwrap_or_else(|| id.to_string())
    };

    // ---- input -----------------------------------------------------------
    section_label(ui, "midi input");
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Controller").size(12.0).color(MUTED));
            egui::ComboBox::from_id_salt("midi_in_page")
                .width(240.0)
                .selected_text(if s.midi_in.is_empty() { "off".to_string() } else { s.midi_in.clone() })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut s.midi_in, String::new(), "off");
                    for name in crate::midi::ports() {
                        ui.selectable_value(&mut s.midi_in, name.clone(), name);
                    }
                });
            status_dot(ui, midi_status.0, if s.midi_in.is_empty() { "off" } else { midi_status.1.as_str() });
        });
        let last = match &mu.last {
            Some((m, at)) => format!("Last heard: {} ({:.0} s ago)", m.label(), at.elapsed().as_secs_f32()),
            None => "Nothing heard yet: move a knob or press a pad to check the controller.".to_string(),
        };
        ui.label(egui::RichText::new(last).size(11.5).color(FAINT));
    });
    ui.add_space(8.0);

    // ---- add a mapping ----------------------------------------------------
    section_label(ui, "add a mapping");
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.small("Pick what it should do, press Learn, then press the pad or move the knob, fader or button. Knobs and faders move sliders; pads, keys, buttons and program changes fire everything else.");
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            for (i, k) in MIDI_KINDS.iter().enumerate() {
                if ui.selectable_label(mu.kind == i, *k).clicked() && mu.kind != i {
                    mu.kind = i;
                    mu.pick = None;
                    mu.filter.clear();
                }
            }
        });
        ui.add_space(4.0);
        // The items of the chosen kind, as (target, label).
        let items: Vec<(Target, String)> = match mu.kind {
            0 => Action::ALL.iter().map(|a| (Target::Action(*a), a.label().to_string())).collect(),
            1 | 2 => scenes
                .iter()
                .filter(|n| *n != "void" && crate::camera::scene_visible(n, !s.camera.trim().is_empty()))
                .map(|n| {
                    let t = if mu.kind == 1 { Target::Scene(n.clone()) } else { Target::QueueScene(n.clone()) };
                    (t, title(n))
                })
                .collect(),
            3 => Fx::ALL.iter().map(|f| (Target::Fx(*f), f.label().to_string())).collect(),
            4 => crate::palettes::all_names().map(|p| (Target::Palette(p.to_string()), p.to_string())).collect(),
            5 => clips.iter().map(|c| (Target::Routine(c.clone()), c.clone())).collect(),
            6 => st.looks.iter().map(|l| (Target::Look(l.id.clone()), l.name.clone())).collect(),
            _ => Control::ALL.iter().map(|c| (Target::Control(*c), c.label())).collect(),
        };
        let q = mu.filter.to_lowercase();
        ui.horizontal(|ui| {
            if items.len() > 12 {
                ui.add(egui::TextEdit::singleline(&mut mu.filter).desired_width(140.0).hint_text("filter…"));
            }
            let shown = mu
                .pick
                .as_ref()
                .and_then(|p| items.iter().find(|(t, _)| t == p))
                .map(|(_, l)| l.clone())
                .unwrap_or_else(|| "choose…".into());
            egui::ComboBox::from_id_salt("midi_pick")
                .width(260.0)
                .height(360.0)
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    for (t, l) in items.iter().filter(|(_, l)| q.is_empty() || l.to_lowercase().contains(&q)) {
                        if ui.selectable_label(mu.pick.as_ref() == Some(t), l).clicked() {
                            mu.pick = Some(t.clone());
                        }
                    }
                });
            if mu.learn.is_some() {
                ui.label(egui::RichText::new("move a knob or press a pad…").size(12.0).color(WARN));
                if ui.small_button("cancel").clicked() {
                    mu.learn = None;
                }
            } else if ui.add_enabled(mu.pick.is_some(), egui::Button::new("Learn")).clicked() {
                mu.learn = mu.pick.clone();
            }
        });
        if mu.kind == 7 {
            ui.small("Scene controls 1-5 move the sliders of whatever scene is on air (its scene controls card).");
        }
    });
    ui.add_space(8.0);

    // ---- mappings ---------------------------------------------------------------
    section_label(ui, "mappings");
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.checkbox(&mut s.desk.pickup, "Soft pickup for absolute faders")
            .on_hover_text("Wait until the hardware crosses the current value before moving it.");
        if s.midi_map.is_empty() && s.midi_notes.is_empty() {
            ui.small("None yet.");
            return;
        }
        let mut remove: Option<usize> = None;
        let mut remove_note: Option<Action> = None;
        let mut relearn: Option<Target> = None;
        egui::Grid::new("midi_map_grid")
            .num_columns(4)
            .spacing(egui::vec2(12.0, 6.0))
            .striped(true)
            .show(ui, |ui| {
                ui.label(egui::RichText::new("control").size(11.0).color(MUTED));
                ui.label(egui::RichText::new("does").size(11.0).color(MUTED));
                ui.label("");
                ui.label("");
                ui.end_row();
                for (i, b) in s.midi_map.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(b.src.label()).monospace().size(11.5));
                        if matches!(b.src, crate::midimap::Src::Cc { .. })
                            && matches!(b.target, crate::midimap::Target::Control(_))
                        {
                            let mut rel = s.desk.relative.contains(&b.src);
                            if ui
                                .checkbox(&mut rel, "Relative")
                                .on_hover_text("Two’s complement encoder · 1 up, 127 down")
                                .changed()
                            {
                                s.desk.relative.retain(|src| *src != b.src);
                                if rel {
                                    s.desk.relative.push(b.src);
                                }
                            }
                        }
                    });
                    ui.label(egui::RichText::new(b.target.label(&title)).size(12.0));
                    if ui
                        .small_button("relearn")
                        .on_hover_text("Map this to a different control")
                        .clicked()
                    {
                        relearn = Some(b.target.clone());
                        remove = Some(i);
                    }
                    if ui.small_button("remove").clicked() {
                        remove = Some(i);
                    }
                    ui.end_row();
                }
                // The Keys page's pad bindings (any channel) belong here too.
                for (a, n) in &s.midi_notes {
                    ui.label(
                        egui::RichText::new(format!("Note {} ({n}) · any ch", crate::midi::note_name(*n)))
                            .monospace()
                            .size(11.5),
                    );
                    ui.label(egui::RichText::new(format!("Action: {} (Keys page)", a.label())).size(12.0));
                    ui.label("");
                    if ui.small_button("remove").clicked() {
                        remove_note = Some(*a);
                    }
                    ui.end_row();
                }
            });
        if let Some(i) = remove {
            s.midi_map.remove(i);
        }
        if let Some(a) = remove_note {
            s.midi_notes.remove(&a);
        }
        if let Some(t) = relearn {
            mu.learn = Some(t);
        }
    });
}
