//! Seven dancers share a beat grid, but trade steps and take turns
//! clearing a circle for a solo. Poses below are in units of body height.
use super::lit::smooth01;
use super::mesh::{MeshData, V3, add, lerp3, mul, sub};
use super::robot::{self, Android, AndroidPose, Kit};
use super::rx::Rx;
use super::show::{Frame, Geometry, Pal, Show};
use super::stage::param;
use super::xf::{euler, m3_apply};
use crate::showparams::ParamDef;
use std::f32::consts::{PI, TAU};

const H: f32 = 7.;
const SOLE: f32 = 0.0491;
const PALM: f32 = 0.071;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Move {
    Toprock,
    Running,
    Pop,
    Wave,
    Shuffle,
    Freeze,
    Mill,
    Six,
    Tuck,
    Groove,
    Clap,
}
use Move::*;
const SET: [Move; 9] = [Toprock, Running, Pop, Wave, Shuffle, Freeze, Mill, Six, Tuck];
const POWER: [Move; 3] = [Mill, Freeze, Tuck];

#[derive(Default)]
pub struct Rave {
    kit: Kit,
    knobs: Option<[f32; 7]>,
    dancers: [Track; 7],
    drop: Option<f32>,
}
#[derive(Default)]
struct Track {
    current: Option<Cue>,
    entry: f32,
    changed: f32,
    from: Option<AndroidPose>,
    last: Option<AndroidPose>,
}

fn turn(p: V3, yaw: f32) -> V3 {
    m3_apply(&euler(0., yaw, 0.), p)
}

// The step has a fixed take-off and landing. Lift even between two
// grounded keyframes so the sole never drags through the transfer.
fn step(a: V3, b: V3, t: f32, lift: f32) -> V3 {
    let t = smooth01(t);
    let mut p = lerp3(a, b, t);
    p[1] += lift * 4. * t * (1. - t);
    p
}
fn blend(a: AndroidPose, b: AndroidPose, t: f32) -> AndroidPose {
    if t <= 0. {
        return a;
    }
    if t >= 1. {
        return b;
    }
    let mut p = b;
    p.pelvis = lerp3(a.pelvis, b.pelvis, t);
    p.yaw = a.yaw + ((b.yaw - a.yaw + 180.).rem_euclid(360.) - 180.) * t;
    p.chest = lerp3(a.chest, b.chest, t);
    p.head = lerp3(a.head, b.head, t);
    for i in 0..2 {
        let d = sub(a.feet[i], b.feet[i]);
        p.feet[i] = step(a.feet[i], b.feet[i], t, 0.09 * smooth01(d[0].hypot(d[2]) / 0.12));
        p.hands[i] = lerp3(a.hands[i], b.hands[i], t);
    }
    p
}

fn routine(m: Move, b: f32, amp: f32, bpm: f32) -> AndroidPose {
    let sway = (PI * b).sin();
    let beat = (TAU * b).cos();
    let dip = 0.5 + 0.5 * beat;
    let slow = (PI * b * 0.5).sin();
    let hip = 0.482 - 0.057 * dip * amp;
    let mut p = AndroidPose {
        pelvis: [0.045 * sway, hip, 0.],
        yaw: 9. * sway,
        chest: [5. + 7. * dip * amp, 14. * slow, 6. * sway],
        head: [7. * beat, -9. * slow, 0.],
        feet: [[0.09, SOLE, 0.], [-0.09, SOLE, 0.]],
        hands: [[0.22, hip + 0.16, -0.13], [-0.22, hip + 0.16, -0.13]],
        eye: 0.,
        core: 0.,
    };
    match m {
        Toprock => {
            // Alternate a forward crossover with a wide open stance.
            let cross = 0.5 - 0.5 * (b * TAU * 0.5).cos();
            p.pelvis[0] = -0.062 * slow;
            p.yaw = 26. * slow;
            p.chest = [9. * dip, -38. * slow, 8. * slow];
            for (i, s) in [1., -1.].into_iter().enumerate() {
                let phase = (b + 2. * i as f32).rem_euclid(4.);
                let land = smooth01(phase / 0.8) * smooth01((2. - phase) / 0.8);
                p.feet[i] = step([s * 0.105, SOLE, 0.], [-s * 0.088, SOLE, -0.193], land, 0.102);
                p.hands[i] = [s * (0.09 + 0.30 * cross), hip + 0.22 + 0.14 * cross, -0.16 + 0.13 * cross];
            }
        }
        Running => {
            p.pelvis = [0.035 * sway, 0.451 - 0.04 * dip, -0.025];
            p.chest = [12., 25. * sway, 0.];
            for (i, s) in [1., -1.].into_iter().enumerate() {
                let lift = (s * sway).max(0.);
                p.feet[i] = [s * 0.085, SOLE + 0.245 * lift * lift, -0.035 - 0.22 * lift * (PI * b).cos() * s];
                p.hands[i] = [s * 0.17, 0.645 - 0.18 * s * sway, 0.235 * s * sway - 0.04];
            }
        }
        Pop => {
            // Hold each angle for the rest of its half beat. At every
            // tempo the actual transition takes about 60 ms.
            let tick = (b * 2.).floor();
            let w = smooth01((b * 2. - tick) * 0.5 / (0.06 * bpm.clamp(60., 200.) / 60.));
            let a = (tick - 1. + w) * PI * 0.5;
            let (s, c) = a.sin_cos();
            p.pelvis = [0.067 * s, 0.447 + 0.033 * c, 0.];
            p.yaw = 0.;
            p.chest = [8. + 8. * c, 26. * s, -13. * c];
            p.head = [-12. * s, -31. * s, 17. * c];
            p.hands = [[0.27, 0.71 + 0.18 * c, -0.15], [-0.28, 0.72 + 0.18 * s, -0.15]];
        }
        Wave => {
            // A crest crosses one wrist, the shoulders, then the other
            // wrist over two beats before travelling back.
            let crest = |x: f32| (-10. * (x - slow).powi(2)).exp();
            p.pelvis[0] = 0.067 * slow;
            p.chest = [3., -18. * slow, 17. * (crest(-0.4) - crest(0.4))];
            p.head = [-14. * crest(0.), -29. * slow, 0.];
            p.hands =
                [[0.39, 0.70 + 0.235 * crest(1.) * amp, -0.065], [-0.39, 0.70 + 0.235 * crest(-1.) * amp, -0.065]];
        }
        Shuffle => {
            let side = smooth01(b.rem_euclid(4.) - 0.5) - smooth01(b.rem_euclid(4.) - 2.5);
            p.pelvis[0] = 0.25 * (side - 0.5);
            p.chest = [9., -15. * sway, 12. * sway];
            for (i, s) in [1., -1.].into_iter().enumerate() {
                let u = b.rem_euclid(4.);
                let t = smooth01(u - i as f32) - smooth01(u - 3. + i as f32);
                p.feet[i] = step([s * 0.085 - 0.125, SOLE, 0.], [s * 0.085 + 0.125, SOLE, 0.], t, 0.085);
                p.hands[i] = add(p.pelvis, [s * 0.17 + 0.115 * sway, 0.198 + 0.08 * s * sway, -0.19]);
            }
        }
        Freeze => {
            // The near palm supports the tilted torso for a full beat.
            let brace = AndroidPose {
                pelvis: [-0.04, 0.236, 0.],
                yaw: 0.,
                chest: [0., 0., 65.],
                head: [0., 0., -32.],
                hands: [[0.285, PALM, -0.045], [0.375, 0.63, -0.1]],
                feet: [[-0.29, 0.50, 0.12], [-0.445, 0.14, -0.08]],
                ..p
            };
            let phase = b.rem_euclid(2.);
            p = blend(p, brace, smooth01(phase * 2.) * smooth01((2. - phase) * 2.));
        }
        Mill => {
            // Rotate the shoulder line and the split together, scissoring
            // the raised leg past the low leg every half turn.
            let yaw = b.rem_euclid(2.) * 180.;
            p.pelvis = [0., 0.17, 0.];
            p.yaw = yaw;
            p.chest = [-9., 0., 75.];
            p.head = [0., 0., -32.];
            for (i, s) in [1., -1.].into_iter().enumerate() {
                p.feet[i] = turn([s * 0.05, 0.228 + s * 0.155 * sway, s * 0.405], yaw);
            }
            p.hands = [turn([0.365, PALM, -0.12], yaw), turn([0.3, 0.41, 0.21], yaw)];
        }
        Six => {
            // One foot stays put while the other passes around the
            // support hand. Each leg visits three stops per cycle.
            let phase = (2. * b).rem_euclid(6.);
            let k = phase.floor() as usize;
            let t = phase - k as f32;
            let a = phase * TAU / 6.;
            p.pelvis = [0.078 * a.sin(), 0.224 - 0.024 * beat, 0.04 * a.cos()];
            p.yaw = 32. * a.sin();
            p.chest = [58., -18. * a.sin(), 7. * a.cos()];
            p.head = [-36., 0., 0.];
            let stops = [[0.26, SOLE, 0.18], [-0.04, SOLE, -0.23], [0.31, SOLE, -0.075]];
            for (i, s) in [1., -1.].into_iter().enumerate() {
                let index = (k + 1 - i) / 2;
                let mut foot = step(stops[index % 3], stops[(index + 1) % 3], if k % 2 == i { t } else { 0. }, 0.096);
                foot[0] *= s;
                p.feet[i] = foot;
                p.hands[i] = [s * 0.185, PALM + 0.078 * (s * a.sin()).max(0.), -0.24];
            }
        }
        Tuck => {
            let phase = b.rem_euclid(2.);
            let air = (1. - ((phase - 1.) / 0.59).powi(2)).max(0.);
            let tuck = smooth01(air);
            let load = (-40. * (phase - 0.32).powi(2)).exp() + (-40. * (phase - 1.68).powi(2)).exp();
            p.pelvis = [0., 0.45 - 0.118 * load + 0.255 * air * amp, 0.];
            p.chest = [9. + 20. * load + 13. * tuck, 0., 0.];
            p.head = [-10. * air, 0., 0.];
            for (i, s) in [1., -1.].into_iter().enumerate() {
                p.feet[i] = [s * (0.09 + 0.04 * tuck), SOLE + 0.255 * air * amp + 0.203 * tuck, -0.115 * tuck];
                p.hands[i] = add(p.pelvis, [s * (0.205 + 0.08 * air), 0.10 + 0.405 * air, 0.16 * load - 0.09 * air]);
            }
        }
        Groove => {
            p.pelvis = [0.065 * slow, 0.445 + 0.032 * (PI * b * 0.5).cos(), 0.];
            p.chest = [6., 21. * slow, 9. * slow];
            p.head = [-3., -12. * slow, 4. * slow];
            for (i, s) in [1., -1.].into_iter().enumerate() {
                p.hands[i] = add(p.pelvis, [s * 0.19 + 0.073 * slow, 0.22 + 0.115 * slow * s, -0.135]);
            }
        }
        Clap => {
            p.pelvis = [0.034 * sway, 0.443 - 0.035 * dip, 0.305];
            p.feet = [[0.095, SOLE, 0.305], [-0.095, SOLE, 0.305]];
            p.chest = [7., 0., 4. * slow];
            p.hands = [1., -1.].map(|s| add(p.pelvis, [s * (0.038 + 0.199 * (1. - dip)), 0.335 + 0.06 * slow, -0.223]));
        }
    }
    p
}

#[derive(Clone, Copy, PartialEq)]
struct Cue {
    action: Move,
    offset: f32,
    slow: bool,
}

// A dancer changes steps on a two-bar boundary. The last bar of
// every eight clears the centre, even if a drop overlaps the solo.
fn selection(b: f32, j: usize, drop: Option<f32>, calm: bool) -> Cue {
    let block = (b / 8.).floor() as i32;
    let offset = j as f32 * 0.5;
    if b.rem_euclid(32.) >= 28. {
        let action = if j == 0 { POWER[(b / 32.).floor().rem_euclid(3.) as usize] } else { Clap };
        return Cue { action, offset, slow: false };
    }
    if let Some(start) = drop.filter(|&start| b - start < 4.) {
        return Cue { action: POWER[(j + 1) % 3], offset: offset - start, slow: false };
    }
    if calm {
        return Cue { action: [Groove, Wave, Shuffle][(block + j as i32).rem_euclid(3) as usize], offset, slow: true };
    }
    Cue { action: SET[(block + 2 * j as i32).rem_euclid(9) as usize], offset, slow: false }
}

impl Track {
    fn sample(&mut self, b: f32, cue: Cue, amp: f32, bpm: f32) -> AndroidPose {
        // Also blend a change to half speed, or a drop that restarts
        // the same move on a different foot.
        let phase = (if cue.slow { b * 0.5 } else { b }) + cue.offset;
        let mut p = routine(cue.action, phase, amp, bpm);
        if self.current != Some(cue) {
            self.from = self.last;
            self.changed = b;
            self.current = Some(cue);
            self.entry = phase;
        }
        if let Some(a) = self.from.filter(|_| b - self.changed < 0.5) {
            let t = smooth01(2. * (b - self.changed));
            let target = p;
            p = blend(a, target, t);
            if cue.action == Clap {
                // Clear the circle one foot at a time.
                for i in 0..2 {
                    p.feet[i] = step(a.feet[i], target.feet[i], t * 1.55 - i as f32 * 0.55, 0.1);
                }
            }
            if cue.action == Mill {
                // Pick the turn once. Re-evaluating shortest arc mid-spin
                // flips the hips when the target crosses the antipode.
                let start = self.entry.rem_euclid(2.) * 180.;
                let arc = (start - a.yaw + 180.).rem_euclid(360.) - 180.;
                p.yaw = a.yaw + t * (arc + 180. * (phase - self.entry));
            }
        }
        self.last = Some(p);
        p
    }
}

// Solve the pelvis height against both world anchors before IK clamps
// the legs. At wide stances the knees must bend a little further.
fn place(mut p: AndroidPose, origin: V3) -> AndroidPose {
    for (i, s) in [1., -1.].into_iter().enumerate() {
        let foot = &mut p.feet[i];
        foot[1] = foot[1].max(SOLE);
        p.hands[i][1] = p.hands[i][1].max(PALM);
        let hip = add(p.pelvis, turn([s * 0.055, -0.02, 0.], p.yaw));
        let d = sub(hip, *foot);
        let rise = (0.4897_f32.powi(2) - d[0] * d[0] - d[2] * d[2]).max(0.).sqrt();
        p.pelvis[1] = p.pelvis[1].min(foot[1] + 0.02 + rise).max(0.16);
    }
    let world = |v| add(origin, mul(v, H));
    p.pelvis = world(p.pelvis);
    p.feet = p.feet.map(world);
    p.hands = p.hands.map(world);
    p
}
impl Show for Rave {
    fn shader(&self) -> &'static str {
        "robot.wgsl"
    }
    fn geometry(&self) -> Geometry {
        Geometry::Instanced
    }
    fn build(&mut self) -> Vec<MeshData> {
        robot::meshes()
    }
    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("hueBase", "Colour", 0., 1., 0.5),
            param("energy", "Dance energy", 0.3, 1.6, 1.),
            param("spread", "Spread", 0.6, 1.4, 1.),
            param("spots", "Spotlights", 0., 2., 1.),
            param("lasers", "Lasers", 0., 3., 1.),
            param("wall", "LED wall", 0., 2., 1.),
            param("sway", "Camera sway", 0., 2., 1.),
        ]
    }
    fn set_params(&mut self, v: &[f32]) {
        self.knobs = v.try_into().ok();
    }
    fn cut_in(&mut self) {
        self.kit = Kit::default();
        self.dancers = Default::default();
        self.drop = None;
    }
    fn frame(&mut self, rx: &Rx, pal: &Pal, _dt: f32, out: &mut Frame) {
        let [base, energy, spread, spots, lasers, wall, sway] = self.knobs.unwrap_or([0.5, 1., 1., 1., 1., 1., 1.]);
        let mut r = self.kit.frame(rx, pal, out, base, 0.1);
        let sw = (r.phrase * 0.5).sin() * sway;
        r.camera([sw * 9., 6.5 + 1.2 * sway * r.phrase.sin(), -27. + 5. * rx.tension], [0., 4.6, 5.], 49.);
        let b = r.b;
        if rx.dropped || (self.dancers[0].current.is_none() && rx.impact > 0.55) {
            self.drop = Some((2. * b).floor() * 0.5);
        }
        // Leave space for a full leg sweep. Tension moves the camera,
        // never the floor marks underneath a planted foot.
        let tight = if spread < 1. { 1. - 0.375 * (1. - spread) } else { spread };
        let line = [(0., 3.), (-5.75, 6.5), (5.75, 6.5), (-11.5, 3.5), (11.5, 3.5), (-17.25, 0.5), (17.25, 0.5)];
        for (j, (x, z)) in line.into_iter().enumerate() {
            let level = r.band(j);
            let amp = ((0.72 + 0.52 * level) * energy).clamp(0.45, 1.35);
            let cue = selection(b, j, self.drop, rx.calm > 0.55);
            let pose = self.dancers[j].sample(b, cue, amp, rx.bpm);
            let mut p = place(pose, [x * tight, 0., z]);
            p.eye = 0.4 + 0.6 * level;
            p.core = 0.3 + 0.8 * level + 0.4 * rx.impact;
            let hue = r.hue + 0.09 * j as f32;
            Android { height: H, phones: j % 2 == 0 }.dance(&mut r, p, hue);
        }
        r.out.mirror_floor(0., 105., 0.32);
        for (j, (x, z)) in line.into_iter().enumerate() {
            let x = x * tight;
            let h = r.hue + 0.09 * j as f32;
            let level = r.band(j);
            r.shaft(
                [x + 3. * (r.phrase + j as f32).sin(), 26., z + 3.],
                [x, 0., z],
                h,
                spots * (0.07 + 0.22 * level + 0.2 * rx.impact),
                0.012,
            );
            // A horizontal pool stays under the feet at any viewing angle.
            r.out.draws.push(super::show::Draw {
                mesh: 3,
                xf: super::xf::Xf::trs([x, 0.1, z], super::xf::euler(90., 0., 0.), [6. + 4. * level; 3]),
                p: [19., h, r.gain * (0.2 + 0.6 * level), 0.],
                e: [0.; 4],
                add: true,
            });
        }
        r.screen([0., 0.04, 6.], [60., 40.], [90., 60.], true, r.hue, r.gain);
        r.screen([0., 13., 22.], [72., 26.], [96., 36.], false, r.hue + 0.1, r.gain * 0.9 * wall);
        for j in 0..10 {
            let i = j as f32;
            let u = (i - 4.5) / 4.5;
            let a = u * 0.8 + 0.5 * (r.phrase + i * 0.5).sin();
            let from = [u * 28., 0.4, 19.];
            r.laser(
                from,
                add(from, [a.sin() * 20., 24., -6. * a.cos()]),
                r.hue + 0.06 * i,
                lasers * (0.25 + 0.6 * rx.mid_fast),
            );
        }
        r.air();
    }
}

#[cfg(test)]
mod tests {
    use super::super::mesh::len;
    use super::*;

    #[test]
    fn floor_contacts_survive_ik_and_move_changes() {
        let mut kit = Kit::default();
        let mut frame = Frame::default();
        let rx = Rx::default();
        let pal = Pal(vec![[1.; 3]; 8]);
        let mut r = kit.frame(&rx, &pal, &mut frame, 0.5, 0.);
        let mut track = Track::default();
        let mut b = 0.;
        for m in SET.into_iter().chain([Groove, Clap, Mill, Tuck, Freeze, Six]) {
            for _ in 0..160 {
                let pose = track.sample(b, Cue { action: m, offset: 0., slow: false }, 1.35, 130.);
                let p = place(pose, [0.; 3]);
                assert!(p.hands.iter().chain(&p.feet).all(|v| v[1] >= 0.));
                r.out.draws.clear();
                Android { height: H, phones: false }.dance(&mut r, p, 0.);
                // Each side ends in eight chrome joints. Check the four
                // end spheres after reach limits, including their radii.
                let mut joints = r.out.draws.iter().filter(|d| d.mesh == 1 && d.p[0] == 11.);
                joints.next().unwrap(); // pelvis
                for foot in p.feet {
                    for joint in 0..8 {
                        let xf = joints.next().unwrap().xf;
                        if joint >= 4 {
                            assert!(xf.t[1] - 0.5 * len(xf.m[1]) >= -1e-4, "{m:?} joint {joint} at {b}");
                        }
                        if joint == 5 && foot[1] <= SOLE * H + 1e-5 {
                            assert!(len(sub(xf.t, foot)) < 1e-4, "{m:?} lost contact at {b}");
                        }
                    }
                }
                b += 1. / 32.;
            }
        }
    }

    #[test]
    fn spin_never_reverses_on_a_tracker_jump() {
        let mut kit = Kit::default();
        let mut frame = Frame::default();
        let mut rx = Rx::default();
        let pal = Pal(vec![[1.; 3]; 8]);
        let mut track = Track::default();
        let mut prev = None::<f32>;
        let mut travel = 0.;
        for beat in [4095.95, 4095.98, 0.01, -0.04, -0.02, 0.01, 0.04] {
            rx.beat_s = beat;
            let b = kit.frame(&rx, &pal, &mut frame, 0.5, 0.).b;
            let p = track.sample(b, Cue { action: Mill, slow: false, offset: 0. }, 1., 130.);
            if let Some(last) = prev {
                let delta = (p.yaw - last + 180.).rem_euclid(360.) - 180.;
                assert!((0.0..8.0).contains(&delta));
                travel += delta;
            }
            prev = Some(p.yaw);
        }
        assert!((travel - 0.09 * 180.).abs() < 0.1);
    }

    #[test]
    fn cypher_clears_the_floor_and_the_drop_freeze_holds() {
        for b in [28., 60., 92.] {
            assert!(POWER.contains(&selection(b, 0, None, false).action));
            for j in 1..7 {
                assert_eq!(selection(b, j, None, false).action, Clap);
            }
        }
        let mut track = Track::default();
        let mut sample = |b| track.sample(b, selection(b, 0, Some(16.), false), 1., 130.);
        sample(15.75);
        sample(16.);
        let a = sample(16.5);
        let z = sample(17.5);
        assert_eq!(a.pelvis, z.pelvis);
        assert_eq!(a.feet, z.feet);
        assert!((a.hands[0][1] - PALM).abs() < 1e-6);
    }
}
