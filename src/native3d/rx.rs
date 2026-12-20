//! The kit shows' view of the music: a port of the Unity engine's `Rx`,
//! `DropDirector`, `Eased` and `ClkAcc` (unity/TrippinStage/Assets/Trippin/
//! Scripts/Kit.cs, DropDirector.cs, Eased.cs), so a show ported from C#
//! reads the same eased vocabulary with the same numbers.
//!
//! Fed from Trippin's `Uniforms` (the same values `link.rs` sends the
//! engine), once a frame. Rules as in the C#: eased fast signals (`*_fast`,
//! `kick`, `lum`) go onto shape and luminance, never into a motion
//! integrator; travel and spin use `clk`; anything on the beat uses
//! `beat_s`.

use crate::render::Uniforms;

/// What a show needs from one frame of Trippin (the engine's `ShowState`).
#[derive(Clone, Debug)]
pub struct Feed {
    pub beat: f32,
    pub bar_phase: f32,
    pub bpm: f32,
    pub build: f32,
    pub calm: f32,
    pub intensity: f32,
    /// Overall loudness (`u.energy`) and the smooth beat clock (`u.flow`).
    pub energy: f32,
    pub flow: f32,
    /// Drums playing (link.rs sends `calm < 0.5`).
    pub drums: bool,
    pub lvl4: [f32; 4],
    pub hits4: [f32; 4],
    pub pres4: [f32; 4],
    pub clock4: [f32; 4],
    pub spectrum: [f32; 32],
    /// The show's Speed and Reactivity controls (showparams.rs).
    pub speed: f32,
    pub react: f32,
}

impl Feed {
    pub fn from_uniforms(u: &Uniforms, speed: f32, react: f32) -> Self {
        let mut spectrum = [0.0; 32];
        for (o, v) in spectrum.iter_mut().zip(u.spectrum.iter()) {
            *o = *v;
        }
        let mut f = Self {
            beat: u.beat,
            bar_phase: u.bar_phase,
            bpm: u.bpm,
            build: u.build,
            calm: u.calm,
            intensity: u.intensity,
            energy: u.energy,
            flow: u.flow,
            drums: u.calm < 0.5,
            lvl4: u.lvl4,
            hits4: u.hits4,
            pres4: u.pres4,
            clock4: u.clock4,
            spectrum,
            speed,
            react,
        };
        f.apply_react();
        f
    }

    /// Reactivity below 1 scales the levels down, above 1 lifts them
    /// (`TrippinLink.ApplyReact`).
    fn apply_react(&mut self) {
        let r = self.react;
        if (r - 1.0).abs() < 1e-3 {
            return;
        }
        let re = |v: f32| {
            let v = v.clamp(0.0, 1.0);
            if r <= 1.0 { v * r.max(0.0) } else { v.powf(1.0 / r) }
        };
        for v in self.lvl4.iter_mut().chain(self.hits4.iter_mut()).chain(self.spectrum.iter_mut()) {
            *v = re(*v);
        }
    }
}

/// One-pole follower with separate attack and release rates (per second).
pub fn follow(cur: f32, target: f32, up: f32, down: f32, dt: f32) -> f32 {
    let k = 1.0 - (-(if target > cur { up } else { down }) * dt).exp();
    cur + (target - cur) * k
}

fn smoothstep01(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Positive modulo, as Unity's `Mathf.Repeat`.
pub fn repeat(t: f32, len: f32) -> f32 {
    (t - (t / len).floor() * len).clamp(0.0, len)
}

/// Build -> drop state (`DropDirector`): `tension` is a slow integrator
/// that climbs while the drums are out or the energy builds; `impact` is 1
/// when the drums come back after 4 s+ out and decays over ~6 beats.
#[derive(Clone, Debug)]
pub struct Drops {
    pub tension: f32,
    pub impact: f32,
    pub dropped: bool,
    calm_long: f32,
    drums_was: bool,
}

impl Default for Drops {
    fn default() -> Self {
        Self { tension: 0.0, impact: 0.0, dropped: false, calm_long: 0.0, drums_was: true }
    }
}

impl Drops {
    pub fn tick(&mut self, s: &Feed, dt: f32) {
        self.dropped = false;
        let dt = dt.min(0.1);
        let build = s.build.max(0.0);
        let rate = if !s.drums {
            0.10 + 0.5 * build
        } else if build > 0.2 {
            0.25 * build
        } else {
            -0.35
        };
        self.tension = (self.tension + rate * dt).clamp(0.0, 1.0);
        if !s.drums {
            self.calm_long += dt;
        }
        if s.drums && !self.drums_was && self.calm_long > 4.0 {
            self.dropped = true;
            self.impact = 1.0;
        }
        if s.drums {
            self.calm_long = 0.0;
        }
        self.drums_was = s.drums;
        if !self.dropped && self.impact > 0.0 {
            self.tension = (self.tension - 1.5 * dt).max(0.0);
        }
        let bps = (s.bpm / 60.0).max(0.5);
        self.impact = (self.impact - dt * bps / 6.0).max(0.0);
    }
}

#[allow(dead_code)] // for shows with a Spin/Speed control (spectrum, helix)
/// A show's own clock run at a control's rate (`ClkAcc`): steps with the
/// clock it follows, so a slider move changes speed and never jumps.
/// Wrap-safe (clocks wrap at 4096); a jump is no travel.
#[derive(Clone, Debug, Default)]
pub struct ClkAcc {
    v: f32,
    prev: Option<f32>,
}

#[allow(dead_code)]
impl ClkAcc {
    pub fn step(&mut self, clock: f32, rate: f32) -> f32 {
        let Some(p) = self.prev.replace(clock) else {
            self.v = clock;
            return clock;
        };
        let mut d = clock - p;
        if d < -2048.0 {
            d += 4096.0;
        }
        if !(0.0..=4.0).contains(&d) {
            d = 0.0;
        }
        self.v += d * rate;
        self.v
    }
}

/// Per-bin slow peak for the spectrum auto-gain. Music state shared by every
/// show in the C# (a static); here the renderer owns one and passes it in,
/// so a cut-in never starts from zero peaks.
#[derive(Clone, Debug)]
pub struct SpecPeak(pub [f32; 32]);

impl Default for SpecPeak {
    fn default() -> Self {
        Self([0.3; 32])
    }
}

impl SpecPeak {
    pub fn tick(&mut self, s: &Feed, dt: f32) {
        let decay = (-dt / 16.0).exp();
        for (p, v) in self.0.iter_mut().zip(s.spectrum.iter()) {
            *p = v.clamp(0.0, 1.0).max(*p * decay);
        }
    }
}

/// The same eased vocabulary for every wgpu scene: `rx4`/`rx5` in the
/// uniforms (`rx_kick()` and friends in common.wgsl). One per renderer (and
/// per snap run), ticked once a frame before the uniforms are written.
pub struct ShaderRx {
    drops: Drops,
    peak: SpecPeak,
    rx: Rx,
    snare: Pulse,
    hats: Pulse,
    wave: [f32; 64],
    wave_peak: f32,
}

/// A hit envelope that returns to 0 between hits. Following
/// `hits4.x` itself rarely decays on dense real music (a trance
/// track sat at 0.40-0.65, so shapes driven by it barely moved); this fires
/// on how far the band *jumped* this frame, auto-gained against the track's
/// recent jumps, with a ~50 ms attack and the given release.
#[derive(Default, Clone, Debug)]
struct Pulse {
    prev: f32,
    peak: f32,
    target: f32,
    env: f32,
    rising: bool,
    hold: f32,
    onset: bool,
}

impl Pulse {
    fn tick(&mut self, x: f32, release: f32, dt: f32) -> f32 {
        let jump = (x - self.prev).max(0.0);
        self.prev = x;
        self.peak = jump.max(self.peak * (-dt / 8.0).exp());
        let trig = (jump / (self.peak * 0.6).max(0.06)).min(1.0);
        // Launch on the jump itself, before the envelope peaks. One
        // attack can climb for several frames with small gaps in it.
        self.hold = (self.hold - dt).max(0.0);
        let rising = trig >= 0.55;
        self.onset = rising && !self.rising && self.hold == 0.0;
        self.rising = rising;
        if self.onset {
            self.hold = 0.12;
        }
        self.target = trig.max(self.target * (-release * dt).exp());
        // Smooth only the attack: the target already decays at `release`.
        self.env = follow(self.env, self.target, 20.0, 60.0, dt);
        self.env
    }
}

/// For a short mechanical stroke the leading edge matters more than
/// the height of the held pose. Reach full throw in ~30 ms, then let
/// the eased kick carry the return. The extra throw is 5% after 250 ms.
#[derive(Default)]
pub(super) struct KickStroke {
    age: Option<f32>,
}

impl KickStroke {
    pub fn step(&mut self, rx: &Rx, dt: f32) -> f32 {
        if rx.kick_onset {
            self.age = Some(0.);
        }
        let held = rx.kick.powi(3);
        let Some(age) = self.age else { return held };
        let t = (age + dt).min(0.6);
        self.age = (t < 0.6).then_some(t);
        // A long frame must still sample the peak.
        let attack = (t / 0.032).min(1.);
        let decay = (t - 0.032).max(0.).min(age);
        held.max((2. - attack) * attack * (-12. * decay).exp())
    }
}

impl Default for ShaderRx {
    fn default() -> Self {
        Self {
            drops: Default::default(),
            peak: Default::default(),
            rx: Default::default(),
            snare: Pulse::default(),
            hats: Pulse::default(),
            wave: [0.0; 64],
            wave_peak: 0.1,
        }
    }
}

impl ShaderRx {
    pub fn fill(&mut self, u: &mut Uniforms) {
        let dt = u.dt.clamp(0.0, 0.25);
        let f = Feed::from_uniforms(u, 1.0, 1.0);
        self.drops.tick(&f, dt);
        self.peak.tick(&f, dt);
        self.rx.tick(&f, &self.drops, &self.peak, dt);
        // The backbeat: the mid-high crack, with some of the mid body.
        let sn = (f.hits4[1] * 0.7).max(f.hits4[2]).clamp(0.0, 1.0);
        let snare = self.snare.tick(sn, 4.0, dt);
        let hats = self.hats.tick(f.hits4[3].clamp(0.0, 1.0), 9.0, dt);
        let r = &self.rx;
        u.rx4 = [r.kick, snare, r.tension, r.impact];
        u.rx5 = [r.beat_s.rem_euclid(4096.0), r.bass_fast, hats, r.mid_fast];
        for (i, v) in r.spec.iter().enumerate() {
            u.spec_e[i / 4][i % 4] = *v;
        }
        // The waveform: a slow peak (rises in ~0.3 s, falls over ~2 s) sets
        // the gain, and each sample eases (~0.15 s) so the trace morphs.
        let raw = |i: usize| u.waveform[i / 4][i % 4];
        let pk = (0..64).map(|i| raw(i).abs()).fold(0.0f32, f32::max);
        self.wave_peak = follow(self.wave_peak, pk.max(0.02), 3.0, 0.5, dt);
        let g = 1.0 / self.wave_peak.max(0.03);
        let k = 1.0 - (-7.0 * dt).exp();
        for i in 0..64 {
            let t = (raw(i) * g).clamp(-1.5, 1.5);
            self.wave[i] += (t - self.wave[i]) * k;
            u.wave_e[i / 4][i % 4] = self.wave[i];
        }
        if std::env::var_os("TRIPPIN_RX_DEBUG").is_some() {
            eprintln!(
                "rx t={:.2} kick {:.2} snare {:.2} tension {:.2} impact {:.2} beat {:.2} bass {:.2} hats {:.2} mids {:.2} | hits4 {:.2?}",
                u.time, u.rx4[0], u.rx4[1], u.rx4[2], u.rx4[3], u.rx5[0], u.rx5[1], u.rx5[2], u.rx5[3], f.hits4
            );
        }
    }
}

/// One show's eased view of the music (`Rx`).
#[derive(Clone, Debug)]
pub struct Rx {
    pub beat: f32,
    pub bpm: f32,
    pub drums: bool,
    pub clk_bass: f32,
    pub clk: f32,
    pub clk_mh: f32,
    pub clk_high: f32,
    /// beat / 64 as an angle: phrase-length sines for direction swings.
    pub phrase: f32,
    /// The beat at the Speed control (camera travel).
    pub cam_beat: f32,
    /// Trippin's beat, continuous across tracker jumps and bar-aligned
    /// (`beat_s mod 4 == 0` on the bar's one).
    pub beat_s: f32,
    pub bass_slow: f32,
    pub mid_slow: f32,
    pub high_slow: f32,
    pub calm: f32,
    pub bass_fast: f32,
    pub mid_fast: f32,
    pub mh_fast: f32,
    pub high_fast: f32,
    pub kick: f32,
    /// One frame, on the auto-gained jump driving `kick`.
    pub kick_onset: bool,
    pub lum: f32,
    pub tension: f32,
    pub impact: f32,
    pub intensity: f32,
    /// Raw, as the engine's shader globals `_TEnergy` and `_TFlow`.
    pub energy: f32,
    pub flow: f32,
    pub dropped: bool,
    kick_pulse: Pulse,
    /// Eased, auto-gained spectrum, 0..1 per bin.
    pub spec: [f32; 32],
    cam_prev: Option<f32>,
    b_prev: Option<f32>,
    b_rate: f32,
    b_off: f32,
    b_shift: f32,
}

impl Default for Rx {
    fn default() -> Self {
        Self {
            beat: 0.0,
            bpm: 0.0,
            drums: false,
            clk_bass: 0.0,
            clk: 0.0,
            clk_mh: 0.0,
            clk_high: 0.0,
            phrase: 0.0,
            cam_beat: f32::NAN,
            beat_s: 0.0,
            bass_slow: 0.0,
            mid_slow: 0.0,
            high_slow: 0.0,
            calm: 0.0,
            bass_fast: 0.0,
            mid_fast: 0.0,
            mh_fast: 0.0,
            high_fast: 0.0,
            kick: 0.0,
            kick_onset: false,
            lum: 0.0,
            tension: 0.0,
            impact: 0.0,
            intensity: 0.0,
            energy: 0.0,
            flow: 0.0,
            dropped: false,
            kick_pulse: Pulse::default(),
            spec: [0.0; 32],
            cam_prev: None,
            b_prev: None,
            b_rate: 2.0,
            b_off: 0.0,
            b_shift: 0.0,
        }
    }
}

impl Rx {
    /// A cut-in (`KitShow.OnEnable`): the drop flare and beat easing start
    /// over; the slow signals and the camera beat carry on.
    pub fn reset(&mut self) {
        self.impact = 0.0;
        self.kick_onset = false;
        self.kick_pulse.hold = 0.0;
        self.kick_pulse.rising = false;
        self.cam_prev = None;
        self.b_prev = None;
        self.b_off = 0.0;
        self.b_shift = 0.0;
        self.spec = [0.0; 32];
    }

    /// `drops` and `peak` are ticked by the caller once a frame before any
    /// show (they're shared, as in the engine).
    pub fn tick(&mut self, s: &Feed, drops: &Drops, peak: &SpecPeak, dt: f32) {
        self.beat = s.beat;
        self.tick_beat(s, dt);

        if self.cam_beat.is_nan() {
            self.cam_beat = s.beat;
        }
        let mut d_cam = self.cam_prev.map_or(0.0, |p| s.beat - p);
        if d_cam < -2048.0 {
            d_cam += 4096.0;
        }
        if !(0.0..=4.0).contains(&d_cam) {
            d_cam = 0.0;
        }
        self.cam_prev = Some(s.beat);
        self.cam_beat += d_cam * s.speed.clamp(0.0, 4.0);

        self.bpm = s.bpm;
        self.drums = s.drums;
        self.clk_bass = s.clock4[0];
        self.clk = s.clock4[1];
        self.clk_mh = s.clock4[2];
        self.clk_high = s.clock4[3];
        self.phrase = s.beat / 64.0 * std::f32::consts::TAU;
        self.intensity = s.intensity;
        self.energy = s.energy;
        self.flow = s.flow;

        let k = 1.0 - (-dt * 1.2).exp();
        self.bass_slow += (s.pres4[0] - self.bass_slow) * k;
        self.mid_slow += (s.pres4[1] - self.mid_slow) * k;
        self.high_slow += (s.pres4[3] - self.high_slow) * k;
        self.calm += (s.calm - self.calm) * k;

        let lvl = |i: usize| s.lvl4[i].clamp(0.0, 1.0);
        self.bass_fast = follow(self.bass_fast, lvl(0), 14.0, 3.0, dt);
        self.mid_fast = follow(self.mid_fast, lvl(1), 8.0, 3.0, dt);
        self.mh_fast = follow(self.mh_fast, lvl(2), 8.0, 3.0, dt);
        self.high_fast = follow(self.high_fast, lvl(3), 8.0, 3.0, dt);
        // A hit envelope (0 between kicks): following hits4 itself sat at
        // 0.40-0.65 on a real trance track, so every kick pump barely moved.
        self.kick = self.kick_pulse.tick(s.hits4[0].clamp(0.0, 1.0), 4.5, dt);
        self.kick_onset = self.kick_pulse.onset;
        let loud = 0.45 * lvl(0) + 0.3 * lvl(1) + 0.15 * lvl(2) + 0.1 * lvl(3);
        self.lum = follow(self.lum, (loud * 1.4).clamp(0.0, 1.0), 6.0, 1.5, dt);

        let all = peak.0.iter().cloned().fold(0.0f32, f32::max);
        // The auto-gain would undo a Reactivity below 1: apply it after.
        let lo = s.react.clamp(0.0, 1.0);
        for i in 0..32 {
            let den = peak.0[i].max(0.35 * all).max(0.12);
            let want = (s.spectrum[i] / den).clamp(0.0, 1.0) * lo;
            self.spec[i] = follow(self.spec[i], want, 16.0, 5.0, dt);
        }

        self.tension = smoothstep01(drops.tension);
        // Impact steps 0 -> 1 in one frame: give it a ~0.25 s attack.
        let imp = drops.impact;
        self.impact = if imp > self.impact {
            self.impact + (imp - self.impact) * (1.0 - (-12.0 * dt).exp())
        } else {
            imp
        };
        self.dropped = drops.dropped;
    }

    fn tick_beat(&mut self, s: &Feed, dt: f32) {
        // Bar-aligned: shift Trippin's count so the bar's one is 0 mod 4; a
        // re-vote of the bar moves the shift the short way and then eases
        // like a tracker jump.
        let raw = repeat((s.beat - s.bar_phase * 4.0).round(), 4.0);
        let d_shift = raw - repeat(self.b_shift, 4.0);
        self.b_shift += if self.b_prev.is_none() { d_shift } else { d_shift - 4.0 * (d_shift / 4.0).round() };
        let bb = s.beat - self.b_shift;
        match self.b_prev {
            Some(prev) if dt > 1e-4 => {
                let mut delta = bb - prev;
                // The 4096 wrap is not a jump.
                if delta < -2048.0 {
                    delta += 4096.0;
                }
                if (delta - self.b_rate * dt).abs() > 0.1 {
                    // The tracker jumped: keep the output continuous.
                    self.b_off = (prev + self.b_off) + self.b_rate * dt - bb;
                    self.b_off -= 4096.0 * (self.b_off / 4096.0).round();
                } else {
                    self.b_rate += ((delta / dt).clamp(0.5, 5.0) - self.b_rate) * 0.1;
                }
                self.b_off *= (-2.5 * dt).exp();
            }
            _ => self.b_off = 0.0,
        }
        self.b_prev = Some(bb);
        self.beat_s = bb + self.b_off;
    }

    /// Eased spectrum at x in 0..1, interpolated between bins.
    pub fn spec_at(&self, x: f32) -> f32 {
        let f = x.clamp(0.0, 1.0) * 31.0;
        let i = (f as usize).min(30);
        let t = f - i as f32;
        self.spec[i] + (self.spec[i + 1] - self.spec[i]) * t
    }

    /// Luminance gain: follows loudness, dips through a build, flares on
    /// the drop.
    pub fn gain(&self, lo: f32, hi: f32) -> f32 {
        (lo + (hi - lo) * self.lum) * (1.0 - 0.35 * self.tension) * (1.0 + 1.2 * self.impact)
    }
}

#[cfg(test)]
mod tests {
    /// A band that never decays between hits (dense real music: hits4.x sat
    /// at 0.17-0.7 on a trance track) must still give a kick that rises on
    /// each hit and falls well back before the next.
    #[test]
    fn pulse_swings_on_a_band_with_a_floor() {
        let mut p = Pulse::default();
        let dt = 1.0 / 60.0;
        let (mut hi, mut lo) = (0.0f32, 1.0f32);
        for f in 0..(60 * 8) {
            let ph = (f as f32 * dt / 0.47).fract();
            let x = 0.3 + 0.4 * (-6.0 * ph).exp();
            let e = p.tick(x, 4.5, dt);
            if f > 120 {
                if ph < 0.15 { hi = hi.max(e); }
                if ph > 0.85 { lo = lo.min(e); }
            }
        }
        assert!(hi > 0.6, "peak {hi}");
        assert!(lo < 0.2, "floor {lo}");
    }

    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// A 120 BPM groove: two beats a second, bar's one on beat `one`.
    fn feed(t: f32, one: f32) -> Feed {
        let beat = t * 2.0;
        let bar_phase = repeat(beat - one, 4.0) / 4.0;
        let ph = beat.fract();
        Feed {
            beat,
            bar_phase,
            bpm: 120.0,
            build: 0.0,
            calm: 0.0,
            intensity: 0.5,
            energy: 0.5,
            flow: beat,
            drums: true,
            lvl4: [0.6, 0.4, 0.3, 0.2],
            hits4: [(-7.0 * ph).exp(), 0.0, 0.0, 0.0],
            pres4: [0.5; 4],
            clock4: [beat; 4],
            spectrum: [0.1; 32],
            speed: 1.0,
            react: 1.0,
        }
    }

    fn run(rx: &mut Rx, drops: &mut Drops, peak: &mut SpecPeak, f: &Feed) {
        drops.tick(f, DT);
        peak.tick(f, DT);
        rx.tick(f, drops, peak, DT);
    }

    #[test]
    fn kick_onset_is_one_frame_on_the_jump_even_over_a_floor() {
        let (mut rx, mut d, mut p) = (Rx::default(), Drops::default(), SpecPeak::default());
        for i in 0..120 {
            let mut f = feed(i as f32 * DT, 0.0);
            f.hits4[0] = match i % 30 { 0 => 0.48, 1 => 0.68, _ => 0.32 };
            run(&mut rx, &mut d, &mut p, &f);
            assert_eq!(rx.kick_onset, i % 30 == 0, "frame {i}");
        }
    }

    #[test]
    fn beat_s_is_bar_aligned() {
        // Trippin's count puts the bar's one on beat 2 (mod 4).
        let (mut rx, mut d, mut p) = (Rx::default(), Drops::default(), SpecPeak::default());
        for i in 0..600 {
            run(&mut rx, &mut d, &mut p, &feed(i as f32 * DT, 2.0));
        }
        let f = feed(600.0 * DT, 2.0);
        run(&mut rx, &mut d, &mut p, &f);
        let at_one = repeat(rx.beat_s - f.bar_phase * 4.0, 4.0);
        assert!(at_one < 0.05 || at_one > 3.95, "bar's one at {at_one}");
    }

    #[test]
    fn beat_s_eases_through_a_tracker_jump() {
        let (mut rx, mut d, mut p) = (Rx::default(), Drops::default(), SpecPeak::default());
        let mut last = 0.0;
        let mut max_step: f32 = 0.0;
        for i in 0..900 {
            let t = i as f32 * DT;
            let mut f = feed(t, 0.0);
            if t > 5.0 {
                f.beat += 0.5; // the tracker jumps half a beat
                f.bar_phase = repeat(f.beat, 4.0) / 4.0;
            }
            run(&mut rx, &mut d, &mut p, &f);
            if i > 0 {
                let step = rx.beat_s - last;
                assert!(step >= 0.0, "beat_s ran backwards at {t}");
                max_step = max_step.max(step);
            }
            last = rx.beat_s;
        }
        assert!(max_step < 0.1, "beat_s stepped {max_step} in a frame");
        // Settled onto the new grid.
        let f = feed(900.0 * DT, 0.0);
        assert!((rx.beat_s - (f.beat + 0.5 - 1.0 / 30.0)).abs() < 0.05, "beat_s {} vs {}", rx.beat_s, f.beat + 0.5);
    }

    #[test]
    fn drone_transfer_survives_mid_flight_tracker_correction() {
        // Both two- and four-bar shows start a transfer at beat 16.
        // Check the earliest and latest paths as well as a centre point.
        for correction in [-0.5, 0.5] {
            let mut rx = Rx::default();
            let mut previous = [0.0; 3];
            for frame in 0..570 {
                let mut f = feed(frame as f32 * DT, 0.0);
                if frame >= 493 {
                    f.beat += correction;
                    f.bar_phase = repeat(f.beat, 4.0) * 0.25;
                }
                rx.tick_beat(&f, DT);
                let into = rx.beat_s - 16.0;
                for (j, (depart, arrive)) in [(0.0, 0.61), (0.39, 0.61), (0.39, 1.0)].into_iter().enumerate() {
                    let t = ((into - depart) / (arrive - depart)).clamp(0.0, 1.0);
                    let phase = t * t * (3.0 - 2.0 * t);
                    assert!((0.0..0.4).contains(&(phase - previous[j])));
                    previous[j] = phase;
                }
            }
            assert_eq!(previous, [1.0; 3]);
        }
    }

    #[test]
    fn beat_s_wraps_with_trippin() {
        let (mut rx, mut d, mut p) = (Rx::default(), Drops::default(), SpecPeak::default());
        let start = 4094.0 / 2.0; // seconds before the 4096-beat wrap
        let mut last = None;
        for i in 0..240 {
            let mut f = feed(start + i as f32 * DT, 0.0);
            f.beat = repeat(f.beat, 4096.0);
            f.bar_phase = repeat(f.beat, 4.0) / 4.0;
            run(&mut rx, &mut d, &mut p, &f);
            if let Some(l) = last {
                let mut step = rx.beat_s - l;
                if step < -2048.0 {
                    step += 4096.0;
                }
                assert!((0.0..0.1).contains(&step), "step {step}");
            }
            last = Some(rx.beat_s);
        }
    }

    #[test]
    fn drop_after_breakdown_flares_with_attack() {
        let (mut rx, mut d, mut p) = (Rx::default(), Drops::default(), SpecPeak::default());
        // 6 s of breakdown, then the drums return.
        for i in 0..360 {
            let mut f = feed(i as f32 * DT, 0.0);
            f.drums = false;
            f.calm = 1.0;
            run(&mut rx, &mut d, &mut p, &f);
        }
        assert!(rx.tension > 0.3, "tension {}", rx.tension);
        let f = feed(6.0, 0.0);
        run(&mut rx, &mut d, &mut p, &f);
        assert!(d.dropped && d.impact > 0.9);
        assert!(rx.impact > 0.1 && rx.impact < 0.3, "impact eased in: {}", rx.impact);
        for i in 1..30 {
            run(&mut rx, &mut d, &mut p, &feed(6.0 + i as f32 * DT, 0.0));
        }
        assert!(rx.impact > 0.7, "impact {}", rx.impact);
        assert!(rx.tension < 0.2, "tension drains on the drop: {}", rx.tension);
    }

    #[test]
    fn spectrum_auto_gain_lifts_quiet_music() {
        let (mut rx, mut d, mut p) = (Rx::default(), Drops::default(), SpecPeak::default());
        for i in 0..1200 {
            let mut f = feed(i as f32 * DT, 0.0);
            f.spectrum = [0.06; 32]; // real music's median
            run(&mut rx, &mut d, &mut p, &f);
        }
        assert!(rx.spec_at(0.5) > 0.4, "spec {}", rx.spec_at(0.5));
    }

    #[test]
    fn clk_acc_follows_rate_without_jumps() {
        let mut c = ClkAcc::default();
        assert_eq!(c.step(10.0, 1.0), 10.0);
        assert!((c.step(11.0, 2.0) - 12.0).abs() < 1e-5);
        assert!((c.step(4095.5, 1.0) - 12.0).abs() < 1e-5); // a jump: no travel
        assert!((c.step(0.5, 1.0) - 13.0).abs() < 1e-5); // the wrap: one beat
    }
}
