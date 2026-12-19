use super::{
    mesh::*,
    rx::{KickStroke, Rx},
    show::{Frame, Geometry, Pal, Show},
};
use std::f32::consts::TAU;

use super::{
    private::{Factory, Mode, Passes},
    show::Cam,
};

pub fn build(b: &Factory<'_>, p: &mut Passes) {
    let buffer = |size| {
        b.d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("leviathan"),
            size,
            usage: wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        })
    };
    let skin = buffer(96 * 33 * 16);
    let strands = buffer(1024 * 24 * 32);
    p.steps.push(b.step("body", &[b.frame(), (2, skin.as_entire_binding())], [50, 1, 1]));
    p.steps.push(b.step("stream", &[b.frame(), (3, strands.as_entire_binding())], [16, 1, 1]));
    p.layers.push(b.layer(
        "vs_skin",
        "fs_skin",
        Mode::Skin,
        &[b.frame(), (4, skin.as_entire_binding())],
        95 * 32 * 6,
        1,
    ));
    p.layers.push(b.layer(
        "vs_thread",
        "fs_thread",
        Mode::Add,
        &[b.frame(), (5, strands.as_entire_binding())],
        23 * 6,
        1024,
    ));
    p.layers.push(b.layer("vs_mote", "fs_mote", Mode::Add, &[b.frame()], 6, 6000));
}

pub struct Leviathan {
    k: [f32; 7],
    prev: Option<f32>,
    spine: [V3; 96],
    yaw: f32,
    pitch: f32,
    travel: f32,
    orbit: f32,
    energy: f32,
    mid: f32,
    bass: f32,
    stroke: KickStroke,
    fov: f32,
    history: std::collections::VecDeque<(f32, f32)>,
}
impl Default for Leviathan {
    fn default() -> Self {
        Self {
            k: [1., 1., 1., 1., 1., 0.15, 1.],
            prev: None,
            spine: [[0.; 3]; 96],
            yaw: 0.,
            pitch: 0.,
            travel: 0.,
            orbit: 0.,
            energy: 0.,
            mid: 0.,
            bass: 0.,
            stroke: KickStroke::default(),
            fov: 0.,
            history: Default::default(),
        }
    }
}
impl Show for Leviathan {
    fn shader(&self) -> &'static str {
        "leviathan.wgsl"
    }
    fn geometry(&self) -> Geometry {
        Geometry::Screen
    }
    fn build(&mut self) -> Vec<MeshData> {
        Vec::new()
    }
    fn params(&self) -> Vec<crate::showparams::ParamDef> {
        use super::stage::param;
        vec![
            param("wingAmt", "Wing beat", 0., 2., 1.),
            param("swaySway", "Swim sway", 0., 3., 1.),
            param("pulseAmt", "Kick pulse", 0., 2., 1.),
            param("strands", "Strands", 0., 4., 1.),
            param("turbAmt", "Turbulence", 0., 6., 1.),
            param("strandHue", "Strand colour", 0., 1., 0.15),
            param("zoom", "Camera distance", 0.5, 2., 1.),
        ]
    }
    fn set_params(&mut self, v: &[f32]) {
        for (a, b) in self.k.iter_mut().zip(v) {
            *a = *b;
        }
    }
    fn cut_in(&mut self) {
        self.prev = None;
        self.history.clear();
        self.stroke = KickStroke::default();
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        let dt = dt.min(1. / 30.);
        let [wing, sway, pulse, strands, turb, hue, zoom] = self.k;
        let first = self.prev.is_none();
        let d = super::scenery::clock_delta(&mut self.prev, rx.clk).min(0.18);
        self.energy += (rx.energy - self.energy) * (1. - (-dt / 0.8).exp());
        self.bass += (rx.bass_fast - self.bass) * (1. - (-dt / 0.2).exp());
        self.mid += ((rx.mid_fast + rx.mh_fast) * 0.5 - self.mid) * (1. - (-dt / 0.35).exp());
        let step = d * ((2.1 + 1.1 * self.energy) * (1. - 0.45 * rx.calm) + 2. * rx.impact);
        self.travel += step;
        let head = self.spine[0];
        let phrase = rx.beat_s * TAU / 64.;
        let home = (-head[0]).atan2(-head[2]);
        let turn = (home - self.yaw + TAU * 0.5).rem_euclid(TAU) - TAU * 0.5;
        self.yaw += dt
            * (0.32 * (phrase * 0.5 + 0.3).sin()
                + 0.13 * (self.travel * 0.043).sin()
                + turn * ((len(head) - 25.) / 30.).clamp(0., 1.) * 0.6);
        let pitch = 14. * (phrase * 0.25 + 1.1).sin() - (head[1] * 1.5).clamp(-25., 25.);
        self.pitch += (pitch.to_radians() - self.pitch) * (1. - (-dt * 0.6).exp());
        let (s, c) = self.yaw.sin_cos();
        let (y, r) = self.pitch.sin_cos();
        let fwd = [s * r, y, c * r];
        if first {
            for (i, p) in self.spine.iter_mut().enumerate() {
                *p = add(head, mul(fwd, -0.36 * i as f32));
            }
        }
        self.spine[0] = add(head, mul(fwd, step));
        for i in 1..96 {
            let a = self.spine[i - 1];
            self.spine[i] = add(a, mul(norm(sub(self.spine[i], a)), 0.36));
        }
        // Time history instead of 45 frames, so the pulse still takes
        // three quarters of a second to reach the tail at 120 Hz.
        for (age, _) in &mut self.history {
            *age += dt;
        }
        let hit = self.stroke.step(rx, dt);
        self.history.push_front((0., hit.max(rx.kick) * (1. - rx.calm)));
        self.history.truncate(256);
        super::scenery::globals(rx, pal, out);
        self.orbit += d * 0.055 * (phrase * 0.5).sin();
        let a = self.yaw + 70f32.to_radians() + self.orbit;
        let look = self.spine[34];
        let dir = norm([
            a.sin() * (38. + 8. * rx.calm),
            16. + 7. * (phrase * 0.5 + 0.8).sin(),
            a.cos() * (38. + 8. * rx.calm),
        ]);
        let range = (38. + 8. * rx.calm).hypot(16. + 7. * (phrase * 0.5 + 0.8).sin());
        let mut distance = range * zoom;
        let across = norm(cross(dir, [0., 1., 0.]));
        let up = cross(across, dir);
        let (mut left, mut rightmost, mut vertical) = (0_f32, 0_f32, 0_f32);
        let mut measure = |point| {
            let q = sub(point, look);
            let depth = (range - dot(q, dir)).max(1.);
            let x = dot(q, across) / depth;
            left = left.min(x);
            rightmost = rightmost.max(x);
            vertical = vertical.max(dot(q, up).abs() / depth);
        };
        let mut k = 0;
        for i in 0usize..96 {
            let u = i as f32 / 95.;
            let t = norm(sub(self.spine[i.saturating_sub(1)], self.spine[(i + 1).min(95)]));
            let right = norm(cross([0., 1., 0.], t));
            // Fit the resting silhouette. Measuring the displaced mesh
            // would zoom out on every kick and hide the stroke.
            measure(self.spine[i]);
            if i == 29 {
                let swept = sub(self.spine[i], mul(t, 5.));
                for side in [-1., 1.] {
                    let tip = add(swept, mul(right, side * 11.));
                    measure(tip);
                    measure(sub(tip, mul(cross(t, right), 7.)));
                }
            }
            let offset = (rx.beat_s * TAU * 0.5 - u * 7.).sin() * (0.15 + 2.4 * u * u) * sway;
            let p = add(self.spine[i], mul(right, offset));
            let delay = u * 0.75;
            while k + 1 < self.history.len() && self.history[k + 1].0 < delay {
                k += 1;
            }
            let (t0, x) = self.history[k];
            let (t1, y) = self.history.get(k + 1).copied().unwrap_or((t0 + 0.04, 0.));
            let v = x + (y - x) * ((delay - t0) / (t1 - t0).max(1e-5)).clamp(0., 1.);
            out.g[32 + i] = [p[0], p[1], p[2], pulse * v];
            // Bound the entire swept wing in front of the eye, even
            // on a tight turn at minimum zoom and maximum pulse.
            let wing_span = if i < 55 { 26. } else { 8. };
            distance = distance.max(dot(sub(p, look), dir) + wing_span);
        }
        // Half-angle tangent for 45% width at normal zoom. Keep the
        // distance knob independent and leave room on a head-on turn.
        let half = ((rightmost - left) / (0.9 * out.aspect.max(0.5))).max(vertical / 0.9);
        let fov = 2. * half.clamp(0.285, 1.25).atan().to_degrees();
        self.fov = if first { fov } else { self.fov + (fov - self.fov) * (1. - (-1.8 * dt).exp()) };
        out.cam = Cam { pos: add(look, mul(dir, distance)), look, fov: self.fov };
        let stroke = (0.46 + 0.85 * rx.bass_fast) * (1. - 0.35 * rx.calm) * wing;
        out.g[0] = [dt, self.travel * 0.045, rx.beat_s.rem_euclid(1.) * TAU, stroke];
        out.g[1] = [
            1. + 0.12 * self.bass * (1. - 0.5 * rx.calm),
            (0.3 + 1.2 * self.mid) * turb,
            rx.impact,
            16. + 7. * self.mid,
        ];
        out.g[20] = [fwd[0], fwd[1], fwd[2], 10. + 3. * (step / dt.max(0.001)).min(20.)];
        let gain = 0.5 + 0.3 * rx.intensity;
        out.g[21] = [gain, gain * (0.28 + 0.8 * rx.impact) * strands, hue, 0.18 + 0.12 * rx.intensity];
        out.g[22] = [first as u8 as f32, self.travel, hit * wing, 0.];
    }
}
