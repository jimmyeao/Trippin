use super::{
    lit::h,
    mesh::*,
    rx::Rx,
    show::{Frame, Geometry, Pal, Show},
};
use std::f32::consts::TAU;

use super::{
    show::{Cam, Draw, Screen},
    stage::BeamStyle,
    xf::*,
};

fn android() -> MeshData {
    let b = include_bytes!("../../assets/native3d/android.bytes");
    assert_eq!(&b[..4], b"TCRC");
    let count = u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize;
    let (data, indices) = b[12..].split_at(count * 36);
    let verts = data
        .chunks_exact(36)
        .map(|v| {
            let read = |i: usize| f32::from_le_bytes(v[i..i + 4].try_into().unwrap());
            // The shipped TCRC has two nonzero influences at most. Pack
            // both joints and both weights losslessly in one float's 24
            // significant bits, leaving the other UV component for RGB8.
            assert_eq!(&v[30..32], &[0, 0]);
            let skin = u32::from_le_bytes([v[24] | (v[25] << 4), v[28], v[29], 0]);
            let rgb = u32::from_le_bytes([v[32], v[33], v[34], 0]);
            Vertex {
                pos: [-read(0), read(4), read(8)],
                n: [-read(12), read(16), read(20)],
                uv: [skin as f32, rgb as f32],
            }
        })
        .collect();
    let idx = indices
        .chunks_exact(6)
        .flat_map(|t| [0usize, 4, 2].map(|i| u16::from_le_bytes([t[i], t[i + 1]]) as u32))
        .collect();
    MeshData { verts, idx }
}
fn joints() -> [V3; 12] {
    let rig: serde_json::Value = serde_json::from_str(include_str!("../../assets/native3d/android_rig.json")).unwrap();
    [
        "pelvis",
        "waist",
        "neck",
        "shoulder_l",
        "elbow_l",
        "shoulder_r",
        "elbow_r",
        "hip_l",
        "knee_l",
        "hip_r",
        "knee_r",
        "head",
    ]
    .map(|key| {
        let p = &rig["joints"][key];
        let [x, y, z]: V3 = std::array::from_fn(|i| p[i].as_f64().unwrap() as f32);
        [-x, y, z]
    })
}
fn about(p: V3, m: M3) -> Xf {
    Xf::tr(sub(p, m3_apply(&m, p)), m)
}

// A thousand towers replayed for depth, colour and reflection. Keep
// the bevels in the facade shader and spend just two triangles per face.
fn tower() -> MeshData {
    let faces = [(0., 0.), (0., 90.), (0., 180.), (0., 270.), (90., 0.), (-90., 0.)];
    MeshData::combine(
        faces
            .into_iter()
            .map(|(x, y)| {
                let m = euler(x, y, 0.);
                let mut face = plane(1., 1.);
                for v in &mut face.verts {
                    v.n = m3_apply(&m, v.n);
                    v.pos = add(m3_apply(&m, v.pos), mul(v.n, 0.5));
                }
                face
            })
            .collect(),
    )
}

pub struct Colossus {
    k: [f32; 6],
    j: [V3; 12],
    city: Vec<Draw>,
    prev: Option<f32>,
    orbit: f32,
    flow: f32,
    arms: f32,
    wave: f32,
    rings: super::gear::Rings,
    energy: f32,
    jaw: f32,
}
impl Default for Colossus {
    fn default() -> Self {
        Self {
            k: [1., 1., 1., 1., 0.4, 1.],
            j: joints(),
            city: Vec::new(),
            prev: None,
            orbit: 0.,
            flow: 0.,
            arms: 0.,
            wave: 10.,
            rings: Default::default(),
            energy: 0.,
            jaw: 0.,
        }
    }
}
impl Show for Colossus {
    fn shader(&self) -> &'static str {
        "colossus.wgsl"
    }
    fn geometry(&self) -> Geometry {
        Geometry::Instanced
    }
    fn build(&mut self) -> Vec<MeshData> {
        self.city.clear();
        for x in -18..=18 {
            for z in -18..=18 {
                let i = (x + 18) * 37 + z + 18;
                let x = x as f32 * 24. + 4. * h(i, 1) - 2.;
                let z = z as f32 * 24. + 4. * h(i, 2) - 2.;
                let r = x.hypot(z);
                if r < 80. || h(i, 3) < 0.12 {
                    continue;
                }
                let u = ((r - 80.) / 240.).clamp(0., 1.);
                let y = 5. + 21. * u + h(i, 4).powi(3) * (8. + 72. * u);
                let mut d = Draw::at(2, [0.; 3], [2., r, y, h(i, 7)]);
                d.xf = Xf::trs([x, y * 0.5, z], I3, [9. + 9. * h(i, 5), y, 9. + 9. * h(i, 6)]);
                self.city.push(d);
            }
        }
        vec![android(), sphere(1., 96, 64), tower()]
    }
    fn params(&self) -> Vec<crate::showparams::ParamDef> {
        use super::stage::param;
        vec![
            param("dance", "Dance energy", 0., 2., 1.),
            param("panel", "Panel glow", 0., 2., 1.),
            param("cityWave", "City kick wave", 0., 2., 1.),
            param("searchlights", "Searchlights", 0., 3., 1.),
            param("glowHue", "Glow colour", 0., 1., 0.4),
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
    }
    fn screens(&self) -> &'static [Screen] {
        &[Screen::Sky]
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        let [dance, panel, wave, lights, hue, zoom] = self.k;
        let phrase = rx.beat_s * TAU / 64.;
        let d = super::scenery::clock_delta(&mut self.prev, rx.clk);
        self.flow += 0.65 * d;
        self.arms += (super::lit::smooth01(rx.calm) - self.arms) * (1. - (-dt / 1.6).exp());
        self.energy += (rx.energy - self.energy) * (1. - (-dt / 0.8).exp());
        self.jaw += ((1.8 * rx.mh_fast - 0.25).clamp(0., 1.) - self.jaw) * (1. - (-dt / 0.08).exp());
        if rx.kick_onset {
            self.wave = -0.045;
        }
        self.wave += dt;
        let kick = rx.kick * (1. - rx.calm);
        let pump = (0.5 - 0.5 * (rx.beat_s * TAU * 0.5).cos()) * (0.25 + 0.75 * self.energy) * (1. - self.arms) * dance;
        let sway = (phrase * 0.5).sin() * (1. - 0.5 * self.arms);
        let mut bone = [Xf::default(); 11];
        let j = self.j;
        bone[0] = Xf::t([0., -0.014 * kick, 0.]).then(&about(j[0], euler(0., 0., 2.5 * sway)));
        bone[1] = bone[0].then(&about(j[1], euler(4. * pump, 12.6 * sway, 0.)));
        bone[2] = bone[1].then(&about(
            j[2],
            euler(
                7. + 4.6 * pump + 3. * (self.flow * 0.16).sin(),
                21. * (self.flow * 0.24).sin() + 11. * phrase.sin(),
                0.,
            ),
        ));
        for k in [3, 5] {
            let s = j[k][0].signum();
            bone[k] = bone[1].then(&about(j[k], euler(0., 0., -s * (2.25 * self.arms + 0.35 * pump).to_degrees())));
            bone[k + 1] =
                bone[k].then(&about(j[k + 1], euler(0., 0., s * (0.9 * pump + 0.35 * self.arms).to_degrees())));
            bone[k + 4] = bone[0].then(&about(j[k + 4], euler(-22. * kick, 0., 0.)));
            bone[k + 5] = bone[k + 4].then(&about(j[k + 5], euler(42. * kick, 0., 0.)));
        }
        // The sculpt faces +Z. Move on the audience arc directly,
        // never on a chord from the previous show's camera.
        self.orbit = (self.orbit + d * 0.055 * (phrase * 0.5 + 0.7).sin()).clamp(-0.8, 0.8);
        let r = ((21. + 6. * rx.calm) * zoom).clamp(17., 54.);
        out.cam = Cam {
            pos: [r * self.orbit.sin(), 4. + 2. * (phrase * 0.25).sin(), r * self.orbit.cos()],
            look: [0., 14.4, 0.],
            fov: 60.,
        };
        super::scenery::globals(rx, pal, out);
        out.g[0] = [panel * (kick * 0.8 + 3. * rx.impact), self.wave * 2.2, self.flow, rx.calm];
        out.g[1] = [self.jaw * (1. - 0.5 * rx.calm), rx.bass_fast, kick, hue + 0.1 * (phrase * 0.25).sin()];
        out.g[20] = [0., 0., (0.2 + 0.8 * self.energy) * (1. - 0.4 * rx.calm), rx.impact];
        for (i, b) in bone.iter().enumerate() {
            out.g[21 + i * 3..24 + i * 3].copy_from_slice(&b.rows());
        }
        let body = Xf::trs([0.; 3], I3, [24.; 3]);
        let head = body.then(&bone[2]).then(&Xf::trs(j[11], I3, mul([0.056, 0.072, 0.064], 1.06)));
        let v = norm(sub(out.cam.pos, head.t));
        let gaze = |i: usize| 2. * dot(v, norm(head.m.map(|row| row[i])));
        out.draws.push(Draw { xf: body, ..Draw::at(0, [0.; 3], [0.; 4]) });
        out.draws.push(Draw { xf: head, ..Draw::at(1, [0.; 3], [1., gaze(0), gaze(1), 0.]) });
        // At 140 m/s the first towers are more than a beat away at
        // club tempos. A new kick mustn't erase the front en route.
        self.rings.step(rx, dt, 0.3, 0.7);
        for d in &self.city {
            let mut tower = *d;
            tower.p[2] = wave * self.rings.at(d.p[1], 140., 0.0015, 1. / 1.2);
            out.draws.push(tower);
        }
        out.mirror_floor(0.02, 260., 0.65);
        for i in 0..10 {
            let u = i as f32 * 0.1;
            let a = u * TAU + 0.3;
            let r = 95. + (i % 3) as f32 * 35.;
            let p = [a.cos() * r, 26. + (i % 4) as f32 * 9., a.sin() * r];
            let sweep = (phrase * 0.5 + u * TAU).sin() * 28. + (self.flow * 0.05 + u * 11.).sin() * 10.;
            let tilt = 19. + 7. * (phrase * 0.25 + u * 4.).sin();
            let dir = m3_apply(&euler(tilt, 90. - a.to_degrees() + sweep, 0.), [0., 420., 0.]);
            out.beam(
                p,
                add(p, dir),
                0.5,
                pal.at(0.3 + u * 0.4),
                (0.04 + 0.08 * self.energy) * (1. - 0.6 * rx.calm) * lights,
                BeamStyle { spread: 0.025, core: 8., smoke: 0.6, fade: 0.35, hot: 0.15 },
            );
        }
    }
}
