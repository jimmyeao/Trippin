//! One-shot envelopes for live Auto FX. A long hold never starts a second
//! pass. Explicit effects and authored shows keep their normal controls.
use crate::config::Fx;
use serde::{Deserialize, Serialize};
use std::time::Instant;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Timing {
    #[default]
    Hold,
    Hit,
    Swell,
    Music,
}

impl Timing {
    pub fn resolve(self, drop: bool) -> Self {
        match self {
            Self::Music if drop => Self::Hit,
            Self::Music => Self::Swell,
            fixed => fixed,
        }
    }

    pub fn level(self, beat: f32) -> f32 {
        let ease = |start: f32| {
            let t = ((beat - start) / 2.0_f32).clamp(0., 1.);
            t * t * (3. - 2. * t)
        };
        match self {
            Self::Hold => 1.,
            Self::Hit => 1. - ease(2.),
            Self::Swell | Self::Music => ease(4.) * (1. - ease(10.)),
        }
    }
}

#[derive(Default)]
pub struct Envelope {
    shot: Option<(Instant, Timing)>,
    beats: f32,
}

#[derive(Clone, Copy)]
pub struct Progress {
    pub fx: Fx,
    pub curve: Timing,
    pub beat: f32,
    pub wet: f32,
}

impl Envelope {
    pub fn progress(&self, fx: Fx, strength: f32) -> Option<Progress> {
        let (_, curve) = self.shot?;
        let beat = self.beats;
        let wet = curve.level(beat) * strength.clamp(0., 1.);
        (fx != Fx::Off && strength > 0. && (wet > 0. || (curve == Timing::Swell && beat <= 4.)))
            .then_some(Progress {
                fx,
                curve,
                beat,
                wet,
            })
    }

    /// None means the normal, fixed strength path. Integrate the tempo so
    /// correcting a downbeat cannot rewind a fade. Latch timing at the cut.
    pub fn tick(
        &mut self,
        timing: Timing,
        started: Instant,
        cut: Option<bool>,
        delta: f32,
    ) -> Option<f32> {
        if timing == Timing::Hold {
            self.shot = None;
            return None;
        }
        if let Some(drop) = cut {
            self.shot = Some((started, timing.resolve(drop)));
            self.beats = 0.;
        } else {
            self.beats += delta.max(0.);
        }
        // After a direct selection or enabling timed FX, wait for Auto.
        let Some((_, curve)) = self.shot.filter(|(id, _)| *id == started) else {
            self.shot = None;
            return Some(0.);
        };
        Some(curve.level(self.beats))
    }
}

/// For a timed transform blend two rendered images. Moving the UV strength
/// through 50% would flatten a mirror to one line. Anamorphic already has
/// a separate linear light control in the lens pass.
pub struct Mix {
    pub fx: Fx,
    pub strength: f32,
    pub dry: f32,
}

impl Mix {
    pub fn new(fx: Fx, strength: f32, envelope: Option<f32>) -> Self {
        let Some(level) = envelope else {
            return Self {
                fx,
                strength,
                dry: 0.,
            };
        };
        let wet = strength.clamp(0., 1.) * level;
        if wet <= 0. || fx == Fx::Off {
            Self {
                fx: Fx::Off,
                strength: 0.,
                dry: 0.,
            }
        } else if fx == Fx::Anamorphic {
            Self {
                fx,
                strength: wet,
                dry: 0.,
            }
        } else {
            Self {
                fx,
                strength: 1.,
                dry: 1. - wet,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn music_lands_on_drops_and_leaves_the_opening_clear_otherwise() {
        use Timing::*;
        let mut env = Envelope::default();
        let id = Instant::now();
        assert_eq!(env.tick(Music, id, None, 1.), Some(0.));
        assert_eq!(env.tick(Music, id, Some(false), 1.), Some(0.));
        assert_eq!(env.progress(Fx::Quad, 1.).unwrap().curve, Swell);
        assert!(env.progress(Fx::Off, 1.).is_none());
        assert!(env.progress(Fx::Quad, 0.).is_none());
        for (beats, level) in [
            (4., 0.),
            (1., 0.5),
            (1., 1.),
            (4., 1.),
            (1., 0.5),
            (1., 0.),
            (32., 0.),
        ] {
            assert_eq!(env.tick(Music, id, None, beats), Some(level));
        }
        assert!(env.progress(Fx::Quad, 1.).is_none());
        assert_eq!(env.tick(Music, id, Some(true), 1.), Some(1.));
        assert_eq!(env.tick(Swell, id, None, 3.), Some(0.5));
        assert_eq!(env.tick(Swell, id, None, 1.), Some(0.));
        assert_eq!(env.tick(Hit, id, Some(false), 0.), Some(1.));
        let next = id + std::time::Duration::from_secs(1);
        assert_eq!(env.tick(Hit, next, None, 0.), Some(0.));
        assert_eq!(env.tick(Hold, next, None, 0.), None);
    }

    #[test]
    fn timed_mirror_dissolves_at_full_geometry_and_lens_fades_once() {
        let m = Mix::new(Fx::MirrorX, 0.8, Some(0.5));
        assert_eq!((m.strength, m.dry), (1., 0.6));
        let a = Mix::new(Fx::Anamorphic, 0.8, Some(0.5));
        assert_eq!((a.strength, a.dry), (0.4, 0.));
        let fixed = Mix::new(Fx::MirrorX, 0.5, None);
        assert_eq!((fixed.strength, fixed.dry), (0.5, 0.));
        for f in Fx::ALL {
            assert_eq!(Mix::new(f, 1., Some(0.)).fx, Fx::Off);
            assert_eq!(Mix::new(f, 0., Some(1.)).fx, Fx::Off);
            assert_eq!(Mix::new(f, 1., Some(1.)).fx, f);
        }
    }
}
