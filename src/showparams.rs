//! Per-scene controls. Native shows register parameters in the same order
//! used by the renderer, desktop controls and remote.

use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;

use serde::Deserialize;

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ParamDef {
    pub id: String,
    pub label: String,
    pub min: f32,
    pub max: f32,
    #[serde(rename = "def")]
    pub default: f32,
}

/// Ids of the built-in controls (Settings keys).
pub const SPEED: &str = "speed";
pub const REACT: &str = "react";

fn builtin() -> [ParamDef; 2] {
    [
        ParamDef { id: SPEED.into(), label: "Speed".into(), min: 0.25, max: 2.5, default: 1.0 },
        ParamDef { id: REACT.into(), label: "Reactivity".into(), min: 0.0, max: 3.0, default: 1.0 },
    ]
}

/// Native 3D shows' own params, by scene (`register_native`).
static NATIVE: Mutex<Option<HashMap<String, Vec<ParamDef>>>> = Mutex::new(None);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// A native 3D scene and its show's own params (render.rs, on load).
pub fn register_native(scene: &str, params: Vec<ParamDef>) {
    lock(&NATIVE).get_or_insert_with(HashMap::new).insert(scene.to_string(), params);
}

fn native_defs(scene: &str) -> Option<Vec<ParamDef>> {
    lock(&NATIVE).as_ref().and_then(|m| m.get(scene).cloned())
}

/// Every control of the scene, in the order the panel, the remote and
/// `SetKey::SceneCtl` index them; empty for scenes without show controls.
pub fn defs(scene: &str) -> Vec<ParamDef> {
    if let Some(own) = native_defs(scene) {
        let [sp, re, ..] = builtin();
        [sp, re].into_iter().chain(own).collect()
    } else {
        Vec::new()
    }
}

/// Does this scene have controls at all?
pub fn has_controls(scene: &str) -> bool {
    lock(&NATIVE).as_ref().is_some_and(|m| m.contains_key(scene))
}

/// A control's current value (its default when unset), clamped to range.
pub fn value(saved: &BTreeMap<String, BTreeMap<String, f32>>, scene: &str, def: &ParamDef) -> f32 {
    saved
        .get(scene)
        .and_then(|m| m.get(&def.id))
        .copied()
        .filter(|v| v.is_finite())
        .unwrap_or(def.default)
        .clamp(def.min, def.max)
}

/// Playback controls and native shader parameters for the on-air scene.
#[derive(Clone, Debug, PartialEq)]
pub struct Tweak {
    pub speed: f32,
    pub react: f32,
    /// Show-specific values in registration order.
    pub knobs: Vec<f32>,
}

impl Default for Tweak {
    fn default() -> Self {
        Tweak { speed: 1.0, react: 1.0, knobs: Vec::new() }
    }
}

pub fn tweak(saved: &BTreeMap<String, BTreeMap<String, f32>>, scene: &str) -> Tweak {
    let Some(own) = native_defs(scene) else { return Tweak::default() };
    let [sp, re] = builtin();
    Tweak {
        speed: value(saved, scene, &sp),
        react: value(saved, scene, &re),
        knobs: own.iter().map(|d| value(saved, scene, d)).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unset_values_are_defaults_and_saved_ones_clamp() {
        let mut saved = BTreeMap::new();
        let [sp, re, ..] = builtin();
        assert_eq!(value(&saved, "spectrum_3d", &sp), 1.0);
        saved.insert("spectrum_3d".to_string(), BTreeMap::from([(SPEED.to_string(), 9.0)]));
        assert_eq!(value(&saved, "spectrum_3d", &sp), 2.5);
        assert_eq!(value(&saved, "spectrum_3d", &re), 1.0);
        assert_eq!(tweak(&saved, "tunnel"), Tweak::default());
        // A native show: Speed, Reactivity and its own knobs, no look.
        let glow = ParamDef { id: "glow".into(), label: "Glow".into(), min: 0.2, max: 2.0, default: 1.0 };
        register_native("native_test", vec![glow]);
        assert!(has_controls("native_test"));
        let ids: Vec<_> = defs("native_test").into_iter().map(|d| d.id).collect();
        assert_eq!(ids, ["speed", "react", "glow"]);
        saved.insert("native_test".to_string(), BTreeMap::from([("glow".to_string(), 1.5), (SPEED.to_string(), 2.0)]));
        assert_eq!(tweak(&saved, "native_test"), Tweak { speed: 2.0, react: 1.0, knobs: vec![1.5] });
    }
}
