//! RobotKit. All actors share three instanced shapes. The draw list is the
//! part pool, so unused parts need neither hidden transforms nor GPU work.
use super::lit::smooth01;
use super::mesh::{self, MeshData, V3, add, cross, dot, len, lerp3, mul, norm, sub};
use super::rx::{ClkAcc, Rx};
use super::show::{Cam, Draw, Frame, Pal};
use super::stage::{self, BeamStyle};
use super::xf::{I3, M3, Xf, euler, from_to, m3_apply, m3_mul};
use std::f32::consts::TAU;

pub fn meshes() -> Vec<MeshData> {
    vec![
        mesh::rounded_box([1.; 3], 0.014, 1),
        mesh::sphere(0.5, 20, 14),
        super::gear::lathe(&[[0., 0.5], [0.5, 0.5], [0.5, -0.5], [0., -0.5]], 28),
        mesh::plane(1., 1.),
    ]
}

#[derive(Default)]
pub struct Kit {
    beat: stage::BeatClock,
    last: Option<f32>,
    travel: ClkAcc,
}
impl Kit {
    fn advance(&mut self, beat_s: f32) -> (f32, f32) {
        // Unwrap before taking a difference (three laser forms don't divide
        // 4096). A downward grid correction can briefly outrun the music.
        // Wait for it to catch up instead of rewinding a step or the record.
        let beat = self.beat.step(beat_s);
        let prev = self.last.unwrap_or(beat);
        let b = beat.max(prev);
        self.last = Some(b);
        (b, b - prev)
    }
    pub fn frame<'a>(&mut self, rx: &'a Rx, pal: &'a Pal, out: &'a mut Frame, base: f32, drift: f32) -> PartPool<'a> {
        let (b, delta) = self.advance(rx.beat_s);
        let t = self.travel.step(rx.clk, 1.);
        let phrase = b * TAU / 64.;
        let hue = base + drift * (phrase * 0.5).sin();
        let gain = rx.gain(0.6, 1.45);
        super::scenery::globals(rx, pal, out);
        out.g[0] = [hue, gain, t, rx.impact];
        out.g[1] = [rx.calm, rx.mid_slow, rx.kick, 0.];
        PartPool { rx, pal, out, b, delta, t, phrase, hue, gain }
    }
}

pub struct PartPool<'a> {
    pub rx: &'a Rx,
    pub pal: &'a Pal,
    pub out: &'a mut Frame,
    pub b: f32,
    pub delta: f32,
    pub t: f32,
    pub phrase: f32,
    pub hue: f32,
    pub gain: f32,
}

// Slots below 10 are GearKit's own modes, used directly by the DJ booths.
#[derive(Clone, Copy)]
pub enum RobotMats {
    Ceramic,
    Chrome,
    Dark,
    Glow(f32, f32),
}
pub enum Fan {
    Booth { z: f32, scale: f32 },
    Battle,
    Band,
}
use RobotMats::*;
impl PartPool<'_> {
    pub fn camera(&mut self, pos: V3, look: V3, fov: f32) {
        self.out.cam = Cam { pos, look, fov };
    }
    pub fn band(&self, i: usize) -> f32 {
        [self.rx.bass_fast, self.rx.mid_fast, self.rx.mh_fast, self.rx.high_fast][i & 3]
    }
    fn part(&mut self, mesh: usize, xf: Xf, mat: RobotMats) {
        let p = match mat {
            Ceramic => [10., 0., 0., 0.],
            Chrome => [11., 0., 0., 0.],
            Dark => [12., 0., 0., 0.],
            Glow(h, level) => [13., h, level, 0.],
        };
        self.out.draws.push(Draw { mesh, xf, p, e: [0.; 4], add: false });
    }
    pub fn block(&mut self, c: V3, size: V3, mat: RobotMats) {
        self.part(0, Xf::trs(c, I3, size), mat);
    }
    pub fn rotated(&mut self, c: V3, q: M3, size: V3, mat: RobotMats) {
        self.part(0, Xf::trs(c, q, size), mat);
    }
    pub fn ellipsoid(&mut self, c: V3, q: M3, size: V3, mat: RobotMats) {
        self.part(1, Xf::trs(c, q, size), mat);
    }
    pub fn ball(&mut self, c: V3, r: f32, mat: RobotMats) {
        self.ellipsoid(c, I3, [2. * r; 3], mat);
    }
    pub fn cyl(&mut self, a: V3, b: V3, r: f32, mat: RobotMats) {
        let d = sub(b, a);
        let q = from_to([0., 1., 0.], d);
        self.part(2, Xf::trs(lerp3(a, b, 0.5), q, [2. * r, len(d).max(0.001), 2. * r]), mat);
    }
    pub fn screen(&mut self, centre: V3, size: [f32; 2], cells: [f32; 2], floor: bool, hue: f32, gain: f32) {
        let q = if floor { euler(90., 0., 0.) } else { I3 };
        let xf = Xf::trs(centre, q, [size[0], size[1], 1.]);
        self.out.draws.push(Draw {
            mesh: 3,
            xf,
            add: true,
            p: [if floor { 15. } else { 14. }, hue, gain, 0.],
            e: [cells[0], cells[1], 0., 0.],
        });
    }
    pub fn shaft(&mut self, a: V3, b: V3, h: f32, k: f32, spread: f32) {
        stage::beam(
            self.out,
            a,
            b,
            0.14,
            self.pal.hue(h),
            self.gain * k,
            BeamStyle { spread, core: 8., smoke: 0.65, fade: 0.55, hot: 0. },
        );
    }
    pub fn laser(&mut self, a: V3, b: V3, h: f32, k: f32) {
        stage::beam(
            self.out,
            a,
            b,
            0.05,
            self.pal.hue(h),
            self.gain * k,
            BeamStyle { smoke: 0.45, hot: 0.3, ..Default::default() },
        );
    }
    pub fn fan(&mut self, rig: Fan, spread: f32, k: f32) {
        let battle = matches!(rig, Fan::Battle);
        let (n, width, z, depth, slope, scale) = match rig {
            Fan::Booth { z, scale } => (14, 15. * scale, z + 10. * scale, 8. * scale, 0.9, scale),
            Fan::Battle => (14, 24., 12., 8., 0.9, 1.),
            Fan::Band => (12, 20., 20., -6., 0.8, 1.),
        };
        let block = (self.b / 16.).floor() as i32;
        let u = smooth01(self.b.rem_euclid(16.));
        let ph = self.phrase;
        for j in 0..n {
            let i = j as f32;
            let x = 2. * i / (n - 1) as f32 - 1.;
            let angle = |index: i32| match index.rem_euclid(3) {
                0 => x * slope + 0.5 * ph.sin(),
                1 => -x * (slope - 0.2) + 0.4 * (ph + i * 0.4).sin(),
                _ => 0.45 * (ph * 2. + i * 0.9).sin(),
            };
            let a = (angle(block - 1) * (1. - u) + angle(block) * u) * spread;
            let p = [x * width, 0.4 * scale, z];
            let h = self.hue + 0.06 * (j % 5) as f32 + if battle && x > 0. { 0.18 } else { 0. };
            self.laser(
                p,
                add(p, [a.sin() * 22. * scale, if battle { 28. } else { 26. * scale }, depth * a.cos()]),
                h,
                k,
            );
        }
    }
    // Keep the additive air out of the mirror. Face the card towards the
    // camera even on the factory orbit.
    pub fn air(&mut self) {
        let cam = self.out.cam;
        let forward = norm(sub(cam.look, cam.pos));
        let q = super::xf::look_rotation(forward, [0., 1., 0.]);
        let xf = Xf::trs(add(cam.look, mul(forward, 18.)), q, [170., 110., 1.]);
        self.out.draws.push(Draw { mesh: 3, xf, p: [18., self.hue, 0.06, 0.], e: [0.; 4], add: true });
    }
}

/// Project the pole onto the bend plane. Clamp both ends of the reachable
/// interval, including a folded arm with the wrist right at the shoulder.
pub fn ik(a: V3, target: V3, l1: f32, l2: f32, pole: V3) -> (V3, V3) {
    let d = sub(target, a);
    let dist = len(d);
    let dir = if dist > 1e-5 { mul(d, 1. / dist) } else { [0., -1., 0.] };
    let reach = dist.clamp((l1 - l2).abs() + 0.001, l1 + l2 - 0.001);
    let along = (l1 * l1 + reach * reach - l2 * l2) / (2. * reach);
    let height = (l1 * l1 - along * along).max(0.).sqrt();
    let mut bend = sub(pole, mul(dir, dot(pole, dir)));
    if len(bend) < 1e-4 {
        bend = cross(dir, if dir[0].abs() < 0.9 { [1., 0., 0.] } else { [0., 1., 0.] });
    }
    (add(a, add(mul(dir, along), mul(norm(bend), height))), add(a, mul(dir, reach)))
}

#[derive(Clone, Copy)]
pub struct AndroidPose {
    pub pelvis: V3,
    pub yaw: f32,
    pub chest: V3,
    pub head: V3,
    /// Left first. The performer's left appears on the right of the shot.
    pub hands: [V3; 2],
    pub feet: [V3; 2],
    pub eye: f32,
    pub core: f32,
}
pub struct Android {
    pub height: f32,
    pub phones: bool,
}
#[derive(Clone, Copy, PartialEq)]
enum Role {
    Stage,
    Crowd(usize),
    Dancer,
}

// The usual downward elbow pole can fold an arm through the floor
// in a handstand. Bend towards the upper side of the same IK circle.
fn limb(a: V3, target: V3, l1: f32, l2: f32, pole: V3, floor: bool) -> (V3, V3) {
    let (joint, end) = ik(a, target, l1, l2, pole);
    let limit = 0.23 * l1;
    if !floor || joint[1] >= limit {
        return (joint, end);
    }
    // Rotate only as far as contact, preserving both bone lengths.
    // Switching poles altogether would snap the elbow on the way down.
    let axis = norm(sub(end, a));
    let centre = add(a, mul(axis, dot(axis, sub(joint, a))));
    let offset = sub(joint, centre);
    let radius = len(offset);
    let side = norm(cross(axis, [0., 1., 0.]));
    let up = cross(side, axis);
    let y = ((limit - centre[1]) / up[1].max(1e-6)).clamp(-radius, radius);
    let x = (radius * radius - y * y).max(0.).sqrt().copysign(dot(side, offset));
    (add(centre, add(mul(side, x), mul(up, y))), end)
}
impl Android {
    pub fn apply(&self, r: &mut PartPool<'_>, p: AndroidPose, hue: f32) {
        self.pose(r, p, hue, Role::Stage);
    }
    pub fn dance(&self, r: &mut PartPool<'_>, p: AndroidPose, hue: f32) {
        self.pose(r, p, hue, Role::Dancer);
    }

    /// The crowd shares the stage IK. Keep the shell and joint finishes
    /// distinct under the same backlight as the complete Alice meshes.
    pub fn audience(&self, r: &mut PartPool<'_>, p: AndroidPose, first: usize, helmet: usize, seed: f32, film: bool) {
        let start = r.out.draws.len();
        self.pose(r, p, 0., Role::Crowd(helmet));
        for d in &mut r.out.draws[start..] {
            d.mesh = match d.mesh {
                0 => first + 2,
                1 => first,
                2 => first + 1,
                mesh => mesh,
            };
            d.e[0] = if d.p[0] == 11. { 0.94 } else { 0.12 + 0.42 * seed };
            d.p = [16., seed, 0., 1.];
        }
        if film {
            let h = self.height;
            let phone = add(p.hands[0], [0., 0.06 * h, 0.]);
            r.block(phone, mul([0.054, 0.099, 0.013], h), Dark);
            r.out.draws.last_mut().unwrap().p = [16., seed, 0., 1.];
            r.block(add(phone, [0., 0., -0.008 * h]), mul([0.044, 0.078, 0.003], h), Glow(r.hue + seed * 0.3, 0.32));
        }
    }

    fn pose(&self, r: &mut PartPool<'_>, p: AndroidPose, hue: f32, role: Role) {
        let h = self.height;
        let dance = role == Role::Dancer;
        let crowd = matches!(role, Role::Crowd(_));
        let body = euler(0., 180. + p.yaw, 0.);
        let rot = |[x, y, z]: V3| euler(x, y, z);
        let chest = m3_mul(&body, &rot(p.chest));
        let head = m3_mul(&chest, &rot(p.head));
        let local = |q: &M3, v| m3_apply(q, mul(v, h));
        let torso = |v| add(p.pelvis, local(&chest, v));
        let neck = torso([0., 0.33, 0.]);
        let skull = add(neck, local(&head, [0., 0.085, 0.]));
        let face = |v| add(skull, local(&head, v));
        r.ball(p.pelvis, 0.052 * h, Chrome);
        r.cyl(p.pelvis, torso([0., 0.15, 0.]), 0.048 * h, Ceramic);
        if let Role::Crowd(shell) = role {
            // Seen over the shoulders, the yoke, collar and helmet seam
            // carry more of the character than a visor on the far side.
            r.rotated(torso([0., 0.199, 0.]), chest, mul([0.232, 0.19, 0.149], h), Ceramic);
            r.rotated(torso([0., 0.271, -0.009]), chest, mul([0.269, 0.086, 0.15], h), Chrome);
            r.rotated(torso([0., 0.228, -0.076]), chest, mul([0.125, 0.116, 0.036], h), Ceramic);
            r.cyl(torso([0., 0.302, 0.]), face([0., -0.045, 0.]), 0.052 * h, Chrome);
            r.part(shell, Xf::trs(skull, head, [h; 3]), Ceramic);
        } else {
            r.ellipsoid(torso([0., 0.2, 0.]), chest, mul([0.235, 0.2, 0.13], h), Ceramic);
            r.ellipsoid(skull, head, mul([0.125, 0.15, 0.135], h), Ceramic);
            r.cyl(torso([0., 0.295, 0.]), face([0., -0.055, 0.]), 0.022 * h, Chrome);
        }
        for (i, s) in [-1., 1.].into_iter().enumerate() {
            let shoulder = torso([s * 0.118, 0.28, 0.]);
            let hip = add(p.pelvis, local(&body, [s * 0.055, -0.02, 0.]));
            let (elbow, wrist) =
                limb(shoulder, p.hands[i], 0.165 * h, 0.155 * h, m3_apply(&body, [s * 0.6, -1., -0.4]), dance);
            let (knee, ankle) = limb(hip, p.feet[i], 0.245 * h, 0.245 * h, m3_apply(&body, [s * 0.1, 0., 1.]), dance);
            if crowd {
                r.rotated(torso([s * 0.132, 0.278, 0.]), chest, mul([0.115, 0.107, 0.139], h), Ceramic);
                for (a, b, width) in [(shoulder, elbow, 0.095), (elbow, wrist, 0.088)] {
                    let axis = sub(b, a);
                    let q = super::xf::look_rotation(axis, m3_apply(&body, [0., 0., -1.]));
                    r.cyl(a, b, 0.033 * h, Chrome);
                    r.rotated(lerp3(a, b, 0.49), q, [width * h, width * h, 0.69 * len(axis)], Ceramic);
                }
                r.cyl(hip, knee, 0.05 * h, Ceramic);
                r.cyl(knee, ankle, 0.043 * h, Ceramic);
            } else {
                for (a, b, radius) in
                    [(shoulder, elbow, 0.034), (elbow, wrist, 0.030), (hip, knee, 0.043), (knee, ankle, 0.03655)]
                {
                    r.cyl(a, b, radius * h, Ceramic);
                }
                r.ellipsoid(torso([s * 0.138, 0.295, 0.]), chest, mul([0.085, 0.07, 0.085], h), Ceramic);
            }
            let mut palm = add(wrist, mul(norm(sub(wrist, elbow)), 0.035 * h));
            let mut toe = local(&body, [0., -0.015, 0.045]);
            if dance {
                // The ankle is a world anchor. Let the hips twist over a
                // planted foot and only turn the toe once it's lifted.
                toe = lerp3(mul([0., -0.015, -0.045], h), toe, smooth01((ankle[1] / h - 0.05) / 0.08));
                let contact = smooth01((wrist[1] / h - 0.071) / 0.035);
                palm[1] = 0.036 * h + (palm[1] - 0.036 * h).max(0.) * contact;
            }
            let foot = add(ankle, toe);
            for (c, radius) in [
                (shoulder, 0.042),
                (elbow, 0.037),
                (hip, 0.05),
                (knee, 0.043),
                (wrist, 0.03),
                (ankle, 0.034),
                (palm, 0.036),
                (foot, 0.034),
            ] {
                r.ball(c, radius * h, Chrome);
            }
            if self.phones {
                r.cyl(face([s * 0.056, 0., 0.]), face([s * 0.084, 0., 0.]), 0.04 * h, Dark);
                let a = face([s * 0.066, 0.07, 0.]);
                r.cyl(face([s * 0.076, 0., 0.]), a, 0.0085 * h, Dark);
                r.cyl(a, face([0., 0.098, 0.]), 0.0085 * h, Dark);
            }
        }
        if crowd {
            return;
        }
        r.ball(torso([0., 0.225, 0.072]), (0.029 + 0.006 * p.core) * h, Glow(hue, 0.3 + 2.2 * p.core));
        r.rotated(face([0., 0.014, 0.062]), head, mul([0.1, 0.04, 0.012], h), Glow(hue + 0.08, 0.25 + 1.4 * p.eye));
        for j in 0..7 {
            let i = j as f32;
            let level = r.rx.spec_at(0.05 + 0.15 * i);
            r.rotated(
                face([(i - 3.) * 0.0135, 0.014, 0.07]),
                head,
                mul([0.008, 0.005 + 0.03 * level, 0.006], h),
                Glow(hue + 0.3 + 0.05 * i, 1.2 + 2.5 * level),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ik_keeps_both_lengths_at_the_limits_and_on_the_pole() {
        let start = [1., 2., 3.];
        for target in [start, [1., 1., 3.], [1., 30., 3.], [-0.5, 1., 3.]] {
            let (elbow, wrist) = ik(start, target, 1.65, 1.55, [0., -1., 0.]);
            assert!((len(sub(start, elbow)) - 1.65).abs() < 1e-4);
            assert!((len(sub(elbow, wrist)) - 1.55).abs() < 1e-4);
            if (0.11..3.19).contains(&len(sub(start, target))) {
                assert!(len(sub(target, wrist)) < 1e-4);
            }
        }
    }

    #[test]
    fn routine_never_rewinds_on_tracker_correction_or_wrap() {
        let mut kit = Kit::default();
        let mut last = 4095.95;
        for beat in [4095.95, 4095.98, 0.01, -0.04, -0.02, 0.01, 0.04] {
            let (b, advance) = kit.advance(beat);
            assert!(b >= last && (0.0..0.05).contains(&advance));
            last = b;
        }
        assert!((last - 4096.04).abs() < 0.001);
    }

    #[test]
    fn left_shoulder_faces_positive_x_and_visor_faces_audience() {
        let mut frame = Frame::default();
        let rx = Rx::default();
        let pal = Pal(vec![[1.; 3]; 8]);
        let mut kit = Kit::default();
        let mut pool = kit.frame(&rx, &pal, &mut frame, 0.5, 0.);
        let pose = AndroidPose {
            pelvis: [0., 5., 0.],
            yaw: 0.,
            chest: [0.; 3],
            head: [0.; 3],
            hands: [[1., 6., -1.], [-1., 6., -1.]],
            feet: [[0.5, 0.4, 0.], [-0.5, 0.4, 0.]],
            eye: 1.,
            core: 1.,
        };
        Android { height: 10., phones: false }.apply(&mut pool, pose, 0.5);
        let arms = frame.draws.iter().filter(|d| d.mesh == 2 && d.p[0] == 10.).collect::<Vec<_>>();
        let first = arms[1].xf.point([0., -0.5, 0.]);
        assert!(len(sub(first, [1.18, 7.8, 0.])) < 1e-4);
        let visor = frame.draws.iter().filter(|d| d.mesh == 0).collect::<Vec<_>>();
        assert_eq!(visor.len(), 8);
        assert!(visor.iter().all(|d| d.xf.t[2] < -0.6));
    }
}
