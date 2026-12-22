use crate::ai::choices::{Choices, available};
use crate::config::Fx;
use crate::ui_theme as t;

#[derive(Default)]
pub(super) struct Picker {
    fx_tab: bool,
    search: String,
    disabled_only: bool,
}

impl Picker {
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        choices: &mut Choices,
        camera: bool,
        scenes: &[String],
        titles: &[String],
    ) -> bool {
        let ready: Vec<_> = scenes
            .iter()
            .enumerate()
            .filter(|(_, n)| available(n, camera))
            .collect();
        let count = ready
            .iter()
            .filter(|(_, n)| !choices.disabled_scenes.contains(*n))
            .count();
        let fx = Fx::ALL
            .into_iter()
            .filter(|&f| f != Fx::Off)
            .collect::<Vec<_>>();
        let fx_count = fx
            .iter()
            .filter(|f| !choices.disabled_fx.contains(f))
            .count();
        ui.separator();
        ui.horizontal(|ui| {
            ui.selectable_value(
                &mut self.fx_tab,
                false,
                format!("Scenes  {count}/{}", ready.len()),
            );
            ui.selectable_value(
                &mut self.fx_tab,
                true,
                format!("FX  {fx_count}/{}", fx.len()),
            );
        });
        ui.small("Saved for future AI builds. Live controls and existing shows stay unchanged.");
        if self.fx_tab {
            ui.horizontal(|ui| {
                if ui.small_button("Enable all").clicked() {
                    choices.disabled_fx.clear();
                    choices.disable_auto_fx = false;
                }
                if ui.small_button("Disable all").clicked() {
                    choices.disabled_fx.clone_from(&fx);
                    choices.disable_auto_fx = true;
                }
            });
            ui.columns(3, |columns| {
                for (i, f) in fx.into_iter().enumerate() {
                    let mut enabled = !choices.disabled_fx.contains(&f);
                    if columns[i % 3].checkbox(&mut enabled, f.label()).changed() {
                        if enabled {
                            choices.disabled_fx.retain(|&x| x != f);
                        } else {
                            choices.disabled_fx.push(f);
                        }
                    }
                }
            });
            let mut auto = choices.auto_allowed();
            let unrestricted = choices.disabled_fx.is_empty();
            if ui
                .add_enabled(
                    unrestricted,
                    egui::Checkbox::new(&mut auto, "Allow Auto FX"),
                )
                .changed()
            {
                choices.disable_auto_fx = !auto;
            }
            if !unrestricted {
                ui.small("Auto FX stays off while any transform is disabled.");
            }
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.search)
                        .desired_width(180.0)
                        .hint_text("Find a scene…"),
                );
                if !self.search.is_empty() && ui.small_button("Clear").clicked() {
                    self.search.clear();
                }
                ui.checkbox(&mut self.disabled_only, "Disabled only");
            });
            let filter = self.search.trim().to_lowercase();
            let shown: Vec<_> = ready
                .iter()
                .copied()
                .filter(|(i, n)| {
                    (!self.disabled_only || choices.disabled_scenes.contains(*n))
                        && (filter.is_empty()
                            || n.to_lowercase().contains(&filter)
                            || titles
                                .get(*i)
                                .is_some_and(|s| s.to_lowercase().contains(&filter)))
                })
                .collect();
            ui.horizontal(|ui| {
                ui.small(format!("{} shown", shown.len()));
                if ui.small_button("Enable shown").clicked() {
                    for &(_, n) in &shown {
                        choices.disabled_scenes.remove(n);
                    }
                }
                if ui.small_button("Disable shown").clicked() {
                    choices
                        .disabled_scenes
                        .extend(shown.iter().map(|(_, n)| (*n).clone()));
                }
                if ui.small_button("Reset all scenes").clicked() {
                    choices.disabled_scenes.clear();
                }
            });
            let area = egui::ScrollArea::vertical()
                .id_salt("ai_scene_pool")
                .max_height(168.0)
                .auto_shrink([false, false]);
            if shown.is_empty() {
                ui.small("No matching scenes.");
            }
            area.show_rows(ui, ui.spacing().interact_size.y, shown.len(), |ui, rows| {
                for row in rows {
                    let (i, name) = shown[row];
                    let title = titles.get(i).unwrap_or(name);
                    let mut enabled = !choices.disabled_scenes.contains(name);
                    let checkbox = egui::Checkbox::new(&mut enabled, title.as_str());
                    if ui.add(checkbox).on_hover_text(name).changed() {
                        if enabled {
                            choices.disabled_scenes.remove(name);
                        } else {
                            choices.disabled_scenes.insert(name.clone());
                        }
                    }
                }
            });
        }
        let can_build = ready
            .iter()
            .any(|(_, n)| n.as_str() != "void" && !choices.disabled_scenes.contains(*n));
        if !can_build {
            ui.colored_label(t::WARN, "Enable at least one available scene besides Void.");
        }
        ui.separator();
        can_build
    }
}
