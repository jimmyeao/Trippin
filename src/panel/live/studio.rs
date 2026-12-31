use super::*;
use crate::desk::studio::*;
#[derive(Clone)]
pub(super) enum Drag {
    Scene(String),
    Swap(usize),
}
pub(super) fn target(ui: &mut egui::Ui, s: &mut Settings, key: usize, res: &egui::Response) {
    if s.performance_lock {
        return;
    }
    if res.dnd_hover_payload::<Drag>().is_some() {
        ui.painter().rect_stroke(
            res.rect.expand(2.),
            6.,
            (2., ACCENT),
            egui::StrokeKind::Outside,
        );
    }
    if let Some(data) = res.dnd_release_payload::<Drag>() {
        match data.as_ref() {
            Drag::Scene(id) => {
                s.desk.pads.insert(
                    key,
                    crate::desk::Pad {
                        target: format!("scene:{id}"),
                        colour: key / 8 % 5,
                        ..Default::default()
                    },
                );
            }
            Drag::Swap(from) if *from != key => {
                let (a, b) = (crate::desk::pad(s, *from), crate::desk::pad(s, key));
                s.desk.pads.insert(*from, b);
                s.desk.pads.insert(key, a);
            }
            _ => {}
        }
    }
}

pub(super) fn popup(ui: &mut egui::Ui, label: &str, body: impl FnOnce(&mut egui::Ui)) {
    let b = ui.button(label);
    egui::Popup::menu(&b)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(body);
}
pub(super) fn layout(ui: &mut egui::Ui, s: &mut Settings, cmd: &mut Vec<UiCommand>) {
    popup(ui, "Layout", |ui| {
        ui.set_min_width(252.);
        if ui
            .button("Toggle desk fullscreen   ·   Esc to exit")
            .clicked()
        {
            cmd.push(UiCommand::DeskScreen);
            ui.close();
        }
        ui.checkbox(&mut s.desk.studio.touch, "Large touch controls");
        ui.checkbox(&mut s.desk.studio.motion, "Animate on-air and preview pads");
        ui.label("Monitor height");
        let h = &mut s.desk.studio.monitor_height;
        ui.horizontal(|ui| {
            if ui.selectable_label(*h == 0, "Auto").clicked() {
                *h = 0;
            }
            let mut val = if *h == 0 { 240 } else { *h };
            if ui
                .add(egui::Slider::new(&mut val, 100..=600).suffix(" px"))
                .changed()
            {
                *h = val;
            }
        });
        ui.label("Mixer position");
        ui.horizontal(|ui| {
            for (k, n) in ["Below", "Left", "Right", "Float"].iter().enumerate() {
                ui.selectable_value(&mut s.desk.dock, k, *n);
            }
        });
        ui.separator();
        ui.strong("Saved layouts");
        let id = ui.scope_id().with("layout-name");
        let mut name = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
        ui.add(
            egui::TextEdit::singleline(&mut name)
                .hint_text("Name this layout")
                .char_limit(32),
        );
        let key = name.trim();
        let exists = s.desk.studio.layouts.contains_key(key);
        if ui
            .add_enabled(
                !key.is_empty(),
                egui::Button::new(if exists {
                    "Replace named layout"
                } else {
                    "Save pads and layout"
                }),
            )
            .clicked()
        {
            let layout = Layout::capture(s);
            s.desk.studio.layouts.insert(key.to_owned(), layout);
            name.clear();
        }
        ui.data_mut(|d| d.insert_temp(id, name));
        let mut recall = None;
        let mut remove = None;
        for key in s.desk.studio.layouts.keys() {
            ui.horizontal(|ui| {
                if ui.button(key).clicked() {
                    recall = Some(key.clone());
                }
                ui.menu_button("…", |ui| {
                    if ui.button("Delete layout").clicked() {
                        remove = Some(key.clone());
                        ui.close();
                    }
                });
            });
        }
        if let Some(key) = recall {
            s.desk.studio.layouts[&key].clone().apply(&mut s.desk);
            ui.close();
        }
        if let Some(key) = remove {
            s.desk.studio.layouts.remove(&key);
        }
    });
}
fn choose(ui: &mut egui::Ui, label: &str, val: &mut usize, names: &[&str]) {
    // A ComboBox takes over egui's popup slot, dismissing the parent menu.
    // Keep the choices inline so several filters can be combined in one visit.
    ui.horizontal_wrapped(|ui| {
        ui.add_sized([58., 20.], egui::Label::new(egui::RichText::new(label).small()));
        for (i, n) in names.iter().enumerate() {
            ui.selectable_value(val, i, if i == 0 { "Any" } else { *n });
        }
    });
}

pub(in crate::panel) fn filters(ui: &mut egui::Ui, s: &mut Settings) -> Filter {
    let id = egui::Id::unique("scene-facets");
    let mut f = ui.data(|d| d.get_temp::<Filter>(id)).unwrap_or_default();
    let mut name = ui
        .data(|d| d.get_temp::<String>(id.with("name")))
        .unwrap_or_default();
    let mut stars = f.stars as usize;
    ui.horizontal_wrapped(|ui| {
        popup(
            ui,
            if f == Filter::default() {
                "Filters"
            } else {
                "Filters •"
            },
            |ui| {
                ui.set_width((ui.ctx().content_rect().width() - 32.).clamp(245., 412.));
                ui.spacing_mut().item_spacing.x = 4.;
                choose(ui, "Energy", &mut f.energy, &ENERGY);
                choose(ui, "Motion", &mut f.motion, &MOTION);
                choose(ui, "Subject", &mut f.kind, &KIND);
                choose(ui, "Colour", &mut f.colour, &COLOUR);
                choose(ui, "History", &mut f.played, &PLAYED);
                choose(ui, "Rating", &mut stars, &["Any rating", "1+", "2+", "3+", "4+", "5"]);
                f.stars = stars as u8;
                ui.small("Rate on a tile or right-click a Browse result.");
                ui.separator();
                ui.strong("Smart collections");
                ui.add(
                    egui::TextEdit::singleline(&mut name)
                        .hint_text("Name this filter")
                        .char_limit(32),
                );
                let key = name.trim();
                let save = if s.desk.studio.collections.contains_key(key) {
                    "Update collection"
                } else {
                    "Save collection"
                };
                if ui
                    .add_enabled(!key.is_empty(), egui::Button::new(save))
                    .clicked()
                {
                    s.desk.studio.collections.insert(key.into(), f.clone());
                    name.clear();
                }
                let mut remove = None;
                for (k, filter) in &s.desk.studio.collections {
                    ui.horizontal(|ui| {
                        if ui.button(k).clicked() {
                            f = filter.clone();
                            ui.close();
                        }
                        ui.menu_button("…", |ui| {
                            if ui.button("Delete collection").clicked() {
                                remove = Some(k.clone());
                                ui.close();
                            }
                        });
                    });
                }
                if let Some(k) = remove {
                    s.desk.studio.collections.remove(&k);
                }
            },
        );
        if f != Filter::default() {
            for (k, labels) in [
                (f.energy, &ENERGY[..]),
                (f.motion, &MOTION[..]),
                (f.kind, &KIND[..]),
                (f.colour, &COLOUR[..]),
                (f.played, &PLAYED[..]),
            ] {
                if k > 0
                    && let Some(label) = labels.get(k)
                {
                    ui.colored_label(ACCENT, *label);
                }
            }
            if f.stars > 0 {
                ui.small(format!("Rated {}+", f.stars));
            }
            if ui.small_button("Clear filters").clicked() {
                f = Filter::default();
            }
        }
    });
    ui.data_mut(|d| {
        d.insert_temp(id, f.clone());
        d.insert_temp(id.with("name"), name);
    });
    f
}
pub(in crate::panel) fn rating(ui: &mut egui::Ui, s: &mut Settings, id: &str) {
    let old = s.desk.studio.ratings.get(id).copied().unwrap_or(0);
    ui.horizontal(|ui| {
        ui.label("Rate");
        for k in 1..=5 {
            if ui.selectable_label(old == k, k.to_string()).clicked() {
                s.desk.studio.ratings.insert(id.into(), k);
                ui.close();
            }
        }
        if old > 0 && ui.small_button("Clear").clicked() {
            s.desk.studio.ratings.remove(id);
            ui.close();
        }
    });
}
pub(super) fn rack(
    ui: &mut egui::Ui,
    s: &mut Settings,
    st: &Status,
    scenes: &[String],
    cmd: &mut Vec<UiCommand>,
) {
    let id = ui.scope_id().with("rack");
    let mut search = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
    let f = ui
        .horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut search)
                    .hint_text("Find a scene")
                    .desired_width(160.),
            );
            let f = filters(ui, s);
            if ui.available_width() > 165. {
                ui.small("Drag to assign · Click to cue");
            }
            f
        })
        .inner;
    let q = search.to_lowercase();
    ui.data_mut(|d| d.insert_temp(id, search));
    let results: Vec<_> = scenes
        .iter()
        .enumerate()
        .filter(|(i, n)| {
            n.as_str() != "void"
                && crate::camera::scene_visible(n, !s.camera.is_empty())
                && (q.is_empty()
                    || n.contains(&q)
                    || st
                        .scene_titles
                        .get(*i)
                        .is_some_and(|n| n.to_lowercase().contains(&q)))
                && f.matches(
                    n,
                    s.desk.studio.ratings.get(*n).copied().unwrap_or(0),
                    st.desk.recent.contains(i),
                )
        })
        .collect();
    if results.is_empty() {
        ui.small("No matching scenes");
        return;
    }
    let cols = ((ui.available_width() / 147.) as usize).max(1);
    let w = (ui.available_width() - 14. - ui.spacing().item_spacing.x * (cols - 1) as f32)
        / cols as f32;
    egui::ScrollArea::vertical()
        .id_salt("source-rack")
        .max_height(if s.desk.studio.touch { 88. } else { 74. })
        .show_rows(
            ui,
            if s.desk.studio.touch { 40. } else { 28. },
            results.len().div_ceil(cols),
            |ui, rows| {
                for row in rows {
                    ui.horizontal(|ui| {
                        for &(i, n) in results.iter().skip(row * cols).take(cols) {
                            let title = st.scene_titles.get(i).unwrap_or(n);
                            let r = ui.add_sized(
                                [w, 28.],
                                egui::Button::new(title)
                                    .truncate()
                                    .sense(egui::Sense::click_and_drag()),
                            );
                            r.dnd_set_drag_payload(Drag::Scene(n.clone()));
                            if r.clicked() {
                                cmd.push(UiCommand::Desk(C::Preview(i)));
                            }
                            r.context_menu(|ui| rating(ui, s, n));
                        }
                    });
                }
            },
        );
}
