//! Live-only timing and quality controls. Times are in musical beats unless noted.
use super::Mix;

pub const PRESETS: [(&str, Mix); 4] = [
    (
        "Relaxed",
        Mix {
            energy: 0.25,
            variety: 0.55,
            complexity: 0.22,
            pace: 0.3,
        },
    ),
    (
        "Club",
        Mix {
            energy: 0.62,
            variety: 0.65,
            complexity: 0.55,
            pace: 0.5,
        },
    ),
    (
        "Festival",
        Mix {
            energy: 0.82,
            variety: 0.8,
            complexity: 0.76,
            pace: 0.7,
        },
    ),
    (
        "Cinematic",
        Mix {
            energy: 0.36,
            variety: 0.9,
            complexity: 0.15,
            pace: 0.18,
        },
    ),
];

/// Accumulate actual GPU pressure, never infer it from a capped window FPS.
/// Apply one step at a cut, preserving feedback for the entire shot.
#[derive(Default)]
pub struct Quality {
    level: u8,
    pressure: f32,
    headroom: f32,
}
impl Quality {
    pub fn step(&mut self, enabled: bool, ms: Option<f32>, dt: f32, cut: bool) -> f32 {
        if !enabled {
            *self = Self::default();
            return 1.;
        }
        if let Some(ms) = ms {
            let dt = dt.clamp(0., 0.1);
            self.pressure = if ms > 15.3 { self.pressure + dt } else { 0. };
            self.headroom = if ms < 9. { self.headroom + dt } else { 0. };
            if cut {
                if self.pressure >= 2. {
                    self.level = (self.level + 1).min(2);
                }
                if self.headroom >= 8. {
                    self.level = self.level.saturating_sub(1);
                }
                self.pressure = 0.;
                self.headroom = 0.;
            }
        }
        [1., 0.85, 0.7][self.level as usize]
    }
}

/// A sustained rise can prepare a high-motion shot, but never triggers a cut.
#[derive(Default)]
pub struct Rise {
    last: Option<f64>,
    evidence: f64,
    active: bool,
}
impl Rise {
    pub fn step(&mut self, beat: f64, build: f32, enabled: bool) -> bool {
        let delta = beat - self.last.replace(beat).unwrap_or(beat);
        if !enabled || !(0.0..=1.0).contains(&delta) {
            self.evidence = 0.;
            self.active = false;
        } else {
            self.evidence = (self.evidence
                + delta
                    * if build > 0.18 {
                        1.
                    } else if build > 0.05 {
                        0.
                    } else {
                        -1.5
                    })
            .clamp(0., 4.);
            if self.evidence >= 2.0 {
                self.active = true;
            }
            if self.evidence < 0.5 {
                self.active = false;
            }
        }
        self.active
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gpu_guard_needs_sustained_load_and_a_cut() {
        let mut q = Quality::default();
        for _ in 0..30 {
            assert_eq!(q.step(true, Some(18.), 0.1, false), 1.);
        }
        assert_eq!(q.step(true, Some(18.), 0.1, true), 0.85);
        assert_eq!(q.step(true, Some(8.), 0.1, true), 0.85);
        for _ in 0..90 {
            q.step(true, Some(8.), 0.1, false);
        }
        assert_eq!(q.step(true, Some(8.), 0.1, true), 1.);
        assert_eq!(q.step(false, None, 0.1, true), 1.);
    }
    #[test]
    fn build_needs_two_beats_and_clears_on_silence_or_clock_reset() {
        let mut r = Rise::default();
        assert!(!r.step(1., 0.7, true));
        assert!(!r.step(2., 0.7, true));
        assert!(r.step(3., 0.7, true));
        assert!(!r.step(3.1, 0.7, false));
        assert!(!r.step(0., 0.8, true));
    }
}
