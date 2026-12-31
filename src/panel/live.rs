pub(super) mod studio;
use super::*;
use crate::desk::{Command as C, Launch};
use crate::ui_theme::*;

type Textures = HashMap<String, egui::TextureHandle>;
type Requests = HashMap<String, Instant>;

pub(super) fn fit(r: egui::Rect, aspect: f32) -> egui::Rect {
    let a = aspect.max(0.01);
    let width = r.width().min(r.height() * a);
    egui::Rect::from_center_size(r.center(), egui::vec2(width, width / a))
}
pub(super) fn image(ui: &egui::Ui, r: egui::Rect, id: egui::TextureId) {
    ui.painter_at(r).image(
        id,
        r,
        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
        egui::Color32::WHITE,
    );
}
pub(super) fn cue_image(ui: &egui::Ui, r: egui::Rect, st: &Status, i: usize) {
    if let Some((id, _)) = st.views[1].filter(|(_, j)| *j == i) {
        image(ui, fit(r, 16. / 9.), id);
    } else {
        ui.painter_at(r).text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            "Waiting for preview",
            egui::FontId::proportional(12.),
            MUTED,
        );
    }
}
fn act(ui: &mut egui::Ui, label: &str, on: bool, c: C, cmd: &mut Vec<UiCommand>) {
    if ui.selectable_label(on, label).clicked() {
        cmd.push(UiCommand::Desk(c));
    }
}
pub(super) fn transport(ui: &mut egui::Ui, st: &Status, cmd: &mut Vec<UiCommand>) {
    let d = &st.desk;
    ui.horizontal_wrapped(|ui| {
        let width = ui.available_width();
        let w = if width > 560. { width - 414. } else { width };
        ui.vertical(|ui| {
            ui.set_width(w);
            let msg = if !d.live {
                "Show controls output".into()
            } else if d.rehearse {
                "Rehearsal · output unchanged".into()
            } else if d.message.contains("unavailable")
                || d.message.contains("failed")
                || d.message.contains("cancelled")
            {
                d.message.clone()
            } else if let Some(n) = d.due {
                format!("Queued · {n} beats left")
            } else if let Some(n) = d.hold {
                format!("Holding · {n} bars left")
            } else if d.recalled {
                "Recalled look · Clear to release".into()
            } else if d.recording {
                "Recording decisions".into()
            } else if d.replay {
                "Replaying visual set".into()
            } else {
                format!(
                    "Bar {} / {}  ·  {:.1} BPM",
                    1 + (d.phase * d.bars as f32) as u32,
                    d.bars,
                    st.bpm
                )
            };
            ui.small(msg);
            let (r, _) = ui.allocate_exact_size(egui::vec2(w, 7.), egui::Sense::hover());
            let n = (4 * d.bars.clamp(1, 8)) as usize;
            for j in 0..n {
                let x = w / n as f32;
                let a = r.left() + j as f32 * x;
                let box_r = egui::Rect::from_min_size(
                    egui::pos2(a, r.top()),
                    egui::vec2((x - if j % 4 == 3 { 4. } else { 1. }).max(1.), 7.),
                );
                ui.painter().rect_filled(
                    box_r,
                    1.,
                    if j <= (d.phase * n as f32) as usize {
                        ACCENT
                    } else {
                        BORDER
                    },
                );
            }
        });
        ui.add_enabled_ui(
            d.live && !d.rehearse && d.preview.or(st.next_scene).is_some(),
            |ui| {
                for (how, label) in [
                    (Launch::Now, "Take now"),
                    (Launch::Bar, "Next bar"),
                    (Launch::Phrase, "Next phrase"),
                ] {
                    let mut b = egui::Button::new(label).min_size(egui::vec2(68., 31.));
                    if how == Launch::Now {
                        b = b.fill(ACCENT_SEL);
                    }
                    if ui.add(b).clicked() {
                        cmd.push(UiCommand::Desk(C::Take(how)));
                    }
                }
            },
        );
        if ui
            .add_enabled(
                d.due.is_some()
                    || d.hold.is_some()
                    || d.recalled
                    || d.preview.is_some()
                    || d.preview_fx.is_some(),
                egui::Button::new(if d.due.is_some() || d.hold.is_some() {
                    "Cancel"
                } else {
                    "Clear"
                }),
            )
            .clicked()
        {
            cmd.push(UiCommand::Desk(C::Cancel));
        }
    });
}

fn mixer(ui: &mut egui::Ui, s: &mut Settings, st: &Status, cmd: &mut Vec<UiCommand>) {
    if st.desk.rehearse || !st.desk.live {
        ui.disable();
    }
    ui.horizontal_wrapped(|ui| {
        section_label(ui, "director");
        ui.small(format!(
            "{} · Auto",
            s.style.as_deref().unwrap_or("Default")
        ));
        if ui.small_button("Reset").clicked() {
            *crate::desk::mix_mut(s) = Default::default();
        }
    });
    let mut m = crate::desk::mix(s);
    let old = m;
    ui.horizontal_wrapped(|ui| {
        for (title, preset) in crate::desk::performance::PRESETS {
            if ui.selectable_label(m == preset, title).clicked() {
                m = preset;
            }
        }
    });
    ui.spacing_mut().slider_width = (ui.available_width() - 125.).clamp(60., 190.);
    for (label, value, hint) in [
        ("Energy", &mut m.energy, "Motion speed and intensity"),
        (
            "Variety",
            &mut m.variety,
            "Favourites to less familiar subjects",
        ),
        (
            "Complexity",
            &mut m.complexity,
            "Strength of FX, accents and echo",
        ),
        ("Pace", &mut m.pace, "Long holds to shorter Auto phrases"),
    ] {
        ui.horizontal(|ui| {
            ui.add_sized([76., 18.], egui::Label::new(label))
                .on_hover_text(hint);
            ui.add(egui::Slider::new(value, 0.0..=1.0).show_value(false));
            ui.monospace(format!("{:>3.0}%", *value * 100.));
        });
    }
    if m != old {
        *crate::desk::mix_mut(s) = m;
    }
    let d = &st.desk;
    ui.separator();
    ui.collapsing("Auto behaviour",|ui|{
        ui.checkbox(&mut s.desk.studio.anticipate,"Anticipate builds")
            .on_hover_text("Prepare a driving scene after two beats of rising energy. Timing still follows the director.");
        ui.checkbox(&mut s.desk.studio.contrast,"Contrast colour and framing")
            .on_hover_text("Prefer a different colour family, composition or motion when suitable scenes tie.");
        ui.checkbox(&mut s.desk.studio.blend,"Blend live palettes");
        ui.checkbox(&mut s.auto_variations,"Use scene variations on return");
    });
    use crate::desk::performance::Gesture;
    ui.horizontal_wrapped(|ui| {
        for (g, hint) in [
            (Gesture::Freeze, "Hold a beat and dissolve"),
            (Gesture::Chop, "Sample once per beat for four beats"),
            (Gesture::Slow, "Ease the motion clocks down for four beats"),
        ] {
            if ui
                .add_enabled(
                    d.gesture_block.is_none(),
                    egui::Button::selectable(d.gesture == Some(g), g.label()),
                )
                .on_disabled_hover_text(d.gesture_block.unwrap_or_default())
                .on_hover_text(hint)
                .clicked()
            {
                cmd.push(UiCommand::Desk(C::Gesture(g)));
            }
        }
        studio::popup(ui, "FX ramp", |ui| {
            ui.label("While-held pads · beats");
            ui.add(
                egui::Slider::new(&mut s.desk.studio.attack, 0.0..=4.)
                    .step_by(0.125)
                    .text("Attack"),
            );
            ui.add(
                egui::Slider::new(&mut s.desk.studio.release, 0.0..=4.)
                    .step_by(0.125)
                    .text("Release"),
            );
        });
    });
    section_label(ui, "lock layers");
    ui.horizontal_wrapped(|ui| {
        act(ui, "Palette", d.palette, C::Palette, cmd);
        act(ui, "FX", d.effect, C::Effect, cmd);
        act(ui, "Dancer", d.dancer, C::Dancer, cmd);
    });
    section_label(ui, "set");
    ui.horizontal_wrapped(|ui| {
        act(
            ui,
            if d.recording {
                "Stop & save"
            } else {
                "Record decisions"
            },
            d.recording,
            C::Record,
            cmd,
        );
        act(
            ui,
            if d.replay {
                "Stop replay"
            } else {
                "Replay last"
            },
            d.replay,
            C::Replay,
            cmd,
        );
    });
    if !d.message.is_empty() {
        ui.small(&d.message);
    }
    ui.collapsing("Recent looks", |ui| {
        for (k, (i, line)) in d.history.iter().enumerate().skip(1) {
            let name = st.scene_titles.get(*i).map_or("", String::as_str);
            if ui.small_button(format!("{name} · {line}")).clicked() {
                cmd.push(UiCommand::Desk(C::Recall(k)));
            }
        }
    });
}

pub(super) fn page(
    ui: &mut egui::Ui,
    s: &mut Settings,
    st: &Status,
    scenes: &[String],
    thumbs: &mut Textures,
    want: &mut Requests,
    cmd: &mut Vec<UiCommand>,
) {
    let d = &st.desk;
    let cue = d.preview.or(st.next_scene);
    if s.desk.studio.touch {
        ui.spacing_mut().interact_size.y = 40.;
        ui.spacing_mut().button_padding = egui::vec2(10., 7.);
    }
    ui.horizontal_wrapped(|ui| {
        if ui
            .add(
                egui::Button::new(if st.blackout {
                    "Restore output"
                } else {
                    "Blackout"
                })
                .fill(if st.blackout { DANGER } else { DANGER_BG }),
            )
            .clicked()
        {
            cmd.push(UiCommand::Do(Action::Blackout));
        }
        ui.add_enabled_ui(d.live && !d.recording && !d.replay, |ui| {
            act(ui, "Rehearse", d.rehearse, C::Rehearse, cmd);
        })
        .response
        .on_hover_text("Scene and FX pads go to preview only. Stop recording or replay first.");
        ui.add_enabled_ui(d.live && !d.rehearse, |ui| {
            act(ui, "Clean", d.clean, C::Clean, cmd);
            act(ui, "Undo", false, C::Undo, cmd);
            for n in [4, 8] {
                act(ui, &format!("+{n} bars"), false, C::Extend(n), cmd);
            }
        });
        act(ui, "Surprise me", false, C::Surprise, cmd);
        if let Some(ms) = d.gpu_ms {
            ui.colored_label(
                if ms > 13.3 { WARN } else { MUTED },
                format!(
                    "GPU {ms:.1} ms · {:.0}% spare",
                    100. * (1. - ms / 16.667).max(0.)
                ),
            )
            .on_hover_text("Render work against a 60 fps budget. Excludes CPU and display waits.");
        } else {
            ui.small(format!("{:.0} fps", st.fps));
        }
        studio::popup(ui,if st.silent {"Check · quiet"}else{"Check"},|ui|{
            ui.set_min_width(260.);
            ui.strong("Pre-show check");
            ui.label(&st.device);
            if st.silent {ui.colored_label(WARN,"No audio signal");}
            else{ui.colored_label(ACCENT,format!("Signal · {:.1} BPM",st.bpm));}
            if let Some(n)=d.retry_secs{ui.small(format!("Audio retry in {n}s"));}
            if d.recovery_count>0 {ui.small(format!("Audio reconnects · {}",d.recovery_count));}
            ui.separator();
            ui.label(st.output.as_deref().unwrap_or("External video outputs off"));
            ui.label(if st.blackout {"Blackout active"}else if d.clean{"Clean output"}else{"Normal output"});
            if let Some(id)=&d.warming {ui.small(format!("Preloading {}",crate::config::titleize(id)));}
            ui.separator();
            ui.label(if st.countdown.live {"New Year live"}else if st.countdown.busy {&st.countdown.message}else{"New Year not armed"});
            ui.small("Film check and rehearsal are under New Year countdown.");
            ui.separator();
            ui.label(format!("{:.0} fps · {:.0}% render scale",st.fps,d.render_scale*100.));
            ui.add_enabled(d.gpu_ms.is_some(),egui::Checkbox::new(&mut s.desk.studio.adaptive,"Adaptive GPU quality"))
                .on_hover_text("Lower internal resolution at a cut after sustained GPU load. Recover on lighter scenes. Output dimensions stay fixed.");
            if d.gpu_ms.is_none(){ui.small("GPU timestamps unavailable");}
        });
        ui.toggle_value(&mut s.performance_lock, "Lock layout")
            .on_hover_text("Keep this layout and protect pad assignments until unlocked.");
        if !s.performance_lock {
            studio::layout(ui, s, cmd);
        }
    });
    let dock = s.desk.dock;
    if dock == 3 {
        egui::Window::new("Live mixer")
            .default_width(265.)
            .show(ui.ctx(), |ui| mixer(ui, s, st, cmd));
    } else if dock == 1 || dock == 2 {
        let p = if dock == 1 {
            egui::Panel::left("live-mix")
        } else {
            egui::Panel::right("live-mix")
        };
        p.default_size(256.)
            .resizable(!s.performance_lock)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("mixer")
                    .show(ui, |ui| mixer(ui, s, st, cmd));
            });
    }
    egui::ScrollArea::vertical().id_salt("live").show(ui, |ui| {
        let width = ui.available_width();
        let browse = !s.performance_lock
            && ui
                .data(|d| d.get_temp::<bool>(egui::Id::unique("live-browser")))
                .unwrap_or_default();
        let short = browse && ui.available_height() < 720.;
        let gap = ui.spacing().item_spacing.x;
        let w = (width - gap) * 0.5;
        ui.horizontal(|ui| {
            for (slot, index) in [Some(st.scene), cue].into_iter().enumerate() {
                let cap = match s.desk.studio.monitor_height {
                    0 => 290.,
                    x => x.clamp(100, 600) as f32,
                };
                let h = (w * 0.5625).min(if short { 75. } else { cap });
                let (r, response) =
                    ui.allocate_exact_size(egui::vec2(w, h + 27.), egui::Sense::drag());
                if !s.performance_lock
                    && !(slot == 0 && st.countdown.live)
                    && let Some(n) = index
                        .and_then(|i| scenes.get(i))
                        .filter(|n| n.as_str() != "void")
                {
                    response.dnd_set_drag_payload(studio::Drag::Scene(n.clone()));
                    response.on_hover_text("Drag this scene to a pad");
                }
                let p = ui.painter_at(r);
                p.rect_filled(r, 5., CARD);
                let frame = egui::Rect::from_center_size(
                    egui::pos2(r.center().x, r.top() + h / 2.),
                    egui::vec2(h * 16. / 9., h),
                );
                if slot == 0 {
                    if let Some((id, _)) = st.views[0] {
                        image(ui, fit(frame, d.aspect), id);
                    }
                } else if let Some(i) = index {
                    cue_image(ui, frame, st, i);
                }
                let (label, col) = if slot == 0 {
                    ("ON AIR", DANGER)
                } else if d.due.is_some() {
                    ("QUEUED", ACCENT)
                } else if d.preview.is_some() {
                    ("PREVIEW", ACCENT)
                } else {
                    ("AUTO NEXT", ACCENT)
                };
                let badge =
                    egui::Rect::from_min_size(r.min + egui::vec2(7., 7.), egui::vec2(80., 21.));
                p.rect_filled(badge, 4., INSET);
                p.text(
                    badge.center(),
                    egui::Align2::CENTER_CENTER,
                    label,
                    egui::FontId::monospace(11.),
                    col,
                );
                let title = if slot == 0 && st.countdown.live {
                    "New Year"
                } else {
                    index
                        .and_then(|i| st.scene_titles.get(i))
                        .map_or("Choose a scene", String::as_str)
                };
                p.text(
                    r.left_bottom() + egui::vec2(9., -14.),
                    egui::Align2::LEFT_CENTER,
                    title,
                    egui::FontId::proportional(14.),
                    TEXT,
                );
                let desc = if slot == 0 {
                    format!("{} · {}", st.palette_now, st.fx.label())
                } else if let Some(fx) = d.preview_fx {
                    let clean = index
                        .and_then(|i| scenes.get(i))
                        .is_some_and(|n| crate::ai::scene_meta(n).clean);
                    if fx.effective(clean) != fx {
                        "FX bypassed".into()
                    } else {
                        fx.label().into()
                    }
                } else if d.preview.is_none() {
                    st.next_reason.into()
                } else {
                    "Private".into()
                };
                if w > 300. && title.len() < 24 {
                    p.text(
                        r.right_bottom() - egui::vec2(8., 14.),
                        egui::Align2::RIGHT_CENTER,
                        desc,
                        egui::FontId::proportional(11.),
                        MUTED,
                    );
                }
            }
        });
        if !s.performance_lock {
            let (line, handle) = ui.allocate_exact_size(egui::vec2(width, 8.), egui::Sense::drag());
            let handle = handle.on_hover_cursor(egui::CursorIcon::ResizeVertical);
            let col = if handle.hovered() || handle.dragged() {
                ACCENT
            } else {
                BORDER
            };
            ui.painter().rect_filled(
                egui::Rect::from_center_size(line.center(), egui::vec2(58., 3.)),
                2.,
                col,
            );
            if handle.dragged() {
                let h = match s.desk.studio.monitor_height {
                    0 => 290.,
                    x => x as f32,
                };
                s.desk.studio.monitor_height =
                    (h.min(w * 0.5625) + handle.drag_delta().y).clamp(100., 600.) as u32;
            }
            if handle.double_clicked() {
                s.desk.studio.monitor_height = 0;
            }
        }
        transport(ui, st, cmd);
        ui.add_space(6.);
        banks(ui, s, st, scenes, thumbs, want, cmd);
        if dock == 0 {
            ui.separator();
            ui.collapsing("Live mixer · locks · set recorder · history", |ui| {
                mixer(ui, s, st, cmd)
            });
        }
    });
}
fn banks(
    ui: &mut egui::Ui,
    s: &mut Settings,
    st: &Status,
    scenes: &[String],
    thumbs: &mut Textures,
    want: &mut Requests,
    cmd: &mut Vec<UiCommand>,
) {
    let mut bank = s.desk.bank.min(5);
    let rack_id = egui::Id::unique("live-browser");
    let mut show = ui.data(|d| d.get_temp::<bool>(rack_id)).unwrap_or(false);
    ui.horizontal_wrapped(|ui| {
        segmented(
            ui,
            &mut bank,
            &[
                (0, "Scenes"),
                (1, "Looks"),
                (2, "FX"),
                (3, "Drops"),
                (4, "Stream"),
                (5, "Events"),
            ],
        );
        if !s.performance_lock {
            ui.toggle_value(&mut show, "Browse +")
                .on_hover_text("Drag a scene to a pad");
            if ui.available_width() > 125. {
                ui.small("Right-click to edit");
            }
        }
    });
    s.desk.bank = bank;
    ui.data_mut(|d| d.insert_temp(rack_id, show));
    if show && !s.performance_lock {
        studio::rack(ui, s, st, scenes, cmd);
    }
    let colours = [
        ACCENT,
        egui::Color32::from_rgb(159, 145, 245),
        WARN,
        DANGER,
        egui::Color32::from_rgb(87, 216, 161),
    ];
    let cols = if ui.available_width() > 820. { 8 } else { 4 };
    let width =
        (ui.available_width() - ui.spacing().item_spacing.x * (cols - 1) as f32) / cols as f32;
    for row in 0..8 / cols {
        ui.horizontal(|ui| {
            for k in row * cols..(row + 1) * cols {
                let key = 8 * bank + k;
                let mut pad = crate::desk::pad(s, key);
                let col = colours[pad.colour % colours.len()];
                let target = pad.target.clone();
                let scene = target.strip_prefix("scene:");
                let i = scene.and_then(|n| scenes.iter().position(|v| v == n));
                let name = i
                    .and_then(|i| st.scene_titles.get(i))
                    .filter(|_| pad.label.trim().is_empty())
                    .cloned()
                    .unwrap_or_else(|| crate::desk::label(&pad, st));
                let h = if show && !s.performance_lock {
                    66.
                } else if bank == 0 {
                    (width * 0.52).min(120.) + 25.
                } else if s.desk.studio.touch {
                    72.
                } else {
                    51.
                };
                let (r, res) =
                    ui.allocate_exact_size(egui::vec2(width, h), egui::Sense::click_and_drag());
                let p = ui.painter_at(r);
                let active = i.is_some_and(|id| st.scene == id);
                let selected = i.is_some() && i == st.desk.preview;
                p.rect_filled(r, 5., if res.hovered() { HOVER } else { CARD });
                if let Some(n) = scene {
                    let im = egui::Rect::from_min_max(
                        r.min + egui::vec2(1., 1.),
                        r.max - egui::vec2(1., 23.),
                    );
                    if bank == 0 && i.is_some() {
                        if s.desk.studio.motion
                            && let Some((id, _)) =
                                st.views.iter().flatten().find(|(_, idx)| Some(*idx) == i)
                        {
                            image(
                                ui,
                                fit(im, if active { st.desk.aspect } else { 16. / 9. }),
                                *id,
                            );
                        } else {
                            scene_thumb(
                                ui,
                                fit(im, 16. / 9.),
                                &format!("scene:{n}"),
                                1.,
                                thumbs,
                                want,
                                cmd,
                            );
                        }
                    }
                }
                let shade = if active {
                    DANGER
                } else if selected {
                    ACCENT
                } else {
                    col
                };
                p.rect_stroke(
                    r,
                    5.,
                    (
                        if active || selected { 2. } else { 1. },
                        if active || selected { shade } else { BORDER },
                    ),
                    egui::StrokeKind::Inside,
                );
                p.rect_filled(
                    egui::Rect::from_min_size(r.min + egui::vec2(4., 4.), egui::vec2(18., 16.)),
                    3.,
                    INSET,
                );
                p.text(
                    r.min + egui::vec2(13., 12.),
                    egui::Align2::CENTER_CENTER,
                    (k + 1).to_string(),
                    egui::FontId::monospace(11.),
                    shade,
                );
                let font = egui::FontId::proportional(12.);
                p.text(
                    r.left_bottom() + egui::vec2(6., -13.),
                    egui::Align2::LEFT_CENTER,
                    ellipsize(&p, &name, &font, width - 10.),
                    font,
                    shade,
                );
                if !s.performance_lock {
                    if !target.starts_with("fx:") || pad.trigger != 1 {
                        res.dnd_set_drag_payload(studio::Drag::Swap(key));
                    }
                    studio::target(ui, s, key, &res);
                    egui::Popup::context_menu(&res)
                        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                        .show(|ui| {
                            ui.set_width(230.);
                            ui.strong(format!("Pad {} · {}", k + 1, name));
                            if let Some(idx) = i {
                                if ui.button("Preview").clicked() {
                                    cmd.push(UiCommand::Desk(C::Preview(idx)));
                                    ui.close();
                                }
                                let enabled = st.desk.live && !st.desk.rehearse;
                                for (label, when) in [
                                    ("Take now", Launch::Now),
                                    ("Next bar", Launch::Bar),
                                    ("Next phrase", Launch::Phrase),
                                ] {
                                    if ui.add_enabled(enabled, egui::Button::new(label)).clicked() {
                                        cmd.push(UiCommand::Desk(C::TakeScene(idx, when)));
                                        ui.close();
                                    }
                                }
                                if !enabled {
                                    ui.small(if st.desk.rehearse {
                                        "Exit rehearsal to take a scene"
                                    } else {
                                        "Show controls output"
                                    });
                                }
                                ui.separator();
                                let modes = ["Preview", "Take now", "Next bar", "Next phrase"];
                                let current = modes.get(pad.trigger).copied().unwrap_or(modes[0]);
                                ui.menu_button(format!("On pad press · {current}"), |ui| {
                                    for (j, title) in modes.into_iter().enumerate() {
                                        if ui.selectable_value(&mut pad.trigger, j, title).clicked()
                                        {
                                            ui.close();
                                        }
                                    }
                                });
                            }
                            ui.separator();
                            ui.small("Pad settings");
                            ui.text_edit_singleline(&mut pad.label);
                            ui.horizontal(|ui| {
                                for (j, c) in colours.iter().enumerate() {
                                    if ui.add(egui::Button::new("  ").fill(*c)).clicked() {
                                        pad.colour = j;
                                    }
                                }
                            });
                            ui.menu_button("Scene", |ui| {
                                egui::ScrollArea::vertical()
                                    .max_height(250.)
                                    .show(ui, |ui| {
                                        for (i, id) in scenes
                                            .iter()
                                            .enumerate()
                                            .filter(|(_, n)| n.as_str() != "void")
                                        {
                                            if ui
                                                .button(st.scene_titles.get(i).unwrap_or(id))
                                                .clicked()
                                            {
                                                pad.target = format!("scene:{id}");
                                                pad.trigger = 0;
                                                ui.close();
                                            }
                                        }
                                    });
                            });
                            ui.menu_button("Look", |ui| {
                                for l in &st.looks {
                                    if ui.button(&l.name).clicked() {
                                        pad.target = format!("look:{}", l.id);
                                        ui.close();
                                    }
                                }
                            });
                            ui.menu_button("Effect", |ui| {
                                for f in Fx::ALL {
                                    if ui.button(f.label()).clicked() {
                                        pad.target = format!("fx:{f:?}");
                                        pad.trigger = 0;
                                        ui.close();
                                    }
                                }
                            });
                            ui.menu_button("Action", |ui| {
                                egui::ScrollArea::vertical()
                                    .max_height(240.)
                                    .show(ui, |ui| {
                                        for a in Action::ALL.into_iter().filter(|a| {
                                            !a.is_hold()
                                                && !matches!(
                                                    a,
                                                    Action::Strobe | Action::ReloadShaders
                                                )
                                        }) {
                                            if ui.button(a.label()).clicked() {
                                                pad.target = format!("act:{a:?}");
                                                ui.close();
                                            }
                                        }
                                    });
                            });
                            if pad.target.starts_with("fx:") {
                                ui.selectable_value(&mut pad.trigger, 0, "Latch");
                                ui.selectable_value(&mut pad.trigger, 1, "While held");
                            }
                            ui.small(format!("Bind Live pad {} under Keys or MIDI.", k + 1));
                            if ui.button("Restore pad").clicked() {
                                s.desk.pads.remove(&key);
                                ui.close();
                            } else if pad != crate::desk::pad(s, key) {
                                s.desk.pads.insert(key, pad.clone());
                            }
                        });
                }
                let hold = pad.trigger == 1 && pad.target.starts_with("fx:");
                if !res.context_menu_opened() {
                    if hold
                        && res.is_pointer_button_down_on()
                        && ui.input(|i| i.pointer.primary_pressed())
                    {
                        ui.ctx()
                            .data_mut(|d| d.insert_temp(egui::Id::unique("live-hold"), true));
                        cmd.push(UiCommand::Do(crate::desk::buttons()[k]));
                    } else if !hold && res.clicked() {
                        cmd.push(UiCommand::Do(crate::desk::buttons()[k]));
                    }
                }
                let mode = if scene.is_some() {
                    ["Preview", "Take now", "Next bar", "Next phrase"]
                        .get(pad.trigger)
                        .copied()
                        .unwrap_or("Preview")
                } else if target.starts_with("fx:") && pad.trigger == 1 {
                    "While held"
                } else {
                    "Press"
                };
                res.on_hover_text(format!("{name} · {mode}"));
            }
        });
    }
    if ui.input(|i| !i.pointer.primary_down())
        && ui
            .ctx()
            .data_mut(|d| d.remove_temp::<bool>(egui::Id::unique("live-hold")))
            .is_some()
    {
        cmd.push(UiCommand::ReleasePad);
    }
}
