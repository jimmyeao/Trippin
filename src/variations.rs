//! Live Auto borrows a native scene's controls for one visit. It never
//! writes them into Settings, consumes the scene queue or recalls layers.
use crate::{
    config::{Mode, Settings},
    looks::SavedLook,
    showparams,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
    time::Instant,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Role {
    Rotation,
    Drop,
}

type Controls = BTreeMap<String, f32>;
type Preset = (&'static str, &'static [(&'static str, f32)]);

/// Camera and material alternatives, deliberately leaving speed, brightness
/// and the rig's colour choices alone. Drop versions never play on a grid cut.
fn preset(scene: &str, role: Role) -> Option<Preset> {
    use Role::*;
    Some(match (scene, role) {
        ("cdj_3d", Rotation) => ("Player detail", &[("detail", 1.)]),
        ("decks_3d", Rotation) => ("Vinyl detail", &[("detail", 1.)]),
        ("spectrum_3d", Rotation) => (
            "Twisting rings",
            &[("height", 0.62), ("zoom", 0.83), ("spinamt", 0.55), ("formation", 1.)],
        ),
        ("spectrum_3d", Drop) => (
            "High crown",
            &[("height", 1.6), ("zoom", 1.18), ("spinamt", 1.28), ("formation", 0.85)],
        ),
        ("basscore_3d", Rotation) => (
            "Wave petals",
            &[("zoom", 0.78), ("shafts", 0.55), ("ripple", 1.25), ("formation", 0.8)],
        ),
        ("basscore_3d", Drop) => (
            "Rolling impact",
            &[("zoom", 1.2), ("kickrings", 1.5), ("shafth", 1.45), ("formation", 1.)],
        ),
        ("midnight_manta_3d", Rotation) => (
            "Wide glide",
            &[("distance", 1.12), ("stroke", 1.22), ("bank", 1.25)],
        ),
        ("chladni_3d", Rotation) => (
            "Folded plate",
            &[("depth", 1.7), ("zoom", 1.1), ("spinamt", 0.65)],
        ),
        ("chladni_3d", Drop) => (
            "Deep ripples",
            &[("depth", 1.45), ("ripple", 1.8), ("zoom", 1.22)],
        ),
        ("fluid_3d", Rotation) => (
            "Ink ribbons",
            &[("splatSize", 0.55), ("swirl", 24.), ("dyeLife", 2.5), ("formation", 1.)],
        ),
        ("fluid_3d", Drop) => (
            "Broad plumes",
            &[("splatSize", 1.5), ("swirl", 56.), ("force", 1.25), ("formation", 0.74)],
        ),
        ("tunnel_3d", Rotation) => (
            "Open bore",
            &[("width", 1.35), ("ribs", 0.4), ("roll", 0.35)],
        ),
        ("tunnel_3d", Drop) => (
            "Ribbed bend",
            &[("bend", 1.35), ("ribs", 1.65), ("roll", 0.55)],
        ),
        _ => return None,
    })
}

pub fn has_drop(scene: &str) -> bool {
    preset(scene, Role::Drop).is_some()
}

pub fn built_in(scene: &str, role: Role) -> Option<(&'static str, Controls)> {
    let (name, values) = preset(scene, role)?;
    Some((
        name,
        values.iter().map(|&(id, v)| (id.to_owned(), v)).collect(),
    ))
}

#[derive(Debug)]
pub struct Active {
    pub label: String,
    pub values: Controls,
    scene: String,
    started: Instant,
    original: Option<Controls>,
}

impl Active {
    pub fn applies(&self, scene: &str, s: &Settings) -> bool {
        scene == self.scene && s.show_params.get(scene) == self.original.as_ref()
    }

    // Only use on a frame/status copy, never on the persisted rig.
    pub fn overlay(&self, scene: &str, s: &mut Settings) {
        if self.applies(scene, s) {
            s.show_params.insert(scene.to_owned(), self.values.clone());
        }
    }
}

#[derive(Default)]
pub struct Variations {
    pub active: Option<Arc<Active>>,
    visits: HashMap<(String, Role), usize>,
}

impl Variations {
    pub fn update(
        &mut self,
        scene: &str,
        started: Instant,
        settings: &Settings,
        live: bool,
        arrival: Option<Role>,
        looks: impl FnOnce() -> Vec<SavedLook>,
    ) {
        if !live
            || settings.mode != Mode::Auto
            || !settings.random_order
            || !settings.auto_variations
        {
            self.active = None;
            return;
        }
        if self
            .active
            .as_ref()
            .is_some_and(|a| a.started != started || !a.applies(scene, settings))
        {
            self.active = None;
        }
        let Some(role) = arrival else { return };
        self.active = None;
        if !showparams::has_controls(scene) {
            return;
        }
        let looks = looks();
        let mut options: Vec<_> = looks
            .iter()
            .filter(|l| {
                l.scene.as_deref() == Some(scene)
                    && l.controls.is_some()
                    && l.variation == Some(role)
            })
            .collect();
        options.sort_by_key(|l| &l.id);
        let original = settings.show_params.get(scene);
        let (label, values) = if !options.is_empty() {
            let visit = self.visits.entry((scene.to_owned(), role)).or_default();
            // A single regular look alternates with the operator's base shot.
            let i = *visit
                % if role == Role::Rotation && options.len() == 1 {
                    2
                } else {
                    options.len()
                };
            *visit += 1;
            let Some(l) = options.get(i) else { return };
            (l.name.clone(), l.controls.clone().unwrap_or_default())
        } else {
            if original.is_some_and(|m| !m.is_empty()) {
                return;
            }
            let Some((name, values)) = built_in(scene, role) else {
                return;
            };
            let visit = self.visits.entry((scene.to_owned(), role)).or_default();
            *visit += 1;
            if role == Role::Rotation && *visit % 2 == 0 {
                return;
            }
            (name.to_owned(), values)
        };
        let values = showparams::defs(scene)
            .into_iter()
            .filter_map(|d| {
                let v = values.get(&d.id).copied().filter(|v| v.is_finite())?;
                Some((d.id, v.clamp(d.min, d.max)))
            })
            .collect();
        self.active = Some(Arc::new(Active {
            scene: scene.to_owned(),
            started,
            label,
            values,
            original: original.cloned(),
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_preset_matches_the_registered_controls() {
        for id in [
            "spectrum", "basscore", "chladni", "tunnel", "fluid", "cdj", "decks", "midnight_manta",
        ] {
            let defs = crate::native3d::params_of(id);
            for role in [Role::Rotation, Role::Drop] {
                let scene = format!("{id}_3d");
                let Some((_, values)) = built_in(&scene, role) else {
                    assert!(role == Role::Drop && matches!(id, "cdj" | "decks" | "midnight_manta"));
                    continue;
                };
                for (key, v) in values {
                    assert!(
                        defs.iter()
                            .any(|d| d.id == key && (d.min..=d.max).contains(&v)),
                        "{scene} {key}"
                    );
                }
            }
        }
    }

    #[test]
    fn repeat_visits_alternate_and_custom_edits_win() {
        let id = "tunnel_3d";
        showparams::register_native(id, crate::native3d::params_of("tunnel"));
        let mut s = Settings::default();
        let mut v = Variations::default();
        let start = Instant::now();
        v.update(id, start, &s, true, Some(Role::Rotation), Vec::new);
        let mut frame = s.clone();
        v.active.as_ref().unwrap().overlay(id, &mut frame);
        assert_eq!(frame.show_params[id]["width"], 1.35);
        assert!(!s.show_params.contains_key(id));
        v.update(id, start, &s, true, None, || panic!());
        assert!(v.active.is_some());
        v.update(id, start, &s, true, Some(Role::Rotation), Vec::new);
        assert!(v.active.is_none());
        v.update(id, start, &s, true, Some(Role::Drop), Vec::new);
        assert_eq!(v.active.as_ref().unwrap().label, "Ribbed bend");
        s.show_params
            .entry(id.into())
            .or_default()
            .insert("width".into(), 1.13);
        v.update(id, start, &s, true, None, Vec::new);
        assert!(v.active.is_none());
        v.update(id, start, &s, true, Some(Role::Drop), Vec::new);
        assert!(v.active.is_none());
    }
}

#[cfg(test)]
mod saved {
    use super::*;
    #[test]
    fn old_looks_stay_out_and_assignments_survive_serialization() {
        let mut l: SavedLook =
            serde_json::from_str(r#"{"version":1,"name":"Angle","controls":{}}"#).unwrap();
        assert_eq!(l.variation, None);
        l.variation = Some(Role::Drop);
        assert_eq!(
            serde_json::from_slice::<SavedLook>(&serde_json::to_vec(&l).unwrap()).unwrap(),
            l
        );
    }

    #[test]
    fn assigned_looks_cycle_only_in_their_role_without_recalling_any_layers() {
        let id = "test_auto_look";
        showparams::register_native(id, vec![]);
        let mut s = Settings::default();
        let mut v = Variations::default();
        let start = Instant::now();
        let looks = || {
            [
                ("ring", Role::Drop, 2.),
                ("soft", Role::Rotation, 0.7),
                ("surge", Role::Drop, 9.),
            ]
            .into_iter()
            .map(|(name, role, speed)| SavedLook {
                name: name.into(),
                id: name.into(),
                scene: Some(id.into()),
                variation: Some(role),
                controls: Some([("speed".into(), speed), ("bogus".into(), 0.)].into()),
                palette: Some("ice".into()),
                ..Default::default()
            })
            .collect()
        };
        for (role, speed) in [(Role::Drop, 2.), (Role::Rotation, 0.7), (Role::Drop, 2.5)] {
            v.update(id, start, &s, true, Some(role), looks);
            let mut frame = s.clone();
            v.active.as_ref().unwrap().overlay(id, &mut frame);
            assert_eq!(frame.show_params[id]["speed"], speed);
            assert_eq!(frame.show_params[id].len(), 1);
            assert_eq!(s.palette, frame.palette);
        }
        v.update(id, start, &s, false, Some(Role::Drop), || panic!());
        assert!(v.active.is_none());
        s.auto_variations = false;
        v.update(id, start, &s, true, Some(Role::Rotation), || panic!());
        assert!(v.active.is_none());
    }
}
