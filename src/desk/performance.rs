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
            // Short shots can add up to a sustained recovery.
            if cut && (self.pressure >= 2. || self.headroom >= 8.) {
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

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Gesture {
    Freeze,
    Chop,
    Slow,
}
impl Gesture {
    pub fn label(self) -> &'static str {
        match self {
            Self::Freeze => "Freeze",
            Self::Chop => "Chop",
            Self::Slow => "Slow",
        }
    }
}
#[derive(Default)]
pub struct BeatFx {
    active: Option<(Gesture, f64, i64)>,
    age: f32,
    held: Option<crate::config::Fx>,
    level: f32,
}
#[derive(Default)]
pub struct Treatment {
    pub still: Option<(bool, f32)>,
    pub slow: bool,
    pub held: Option<(crate::config::Fx, f32)>,
    pub active: Option<Gesture>,
}
impl BeatFx {
    pub fn step(
        &mut self,
        pos: f64,
        request: Option<Gesture>,
        allow_transport: bool,
        held: Option<crate::config::Fx>,
        dt_beats: f32,
        attack: f32,
        release: f32,
    ) -> Treatment {
        let mut out = Treatment::default();
        if !allow_transport {
            self.active = None;
        } else if let Some(g) = request {
            self.age = 0.;
            self.active = if self.active.is_some_and(|(old, ..)| old == g) {
                None
            } else {
                Some((g, pos, -1))
            };
        }
        if let Some((g, start, last)) = self.active {
            let elapsed = pos - start;
            self.age += dt_beats;
            let len = if g == Gesture::Freeze { 1.25 } else { 4. };
            if elapsed < -0.5 || elapsed >= len || self.age > len as f32 + 1. {
                self.active = None;
            } else {
                out.active = Some(g);
                let t = elapsed.max(0.) as f32;
                let pulse = if g == Gesture::Chop {
                    t.floor() as i64
                } else {
                    0
                };
                if g == Gesture::Slow {
                    out.slow = true;
                } else {
                    let a = if g == Gesture::Freeze {
                        (1.25 - t) * 4.
                    } else {
                        (0.65 - t.fract()) * 5.
                    };
                    let a = a.clamp(0., 1.);
                    if a > 0. {
                        out.still = Some((pulse != last, a * a * (3. - 2. * a)));
                    }
                }
                self.active = Some((g, start, pulse));
            }
        }
        let ramp = |time: f32| if time <= 0. { 1. } else { dt_beats / time };
        if let Some(fx) = held {
            if self.held != held {
                self.level = 0.;
            }
            self.held = Some(fx);
            self.level = (self.level + ramp(attack)).min(1.);
        } else {
            self.level = (self.level - ramp(release)).max(0.);
            if self.level == 0. {
                self.held = None;
            }
        }
        out.held = self.held.map(|fx| (fx, self.level));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn freeze_and_chop_have_a_finite_release_and_abort_on_takeover() {
        use Gesture::*;
        let mut fx = BeatFx::default();
        let mut step = |pos, req, ok| fx.step(pos, req, ok, None, 0.01, 0., 0.);
        assert_eq!(step(10., Some(Freeze), true).still, Some((true, 1.)));
        assert_eq!(step(10.5, None, true).still, Some((false, 1.)));
        assert_eq!(step(11.125, None, true).still, Some((false, 0.5)));
        assert_eq!(step(11.25, None, true).still, None);
        assert_eq!(step(12., Some(Chop), true).still, Some((true, 1.)));
        assert_eq!(step(12.75, None, true).still, None);
        assert_eq!(step(13., None, true).still, Some((true, 1.)));
        assert_eq!(step(14., None, false).active, None);
        assert!(step(20., Some(Slow), true).slow);
        assert!(!step(24., None, true).slow);
    }
    #[test]
    fn a_stalled_clock_cannot_leave_the_output_frozen() {
        let mut fx = BeatFx::default();
        fx.step(1., Some(Gesture::Freeze), true, None, 0., 0., 0.);
        for _ in 0..24 {
            fx.step(1., None, true, None, 0.1, 0., 0.);
        }
        assert!(fx.active.is_none());
    }
    #[test]
    fn momentary_ramps_are_continuous_on_release() {
        let mut fx = BeatFx::default();
        let mut step = |held| fx.step(0., None, true, held, 0.25, 0.5, 1.).held;
        let f = crate::config::Fx::MirrorX;
        assert_eq!(step(Some(f)), Some((f, 0.5)));
        assert_eq!(step(None), Some((f, 0.25)));
        assert_eq!(step(None), None);
    }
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
    fn frequent_cuts_still_allow_gpu_recovery() {
        let mut q = Quality::default();
        for i in 1..=30 {
            q.step(true, Some(18.), 0.1, i % 10 == 0);
        }
        assert_eq!(q.level, 1);
        for i in 1..=90 {
            q.step(true, Some(8.), 0.1, i % 10 == 0);
        }
        assert_eq!(q.level, 0);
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
