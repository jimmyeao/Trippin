//! Measure native heavy scenes on this GPU and flag those below 30 fps.

use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Slower than this and the scene leaves rotation (30 fps).
pub const MAX_MS: f64 = 1000.0 / 30.0;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Report {
    /// Unix seconds when the check finished (displayed in Settings).
    pub checked: u64,
    /// Render size the numbers were measured at, so stale results are
    /// recognisable after a resolution change.
    pub size: (u32, u32),
    /// `@heavy` scenes: mean ms per rendered frame.
    pub ms: BTreeMap<String, f64>,
}

impl Report {
    pub fn path() -> PathBuf {
        crate::config::data_dir().join("perf.json")
    }

    pub fn load() -> Self {
        std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(Self::path(), s);
        }
    }

    /// Scenes measured below 30 fps-equivalent, for the picker's "slow"
    /// flag and the auto-deselect.
    pub fn slow(&self) -> Vec<String> {
        self.ms
            .iter()
            .filter(|(_, ms)| **ms > MAX_MS)
            .map(|(n, _)| n.clone())
            .collect()
    }
}

/// Frames skipped after a cut before sampling (pipeline warm-up, the
/// fade-in, and vsync queue refill).
const WARM: u32 = 30;
/// wgpu scenes: samples per scene — ~1 s at 60 fps.
const SAMPLES: usize = 60;

/// Per-scene timing state driven from the render loop.
pub struct Check {
    /// Compiled heavy scenes left to measure, by renderer index.
    pub queue: VecDeque<usize>,
    /// The scene under test now (None = between scenes).
    pub cur: Option<usize>,
    /// Scene ids, parallel with the renderer list — progress + report keys.
    pub names: Vec<String>,
    /// Display titles for the progress line, same index-space as `names`.
    pub titles: Vec<String>,
    /// The user's scene before the check — restored on finish/cancel.
    pub home: usize,
    /// Warm-up frames remaining before wgpu sampling starts.
    pub warm: u32,
    /// wgpu scenes: collected per-frame ms.
    pub dts: Vec<f32>,
    pub rep: Report,
    pub total: usize,
    pub done: usize,
}

impl Check {
    pub fn new(r: &crate::render::Renderer, home: usize) -> Self {
        let names = r.scene_names();
        let heavy = r.scene_heavy();
        let compiled: std::collections::HashSet<usize> =
            r.usable_scenes().into_iter().collect();
        let queue: VecDeque<usize> = (0..names.len())
            .filter(|&i| compiled.contains(&i) && heavy[i])
            .collect();
        Self {
            total: queue.len(),
            queue,
            cur: None,
            titles: r.scene_titles(),
            names,
            home,
            warm: WARM,
            dts: Vec::with_capacity(SAMPLES),
            rep: Report::default(),
            done: 0,
        }
    }

    /// Pop the next scene to test; resets the per-scene timers.
    pub fn advance(&mut self) -> Option<usize> {
        self.cur = self.queue.pop_front();
        if self.cur.is_some() {
            self.warm = WARM;
            self.dts.clear();
        }
        self.cur
    }

    /// "(done/total) current scene" for the Settings progress line — the
    /// current scene's display title, falling back to the id.
    pub fn prog(&self) -> (u32, u32, String) {
        let cur = self
            .cur
            .map(|i| {
                self.titles
                    .get(i)
                    .cloned()
                    .unwrap_or_else(|| self.names[i].clone())
            })
            .unwrap_or_default();
        (self.done as u32, self.total as u32, cur)
    }

    /// wgpu scene: skip the warm-up, then collect per-frame ms; returns the
    /// mean once enough samples are in.
    pub fn step_wgpu(&mut self, dt_ms: f32) -> Option<f64> {
        if self.warm > 0 {
            self.warm -= 1;
            return None;
        }
        self.dts.push(dt_ms);
        (self.dts.len() >= SAMPLES).then(|| {
            self.dts.iter().map(|v| *v as f64).sum::<f64>() / self.dts.len() as f64
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_player_fps_does_not_disable_native_replacements() {
        let rep: Report = serde_json::from_str(r#"{"fps":{"unity_stage":0.0}}"#).unwrap();
        assert!(rep.slow().is_empty());
    }

    #[test]
    fn slow_marks_only_under_threshold() {
        let mut rep = Report::default();
        rep.ms.insert("cheap".into(), 8.0);
        rep.ms.insert("heavy".into(), 40.0); // >33.3 ms = under 30 fps
        let mut slow = rep.slow();
        slow.sort();
        assert_eq!(slow, ["heavy"]);
    }

    #[test]
    fn report_round_trips() {
        let mut rep = Report::default();
        rep.checked = 1_700_000_000;
        rep.size = (1920, 1080);
        rep.ms.insert("crystal_cave".into(), 41.2);
        let json = serde_json::to_string(&rep).unwrap();
        let back: Report = serde_json::from_str(&json).unwrap();
        assert_eq!(back.checked, 1_700_000_000);
        assert_eq!(back.size, (1920, 1080));
        assert_eq!(back.ms["crystal_cave"], 41.2);
    }
}
