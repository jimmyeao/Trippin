//! The timeline editor — a dedicated, resizable Clipchamp-style window:
//! a palette of scenes / routines / effects to drag onto the strip, song
//! clip regions on a shared ruler, a cue lane, and a live playhead.
//! Clicks on palette items preview them on the visuals window; the doc
//! itself lives in `timeline::Shared`, so edits show up instantly.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::window::{Icon, Window};

use crate::config::Fx;
use crate::dancer::STYLES;
use crate::egui_win::{EguiWin, Frame};
use crate::panel::{UiCommand, cue_color, cue_param_ui, fmt_time};
use crate::render::Gpu;
use crate::timeline::{Cue, CueKind, PlayMode, SongCtl, Timeline, TimelineState};
use crate::ui_theme as t;

mod choices;
mod selection;
use selection::{History, Selection};

pub struct Editor {
    /// Clone of `win.window` for event matching.
    pub window: Arc<Window>,
    win: EguiWin,
    /// Zoom — pixels per second on the strip.
    px_per_s: f64,
    /// Left edge of the strip, in timeline seconds.
    scroll_s: f64,
    sel_cue: Selection,
    history: History,
    /// Selected clip index into `doc.clips`.
    sel_clip: Option<usize>,
    /// Cue being dragged/trimmed: (index, mode, grab offset).
    cue_drag: Option<(usize, CueDrag, f64)>,
    /// Clip being dragged: (index, grab offset in global seconds).
    clip_drag: Option<(usize, f64)>,
    /// Lyrics being slid on a clip's lyric strip: (clip, grab x, shift at grab).
    lyric_drag: Option<(usize, f32, f64, bool)>,
    /// A phrase marker being dragged on the ruler: (clip, its beat).
    phrase_drag: Option<(usize, f64)>,
    /// Pan by grabbing empty lane space: (grab x in px, scroll at grab).
    pan: Option<(f32, f64)>,
    /// Copied cues in global time order, pasted together at the playhead.
    clipboard: Vec<Cue>,
    /// Ctrl+X/C/V queued from the winit side ('x'/'c'/'v') — merged into the
    /// same flags as egui's Cut/Copy/Paste events next frame.
    pending_edit: Option<char>,
    /// Cue the pointer is over — a change previews the block's effect.
    hover_cue: Option<usize>,
    /// Library item the pointer is over — a change previews its kind.
    hover_lib: Option<egui::Id>,
    /// Pointer position when a right-click opened a lane menu — the menu
    /// body runs later frames too, when the pointer is over menu buttons.
    menu_at: Option<egui::Pos2>,
    /// File-picked audio or timeline path, written by a dialog thread.
    /// A file picked in the native dialog, and whether it came from Open
    /// (a new set) rather than Add song (append).
    file_pick: Arc<Mutex<Option<(PathBuf, bool)>>>,
    /// Set by the toolbar's "fit" button; consumed by the canvas.
    zoom_fit: bool,
    /// Scrubbing the playhead by dragging on the ruler.
    scrub: bool,
    /// egui textures for cue-block thumbnails, keyed by scene/clip name.
    thumbs: HashMap<String, egui::TextureHandle>,
    /// Names already asked of the render thread or the disk loader.
    want_thumbs: HashSet<String>,
    /// Grab offset inside the scrollbar thumb while it is being dragged.
    sb_grab: Option<f32>,
    /// The text being composed in the palette — dragged on as a Text cue.
    text_draft: crate::text::TextSpec,
    /// AI show-builder dialog open.
    ai_open: bool,
    ai_picker: choices::Picker,
    /// Clear existing cues before applying the generated show.
    ai_replace: bool,
    /// Shared state with the AI worker thread (analysis + API call).
    ai_job: Arc<Mutex<AiJob>>,
    /// Which section the left library is showing.
    lib_tab: LibTab,
    /// Search filter inside the library.
    lib_filter: String,
}

/// Left-library sections, matching the timeline lanes they feed.
#[derive(Clone, Copy, PartialEq, Eq)]
enum LibTab {
    Scenes,
    Dancer,
    Fx,
    Cues,
}

/// AI show-builder state shared with its worker thread.
struct AiJob {
    busy: bool,
    status: String,
    /// Finished build: cues + a summary note, or the error message.
    result: Option<Result<crate::ai::ShowBuild, String>>,
}

/// What part of a cue block is being dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
enum CueDrag {
    Move,
    TrimStart,
    TrimEnd,
}

impl Editor {
    pub fn new(
        event_loop: &ActiveEventLoop,
        gpu: Gpu,
        icon: Option<Icon>,
        anchor: Option<&Window>,
    ) -> anyhow::Result<Self> {
        let win = EguiWin::new(
            event_loop,
            gpu,
            icon,
            "Trippin — timeline editor",
            winit::dpi::LogicalSize::new(1180, 640),
            anchor,
        )?;
        let window = win.window.clone();
        Ok(Self {
            window,
            win,
            px_per_s: 60.0,
            scroll_s: 0.0,
            sel_cue: Selection::default(),
            history: History::default(),
            sel_clip: None,
            cue_drag: None,
            clip_drag: None,
            lyric_drag: None,
            phrase_drag: None,
            pan: None,
            clipboard: Vec::new(),
            pending_edit: None,
            menu_at: None,
            hover_cue: None,
            hover_lib: None,
            file_pick: Arc::new(Mutex::new(None)),
            zoom_fit: false,
            scrub: false,
            thumbs: HashMap::new(),
            want_thumbs: HashSet::new(),
            sb_grab: None,
            text_draft: crate::text::TextSpec {
                text: "TRIPPIN".into(),
                ..Default::default()
            },
            ai_open: false,
            ai_picker: choices::Picker::default(),
            ai_replace: true,
            lib_tab: LibTab::Scenes,
            lib_filter: String::new(),
            ai_job: Arc::new(Mutex::new(AiJob {
                busy: false,
                status: String::new(),
                result: None,
            })),
        })
    }

    pub fn on_event(&mut self, event: &WindowEvent) -> bool {
        self.win.on_event(event)
    }

    pub fn has_selection(&self) -> bool {
        !self.sel_cue.indices.is_empty() || self.sel_clip.is_some()
    }

    pub fn wants_keyboard(&self) -> bool {
        self.win.wants_keyboard()
    }

    /// Queue an edit op for the next frame ('c'/'x'/'v'). The winit side
    /// feeds both this and egui's Cut/Copy/Paste event for the same press;
    /// they merge into one action in run_ui.
    pub fn queue_edit(&mut self, op: char) {
        self.pending_edit = Some(op);
    }

    pub fn present(&mut self, frame: Frame) {
        self.win.present(frame);
    }

    /// Build the editor UI. Mutates the timeline doc directly under its lock;
    /// anything that must happen on the render/event thread comes back as a
    /// `UiCommand`.
    pub fn run_ui(
        &mut self,
        scenes: &[String],
        scene_titles: &[String],
        routines: &[String],
        clip_titles: &[String],
        tl_shared: &crate::timeline::Shared,
        settings: &Mutex<crate::config::Settings>,
        thumb_store: &Mutex<HashMap<String, (u32, u32, Vec<u8>)>>,
    ) -> (Vec<UiCommand>, Frame) {
        let mut cmd = Vec::new();
        // Read before the timeline lock is taken (lock order: AGENTS.md);
        // a change goes back as a command.
        let (accent_shows, lyrics_online, camera_enabled, mut ai_conf) = {
            let s = settings.lock().unwrap_or_else(|e| e.into_inner());
            (s.accent_shows, s.lyrics_online, !s.camera.trim().is_empty(),
                self.ai_open.then(|| crate::ai::AiConf::from_settings(&s)))
        };

        // Scene thumbnails rendered on the render thread land in the shared
        // store; the panel reads from it too, so we only take keys we asked
        // for and leave entries in place.
        {
            let store = thumb_store.lock().unwrap_or_else(|e| e.into_inner());
            let got: Vec<(String, u32, u32, Vec<u8>)> = self
                .want_thumbs
                .iter()
                .filter(|k| !self.thumbs.contains_key(*k))
                .filter_map(|k| {
                    store
                        .get(k)
                        .map(|(w, h, px)| (k.clone(), *w, *h, px.clone()))
                })
                .collect();
            drop(store);
            for (name, w, h, px) in got {
                let img =
                    egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &px);
                let tex = self.win.ctx.load_texture(
                    format!("thumb:{name}"),
                    img,
                    egui::TextureOptions::LINEAR,
                );
                self.thumbs.insert(name, tex);
            }
        }

        // A file picked in the native dialog lands here.
        if let Some(p) = self
            .file_pick
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        {
            let (p, open) = p;
            eprintln!("Editor: picked {}", p.display());
            if crate::song::is_audio_file(&p) {
                cmd.push(if open { UiCommand::OpenSong(p) } else { UiCommand::AddSong(p) });
            } else if p.extension().and_then(|e| e.to_str()) == Some("json") {
                cmd.push(UiCommand::LoadTimeline(p));
            }
        }

        let mut guard = tl_shared.lock().unwrap_or_else(|e| e.into_inner());
        let TimelineState {
            doc: doc_opt,
            mode,
            pos_s,
            cursor_s,
            recording,
            autosync,
            live_locked,
            live_score: _,
            dirty,
            snap,
            message,
            busy,
        } = &mut *guard;

        let (sel_cue, sel_clip, cue_drag, clip_drag) = (
            &mut self.sel_cue,
            &mut self.sel_clip,
            &mut self.cue_drag,
            &mut self.clip_drag,
        );
        let history = &mut self.history;
        if doc_opt.as_ref().is_none_or(|d| history.sync(d)) {
            sel_cue.clear();
            *sel_clip = None;
            *cue_drag = None;
            self.hover_cue = None;
            if doc_opt.is_none() { *history = History::default(); }
        }
        let (pan, clipboard) = (&mut self.pan, &mut self.clipboard);
        let lyric_drag = &mut self.lyric_drag;
        let phrase_drag = &mut self.phrase_drag;
        let (pending_edit, menu_at) = (&mut self.pending_edit, &mut self.menu_at);
        let hover_cue = &mut self.hover_cue;
        let hover_lib = &mut self.hover_lib;
        let (pps, scroll) = (&mut self.px_per_s, &mut self.scroll_s);
        let (zoom_fit, scrub, sb_grab) = (&mut self.zoom_fit, &mut self.scrub, &mut self.sb_grab);
        let (thumbs, want_thumbs) = (&mut self.thumbs, &mut self.want_thumbs);
        let (lib_tab, lib_filter) = (&mut self.lib_tab, &mut self.lib_filter);
        let text_draft = &mut self.text_draft;
        let (ai_open, ai_replace, ai_job) = (&mut self.ai_open, &mut self.ai_replace, &self.ai_job);
        let ai_picker = &mut self.ai_picker;
        let file_pick = &self.file_pick;

        let frame = self.win.frame(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
            // Editor sits at reading distance — bump the widget fonts a step
            // over egui defaults (the strip's painted text has its own sizes).
            ui.style_mut()
                .text_styles
                .insert(egui::TextStyle::Body, egui::FontId::proportional(15.0));
            ui.style_mut()
                .text_styles
                .insert(egui::TextStyle::Button, egui::FontId::proportional(15.0));
            ui.style_mut()
                .text_styles
                .insert(egui::TextStyle::Small, egui::FontId::proportional(12.0));

            // --- One 40px toolbar row (review G2): File menu, painted
            // transport + record, timecode │ snap/follow │ marker │ flex │
            // name, Save, AI show │ zoom.
            egui::Panel::top("ed_tool")
                .frame(
                    egui::Frame::NONE
                        .fill(t::PANEL)
                        .inner_margin(egui::Margin::symmetric(10, 6))
                        .stroke(egui::Stroke::new(1.0, t::BORDER)),
                )
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.set_min_height(28.0);
                        ui.spacing_mut().item_spacing.x = 6.0;

                        // File menu: Open… / Add song… (off the big row).
                        ui.menu_button(
                            egui::RichText::new("File").size(12.0).color(t::MUTED),
                            |ui| {
                                if ui
                                    .button("Open…")
                                    .on_hover_text("audio or a saved timeline .json")
                                    .clicked()
                                {
                                    let slot = file_pick.clone();
                                    std::thread::spawn(move || {
                                        let p = rfd::FileDialog::new()
                                            .add_filter(
                                                "audio / timeline",
                                                &[
                                                    "mp3", "flac", "wav", "m4a", "aac", "ogg",
                                                    "opus", "aiff", "json",
                                                ],
                                            )
                                            .pick_file();
                                        *slot.lock().unwrap_or_else(|e| e.into_inner()) = p.map(|p| (p, true));
                                    });
                                    ui.close();
                                }
                                if ui
                                    .add_enabled(!*busy, egui::Button::new("Add song…"))
                                    .on_hover_text("append another song to this timeline")
                                    .clicked()
                                {
                                    let slot = file_pick.clone();
                                    std::thread::spawn(move || {
                                        let p = rfd::FileDialog::new()
                                            .add_filter(
                                                "audio",
                                                &[
                                                    "mp3", "flac", "wav", "m4a", "aac", "ogg",
                                                    "opus", "aiff",
                                                ],
                                            )
                                            .pick_file();
                                        *slot.lock().unwrap_or_else(|e| e.into_inner()) = p.map(|p| (p, false));
                                    });
                                    ui.close();
                                }
                            },
                        );
                        ui.separator();

                        let playing = *mode == PlayMode::Playing;
                        if t::tr_btn(
                            ui,
                            if playing { t::TrIcon::Pause } else { t::TrIcon::Play },
                            doc_opt.is_some() && !*busy,
                        ) {
                            cmd.push(UiCommand::Song(SongCtl::Toggle));
                        }
                        if t::tr_btn(ui, t::TrIcon::Stop, *mode != PlayMode::Stopped) {
                            cmd.push(UiCommand::Song(SongCtl::Stop));
                        }
                        if t::rec_btn(ui, *recording) {
                            *recording = !*recording;
                        }

                        ui.add_space(4.0);
                        // Timecode + bar·beat under it.
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.label(
                                egui::RichText::new(fmt_time(*pos_s))
                                    .monospace()
                                    .size(17.0)
                                    .color(t::TEXT),
                            );
                            let loc = doc_opt
                                .as_ref()
                                .and_then(|d| d.clip_at(*pos_s))
                                .map(|(_, c)| {
                                    let beat = c.beat_at(*pos_s - c.offset_s);
                                    format!(
                                        "bar {} · beat {}",
                                        beat as u32 / 4 + 1,
                                        beat as u32 % 4 + 1
                                    )
                                })
                                .unwrap_or_else(|| "no track loaded".into());
                            ui.label(egui::RichText::new(loc).size(9.5).color(t::FAINT));
                        });

                        ui.separator();
                        // Pill-shaped toggles: accent fill when on.
                        let snap_btn = egui::Button::new(
                            egui::RichText::new("snap ¼")
                                .size(11.0)
                                .color(if *snap { t::ACCENT } else { t::MUTED }),
                        )
                        .fill(if *snap { t::ACCENT_SEL } else { t::RAISED })
                        .corner_radius(egui::CornerRadius::same(10));
                        if ui.add(snap_btn).clicked() {
                            *snap = !*snap;
                        }
                        let follow_btn = egui::Button::new(
                            egui::RichText::new("follow live")
                                .size(11.0)
                                .color(if *autosync { t::ACCENT } else { t::MUTED }),
                        )
                        .fill(if *autosync { t::ACCENT_SEL } else { t::RAISED })
                        .corner_radius(egui::CornerRadius::same(10));
                        if ui
                            .add(follow_btn)
                            .on_hover_text(crate::panel::FOLLOW_HINT)
                            .clicked()
                        {
                            *autosync = !*autosync;
                        }
                        let acc_btn = egui::Button::new(
                            egui::RichText::new("accents")
                                .size(11.0)
                                .color(if accent_shows { t::ACCENT } else { t::MUTED }),
                        )
                        .fill(if accent_shows { t::ACCENT_SEL } else { t::RAISED })
                        .corner_radius(egui::CornerRadius::same(10));
                        if ui
                            .add(acc_btn)
                            .on_hover_text(
                                "Accent layer during shows: a light scene (embers, streaks, notes...) \
                                 over some of the show's scenes, rolled on each scene change.",
                            )
                            .clicked()
                        {
                            cmd.push(UiCommand::AccentShows(!accent_shows));
                        }
                        if *autosync {
                            ui.label(
                                egui::RichText::new(if *live_locked {
                                    "locked"
                                } else {
                                    "listening"
                                })
                                .size(11.0)
                                .color(if *live_locked { t::GOOD } else { t::FAINT }),
                            );
                        }
                        // Marker at the playhead — was buried in the
                        // inspector's empty state (review G4).
                        if let Some(doc) = doc_opt.as_mut() {
                            if doc.clip_at(*cursor_s).is_some()
                                && ui
                                    .small_button("+ marker")
                                    .on_hover_text("drop a cue at the playhead")
                                    .clicked()
                            {
                                let (ci, c) = doc.clip_at(*cursor_s).unwrap();
                                let mut beat = c.beat_at(*cursor_s - c.offset_s);
                                if *snap {
                                    beat = (beat * 4.0).round() / 4.0;
                                }
                                doc.cues.push(Cue {
                                    clip: ci,
                                    beat: beat.max(0.0),
                                    beats: 4.0,
                                    kind: CueKind::NextScene,
                                });
                                sel_cue.single(doc.cues.len() - 1);
                                *sel_clip = None;
                                sel_cue.sort(doc);
                                *dirty = true;
                            }
                        }

                        // Where the left-hand buttons end: the status line
                        // gets only the room between them and the right-hand
                        // group (it overlapped "+ marker").
                        let left_end = ui.min_rect().right();
                        // Right edge: zoom · AI show · Save · name · status.
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                if ui
                                    .small_button("fit")
                                    .on_hover_text("zoom to fit the whole timeline")
                                    .clicked()
                                {
                                    *zoom_fit = true;
                                }
                                if ui.small_button("+").clicked() {
                                    *pps = (*pps * 1.4).clamp(4.0, 600.0);
                                }
                                let mut z = *pps;
                                if ui
                                    .add_sized(
                                        egui::vec2(80.0, 16.0),
                                        egui::Slider::new(&mut z, 4.0..=600.0)
                                            .logarithmic(true)
                                            .show_value(false),
                                    )
                                    .changed()
                                {
                                    *pps = z;
                                }
                                if ui.small_button("-").clicked() {
                                    *pps = (*pps / 1.4).clamp(4.0, 600.0);
                                }
                                if let Some(doc) = doc_opt.as_mut() {
                                    if ui
                                        .button("AI show…")
                                        .on_hover_text(
                                            "analyse the tracks and have an LLM write the cue list",
                                        )
                                        .clicked()
                                    {
                                        *ai_open = !*ai_open;
                                        if *ai_open { crate::video::rescan(); }
                                    }
                                    if ui
                                        .checkbox(&mut doc.dancers, "Dancers")
                                        .on_hover_text(
                                            "off: no dancer while this show plays (its dancer
                                             cues stay, so you can switch it back on), and
                                             the AI builds the show without one",
                                        )
                                        .changed()
                                    {
                                        *dirty = true;
                                    }
                                    if ui
                                        .button("Save")
                                        .on_hover_text("timelines/<name>.json")
                                        .clicked()
                                    {
                                        cmd.push(UiCommand::SaveTimeline);
                                    }
                                    if ui
                                        .add(
                                            egui::TextEdit::singleline(&mut doc.name)
                                                .desired_width(110.0),
                                        )
                                        .changed()
                                    {
                                        *dirty = true;
                                    }
                                }
                                if *busy {
                                    ui.spinner();
                                }
                                let room = ui.cursor().max.x - left_end - 10.0;
                                if !message.is_empty() && room > 40.0 {
                                    let failed = message.starts_with("load failed")
                                        || message.starts_with("save failed")
                                        || message.starts_with("open failed");
                                    let col = if failed { t::DANGER } else { t::MUTED };
                                    // Cap it — a long file name otherwise
                                    // collides with the marker button.
                                    // One line: an AI build's note runs to a
                                    // paragraph and pushed the whole editor
                                    // down (the full text is on hover).
                                    // ~5.6 px a character at 11 pt.
                                    let fit = ((room / 5.6) as usize).min(60);
                                    let mut short: String =
                                        message.lines().next().unwrap_or("").chars().take(fit).collect();
                                    if short.len() < message.len() && fit > 3 {
                                        short.pop();
                                        short.push('\u{2026}');
                                    }
                                    let g = ui.painter().layout_no_wrap(
                                        short,
                                        egui::FontId::proportional(11.0),
                                        col,
                                    );
                                    ui.add(egui::Label::new(g).truncate())
                                        .on_hover_text(message.as_str());
                                }
                            },
                        );
                    });
                });

            // --- AI show builder ------------------------------------------
            // Poll the worker: apply finished cues into the doc.
            if let Some(res) = ai_job
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .result
                .take()
            {
                match res {
                    Ok(crate::ai::ShowBuild { cues, grids, phrases, note }) => {
                        if let Some(doc) = doc_opt.as_mut() {
                            for (i, bpm, first_beat, times) in grids {
                                if let Some(c) = doc.clips.get_mut(i) {
                                    c.bpm = bpm;
                                    c.first_beat = first_beat;
                                    c.beat_times = times;
                                }
                            }
                            for (i, marks) in phrases {
                                if let Some(c) = doc.clips.get_mut(i) {
                                    c.phrases = marks;
                                }
                            }
                            sel_cue.clear();
                            *cue_drag = None;
                            if *ai_replace {
                                doc.cues.clear();
                            }
                            doc.cues.extend(cues);
                            doc.cues.sort_by(|a, b| {
                                a.clip.cmp(&b.clip).then_with(|| a.beat.total_cmp(&b.beat))
                            });
                            history.reset(doc);
                            *dirty = true;
                        }
                        *message = format!("AI: {note}");
                        // Done: back to the timeline (a failure keeps the
                        // builder open to show it).
                        *ai_open = false;
                    }
                    Err(e) => *message = format!("AI failed: {e}"),
                }
            }
            if *ai_open && let Some(conf) = ai_conf.as_mut() {
                let mut open = true;
                egui::Window::new("AI show builder")
                    .open(&mut open)
                    .collapsible(false)
                    .default_width(480.0)
                    .default_height(545.0)
                    .default_pos(egui::pos2(20.0, 20.0))
                    .vscroll(true)
                    .show(ui, |ui| {
                        // Provider, model and key live on the control
                        // panel's Settings page — summarise them here.
                        let model = if conf.model.is_empty() {
                            "default model".to_string()
                        } else {
                            conf.model.clone()
                        };
                        ui.label(format!("{} · {model}", conf.provider.label()));
                        ui.small("Change the provider, model or API key on the control panel's Settings tab (F1).");
                        if conf.key.is_empty() && conf.provider != crate::ai::AiProvider::Compatible {
                            ui.colored_label(t::WARN, "No API key set.");
                        }
                        ui.add_space(2.0);
                        let busy = ai_job.lock().unwrap_or_else(|e| e.into_inner()).busy;
                        let original = conf.choices.clone();
                        let can_build = ui.add_enabled_ui(!busy, |ui| {
                            ai_picker.show(ui, &mut conf.choices, conf.camera, scenes, scene_titles)
                        }).inner;
                        if original != conf.choices {
                            cmd.push(UiCommand::AiChoices(conf.choices.clone()));
                        }
                        // Lyrics still being placed by ear: the show would be built on
                        // the old timings (or wait inside the build with no word why).
                        let ear = doc_opt.as_ref().is_some_and(|d| d.clips.iter().any(|c| crate::whisper::listening(&c.song)));
                        if ear {
                            ui.colored_label(t::ACCENT, "Wait: the lyrics are still being placed by ear (see the lyric strip).");
                            ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
                        }
                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(
                                    !busy && !ear && can_build && doc_opt.is_some(),
                                    egui::Button::new("Build cues").fill(t::ACCENT_SEL),
                                )
                                .on_hover_text(
                                    "analyse the tracks locally, then the model\n\
                                     designs scene/dancer/fx/text cues per section",
                                )
                                .clicked()
                            {
                                let clips = doc_opt.as_ref().unwrap().clips.clone();
                                let scenes = scenes.to_vec();
                                let routines = routines.to_vec();
                                let mut conf = conf.clone();
                                conf.dancers = doc_opt.as_ref().unwrap().dancers;
                                let job = ai_job.clone();
                                {
                                    let mut j = job.lock().unwrap_or_else(|e| e.into_inner());
                                    j.busy = true;
                                    j.status = "analysing…".into();
                                    j.result = None;
                                }
                                std::thread::spawn(move || {
                                    let r =
                                        crate::ai::build_show(&clips, &scenes, &routines, &conf)
                                            .map_err(|e| format!("{e:#}"));
                                    let mut j = job.lock().unwrap_or_else(|e| e.into_inner());
                                    j.busy = false;
                                    j.status = match &r {
                                        Ok(b) => b.note.clone(),
                                        Err(e) => e.clone(),
                                    };
                                    j.result = Some(r);
                                });
                            }
                            ui.add_enabled(!busy, egui::Checkbox::new(ai_replace, "Replace existing cues"));
                            if busy {
                                ui.spinner();
                            }
                        });
                        {
                            let st = ai_job
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .status
                                .clone();
                            if !st.is_empty() {
                                ui.small(&st);
                            }
                        }
                        // Teach by example (teach.rs): a show made by hand
                        // goes into every later build's prompt.
                        ui.separator();
                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(
                                    !busy && doc_opt.as_ref().is_some_and(|d| !d.cues.is_empty()),
                                    egui::Button::new("Teach the AI from this show"),
                                )
                                .on_hover_text(
                                    "save this show as an example of your style: later\n\
                                     builds read what you did in each section, and how\n\
                                     you put lyrics on screen (the newest two are used)",
                                )
                                .clicked()
                            {
                                let tl = doc_opt.as_ref().unwrap().clone();
                                let online = conf.lyrics_online;
                                let job = ai_job.clone();
                                {
                                    let mut j = job.lock().unwrap_or_else(|e| e.into_inner());
                                    j.busy = true;
                                    j.status = "learning from this show…".into();
                                }
                                std::thread::spawn(move || {
                                    let r = std::panic::catch_unwind(|| crate::teach::learn(&tl, online));
                                    let mut j = job.lock().unwrap_or_else(|e| e.into_inner());
                                    j.busy = false;
                                    j.status = match r {
                                        Ok(Ok(_)) => format!(
                                            "learned \"{}\": {} example show(s) now",
                                            tl.name,
                                            crate::teach::count()
                                        ),
                                        Ok(Err(e)) => format!("couldn't learn from it: {e:#}"),
                                        Err(_) => "couldn't learn from it (crashed)".into(),
                                    };
                                });
                            }
                            let n = crate::teach::count();
                            if n > 0 {
                                ui.small(format!("{n} example show(s)"));
                                if ui.small_button("Forget them").clicked() {
                                    crate::teach::forget_all();
                                }
                            }
                        });
                    });
                *ai_open = open;
            }

            // --- Edit keys for the active selection ----------------------
            // Space transport is handled on the winit side (main.rs). egui-
            // winit turns Ctrl+X/C/V into Copy/Cut/Paste events — they never
            // arrive as `Event::Key` — so read the event list. A focused
            // text field keeps these events for itself.
            let queued = pending_edit.take();
            if !ui.ctx().text_edit_focused() && !*ai_open && cue_drag.is_none() && sel_cue.marquee.is_none() {
                let (mut copy, mut cut, mut pasted, del) = ui.ctx().input(|i| {
                    let mut copy = false;
                    let mut cut = false;
                    let mut pasted = false;
                    for e in &i.events {
                        match e {
                            egui::Event::Copy => copy = true,
                            egui::Event::Cut => cut = true,
                            egui::Event::Paste(_) => pasted = true,
                            _ => {}
                        }
                    }
                    (
                        copy,
                        cut,
                        pasted,
                        i.key_pressed(egui::Key::Delete)
                            || i.key_pressed(egui::Key::Backspace),
                    )
                });
                match queued {
                    Some('c') => copy = true,
                    Some('x') => cut = true,
                    Some('v') => pasted = true,
                    _ => {}
                }
                if let Some(doc) = doc_opt.as_mut() {
                    let mods = ui.input(|i| i.modifiers);
                    let key = |k| ui.input(|i| i.key_pressed(k));
                    if key(egui::Key::Escape) {
                        sel_cue.clear();
                        *sel_clip = None;
                    }
                    if mods.command && key(egui::Key::A) {
                        sel_cue.clear();
                        sel_cue.indices.extend(0..doc.cues.len());
                        *sel_clip = None;
                    }
                    if mods.command && (key(egui::Key::Z) || key(egui::Key::Y))
                        && history.restore(doc, mods.shift || key(egui::Key::Y))
                    {
                        sel_cue.clear();
                        *sel_clip = None;
                        *dirty = true;
                    }
                    if copy || cut {
                        sel_cue.copy(doc, ui.ctx(), clipboard);
                    }
                    if pasted {
                        let os = ui.input(|i| i.events.iter().find_map(|e| match e {
                            egui::Event::Paste(t) => selection::read_clipboard(t),
                            _ => None,
                        }));
                        let cues = os.as_deref().unwrap_or(clipboard);
                        if sel_cue.paste(doc, cues, *cursor_s, *snap) {
                            *sel_clip = None;
                            *dirty = true;
                        } else if !cues.is_empty() {
                            *message = "Paste needs room for all selected cues on the song.".into();
                        }
                    }
                    if (cut || del) && !sel_cue.indices.is_empty() {
                        *dirty |= sel_cue.delete(doc);
                    } else if del && let Some(i) = sel_clip.take() {
                        doc.remove_clip(i);
                        history.reset(doc);
                        *dirty = true;
                    }
                }
            }

            // --- Inspector (right, mockup 1d): selected cue / clip ----------
            egui::Panel::right("ed_insp")
                .resizable(true)
                .default_size(252.0)
                .size_range(200.0..=400.0)
                .show(ui, |ui| {
                    inspector(
                        ui, doc_opt, scenes, scene_titles, camera_enabled, routines, clip_titles, thumbs,
                        sel_cue, sel_clip, dirty, &mut cmd, history,
                    );
                });

            // --- Library (left): tabbed palette per lane ---------------------
            egui::Panel::left("ed_lib")
                .resizable(true)
                .default_size(236.0)
                .size_range(190.0..=380.0)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    t::segmented(
                        ui,
                        lib_tab,
                        &[
                            (LibTab::Scenes, "scenes"),
                            (LibTab::Dancer, "dancer"),
                            (LibTab::Fx, "fx"),
                            (LibTab::Cues, "cues"),
                        ],
                    );
                    ui.add_space(4.0);
                    ui.add(
                        egui::TextEdit::singleline(lib_filter)
                            .desired_width(f32::INFINITY)
                            .hint_text("filter…"),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new("drag onto the timeline · hover = preview")
                            .size(10.0)
                            .color(t::FAINT),
                    );
                    ui.separator();
                    let filt = lib_filter.to_lowercase();
                    let show = |name: &str| filt.is_empty() || name.to_lowercase().contains(&filt);
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .horizontal_scroll_offset(0.0)
                        .show(ui, |ui| match *lib_tab {
                            LibTab::Scenes => {
                                for name in scenes.iter().filter(|n| crate::camera::scene_visible(n, camera_enabled) && show(n)) {
                                    let key = format!("scene:{name}");
                                    let tex = lib_thumb(
                                        ui, &key, thumbs, want_thumbs, None, &mut cmd,
                                    );
                                    let kind = CueKind::Scene(name.clone());
                                    if lib_item(ui, name, &kind, tex, &mut cmd, hover_lib) {
                                        cmd.push(UiCommand::FireCue(kind));
                                    }
                                }
                            }
                            LibTab::Dancer => {
                                t::section_label(ui, "state");
                                for (lbl, kind) in [
                                    ("dancer on", CueKind::Dancer(true)),
                                    ("dancer off", CueKind::Dancer(false)),
                                    ("next look", CueKind::NextLook),
                                    ("auto look", CueKind::Look(None)),
                                    ("canon", CueKind::Canon(crate::config::Tristate::On)),
                                    ("canon auto", CueKind::Canon(crate::config::Tristate::Auto)),
                                    ("canon off", CueKind::Canon(crate::config::Tristate::Off)),
                                    ("trails on", CueKind::Trails(true)),
                                    ("trails off", CueKind::Trails(false)),
                                ]
                                .into_iter()
                                .filter(|(l, _)| show(l))
                                {
                                    if lib_item(ui, lbl, &kind, None, &mut cmd, hover_lib) {
                                        cmd.push(UiCommand::FireCue(kind));
                                    }
                                }
                                if filt.is_empty() {
                                    t::section_label(ui, "looks");
                                    for (i, n) in STYLES.iter().enumerate() {
                                        let kind = CueKind::Look(Some(i));
                                        if lib_item(ui, n, &kind, None, &mut cmd, hover_lib) {
                                            cmd.push(UiCommand::FireCue(kind));
                                        }
                                    }
                                    t::section_label(ui, "routines");
                                }
                                for name in routines.iter().filter(|n| show(n)) {
                                    let key = format!("clip:{name}");
                                    let tex = lib_thumb(
                                        ui,
                                        &key,
                                        thumbs,
                                        want_thumbs,
                                        Some(name.as_str()),
                                        &mut cmd,
                                    );
                                    let kind = CueKind::Clip(name.clone());
                                    if lib_item(ui, name, &kind, tex, &mut cmd, hover_lib) {
                                        cmd.push(UiCommand::FireCue(kind));
                                    }
                                }
                            }
                            LibTab::Fx => {
                                let mut kinds: Vec<CueKind> =
                                    Fx::ALL.iter().map(|f| CueKind::Fx(*f)).collect();
                                kinds.push(CueKind::FxAuto(true));
                                kinds.push(CueKind::FxAuto(false));
                                for kind in kinds {
                                    let lbl = match &kind {
                                        CueKind::Fx(f) => f.label(),
                                        CueKind::FxAuto(true) => "auto FX",
                                        _ => "auto FX off",
                                    };
                                    if !show(lbl) {
                                        continue;
                                    }
                                    if lib_item(ui, lbl, &kind, None, &mut cmd, hover_lib) {
                                        cmd.push(UiCommand::FireCue(kind));
                                    }
                                }
                            }
                            LibTab::Cues => {
                                t::section_label(ui, "actions");
                                for (lbl, kind) in [
                                    ("next scene", CueKind::NextScene),
                                    ("prev scene", CueKind::PrevScene),
                                    ("auto mode", CueKind::Mode(crate::config::Mode::Auto)),
                                    ("static mode", CueKind::Mode(crate::config::Mode::Static)),
                                    ("manual mode", CueKind::Mode(crate::config::Mode::Manual)),
                                    ("blackout", CueKind::Blackout(true)),
                                    ("strobe", CueKind::Strobe(true)),
                                    ("fade out", CueKind::FadeOut),
                                ]
                                .into_iter()
                                .filter(|(l, _)| show(l))
                                {
                                    if lib_item(ui, lbl, &kind, None, &mut cmd, hover_lib) {
                                        cmd.push(UiCommand::FireCue(kind));
                                    }
                                }
                                // Show moves: how scenes change, and builds.
                                t::section_label(ui, "transitions & builds");
                                let mut moves: Vec<(String, CueKind)> = crate::timeline::Transition::ALL
                                    .into_iter()
                                    .map(|t| (format!("transition: {}", t.name()), CueKind::Transition(t)))
                                    .collect();
                                moves.push(("echo build".into(), CueKind::Echo(0.7)));
                                moves.push(("drive (speed up)".into(), CueKind::Drive(1.5)));
                                moves.push(("drive (slow down)".into(), CueKind::Drive(0.75)));
                                for (n, _) in crate::accent::catalogue() {
                                    moves.push((format!("accent: {n}"), CueKind::Accent(n)));
                                }
                                for (lbl, kind) in moves.into_iter().filter(|(l, _)| show(l)) {
                                    if lib_item(ui, &lbl, &kind, None, &mut cmd, hover_lib) {
                                        cmd.push(UiCommand::FireCue(kind));
                                    }
                                }
                                t::section_label(ui, "lens & film finish");
                                for (name, f) in crate::config::Finish::PRESETS
                                    .into_iter()
                                    .filter(|(n, _)| show(n))
                                {
                                    let kind = CueKind::Finish(f);
                                    if lib_item(ui, name, &kind, None, &mut cmd, hover_lib) {
                                        cmd.push(UiCommand::FireCue(kind));
                                    }
                                }
                                t::section_label(ui, "palettes");
                                for name in crate::palettes::all_names()
                                    .into_iter()
                                    .filter(|n| show(n))
                                {
                                    let kind = CueKind::Palette(name.to_string());
                                    if lib_item(ui, name, &kind, None, &mut cmd, hover_lib) {
                                        cmd.push(UiCommand::FireCue(kind));
                                    }
                                }
                                if filt.is_empty() {
                                    t::section_label(ui, "text");
                                    ui.add(
                                        egui::TextEdit::singleline(&mut text_draft.text)
                                            .desired_width(f32::INFINITY)
                                            .hint_text("say something…"),
                                    );
                                    ui.horizontal_wrapped(|ui| {
                                        egui::ComboBox::from_id_salt("text_style")
                                            .width(70.0)
                                            .selected_text(text_draft.style.label())
                                            .show_ui(ui, |ui| {
                                                for v in crate::text::TextStyle::ALL {
                                                    ui.selectable_value(
                                                        &mut text_draft.style,
                                                        v,
                                                        v.label(),
                                                    );
                                                }
                                            });
                                        for v in crate::text::TextPos::ALL {
                                            ui.selectable_value(
                                                &mut text_draft.pos,
                                                v,
                                                v.label(),
                                            );
                                        }
                                        egui::ComboBox::from_id_salt("text_anim")
                                            .width(74.0)
                                            .selected_text(text_draft.anim.label())
                                            .show_ui(ui, |ui| {
                                                for v in crate::text::TextAnim::ALL {
                                                    ui.selectable_value(
                                                        &mut text_draft.anim,
                                                        v,
                                                        v.label(),
                                                    );
                                                }
                                            });
                                        egui::ComboBox::from_id_salt("text_fx")
                                            .width(74.0)
                                            .selected_text(text_draft.fx.label())
                                            .show_ui(ui, |ui| {
                                                for v in crate::text::TextFx::ALL {
                                                    ui.selectable_value(
                                                        &mut text_draft.fx,
                                                        v,
                                                        v.label(),
                                                    );
                                                }
                                            });
                                    });
                                    if !text_draft.text.trim().is_empty() {
                                        let kind = CueKind::Text(text_draft.clone());
                                        if lib_item(
                                            ui,
                                            &format!("“{}”", text_draft.text),
                                            &kind,
                                            None,
                                            &mut cmd,
                                            hover_lib,
                                        ) {
                                            cmd.push(UiCommand::FireCue(kind));
                                        }
                                    } else {
                                        ui.label(
                                            egui::RichText::new(
                                                "type, then drag onto a text lane",
                                            )
                                            .size(10.0)
                                            .color(t::FAINT),
                                        );
                                    }
                                }
                            }
                        });
                });

            // --- Timeline canvas ----------------------------------------------
            egui::CentralPanel::default().show(ui, |ui| {
                canvas(
                    ui,
                    doc_opt,
                    *mode,
                    *pos_s,
                    cursor_s,
                    *recording,
                    *snap,
                    pps,
                    scroll,
                    sel_cue,
                    sel_clip,
                    cue_drag,
                    clip_drag,
                    pan,
                    clipboard,
                    menu_at,
                    hover_cue,
                    zoom_fit,
                    scrub,
                    sb_grab,
                    dirty,
                    thumbs,
                    want_thumbs,
                    &mut cmd,
                    lyric_drag,
                    phrase_drag,
                    lyrics_online,
                    history,
                    message,
                );
            });
            if let Some(doc) = doc_opt.as_ref() {
                history.record(doc, ui.input(|i| i.pointer.primary_down()));
            }
        });
        (cmd, frame)
    }
}

/// Fetch a library-row thumbnail: hit the texture map, else kick off the
/// request once per key (scenes render on the render thread; routines load
/// a mid-frame PNG from disk). Only requests while the row is on screen.
fn lib_thumb<'a>(
    ui: &egui::Ui,
    key: &str,
    thumbs: &'a mut HashMap<String, egui::TextureHandle>,
    want_thumbs: &mut HashSet<String>,
    clip_name: Option<&str>,
    cmd: &mut Vec<UiCommand>,
) -> Option<&'a egui::TextureHandle> {
    if thumbs.contains_key(key) {
        return thumbs.get(key);
    }
    let row = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(200.0, 28.0));
    if !ui.clip_rect().intersects(row) || !want_thumbs.insert(key.to_string()) {
        return None;
    }
    match clip_name {
        Some(name) => match load_clip_thumb(ui.ctx(), name) {
            Some(tex) => {
                thumbs.insert(key.to_string(), tex);
            }
            None => eprintln!("Editor: no clip thumbnail for {name}"),
        },
        None => cmd.push(UiCommand::Thumb(key.to_string())),
    }
    thumbs.get(key)
}

/// A library row: lane-coloured edge, optional thumbnail, mono name. Drag =
/// cue payload (same press/release-vs-drag discipline as `palette_item`),
/// click = preview on the visuals window.
fn lib_item(
    ui: &mut egui::Ui,
    label: &str,
    kind: &CueKind,
    thumb: Option<&egui::TextureHandle>,
    cmd: &mut Vec<UiCommand>,
    hover_lib: &mut Option<egui::Id>,
) -> bool {
    let col = cue_color(kind);
    let w = ui.available_width();
    let id = egui::Id::unique(("lib", kind.label(), label));
    let resp = ui
        .dnd_drag_source(id, kind.clone(), |ui| {
            egui::Frame::default()
                .fill(t::RAISED)
                .corner_radius(egui::CornerRadius::same(4))
                .inner_margin(egui::Margin::same(0))
                .show(ui, |ui| {
                    ui.set_width((w - 2.0).max(40.0));
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let (r, _) = ui.allocate_exact_size(
                            egui::vec2(3.0, 26.0),
                            egui::Sense::hover(),
                        );
                        ui.painter().rect_filled(r, 0.0, col);
                        if let Some(tex) = thumb {
                            ui.add(egui::Image::new(tex).max_size(egui::vec2(44.0, 22.0)));
                        }
                        ui.label(
                            egui::RichText::new(label)
                                .monospace()
                                .size(11.5)
                                .color(t::TEXT),
                        );
                    });
                });
        })
        .response
        .on_hover_text("click or hover to preview — drag onto the timeline");
    // Hover previews the kind on the visuals window, once per item —
    // never a recording, and only for absolute-state kinds.
    if resp.hovered() {
        if *hover_lib != Some(id) {
            *hover_lib = Some(id);
            if previewable(kind) {
                cmd.push(UiCommand::PreviewCue(kind.clone()));
            }
        }
    } else if *hover_lib == Some(id) {
        *hover_lib = None;
    }
    let ctx = ui.ctx();
    let (released, origin) =
        ctx.input(|i| (i.pointer.primary_released(), i.pointer.press_origin()));
    released
        && resp.contains_pointer()
        && origin.is_some_and(|o| resp.rect.contains(o))
        && ctx.dragged_id().is_none()
        && ctx.drag_stopped_id() != Some(id)
}

// ---------------------------------------------------------------------------
// The strip: ruler + clip regions + cue lane + playhead.
// ---------------------------------------------------------------------------

const RULER_H: f32 = 26.0;
const CLIP_H: f32 = 84.0;
/// The lyric strip along the bottom of a clip block.
const LYRIC_H: f32 = 17.0;
const TRACK_H: f32 = 30.0;
/// Resolve-style track header column at the left of the strip.
const GUTTER: f32 = 110.0;
const SCROLL_H: f32 = 12.0;
/// Cue lanes, in `CueKind::track()` order.
const TRACK_NAMES: [&str; 6] = ["scenes", "dancer", "fx", "show", "text 1", "text 2"];
const LANE_COLORS: [egui::Color32; 6] = [
    t::LANE_SCENE,
    t::LANE_DANCER,
    t::LANE_FX,
    t::LANE_SHOW,
    t::LANE_TEXT,
    t::LANE_TEXT,
];
const CUE_H: f32 = TRACK_H * TRACK_NAMES.len() as f32;
/// Trim zone: this many px *inside* a block's edge plus `EDGE_OUT` px of
/// overshoot past it, so grabbing an edge doesn't take pixel aim.
const EDGE: f32 = 8.0;
const EDGE_OUT: f32 = 5.0;

/// The by-ear listen's progress along the top of a lyric strip (`pr` from
/// `whisper::progress`: negative = waiting its turn, a sweeping segment).
fn ear_bar(painter: &egui::Painter, vis: egui::Rect, pr: f32, time: f64) {
    use egui::{Color32, Rect, pos2, vec2};
    if vis.width() <= 0.0 {
        return;
    }
    let bar = Rect::from_min_size(pos2(vis.left(), vis.top() - 4.0), vec2(vis.width(), 4.0));
    painter.rect_filled(bar, 1.0, Color32::from_black_alpha(170));
    if pr >= 0.0 {
        painter.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * pr.clamp(0.02, 1.0), 4.0)), 1.0, t::ACCENT);
    } else {
        let w = (bar.width() * 0.2).min(120.0);
        let x = bar.left() + ((time * 0.4).fract() as f32) * (bar.width() - w).max(0.0);
        painter.rect_filled(Rect::from_min_size(pos2(x, bar.top()), vec2(w, 4.0)), 1.0, t::ACCENT.gamma_multiply(0.6));
    }
}

fn ear_label(pr: f32) -> String {
    if pr < 0.0 {
        "waiting to listen for the lyrics (another song first)…".into()
    } else if pr < 0.4 {
        format!("listening for the lyrics: separating the vocals {:.0}%", pr * 100.0)
    } else {
        format!("listening for the lyrics: hearing the words {:.0}%", pr * 100.0)
    }
}

/// Which text lane a strip-space y lands on — the two text tracks are the
/// last `TEXT_SLOTS` rows; anything higher clamps to lane 0.
fn text_lane_at(y: f32, cue_lane_top: f32) -> u8 {
    let row = ((y - cue_lane_top) / TRACK_H) as i32;
    let first = TRACK_NAMES.len() as i32 - crate::text::TEXT_SLOTS as i32;
    (row - first).clamp(0, crate::text::TEXT_SLOTS as i32 - 1) as u8
}

/// Edge-trim vs move for a press at pointer-x `px` on a block spanning
/// `x0..=x1`: the nearer edge wins inside the trim zone (which overshoots
/// the drawn edge by `EDGE_OUT`), so any block can be trimmed however
/// small it renders.
fn cue_drag_mode(px: f32, x0: f32, x1: f32) -> CueDrag {
    let dl = (px - x0).abs();
    let dr = (px - x1).abs();
    let zone = (EDGE + EDGE_OUT).min((x1 - x0) * 0.45);
    if dl <= zone && dl <= dr {
        CueDrag::TrimStart
    } else if dr <= zone {
        CueDrag::TrimEnd
    } else {
        CueDrag::Move
    }
}

#[allow(clippy::too_many_arguments)]
/// Can hovering a block preview the kind live? Absolute-state cues only —
/// a latched blackout/strobe or a Next/Prev step isn't a preview.
fn previewable(k: &CueKind) -> bool {
    matches!(
        k,
        CueKind::Scene(_)
            | CueKind::Clip(_)
            | CueKind::Look(_)
            | CueKind::Fx(_)
            | CueKind::Palette(_)
            | CueKind::Finish(_)
            | CueKind::Text(_)
    )
}

/// Text cues for sung lines on clip `ci`: one card per line (bottom of the
/// frame, second text lane, held until the next line), or one word at a
/// time as it's sung (zooming in, alternating lanes so each word replaces
/// the last). A line whose span already has text on that lane is skipped:
/// the user's own cards win.
fn add_lyric_cues(doc: &mut Timeline, ci: usize, lines: &[crate::lyrics::Line], words: bool, lane: u8) {
    use crate::text::{TextAnim, TextFx, TextPos, TextSpec, TextStyle};
    let Some(c) = doc.clips.get(ci).cloned() else { return };
    let sh = c.lyrics_shift_s;
    let busy = |doc: &Timeline, lane: u8, b0: f64, b1: f64| {
        doc.cues.iter().any(|q| {
            q.clip == ci
                && matches!(&q.kind, CueKind::Text(s) if s.lane == lane)
                && q.beat < b1
                && q.beat + q.beats > b0
        })
    };
    let mut new = Vec::new();
    for (k, ln) in lines.iter().enumerate() {
        if ln.text.trim().is_empty() {
            continue;
        }
        let b0 = c.beat_at(ln.t0 + sh);
        let next = lines.get(k + 1).map(|n| c.beat_at(n.t0 + sh));
        let mut b1 = c.beat_at(ln.t1 + sh).max(b0 + 1.0);
        if let Some(n) = next {
            b1 = b1.min(n).max(b0 + 0.5);
        }
        if b0 < 0.0 {
            continue;
        }
        if words && !ln.words.is_empty() {
            for (j, w) in ln.words.iter().enumerate() {
                let at = c.beat_at(w.t + sh);
                let end = ln.words.get(j + 1).map(|n| c.beat_at(n.t + sh)).unwrap_or(b1);
                let len = if j + 1 == ln.words.len() { (b1 - at).clamp(0.5, 2.0) } else { (end - at).clamp(0.25, 2.0) };
                new.push(Cue {
                    clip: ci,
                    beat: at,
                    beats: len,
                    kind: CueKind::Text(TextSpec {
                        text: w.text.clone(),
                        style: TextStyle::Neon,
                        pos: TextPos::Center,
                        lane: (j % 2) as u8,
                        anim: TextAnim::Zoom,
                        fx: TextFx::None,
                        size: None,
                    }),
                });
            }
        } else if lines.len() == 1 || !busy(doc, lane, b0, b1) {
            new.push(Cue {
                clip: ci,
                beat: b0,
                beats: b1 - b0,
                kind: CueKind::Text(TextSpec {
                    text: ln.text.clone(),
                    style: TextStyle::Neon,
                    pos: TextPos::Bottom,
                    lane,
                    anim: TextAnim::Fade,
                    fx: TextFx::None,
                    size: Some(0.8),
                }),
            });
        }
    }
    doc.cues.extend(new);
    doc.sort_cues();
}

fn canvas(
    ui: &mut egui::Ui,
    doc_opt: &mut Option<Timeline>,
    mode: PlayMode,
    pos_s: f64,
    cursor_s: &mut f64,
    recording: bool,
    snap: bool,
    pps: &mut f64,
    scroll: &mut f64,
    sel_cue: &mut Selection,
    sel_clip: &mut Option<usize>,
    cue_drag: &mut Option<(usize, CueDrag, f64)>,
    clip_drag: &mut Option<(usize, f64)>,
    pan: &mut Option<(f32, f64)>,
    clipboard: &mut Vec<Cue>,
    menu_at: &mut Option<egui::Pos2>,
    hover_cue: &mut Option<usize>,
    zoom_fit: &mut bool,
    scrub: &mut bool,
    sb_grab: &mut Option<f32>,
    dirty: &mut bool,
    thumbs: &mut HashMap<String, egui::TextureHandle>,
    want_thumbs: &mut HashSet<String>,
    cmd: &mut Vec<UiCommand>,
    lyric_drag: &mut Option<(usize, f32, f64, bool)>,
    phrase_drag: &mut Option<(usize, f64)>,
    lyrics_online: bool,
    history: &mut History,
    message: &mut String,
) {
    use egui::{Align2, Color32, FontId, Rect, Sense, Shape, Stroke, pos2, vec2};

    let strip_h = ui
        .available_height()
        .max(RULER_H + CLIP_H + CUE_H + SCROLL_H + 8.0);
    let (rect, resp) =
        ui.allocate_exact_size(vec2(ui.available_width(), strip_h), Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    // Time space starts after the track-header gutter; the horizontal
    // scrollbar takes the bottom edge.
    let lane_x = rect.left() + GUTTER;
    let bar = Rect::from_min_max(
        pos2(rect.left(), rect.bottom() - SCROLL_H - 2.0),
        pos2(rect.right(), rect.bottom() - 2.0),
    );
    let content = Rect::from_min_max(pos2(lane_x, rect.top()), pos2(rect.right(), bar.top()));
    let ruler = Rect::from_min_size(rect.min, vec2(rect.width(), RULER_H));
    let clip_lane = Rect::from_min_max(
        pos2(lane_x, ruler.bottom()),
        pos2(rect.right(), ruler.bottom() + CLIP_H),
    );
    let cue_lane = Rect::from_min_max(
        pos2(lane_x, clip_lane.bottom()),
        pos2(rect.right(), clip_lane.bottom() + CUE_H),
    );
    let gutter = Rect::from_min_max(pos2(rect.left(), ruler.bottom()), pos2(lane_x, bar.top()));
    // Register the cue lane as its own interactive region up front — inside
    // its rect it wins clicks/drags over the strip's response.
    let cue_resp = ui.interact(cue_lane, egui::Id::unique("cue_lane"), Sense::click_and_drag());

    // Zoom on Ctrl+wheel around the cursor; wheel (or Shift+wheel) pans.
    // Gate on rect-contains-pointer: `resp.hovered()` is false during drags
    // and under some overlap cases, which reads as "scroll is broken".
    let pointer = || ui.ctx().input(|i| i.pointer.latest_pos());
    if pointer().is_some_and(|p| rect.contains(p)) {
        let zoom = ui.ctx().input(|i| i.zoom_delta());
        if (zoom - 1.0).abs() > 1e-3 {
            if let Some(hp) = pointer() {
                let anchor = *scroll + (hp.x - lane_x) as f64 / *pps;
                *pps = (*pps * zoom as f64).clamp(4.0, 600.0);
                *scroll = (anchor - (hp.x - lane_x) as f64 / *pps).max(0.0);
            }
        }
        let (dx, dy) = ui.ctx().input(|i| {
            let d = i.smooth_scroll_delta;
            (d.x, d.y)
        });
        let ds = if dy.abs() > 0.1 { dy } else { dx };
        if ds.abs() > 0.1 {
            *scroll = (*scroll - ds as f64 / *pps).max(0.0);
        }
    }
    // Middle-drag pans the timeline — inside the cue lane the lane widget
    // owns the drag, so check both responses.
    let mid = if resp.dragged_by(egui::PointerButton::Middle) {
        resp.drag_delta()
    } else if cue_resp.dragged_by(egui::PointerButton::Middle) {
        cue_resp.drag_delta()
    } else {
        egui::Vec2::ZERO
    };
    if mid.x != 0.0 {
        *scroll = (*scroll - mid.x as f64 / *pps).max(0.0);
    }
    // A left-drag that grabbed empty lane space pans too — the grab is
    // classified by the clip/cue hit-tests further down.
    if let Some((x0, s0)) = *pan {
        if ui.ctx().input(|i| i.pointer.any_down()) {
            if let Some(p) = pointer() {
                *scroll = (s0 - (p.x - x0) as f64 / *pps).max(0.0);
            }
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        } else {
            *pan = None;
        }
    }
    if *zoom_fit {
        *zoom_fit = false;
        let dur = doc_opt.as_ref().map(|d| d.end_s()).unwrap_or(60.0).max(1.0);
        *pps = ((content.width() - 16.0) as f64 / dur).clamp(4.0, 600.0);
        *scroll = 0.0;
    }

    // Clamp the view to the doc (plus a short tail) — wheel/pan can't run
    // off into empty space, and the scrollbar range uses the same bound.
    let total_s = doc_opt.as_ref().map(|d| d.end_s() + 8.0).unwrap_or(120.0);
    let max_scroll = (total_s - content.width() as f64 / *pps).max(0.0);
    *scroll = scroll.clamp(0.0, max_scroll);

    // Bound once so the closures don't fight writes to the refs.
    let pps_v = *pps;
    let scroll_v = *scroll;
    let x_at = |t: f64| lane_x + ((t - scroll_v) * pps_v) as f32;
    let t_at = |x: f32| (scroll_v + (x - lane_x) as f64 / pps_v).max(0.0);
    let white = t::TEXT;
    let faint = t::FAINT;

    // --- Ruler ---------------------------------------------------------------
    painter.rect_filled(ruler, 0.0, t::PANEL);
    let steps = [0.5, 1.0, 2.0, 5.0, 10.0, 30.0, 60.0, 120.0, 300.0];
    let step = steps
        .iter()
        .copied()
        .find(|s| s * pps_v >= 80.0)
        .unwrap_or(600.0);
    let mut t = (scroll_v / step).floor() * step;
    while x_at(t) < rect.right() {
        let x = x_at(t);
        if x >= lane_x {
            painter.vline(x, ruler.y_range(), Stroke::new(1.0, t::BORDER_HI));
            painter.text(
                pos2(x + 3.0, ruler.top() + 3.0),
                Align2::LEFT_TOP,
                fmt_time(t),
                FontId::proportional(11.5),
                faint,
            );
        }
        t += step;
    }

    painter.rect_filled(clip_lane, 0.0, t::CARD);
    painter.rect_filled(cue_lane, 0.0, t::BG);

    // Track header gutter + lane separators.
    painter.rect_filled(gutter, 0.0, t::PANEL);
    painter.vline(
        lane_x,
        egui::Rangef::new(rect.top(), bar.top()),
        Stroke::new(1.0, t::BORDER_HI),
    );
    // Lane headers hug the lane edge (review G5): dot, then the name
    // right-aligned so there is no dead space inside the gutter.
    painter.rect_filled(
        Rect::from_center_size(pos2(lane_x - 12.0, clip_lane.center().y), vec2(7.0, 7.0)),
        2.0,
        t::ACCENT,
    );
    painter.text(
        pos2(lane_x - 20.0, clip_lane.center().y),
        Align2::RIGHT_CENTER,
        "audio",
        FontId::proportional(12.0),
        t::MUTED,
    );
    for (i, name) in TRACK_NAMES.iter().enumerate() {
        let ty = cue_lane.top() + i as f32 * TRACK_H;
        painter.rect_filled(
            Rect::from_center_size(pos2(lane_x - 12.0, ty + TRACK_H * 0.5), vec2(7.0, 7.0)),
            2.0,
            LANE_COLORS[i],
        );
        painter.text(
            pos2(lane_x - 20.0, ty + TRACK_H * 0.5),
            Align2::RIGHT_CENTER,
            *name,
            FontId::proportional(12.0),
            t::MUTED,
        );
        if i > 0 {
            painter.hline(
                egui::Rangef::new(lane_x, rect.right()),
                ty,
                Stroke::new(1.0, t::BORDER),
            );
        }
    }

    let Some(doc) = doc_opt.as_mut() else {
        painter.text(
            clip_lane.center(),
            Align2::CENTER_CENTER,
            "open a song or drop one here to start a timeline",
            FontId::proportional(15.0),
            faint,
        );
        return;
    };

    // --- Clip regions ---------------------------------------------------------
    // Each song's lyrics, looked up in the background (lyrics.rs).
    let lyr: Vec<crate::lyrics::EditorLyrics> = doc
        .clips
        .iter()
        .map(|c| {
            let ctx = ui.ctx().clone();
            crate::lyrics::for_editor(&c.song, lyrics_online, move || ctx.request_repaint())
        })
        .collect();

    for (i, c) in doc.clips.iter_mut().enumerate() {
        let r = Rect::from_min_max(
            pos2(x_at(c.offset_s), clip_lane.top() + 3.0),
            pos2(x_at(c.end_s()), clip_lane.bottom() - 3.0),
        );
        if r.right() < rect.left() || r.left() > rect.right() {
            continue;
        }
        let hovered_clip = resp.hover_pos().is_some_and(|p| r.contains(p));
        let fill = if *sel_clip == Some(i) {
            Color32::from_rgb(46, 74, 96)
        } else {
            Color32::from_rgb(30, 44, 58)
        };
        painter.rect_filled(r, 4.0, fill);
        painter.rect_stroke(
            r,
            4.0,
            Stroke::new(
                1.0,
                if hovered_clip {
                    white
                } else {
                    t::BORDER_HI
                },
            ),
            egui::StrokeKind::Inside,
        );

        // Waveform inside the block.
        let n = c.overview.len();
        if n > 1 && c.duration_s > 0.0 {
            let mid = r.center().y;
            let h = r.height() * 0.42;
            let px_per_pt = r.width() / n as f32;
            if px_per_pt > 0.4 {
                for (j, &v) in c.overview.iter().enumerate() {
                    let x = r.left() + j as f32 * px_per_pt;
                    if x < rect.left() || x > rect.right() || x > r.right() {
                        continue;
                    }
                    let hh = (v * h).max(1.0);
                    painter.vline(
                        x,
                        egui::Rangef::new(mid - hh, mid + hh),
                        Stroke::new(1.0, t::ACCENT.gamma_multiply(0.8)),
                    );
                }
            }
        }
        painter.text(
            pos2(r.left() + 5.0, r.top() + 4.0),
            Align2::LEFT_TOP,
            format!("{} · {:.0} BPM", c.name, c.bpm),
            FontId::proportional(12.5),
            white,
        );

        // Lyric strip: each line at the time it's sung, the one under the
        // playhead lit. Dim when not lined up with this mix (drag to fix).
        let lr = Rect::from_min_max(pos2(r.left() + 1.0, r.bottom() - LYRIC_H), pos2(r.right() - 1.0, r.bottom() - 1.0));
        match &lyr[i] {
            crate::lyrics::EditorLyrics::Loading => {
                painter.text(lr.left_center() + vec2(5.0, 0.0), Align2::LEFT_CENTER, "lyrics…", FontId::proportional(11.0), faint);
            }
            crate::lyrics::EditorLyrics::None => {
                let x = r.left().max(rect.left());
                match crate::whisper::progress(&c.song) {
                    Some(pr) => {
                        ear_bar(&painter, lr.intersect(content), pr, ui.ctx().input(|i| i.time));
                        painter.text(pos2(x + 5.0, lr.center().y), Align2::LEFT_CENTER, ear_label(pr), FontId::proportional(11.0), t::ACCENT);
                        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
                    }
                    None => {
                        painter.text(pos2(x + 5.0, lr.center().y), Align2::LEFT_CENTER, "no lyrics found", FontId::proportional(11.0), faint);
                    }
                }
            }
            crate::lyrics::EditorLyrics::Found(l) => {
                let sh = c.lyrics_shift_s;
                let placed = l.placed || sh != 0.0;
                let clip_r = lr.intersect(content);
                painter.rect_filled(lr, 0.0, Color32::from_black_alpha(130));
                // With no line in view (an intro, an outro), say where the
                // nearest one is, so an empty strip doesn't read as "none".
                let sung = |ln: &&crate::lyrics::Line| !ln.text.trim().is_empty();
                let in_view = l.lines.iter().filter(sung).any(|ln| {
                    let a = x_at(c.offset_s + ln.t0 + sh);
                    let b = x_at(c.offset_s + ln.t1 + sh + 2.0);
                    b >= clip_r.left() && a <= clip_r.right()
                });
                if !in_view && clip_r.width() > 40.0 {
                    let t_left = c.offset_s + ((clip_r.left() - x_at(c.offset_s)) / (x_at(c.offset_s + 1.0) - x_at(c.offset_s))) as f64;
                    let next = l.lines.iter().filter(sung).find(|ln| c.offset_s + ln.t0 + sh >= t_left);
                    let msg = match next {
                        Some(ln) => {
                            let t = (ln.t0 + sh).max(0.0);
                            format!("lyrics from {}:{:02} → “{}”", (t / 60.0) as u32, (t % 60.0) as u32, ln.text.trim())
                        }
                        None => "lyrics end before here".to_string(),
                    };
                    painter.with_clip_rect(clip_r).text(
                        pos2(clip_r.left() + 5.0, lr.center().y),
                        Align2::LEFT_CENTER,
                        msg,
                        FontId::proportional(11.0),
                        if placed { white.gamma_multiply(0.6) } else { faint },
                    );
                }
                for (k, ln) in l.lines.iter().enumerate() {
                    if ln.text.trim().is_empty() {
                        continue;
                    }
                    let t0 = c.offset_s + ln.t0 + sh;
                    let x0 = x_at(t0);
                    let xn = l
                        .lines
                        .get(k + 1)
                        .map(|n| x_at(c.offset_s + n.t0 + sh))
                        .unwrap_or(x_at(c.offset_s + ln.t1 + sh + 2.0));
                    if xn < clip_r.left() || x0 > clip_r.right() {
                        continue;
                    }
                    let live = pos_s >= t0 && pos_s < c.offset_s + ln.t1 + sh;
                    let col = if !placed {
                        faint
                    } else if live {
                        t::ACCENT
                    } else {
                        white.gamma_multiply(0.85)
                    };
                    painter.with_clip_rect(clip_r).vline(x0, lr.y_range(), Stroke::new(1.0, col.gamma_multiply(0.6)));
                    let tr = Rect::from_min_max(pos2(x0 + 3.0, lr.top()), pos2(xn - 3.0, lr.bottom())).intersect(clip_r);
                    if tr.width() > 6.0 {
                        painter.with_clip_rect(tr).text(
                            pos2(x0 + 3.0, lr.center().y),
                            Align2::LEFT_CENTER,
                            &ln.text,
                            FontId::proportional(11.5),
                            col,
                        );
                    }
                }
                if let Some(pr) = crate::whisper::progress(&c.song) {
                    ear_bar(&painter, lr.intersect(content), pr, ui.ctx().input(|i| i.time));
                    painter.text(
                        pos2(r.right().min(rect.right()) - 6.0, r.top() + 4.0),
                        Align2::RIGHT_TOP,
                        ear_label(pr),
                        FontId::proportional(11.0),
                        t::ACCENT,
                    );
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
                } else if !placed {
                    painter.text(
                        pos2(r.right().min(rect.right()) - 6.0, r.top() + 4.0),
                        Align2::RIGHT_TOP,
                        "lyrics not lined up: drag them into place",
                        FontId::proportional(11.0),
                        t::WARN,
                    );
                } else if l.saved() {
                    painter.text(
                        pos2(r.right().min(rect.right()) - 6.0, r.top() + 4.0),
                        Align2::RIGHT_TOP,
                        "lyrics saved in the song",
                        FontId::proportional(11.0),
                        faint,
                    );
                } else if l.source.contains("by ear") {
                    let what = if l.source.contains("placed by ear") { "lyrics placed by ear" } else { "lyrics checked by ear" };
                    painter.text(
                        pos2(r.right().min(rect.right()) - 6.0, r.top() + 4.0),
                        Align2::RIGHT_TOP,
                        what,
                        FontId::proportional(11.0),
                        faint,
                    );
                }
            }
        }
    }

    // --- Beat grid ------------------------------------------------------------
    // Full-height beat lines per clip, across the clip and cue lanes; bar
    // lines brighter with bar numbers on the clip block's top row.
    let grid_top = clip_lane.top();
    let grid_bot = cue_lane.bottom();
    for c in doc.clips.iter() {
        if c.bpm <= 0.0 {
            continue;
        }
        let spb = 60.0 / c.bpm;
        if spb * pps_v < 3.0 {
            continue; // too dense to be useful at this zoom
        }
        let r_left = x_at(c.offset_s).max(rect.left());
        let r_right = x_at(c.end_s()).min(rect.right());
        if r_right <= r_left {
            continue;
        }
        // Bars count from the phrase marks, so a phrase moved by a beat
        // moves every bar line after it too.
        let marks: Vec<f64> = if c.phrases.is_empty() { vec![0.0] } else { c.phrases.clone() };
        let mut bar_no = 0u32;
        let mut b = 0u32;
        loop {
            let lt = c.time_at(b as f64);
            if lt >= c.duration_s {
                break;
            }
            let x = x_at(c.offset_s + lt);
            if x > r_right {
                break;
            }
            let m = marks.iter().rev().find(|&&m| m <= b as f64 + 1e-6).copied().unwrap_or(marks[0]);
            let bar = ((b as f64 - m).rem_euclid(4.0)) < 1e-6;
            if bar {
                bar_no += 1;
            }
            if x >= r_left {
                painter.vline(
                    x,
                    egui::Rangef::new(grid_top, grid_bot),
                    Stroke::new(
                        1.0,
                        if bar { t::BORDER_HI } else { t::BORDER },
                    ),
                );
                if bar {
                    // Bar numbers live on the ruler's bottom edge — in the
                    // clip lane they collided with the song title (G3).
                    painter.text(
                        pos2(x + 3.0, ruler.bottom() - 13.0),
                        Align2::LEFT_TOP,
                        format!("{bar_no}"),
                        FontId::proportional(10.0),
                        faint,
                    );
                }
            }
            b += 1;
        }
        // Phrase starts over the bar lines: the grid the AI builder cut on,
        // which right-click shifts (an edit that drops a bar).
        let end = c.beat_at(c.duration_s).max(0.0);
        for (k, pb) in c.phrase_lines(end).into_iter().enumerate() {
            let x = x_at(c.offset_s + c.time_at(pb));
            if x < r_left || x > r_right {
                continue;
            }
            painter.vline(x, egui::Rangef::new(grid_top, grid_bot), Stroke::new(1.5, t::ACCENT.gamma_multiply(0.55)));
            if spb * 16.0 * pps_v > 28.0 {
                painter.text(
                    pos2(x + 3.0, ruler.top() + 1.0),
                    Align2::LEFT_TOP,
                    format!("P{}", k + 1),
                    FontId::proportional(10.0),
                    t::ACCENT,
                );
            }
        }
    }

    // --- Clip interactions ----------------------------------------------------
    // Click selects, drag moves, right-click removes — all via `resp`, which
    // owns the clip lane and ruler (the cue lane belongs to cue_resp).
    let clip_hit = |clips: &[crate::timeline::Clip], p: egui::Pos2| -> Option<usize> {
        clips.iter().position(|c| {
            Rect::from_min_max(
                pos2(x_at(c.offset_s), clip_lane.top()),
                pos2(x_at(c.end_s()), clip_lane.bottom()),
            )
            .contains(p)
        })
    };
    let mut clicked_thing = false;
    if let Some(p) = resp
        .interact_pointer_pos()
        .filter(|p| cue_drag.is_none() && clip_lane.contains(*p))
    {
        match clip_hit(&doc.clips, p) {
            Some(i) => {
                if resp.clicked() {
                    *sel_clip = Some(i);
                    sel_cue.clear();
                    clicked_thing = true;
                }
            }
            // Empty clip space is a grab-to-pan affordance.
            None => ui.ctx().set_cursor_icon(egui::CursorIcon::Grab),
        }
    }
    // Clip drags classify by press position too (see the cue code below).
    if resp.drag_started_by(egui::PointerButton::Primary)
        && let Some(p) = ui.ctx().input(|i| i.pointer.press_origin())
    {
        if cue_drag.is_none()
            && clip_lane.contains(p)
            && let Some(i) = clip_hit(&doc.clips, p)
        {
            // The lyric strip slides the lyrics; the rest moves the clip.
            if p.y > clip_lane.bottom() - 3.0 - LYRIC_H
                && matches!(lyr.get(i), Some(crate::lyrics::EditorLyrics::Found(_)))
            {
                *lyric_drag = Some((i, p.x, doc.clips[i].lyrics_shift_s, false));
            } else {
                *clip_drag = Some((i, t_at(p.x) - doc.clips[i].offset_s));
            }
        }
        // A drag on empty strip space pans the view; a click on the
        // same spot still seeks, and the ruler scrubs.
        if clip_drag.is_none() && lyric_drag.is_none() && content.contains(p) && !ruler.contains(p) {
            *pan = Some((p.x, *scroll));
        }
    }
    // Dragged along the strip, the lyrics slide; pulled down off it, the
    // line under the press is carried, and dropped on a text track it
    // becomes a text card at the time it's sung (Shift: word by word).
    if let Some((i, x0, s0, carry)) = *lyric_drag {
        let line = || {
            let crate::lyrics::EditorLyrics::Found(l) = lyr.get(i)? else { return None };
            let c = doc.clips.get(i)?;
            let t = t_at(x0) - c.offset_s - s0;
            let sung = |ln: &&crate::lyrics::Line| !ln.text.trim().is_empty();
            l.lines.iter().filter(sung).rev().find(|ln| ln.t0 <= t + 0.05).or_else(|| l.lines.iter().find(sung)).cloned()
        };
        let text_top = cue_lane.top() + (TRACK_NAMES.len() - crate::text::TEXT_SLOTS) as f32 * TRACK_H;
        let on_text = |p: egui::Pos2| cue_lane.contains(p) && p.y >= text_top;
        if ui.ctx().input(|i| i.pointer.any_down()) {
            if let Some(p) = pointer() {
                if !carry && p.y > clip_lane.bottom() + 8.0 {
                    // Leaving the strip: the slide so far is undone.
                    if let Some(c) = doc.clips.get_mut(i)
                        && c.lyrics_shift_s != s0
                    {
                        c.lyrics_shift_s = s0;
                        *dirty = true;
                    }
                    *lyric_drag = Some((i, x0, s0, true));
                } else if carry {
                    let fg = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("lyric_carry")));
                    if on_text(p) {
                        let lane = text_lane_at(p.y, cue_lane.top()) as usize;
                        let y = text_top + lane as f32 * TRACK_H;
                        fg.rect_stroke(
                            Rect::from_min_max(pos2(content.left(), y), pos2(content.right(), y + TRACK_H)),
                            0.0,
                            Stroke::new(1.5, t::ACCENT),
                            egui::StrokeKind::Inside,
                        );
                    }
                    if let Some(ln) = line() {
                        let shift = ui.ctx().input(|i| i.modifiers.shift);
                        let label = format!("{}{}", ln.text, if shift { "  (word by word)" } else { "" });
                        let g = fg.layout_no_wrap(label, FontId::proportional(12.0), Color32::WHITE);
                        let at = p + vec2(12.0, -18.0);
                        fg.rect_filled(Rect::from_min_size(at - vec2(4.0, 2.0), g.size() + vec2(8.0, 4.0)), 3.0, Color32::from_black_alpha(200));
                        fg.galley(at, g, Color32::WHITE);
                    }
                    ui.ctx().set_cursor_icon(if on_text(p) { egui::CursorIcon::Copy } else { egui::CursorIcon::NoDrop });
                } else if let Some(c) = doc.clips.get_mut(i) {
                    let mut s = s0 + (p.x - x0) as f64 / pps_v;
                    if snap {
                        s = (s * 20.0).round() / 20.0;
                    }
                    if (c.lyrics_shift_s - s).abs() > 1e-6 {
                        c.lyrics_shift_s = s;
                        *dirty = true;
                    }
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                }
            }
        } else {
            if carry
                && let Some(p) = pointer()
                && on_text(p)
                && let Some(ln) = line()
            {
                let words = ui.ctx().input(|i| i.modifiers.shift);
                sel_cue.clear();
                add_lyric_cues(doc, i, std::slice::from_ref(&ln), words, text_lane_at(p.y, cue_lane.top()));
                *dirty = true;
            }
            *lyric_drag = None;
        }
    }
    if let Some((i, grab)) = *clip_drag {
        if ui.ctx().input(|i| i.pointer.any_down()) {
            if let Some(p) = pointer() {
                let dur = doc.clips.get(i).map(|c| c.duration_s).unwrap_or(0.0);
                let mut new_off = (t_at(p.x) - grab).max(0.0);
                if snap {
                    // Snap to half-seconds and to neighbouring clip edges.
                    new_off = (new_off * 2.0).round() / 2.0;
                    for (j, o) in doc.clips.iter().enumerate() {
                        if j == i {
                            continue;
                        }
                        for edge in [o.offset_s, o.end_s()] {
                            for mine in [new_off, new_off + dur] {
                                if (mine - edge).abs() < 0.15 {
                                    new_off += edge - mine;
                                }
                            }
                        }
                    }
                }
                if let Some(c) = doc.clips.get_mut(i) {
                    if (c.offset_s - new_off).abs() > 1e-6 {
                        c.offset_s = new_off;
                        *dirty = true;
                    }
                }
            }
        } else {
            *clip_drag = None;
        }
    }
    // --- Cue lane -------------------------------------------------------------
    // Palette drops land anywhere on the strip (the cue lane gets first pick).
    let drop = cue_resp
        .dnd_release_payload::<CueKind>()
        .or_else(|| resp.dnd_release_payload::<CueKind>());
    if let Some(payload) = drop {
        if let Some(pos) = pointer().filter(|p| content.contains(*p)) {
            let t = t_at(pos.x);
            if let Some((ci, c)) = doc.clip_at(t) {
                let mut beat = c.beat_at(t - c.offset_s);
                if snap {
                    beat = (beat * 4.0).round() / 4.0;
                }
                let mut kind = (*payload).clone();
                // Text drops pick their lane from the row they land on.
                if let CueKind::Text(spec) = &mut kind {
                    spec.lane = text_lane_at(pos.y, cue_lane.top());
                }
                doc.cues.push(Cue {
                    clip: ci,
                    beat: beat.max(0.0),
                    beats: 4.0,
                    kind,
                });
                sel_cue.single(doc.cues.len() - 1);
                *sel_clip = None;
                sel_cue.sort(doc);
                *dirty = true;
            }
        }
    }
    // Drop highlight across both lanes.
    if cue_resp.dnd_hover_payload::<CueKind>().is_some()
        || resp.dnd_hover_payload::<CueKind>().is_some()
    {
        painter.rect_stroke(
            Rect::from_min_max(pos2(lane_x, clip_lane.top()), cue_lane.max),
            0.0,
            Stroke::new(1.5, t::ACCENT),
            egui::StrokeKind::Inside,
        );
    }


    // Clip timing constants, copied out so cue iteration can be mutable.
    let clip_ts: Vec<(f64, f64, f64, Vec<f64>)> = doc
        .clips
        .iter()
        .map(|c| (c.offset_s, c.first_beat, c.bpm, c.beat_times.clone()))
        .collect();
    let at = |c: usize, beat: f64| -> f64 {
        clip_ts
            .get(c)
            .map(|(o, fb, bpm, ts)| o + crate::timeline::grid_time(*bpm, *fb, ts, beat))
            .unwrap_or(f64::MAX)
    };
    let cue_gt = |c: &Cue| -> f64 { at(c.clip, c.beat) };
    let cue_ge = |c: &Cue| -> f64 { at(c.clip, c.beat + c.beats.max(0.0)) };

    // A block's visible span ends where the next block on its track starts —
    // a covering block occludes its tail. AI shows emit scene cues that all
    // run to the song's end (scene state latches, so the length is nominal);
    // drawn full-length they stack on the same row and every click landed on
    // the bottom-most block instead of the one it saw.
    let mut vis_end: Vec<f64> = doc.cues.iter().map(|c| cue_ge(c)).collect();
    for (i, c) in doc.cues.iter().enumerate() {
        let gi = cue_gt(c);
        if !gi.is_finite() {
            continue;
        }
        for (j, d) in doc.cues.iter().enumerate() {
            if i == j || d.kind.track() != c.kind.track() {
                continue;
            }
            let gj = cue_gt(d);
            if gj > gi && gj < vis_end[i] {
                vis_end[i] = gj;
            }
        }
    }

    // --- Cue blocks (Resolve-style: label + thumbnails + trim handles) ---------
    let mut want: Vec<String> = Vec::new();
    let mut blocks = Vec::new();
    for (i, cue) in doc.cues.iter().enumerate() {
        let gt = cue_gt(cue);
        let ge = vis_end[i];
        if !gt.is_finite() || !ge.is_finite() {
            continue;
        }
        let x0 = x_at(gt).max(lane_x);
        let x1 = (x_at(ge) - x_at(gt)).max(8.0) + x_at(gt);
        let y = cue_lane.top() + cue.kind.track() as f32 * TRACK_H;
        let r = Rect::from_min_max(pos2(x0, y + 1.5), pos2(x1.max(x0 + 4.0), y + TRACK_H - 1.5));
        if x1 < lane_x || r.left() > rect.right() {
            continue;
        }
        let col = cue_color(&cue.kind);
        blocks.push((i, r));
        let sel = sel_cue.indices.contains(&i);
        painter.rect_filled(r, 3.0, col.gamma_multiply(if sel { 0.56 } else { 0.28 }));
        painter.rect_stroke(
            r,
            3.0,
            if sel { Stroke::new(2.0, Color32::WHITE) } else { Stroke::new(1.0, col) },
            egui::StrokeKind::Inside,
        );

        // Thumbnail strip: rendered scene frames or dancer clip frames.
        let mut text_x = r.left() + 4.0;
        let thumb_key: Option<String> = match &cue.kind {
            CueKind::Scene(n) => Some(format!("scene:{n}")),
            CueKind::Clip(n) => Some(format!("clip:{n}")),
            CueKind::Text(s) => Some(format!("text:{}:{}", s.style.index(), s.text)),
            _ => None,
        };
        if let Some(key) = thumb_key {
            if let Some(tex) = thumbs.get(&key) {
                let th = r.height() - 4.0;
                let asp = tex.resolution()[0] as f32 / (tex.resolution()[1] as f32).max(1.0);
                let tw = (th * asp).min(r.width() - 6.0);
                painter.image(
                    tex.id(),
                    Rect::from_min_size(pos2(r.left() + 2.0, r.top() + 2.0), vec2(tw, th)),
                    egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
                text_x += tw + 3.0;
            } else if let CueKind::Clip(name) = &cue.kind {
                // Dancer clips: pull a mid-frame PNG straight off disk.
                if want_thumbs.insert(key.clone()) {
                    match load_clip_thumb(ui.ctx(), name) {
                        Some(tex) => {
                            thumbs.insert(key, tex);
                        }
                        None => eprintln!("Editor: no clip thumbnail for {name}"),
                    }
                }
            } else if let CueKind::Text(spec) = &cue.kind {
                // Text: rasterise the same mask the GPU gets — the block's
                // thumbnail shows the real lettering.
                if want_thumbs.insert(key.clone()) {
                    if let Some((w, h, px)) = crate::text::rasterize_rgba(&spec.text, 40.0) {
                        let img =
                            egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &px);
                        thumbs.insert(
                            key,
                            ui.ctx()
                                .load_texture("text-thumb", img, egui::TextureOptions::LINEAR),
                        );
                    }
                }
            } else if want_thumbs.insert(key.clone()) {
                // Scenes: ask the render thread for a one-shot offscreen frame.
                if let CueKind::Scene(name) = &cue.kind {
                    want.push(format!("scene:{name}"));
                }
            }
        }
        if r.width() > 24.0 {
            painter.text(
                pos2(text_x, r.center().y),
                Align2::LEFT_CENTER,
                cue.kind.text(),
                FontId::proportional(12.0),
                Color32::WHITE,
            );
        }
        // Trim grips: always drawn once the block is wide enough to see
        // them; the grip under the pointer (or being dragged) lights up.
        let (mut hot_l, mut hot_r) = (false, false);
        if let Some(p) = pointer() {
            if p.y >= y && p.y <= y + TRACK_H {
                match cue_drag_mode(p.x, r.left(), r.right()) {
                    CueDrag::TrimStart => hot_l = true,
                    CueDrag::TrimEnd => hot_r = true,
                    CueDrag::Move => {}
                }
            }
        }
        match cue_drag.as_ref() {
            Some((di, CueDrag::TrimStart, _)) if *di == i => hot_l = true,
            Some((di, CueDrag::TrimEnd, _)) if *di == i => hot_r = true,
            _ => {}
        }
        if r.width() > 8.0 {
            for (left_edge, hot) in [(true, hot_l), (false, hot_r)] {
                let x = if left_edge {
                    r.left() + 1.0
                } else {
                    r.right() - 4.0
                };
                painter.rect_filled(
                    Rect::from_min_size(pos2(x, r.top() + 1.0), vec2(3.0, r.height() - 2.0)),
                    0.0,
                    if hot {
                        Color32::WHITE.gamma_multiply(0.85)
                    } else {
                        col.gamma_multiply(0.9)
                    },
                );
            }
        }
    }
    for n in want {
        cmd.push(UiCommand::Thumb(n));
    }

    // Cue hit-testing — blocks on cue_resp. The hit row covers the whole
    // track height and overshoots the block's edges by EDGE_OUT, so aiming
    // at the visible edge line (or a hair outside it) still trims.
    let cue_at = |cues: &[Cue], p: egui::Pos2| -> Option<(usize, CueDrag, f64)> {
        if !cue_lane.contains(p) {
            return None;
        }
        if cues.len() != vis_end.len() { return None; }
        let mut best: Option<(usize, CueDrag, f64, f32)> = None;
        for (i, c) in cues.iter().enumerate() {
            let gt = cue_gt(c);
            let ge = vis_end[i];
            if !gt.is_finite() || !ge.is_finite() {
                continue;
            }
            let x0 = x_at(gt).max(lane_x);
            let x1 = (x_at(ge) - x_at(gt)).max(8.0) + x_at(gt);
            if x1 < lane_x || x0 > rect.right() { continue; }
            let y = cue_lane.top() + c.kind.track() as f32 * TRACK_H;
            let row = Rect::from_min_max(
                pos2(x0 - EDGE_OUT, y),
                pos2(x1.max(x0 + 4.0) + EDGE_OUT, y + TRACK_H),
            );
            if !row.contains(p) {
                continue;
            }
            // Distance to the visible edge decides — nearer edge wins on
            // narrow blocks, so any block can be trimmed however small.
            let mode = cue_drag_mode(p.x, x0, x1);
            let grab = if mode == CueDrag::Move {
                t_at(p.x) - gt
            } else {
                0.0
            };
            let d = (p.y - row.center().y).abs();
            // Overlapping blocks: the later one paints on top, so it wins.
            if best.is_none_or(|b| d <= b.3) {
                best = Some((i, mode, grab, d));
            }
        }
        best.map(|(i, m, g, _)| (i, m, g))
    };
    let mods = ui.input(|i| i.modifiers);
    if let Some(p) = cue_resp.interact_pointer_pos()
        && cue_drag.is_none() && sel_cue.marquee.is_none()
    {
        if let Some((i, mode, _grab)) = cue_at(&doc.cues, p) {
            if *hover_cue != Some(i) {
                *hover_cue = Some(i);
                // Hovering a block previews its effect on the visuals window,
                // once per target — never a recording.
                if previewable(&doc.cues[i].kind) {
                    cmd.push(UiCommand::PreviewCue(doc.cues[i].kind.clone()));
                }
            }
            // Show the affordance before the press: grab in the middle,
            // resize on the trim edges.
            let group = sel_cue.indices.len() > 1 && sel_cue.indices.contains(&i);
            ui.ctx().set_cursor_icon(match if group { CueDrag::Move } else { mode } {
                CueDrag::Move => egui::CursorIcon::Grab,
                _ => egui::CursorIcon::ResizeHorizontal,
            });
            if cue_resp.clicked() {
                sel_cue.click(doc, i, mods.command, mods.shift);
                *sel_clip = None;
                clicked_thing = true;
            }
        } else {
            *hover_cue = None;
            // Empty lane space grabs to pan.
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
    }
    // Classify drags by where the button went DOWN, not where the pointer
    // is when the drag registers — a fast flick off an edge can already be
    // outside the row by then, which used to start no drag at all.
    if cue_resp.drag_started_by(egui::PointerButton::Primary)
        && let Some(p) = ui.input(|i| i.pointer.press_origin())
    {
        *sel_clip = None;
        if mods.shift {
            let base = if mods.command { sel_cue.indices.clone() } else { Default::default() };
            sel_cue.clear();
            sel_cue.marquee = Some((p, base));
        } else if let Some((i, mode, grab)) = cue_at(&doc.cues, p) {
            if !sel_cue.indices.contains(&i) {
                sel_cue.click(doc, i, mods.command, false);
            }
            if sel_cue.indices.len() > 1 {
                sel_cue.begin_move(doc);
                *cue_drag = Some((i, CueDrag::Move, t_at(p.x) - cue_gt(&doc.cues[i])));
            } else {
                *cue_drag = Some((i, mode, grab));
            }
        } else {
            *pan = Some((p.x, *scroll));
        }
    }
    if let Some((origin, base)) = &sel_cue.marquee {
        if let Some(p) = pointer() {
            let area = Rect::from_two_pos(*origin, p).intersect(cue_lane);
            sel_cue.indices.clone_from(base);
            sel_cue.indices.extend(blocks.iter().filter(|(_, r)| area.intersects(*r)).map(|(i, _)| *i));
            painter.rect_filled(area, 2.0, t::ACCENT.gamma_multiply(0.2));
            painter.rect_stroke(area, 2.0, Stroke::new(1.0, t::ACCENT), egui::StrokeKind::Inside);
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            sel_cue.marquee = None;
        }
    }
    // Keep the resize cursor while a trim is in flight.
    if let Some((_, mode, _)) = cue_drag {
        if matches!(mode, CueDrag::TrimStart | CueDrag::TrimEnd) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
    }
    if let Some((i, mode, grab)) = *cue_drag {
        if ui.ctx().input(|i| i.pointer.any_down()) {
            if let Some(p) = pointer() {
                match mode {
                    CueDrag::Move if !sel_cue.origins.is_empty() => {
                        let cue = &doc.cues[i];
                        if let Some(c) = doc.clips.get(cue.clip)
                            && let Some(&(_, start)) = sel_cue.origins.iter().find(|&&(j, _)| j == i)
                        {
                            let mut delta = c.beat_at(t_at(p.x) - grab - c.offset_s) - start;
                            if snap { delta = (delta * 4.0).round() / 4.0; }
                            *dirty |= sel_cue.shift(doc, delta, snap);
                            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                        }
                    }
                    CueDrag::Move => {
                        let t = (t_at(p.x) - grab).max(0.0);
                        if let Some((ci, c)) = doc.clip_at(t) {
                            let mut beat = c.beat_at(t - c.offset_s);
                            if snap {
                                beat = (beat * 4.0).round() / 4.0;
                            }
                            if let Some(cue) = doc.cues.get_mut(i) {
                                cue.clip = ci;
                                cue.beat = beat.max(0.0);
                                // Text blocks ride either text lane — a drag
                                // across the lanes retargets the slot.
                                if let CueKind::Text(spec) = &mut cue.kind {
                                    let lane = text_lane_at(p.y, cue_lane.top());
                                    if spec.lane != lane {
                                        spec.lane = lane;
                                    }
                                }
                                *dirty = true;
                            }
                        }
                    }
                    CueDrag::TrimStart | CueDrag::TrimEnd => {
                        // Trim against the cue's OWN clip — the edge can sit
                        // beyond neighbouring clips without re-pinning.
                        let t = t_at(p.x).max(0.0);
                        let ci = doc.cues.get(i).map(|c| c.clip);
                        if let Some((ci, c)) =
                            ci.and_then(|ci| doc.clips.get(ci).map(|c| (ci, (c.offset_s, c))))
                        {
                            let mut beat = c.1.beat_at(t - c.0);
                            if snap {
                                beat = (beat * 4.0).round() / 4.0;
                            }
                            if let Some(cue) = doc.cues.get_mut(i) {
                                let end = cue.beat + cue.beats;
                                match mode {
                                    CueDrag::TrimStart => {
                                        cue.beat = beat.min(end - 0.25);
                                        cue.beats = (end - cue.beat).max(0.25);
                                    }
                                    _ => {
                                        cue.clip = ci;
                                        cue.beats = (beat - cue.beat).max(0.25);
                                    }
                                }
                                *dirty = true;
                            }
                        }
                    }
                }
            }
        } else {
            *cue_drag = None;
            sel_cue.sort(doc);
        }
    }
    // --- Right-click menus -----------------------------------------------------
    // Blocks get copy/cut/split/delete; the clip lane gets remove-clip;
    // anywhere gets paste while the clipboard has a block. `menu_at` holds
    // the click point — the menu body re-runs while open, by which time the
    // pointer is over menu buttons.
    if cue_resp.secondary_clicked() || resp.secondary_clicked() {
        *menu_at = pointer();
        if let Some((i, _, _)) = menu_at.and_then(|p| cue_at(&doc.cues, p)) {
            if !sel_cue.indices.contains(&i) { sel_cue.single(i); }
            *sel_clip = None;
        }
    }
    cue_resp.context_menu(|ui| {
        let p = (*menu_at).unwrap_or_else(|| cue_lane.center());
        let hit = cue_at(&doc.cues, p);
        if let Some((i, _, _)) = hit {
            if sel_cue.indices.len() > 1 {
                ui.strong(format!("{} cues selected", sel_cue.indices.len()));
            }
            if ui.button("copy").clicked() {
                sel_cue.copy(doc, ui.ctx(), clipboard);
                ui.close();
            }
            if ui.button("cut").clicked() {
                sel_cue.copy(doc, ui.ctx(), clipboard);
                *dirty |= sel_cue.delete(doc);
                ui.close();
            }
            if sel_cue.indices.len() == 1 && ui.button("split").clicked() {
                // Cut the block into two at the click point's beat.
                if let Some(c) = doc.cues.get(i).and_then(|q| doc.clips.get(q.clip)) {
                    let mut b = c.beat_at(t_at(p.x) - c.offset_s);
                    if snap {
                        b = (b * 4.0).round() / 4.0;
                    }
                    let (s0, s1) = (doc.cues[i].beat, doc.cues[i].beat + doc.cues[i].beats);
                    if b > s0 + 0.05 && b < s1 - 0.05 {
                        let mut tail = doc.cues[i].clone();
                        tail.beat = b;
                        tail.beats = s1 - b;
                        doc.cues[i].beats = b - s0;
                        doc.cues.push(tail);
                        sel_cue.sort(doc);
                        *dirty = true;
                    }
                }
                ui.close();
            }
            if ui.button("delete").clicked() {
                *dirty |= sel_cue.delete(doc);
                ui.close();
            }
        } else if ui.add_enabled(!clipboard.is_empty(), egui::Button::new("paste")).clicked() {
            if sel_cue.paste(doc, clipboard, t_at(p.x), snap) {
                *sel_clip = None;
                *dirty = true;
            } else {
                *message = "Paste needs room for all selected cues on the song.".into();
            }
            ui.close();
        }
    });
    resp.context_menu(|ui| {
        let p = (*menu_at).unwrap_or_else(|| clip_lane.center());
        // Any clip, lyrics found or not: look them up (and listen) again.
        if clip_lane.contains(p)
            && let Some(i) = clip_hit(&doc.clips, p)
        {
            let song = doc.clips[i].song.clone();
            let busy = matches!(lyr.get(i), Some(crate::lyrics::EditorLyrics::Loading)) || crate::whisper::listening(&song);
            let saved = matches!(lyr.get(i), Some(crate::lyrics::EditorLyrics::Found(l)) if l.saved());
            let r = ui
                .add_enabled(!busy, egui::Button::new("look up the lyrics again"))
                .on_hover_text(if saved {
                    "these lyrics are saved in the song file and win over a new lookup:
remove them from the file first (below)"
                } else {
                    "asks LRCLIB again and, with Place by ear on, listens to the song again"
                })
                .on_disabled_hover_text("still looking up or listening");
            if r.clicked() {
                crate::lyrics::refresh(&song);
                ui.close();
            }
        }
        if clip_lane.contains(p)
            && let Some(i) = clip_hit(&doc.clips, p)
            && let Some(crate::lyrics::EditorLyrics::Found(l)) = lyr.get(i)
        {
            let c = doc.clips[i].clone();
            let sh = c.lyrics_shift_s;
            let t = t_at(p.x) - c.offset_s - sh;
            // The line sung at the click (or the last one before it).
            let line = l.lines.iter().rev().find(|ln| ln.t0 <= t && !ln.text.trim().is_empty());
            if let Some(ln) = line {
                let short: String = ln.text.chars().take(28).collect();
                let short = if short.len() < ln.text.len() { format!("{short}…") } else { short };
                if ui.button(format!("show \"{short}\" on screen")).clicked() {
                    sel_cue.clear();
                    add_lyric_cues(doc, i, std::slice::from_ref(ln), false, 1);
                    *dirty = true;
                    ui.close();
                }
                if ui.button("show it word by word").clicked() {
                    sel_cue.clear();
                    add_lyric_cues(doc, i, std::slice::from_ref(ln), true, 1);
                    *dirty = true;
                    ui.close();
                }
            }
            if ui
                .button("show every line on screen")
                .on_hover_text("a text card per sung line on the second text lane;\nlines that already have text there are left alone")
                .clicked()
            {
                sel_cue.clear();
                add_lyric_cues(doc, i, &l.lines, false, 1);
                *dirty = true;
                ui.close();
            }
            // Saving needs lyrics that are lined up (by Trippin or a drag).
            let can_save = (l.placed || sh != 0.0) && (!l.saved() || sh != 0.0);
            if !l.placed && sh == 0.0 {
                ui.add_enabled(false, egui::Button::new("save these lyrics into the song file"))
                    .on_disabled_hover_text("they aren't lined up with this mix yet: drag the lyric strip into place first");
            }
            if l.saved()
                && ui
                    .button("remove the saved lyrics from the song file")
                    .on_hover_text("takes Trippin's saved lyrics out of the song's tag (any other lyrics in it stay),
so they're looked up and placed again")
                    .clicked()
            {
                match crate::lyrics::remove_from_song(&c.song) {
                    Ok(()) => crate::lyrics::forget_editor_song(&c.song),
                    Err(e) => eprintln!("lyrics: couldn't remove from {}: {e:#}", c.song.display()),
                }
                ui.close();
            }
            if can_save {
                let r = ui.button("save these lyrics into the song file").on_hover_text(
                    "writes the timed lyrics (as you see them here, any drag included) into the song's own
                     lyrics tag, so next time they load at once without looking up or listening again.
                     Only the lyrics tag changes: cue points, beat grids and the audio are left alone.",
                );
                if r.clicked() {
                    let saved = crate::lyrics::shifted((**l).clone(), sh);
                    match crate::lyrics::save_to_song(&c.song, &saved) {
                        Ok(()) => {
                            for cl in doc.clips.iter_mut().filter(|x| x.song == c.song) {
                                cl.lyrics_shift_s = 0.0;
                            }
                            crate::lyrics::forget_editor_song(&c.song);
                            *dirty = true;
                        }
                        Err(e) => eprintln!("lyrics: couldn't save into {}: {e:#}", c.song.display()),
                    }
                    ui.close();
                }
            }
            if sh != 0.0 && ui.button("reset the lyric timing").clicked() {
                doc.clips[i].lyrics_shift_s = 0.0;
                *dirty = true;
                ui.close();
            }
            ui.separator();
        }
        // The phrase nearest the click: start it a bar earlier or later,
        // moving every later phrase and cue with it.
        if (clip_lane.contains(p) || cue_lane.contains(p))
            && let Some(i) = clip_hit(&doc.clips, pos2(p.x, clip_lane.center().y))
        {
            let c = &doc.clips[i];
            let end = c.beat_at(c.duration_s).max(0.0);
            let at = c.beat_at(t_at(p.x) - c.offset_s);
            let edited = !c.phrases.is_empty();
            if let Some(line) = c.phrase_lines(end).into_iter().min_by(|a, b| (a - at).abs().total_cmp(&(b - at).abs())) {
                let bar = (line / 4.0).round() as i64 + 1;
                let hint = "moves this phrase's start and everything after it (later phrases, scenes, effects, text) by a bar;
the AI builder keeps this phrasing when it rebuilds the show";
                if ui.button(format!("phrase at bar {bar}: start it a bar earlier")).on_hover_text(hint).clicked() {
                    doc.shift_phrase(i, line, -4.0);
                    sel_cue.clear();
                    history.reset(doc);
                    *dirty = true;
                    ui.close();
                }
                if ui.button(format!("phrase at bar {bar}: start it a bar later")).on_hover_text(hint).clicked() {
                    doc.shift_phrase(i, line, 4.0);
                    sel_cue.clear();
                    history.reset(doc);
                    *dirty = true;
                    ui.close();
                }
                let hint_b = "an edit that drops or adds a beat: moves this phrase's start and everything after it by a beat";
                if ui.button(format!("phrase at bar {bar}: start it a beat earlier")).on_hover_text(hint_b).clicked() {
                    doc.shift_phrase(i, line, -1.0);
                    sel_cue.clear();
                    history.reset(doc);
                    *dirty = true;
                    ui.close();
                }
                if ui.button(format!("phrase at bar {bar}: start it a beat later")).on_hover_text(hint_b).clicked() {
                    doc.shift_phrase(i, line, 1.0);
                    sel_cue.clear();
                    history.reset(doc);
                    *dirty = true;
                    ui.close();
                }
                if edited
                    && ui
                        .button("forget the phrasing")
                        .on_hover_text("back to phrases every 4 bars from the first beat, and the AI builder finds its own;
the cues stay where they are")
                        .clicked()
                {
                    doc.clips[i].phrases.clear();
                    sel_cue.clear();
                    history.reset(doc);
                    *dirty = true;
                    ui.close();
                }
                ui.separator();
            }
        }
        if clip_lane.contains(p)
            && let Some(i) = clip_hit(&doc.clips, p)
            && ui.button("remove clip").clicked()
        {
            doc.remove_clip(i);
            sel_cue.clear();
            history.reset(doc);
            *sel_clip = None;
            *dirty = true;
            ui.close();
        }
        if !clipboard.is_empty() && ui.button("paste").clicked() {
            if sel_cue.paste(doc, clipboard, t_at(p.x), snap) {
                *sel_clip = None;
                *dirty = true;
            } else {
                *message = "Paste needs room for all selected cues on the song.".into();
            }
            ui.close();
        }
    });

    // A phrase line grabbed on the ruler drags along it, snapped to the beat;
    // let go, and that phrase and everything after it (later phrases, bar
    // lines, scenes, effects, text) moves by as much (`shift_phrase`).
    let phrase_near = |doc: &Timeline, p: egui::Pos2| -> Option<(usize, f64)> {
        if !ruler.contains(p) || p.x < lane_x {
            return None;
        }
        let i = doc.clips.iter().position(|c| c.contains_s(t_at(p.x)))?;
        let c = &doc.clips[i];
        let end = c.beat_at(c.duration_s).max(0.0);
        c.phrase_lines(end)
            .into_iter()
            .map(|b| (b, (x_at(c.offset_s + c.time_at(b)) - p.x).abs()))
            .filter(|&(_, d)| d <= 6.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(b, _)| (i, b))
    };
    if phrase_drag.is_none() && pointer().is_some_and(|p| phrase_near(doc, p).is_some()) {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
    if resp.drag_started_by(egui::PointerButton::Primary)
        && clip_drag.is_none()
        && cue_drag.is_none()
        && let Some(hit) = ui.ctx().input(|i| i.pointer.press_origin()).and_then(|p| phrase_near(doc, p))
    {
        *phrase_drag = Some(hit);
        *pan = None;
    }
    if let Some((i, line)) = *phrase_drag {
        let to = |p: egui::Pos2| -> Option<f64> {
            let c = doc.clips.get(i)?;
            Some(c.beat_at(t_at(p.x) - c.offset_s).round())
        };
        if ui.ctx().input(|i| i.pointer.any_down()) {
            if let (Some(p), Some(c)) = (pointer(), doc.clips.get(i)) {
                let nb = to(p).unwrap_or(line);
                let x = x_at(c.offset_s + c.time_at(nb));
                let fg = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("phrase_drag")));
                fg.vline(x, egui::Rangef::new(ruler.top(), cue_lane.bottom()), Stroke::new(2.0, t::ACCENT));
                let d = nb - line;
                let label = match d as i64 {
                    0 => "phrase start".to_string(),
                    n if n % 4 == 0 => format!("{:+} bar{}", n / 4, if n.abs() == 4 { "" } else { "s" }),
                    n => format!("{n:+} beat{}", if n.abs() == 1 { "" } else { "s" }),
                };
                let g = fg.layout_no_wrap(label, FontId::proportional(12.0), Color32::WHITE);
                let at = pos2(x + 6.0, ruler.bottom() + 4.0);
                fg.rect_filled(Rect::from_min_size(at - vec2(4.0, 2.0), g.size() + vec2(8.0, 4.0)), 3.0, Color32::from_black_alpha(200));
                fg.galley(at, g, Color32::WHITE);
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            }
        } else {
            if let Some(nb) = pointer().and_then(to)
                && (nb - line).abs() > 0.5
            {
                doc.shift_phrase(i, line, nb - line);
                sel_cue.clear();
                history.reset(doc);
                *dirty = true;
            }
            *phrase_drag = None;
        }
    }

    // --- Scrub, cursor, playhead ----------------------------------------------
    // Drag starting on the ruler scrubs the playhead; a click anywhere on
    // empty strip space moves it (Seek works stopped or playing).
    if resp.drag_started_by(egui::PointerButton::Primary)
        && clip_drag.is_none()
        && cue_drag.is_none()
        && pan.is_none()
        && phrase_drag.is_none()
    {
        if ui
            .ctx()
            .input(|i| i.pointer.press_origin())
            .is_some_and(|p| ruler.contains(p) && p.x >= lane_x)
        {
            *scrub = true;
        }
    }
    if *scrub {
        if ui.ctx().input(|i| i.pointer.any_down()) {
            if let Some(p) = pointer() {
                let t = t_at(p.x);
                if (t - *cursor_s).abs() > 0.01 {
                    *cursor_s = t;
                    cmd.push(UiCommand::Song(SongCtl::Seek(t)));
                }
            }
        } else {
            *scrub = false;
        }
    }
    let strip_clicked = (resp.clicked() || cue_resp.clicked()) && !clicked_thing;
    if strip_clicked {
        if let Some(p) = resp
            .interact_pointer_pos()
            .or_else(|| cue_resp.interact_pointer_pos())
            .or_else(pointer)
            .filter(|p| content.contains(*p))
        {
            sel_cue.clear();
            *sel_clip = None;
            *cursor_s = t_at(p.x);
            cmd.push(UiCommand::Song(SongCtl::Seek(*cursor_s)));
        }
    }
    let cur_x = x_at(*cursor_s);
    painter.vline(
        cur_x,
        egui::Rangef::new(rect.top(), bar.top()),
        Stroke::new(1.0, t::MUTED),
    );
    // Red playhead (mockup); it glows a touch hotter while recording cues.
    let ph_x = x_at(pos_s);
    let ph_col = if recording {
        Color32::from_rgb(255, 70, 60)
    } else {
        t::DANGER
    };
    painter.vline(
        ph_x,
        egui::Rangef::new(rect.top(), bar.top()),
        Stroke::new(1.5, ph_col),
    );
    painter.add(Shape::convex_polygon(
        vec![
            pos2(ph_x - 5.0, rect.top()),
            pos2(ph_x + 5.0, rect.top()),
            pos2(ph_x, rect.top() + 7.0),
        ],
        ph_col,
        Stroke::NONE,
    ));
    // Keep the playhead in view while playing.
    if mode == PlayMode::Playing && (ph_x > rect.right() - 40.0 || ph_x < lane_x) {
        *scroll = (pos_s - 40.0 / pps_v).clamp(0.0, max_scroll);
    }

    // --- Horizontal scrollbar --------------------------------------------------
    // Proportional thumb over the whole doc. Drag it, click the track to
    // page, or grab the track beside the thumb to centre it on the cursor.
    let sb = ui.interact(bar, egui::Id::unique("hscroll"), Sense::click_and_drag());
    painter.rect_filled(bar, 4.0, t::INSET);
    if max_scroll > 0.0 {
        let visible_s = total_s - max_scroll;
        let tw = (bar.width() * (visible_s / total_s) as f32).clamp(20.0, bar.width());
        let range = (bar.width() - tw).max(1.0);
        let frac_p = (*scroll / max_scroll).clamp(0.0, 1.0) as f32;
        let thumb = Rect::from_min_size(
            pos2(bar.left() + frac_p * range, bar.top() + 1.5),
            vec2(tw, bar.height() - 3.0),
        );
        if sb.drag_started() {
            *sb_grab = pointer().map(|p| {
                if thumb.contains(p) {
                    p.x - thumb.left()
                } else {
                    tw / 2.0 // grabbed the track — centre the thumb on the cursor
                }
            });
        }
        if sb.dragged() {
            if let (Some(g), Some(p)) = (*sb_grab, pointer()) {
                let f = ((p.x - bar.left() - g) / range).clamp(0.0, 1.0) as f64;
                *scroll = f * max_scroll;
            }
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        } else {
            *sb_grab = None;
            if sb.clicked() {
                // Page in the click direction (never when the click lands
                // on the thumb itself).
                if let Some(p) = pointer().filter(|p| !thumb.contains(*p)) {
                    let dir = if p.x > thumb.center().x { 1.0 } else { -1.0 };
                    *scroll = (*scroll + dir * visible_s * 0.9).clamp(0.0, max_scroll);
                }
            }
        }
        painter.rect_filled(
            thumb,
            4.0,
            if sb.hovered() || sb.dragged() {
                t::HOVER
            } else {
                t::RAISED
            },
        );
        if sb.hovered() && !sb.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }
}

// ---------------------------------------------------------------------------
// Inspector: edit the selected cue's params, or the selected clip's offset.
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn inspector(
    ui: &mut egui::Ui,
    doc_opt: &mut Option<Timeline>,
    scenes: &[String],
    scene_titles: &[String],
    camera_enabled: bool,
    routines: &[String],
    clip_titles: &[String],
    thumbs: &HashMap<String, egui::TextureHandle>,
    sel_cue: &mut Selection,
    sel_clip: &mut Option<usize>,
    dirty: &mut bool,
    cmd: &mut Vec<UiCommand>,
    history: &mut History,
) {
    ui.set_width(ui.available_width());
    t::section_label(ui, "inspector");
    let Some(doc) = doc_opt.as_mut() else {
        ui.label(
            egui::RichText::new("open a song to start building")
                .size(11.0)
                .color(t::MUTED),
        );
        return;
    };
    ui.add_space(4.0);

    if sel_cue.indices.len() > 1 {
        t::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            let lanes: HashSet<_> = sel_cue.indices.iter().map(|&i| doc.cues[i].kind.track()).collect();
            ui.strong(format!("{} cues selected", sel_cue.indices.len()));
            ui.colored_label(t::ACCENT, format!("{} lane{}", lanes.len(), if lanes.len() == 1 { "" } else { "s" }));
            ui.small("Drag any selected cue to move the group.");
            ui.add_space(6.0);
            t::section_label(ui, "move together");
            for (label, step) in [("¼ beat", 0.25), ("1 beat", 1.0), ("1 bar", 4.0), ("4 bars", 16.0)] {
                ui.horizontal(|ui| {
                    let back = ui.button("Earlier").on_hover_text(format!("{label} earlier")).clicked();
                    ui.add_sized([54.0, 20.0], egui::Label::new(label));
                    let ahead = ui.button("Later").on_hover_text(format!("{label} later")).clicked();
                    if back || ahead {
                        sel_cue.begin_move(doc);
                        *dirty |= sel_cue.shift(doc, if back { -step } else { step }, true);
                        sel_cue.sort(doc);
                    }
                });
            }
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button("clear").clicked() { sel_cue.clear(); }
                if ui.button(egui::RichText::new("delete group").color(t::DANGER)).clicked() {
                    *dirty |= sel_cue.delete(doc);
                }
            });
        });
        ui.small("Right-click for copy or cut. Esc clears the selection.");
    } else if let Some(&i) = sel_cue.indices.first() {
        t::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            let when = doc.cues.get(i).and_then(|c| doc.cue_time(c)).unwrap_or(0.0);
            if let Some(cue) = doc.cues.get_mut(i) {
                // Title row: lane-coloured square + mono name + kind + time.
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(
                        egui::vec2(8.0, 8.0),
                        egui::Sense::hover(),
                    );
                    ui.painter().rect_filled(r, 2.0, cue_color(&cue.kind));
                    ui.label(
                        egui::RichText::new(cue.kind.text())
                            .monospace()
                            .size(13.0)
                            .color(t::TEXT),
                    );
                });
                ui.label(
                    egui::RichText::new(format!("{} · @ {}", cue.kind.label(), fmt_time(when)))
                        .size(10.5)
                        .color(t::MUTED),
                );

                // Preview: the same thumbnail the lane block draws.
                let key = match &cue.kind {
                    CueKind::Scene(n) => Some(format!("scene:{n}")),
                    CueKind::Clip(n) => Some(format!("clip:{n}")),
                    CueKind::Text(s) => Some(format!("text:{}:{}", s.style.index(), s.text)),
                    _ => None,
                };
                if let Some(tex) = key.as_deref().and_then(|k| thumbs.get(k)) {
                    ui.add_space(4.0);
                    ui.add(
                        egui::Image::new(tex)
                            .max_size(egui::vec2(ui.available_width(), 110.0)),
                    );
                    ui.add_space(4.0);
                }

                egui::Grid::new(("insp_grid", i))
                    .num_columns(2)
                    .spacing(egui::vec2(8.0, 6.0))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new("start").size(11.0).color(t::MUTED));
                        let mut beat = cue.beat;
                        if ui
                            .add(egui::DragValue::new(&mut beat).speed(0.1).suffix(" bt"))
                            .changed()
                        {
                            cue.beat = beat;
                            *dirty = true;
                        }
                        ui.end_row();
                        ui.label(egui::RichText::new("length").size(11.0).color(t::MUTED));
                        let mut beats = cue.beats;
                        if ui
                            .add(
                                egui::DragValue::new(&mut beats)
                                    .speed(0.1)
                                    .range(0.25..=512.0)
                                    .suffix(" bt"),
                            )
                            .changed()
                        {
                            cue.beats = beats;
                            *dirty = true;
                        }
                        ui.end_row();
                    });
                // Bar-length presets — one tap for the common spans.
                ui.horizontal(|ui| {
                    for bars in [1.0_f64, 2.0, 4.0, 8.0] {
                        if ui
                            .small_button(format!("{}b", bars as u32))
                            .on_hover_text(format!("{bars} bars"))
                            .clicked()
                        {
                            cue.beats = bars * 4.0;
                            *dirty = true;
                        }
                    }
                });

                let mut kind = cue.kind.clone();
                if cue_param_ui(
                    ui,
                    &mut kind,
                    scenes,
                    scene_titles,
                    camera_enabled,
                    routines,
                    clip_titles,
                    egui::Id::unique(("insp", i)),
                ) {
                    cue.kind = kind;
                    *dirty = true;
                }
                ui.add_space(4.0);
                let (prev_click, del_click) = ui
                    .horizontal(|ui| {
                        (
                            ui.button("preview").clicked(),
                            ui.button(egui::RichText::new("delete").color(t::DANGER))
                                .clicked(),
                        )
                    })
                    .inner;
                if prev_click {
                    cmd.push(UiCommand::FireCue(cue.kind.clone()));
                }
                if del_click {
                    *dirty |= sel_cue.delete(doc);
                }
            }
        });
    } else if let Some(i) = *sel_clip {
        t::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            if let Some(c) = doc.clips.get_mut(i) {
                ui.label(
                    egui::RichText::new(c.name.clone())
                        .monospace()
                        .size(13.0)
                        .color(t::TEXT),
                );
                ui.label(
                    egui::RichText::new(format!("{:.1} BPM · {}", c.bpm, fmt_time(c.duration_s)))
                        .size(10.5)
                        .color(t::MUTED),
                );
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("offset").size(11.0).color(t::MUTED));
                    let mut off = c.offset_s;
                    if ui
                        .add(egui::DragValue::new(&mut off).speed(0.1).suffix(" s"))
                        .changed()
                    {
                        c.offset_s = off.max(0.0);
                        *dirty = true;
                    }
                });
                if ui
                    .button(egui::RichText::new("remove from timeline").color(t::DANGER))
                    .clicked()
                {
                    doc.remove_clip(i);
                    *sel_clip = None;
                    history.reset(doc);
                    *dirty = true;
                }
            }
        });
    } else {
        let ctrl = if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" };
        ui.label("Click a cue to edit it, or drag a new one from the library.");
        ui.add_space(10.0);
        for (title, rows) in [
            ("select", [
                (format!("{ctrl}+click"), "toggle a cue"),
                ("Shift+click".into(), "select a range"),
                ("Shift+drag".into(), "select a box"),
                (format!("{ctrl}+A"), "select all"),
                ("Esc".into(), "clear selection"),
            ]),
            ("edit", [
                ("Drag".into(), "move selected cues"),
                ("Drag edge".into(), "trim one cue"),
                (format!("{ctrl}+X / C / V"), "cut, copy, paste"),
                (format!("{ctrl}+Z"), "undo cue edit"),
                (format!("{ctrl}+Shift+Z"), "redo cue edit"),
            ]),
            ("navigate", [
                ("Space".into(), "play or pause"),
                ("Wheel".into(), "scroll timeline"),
                (format!("{ctrl}+wheel"), "zoom at pointer"),
                ("Drag space".into(), "pan timeline"),
                ("F1".into(), "show controls"),
            ]),
        ] {
            t::section_label(ui, title);
            egui::Grid::new(("editor_help", title)).min_col_width(78.0).spacing([6.0, 4.0]).show(ui, |ui| {
                for (shortcut, action) in rows {
                    ui.label(egui::RichText::new(shortcut).size(12.0).color(t::ACCENT));
                    ui.label(egui::RichText::new(action).size(12.0).color(t::TEXT));
                    ui.end_row();
                }
            });
            ui.add_space(10.0);
        }
    }
}

/// Load a mid-sequence frame from `dancers/<name>/frames/` as an egui texture.
pub(crate) fn load_clip_thumb(ctx: &egui::Context, name: &str) -> Option<egui::TextureHandle> {
    let dir = crate::dancer::find_dancer_dir()?.join(name).join("frames");
    let n = std::fs::read_dir(&dir).ok()?.filter_map(|e| e.ok()).count();
    if n == 0 {
        return None;
    }
    let path = dir.join(format!("{:04}.png", n / 2));
    let mut img = image::open(path).ok()?.to_rgba8();
    // Clip frames are white-on-black renders — turn luminance into alpha so
    // the thumbnail is a white silhouette on the card's INSET background,
    // not a black box.
    for px in img.pixels_mut() {
        let a = px[0].max(px[1]).max(px[2]).min(px[3]);
        *px = image::Rgba([255, 255, 255, a]);
    }
    let (w, h) = img.dimensions();
    let tex = ctx.load_texture(
        format!("clipthumb:{name}"),
        egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &img),
        egui::TextureOptions::LINEAR,
    );
    Some(tex)
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn test_clip() -> crate::timeline::Clip {
        let clip = crate::timeline::Clip {
            song: "x.mp3".into(),
            name: "x".into(),
            offset_s: 10.0,
            bpm: 120.0,
            first_beat: 0.0,
            duration_s: 60.0,
            onsets: vec![],
            onset_fps: 0.0,
            overview: vec![],
            lyrics_shift_s: 1.0,
            beat_times: Vec::new(),
            phrases: Vec::new(),
        };
        clip
    }

    #[test]
    fn lyric_lines_become_text_cues() {
        use crate::lyrics::{Line, Word};
        let mut doc = Timeline::default();
        doc.clips.push(test_clip());
        let w = |t: f64, s: &str| Word { text: s.into(), t, timed: true };
        let lines = vec![
            Line { t0: 4.0, t1: 6.0, text: "money for nothing".into(), words: vec![w(4.0, "money"), w(4.5, "for"), w(5.0, "nothing")] },
            Line { t0: 5.5, t1: 8.0, text: "chicks for free".into(), words: vec![] },
        ];
        add_lyric_cues(&mut doc, 0, &lines, false, 1);
        // Clip-local seconds + the 1 s shift, at 2 beats a second; the first
        // card is cut where the next line starts.
        let b: Vec<(f64, f64)> = doc.cues.iter().map(|c| (c.beat, c.beats)).collect();
        assert_eq!(b, vec![(10.0, 3.0), (13.0, 5.0)]);
        // Again: the lane is taken, nothing is doubled.
        add_lyric_cues(&mut doc, 0, &lines, false, 1);
        assert_eq!(doc.cues.len(), 2);
        add_lyric_cues(&mut doc, 0, &lines[..1], true, 1);
        let words: Vec<String> = doc
            .cues
            .iter()
            .filter_map(|c| match &c.kind {
                CueKind::Text(s) if s.pos == crate::text::TextPos::Center => Some(s.text.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(words, ["money", "for", "nothing"]);
    }

    #[test]
    fn cue_drag_mode_picks_nearest_edge() {
        // Wide block 100..200: inside zones trim, centre moves.
        assert_eq!(cue_drag_mode(103.0, 100.0, 200.0), CueDrag::TrimStart);
        assert_eq!(cue_drag_mode(197.0, 100.0, 200.0), CueDrag::TrimEnd);
        assert_eq!(cue_drag_mode(150.0, 100.0, 200.0), CueDrag::Move);
        // Overshoot: aiming a few px past the drawn edge still trims.
        assert_eq!(cue_drag_mode(97.0, 100.0, 200.0), CueDrag::TrimStart);
        assert_eq!(cue_drag_mode(204.0, 100.0, 200.0), CueDrag::TrimEnd);
        // …but not forever: well clear of the block is a move/hover.
        assert_eq!(cue_drag_mode(80.0, 100.0, 200.0), CueDrag::Move);
        // Narrow block (w=10, zone=4.5): nearer edge wins mid-block.
        assert_eq!(cue_drag_mode(102.0, 100.0, 110.0), CueDrag::TrimStart);
        assert_eq!(cue_drag_mode(108.0, 100.0, 110.0), CueDrag::TrimEnd);
    }
}
