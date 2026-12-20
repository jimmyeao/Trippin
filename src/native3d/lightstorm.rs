//! LightstormShow. Three overhead trusses and a floor ring aim through the same six cues.

use std::f32::consts::TAU;

use super::lit::smooth01;
use super::mesh::{self, MeshData, V3, add, lerp3, mul, norm, sub};
use super::rx::{ClkAcc, Rx};
use super::show::{CamRig, Draw, Frame, Pal, Show};
use super::stage::{self, BeamStyle, BeatClock, param};
use super::xf::{Xf, euler};
use crate::showparams::ParamDef;

fn head(i: usize) -> V3 {
    if i < 30 {
        [-27.0 + (i % 10) as f32 * 6.0, 19.0 + (i / 10) as f32 * 1.5, -12.0 + (i / 10) as f32 * 12.0]
    } else {
        let (s, c) = ((i - 30) as f32 * TAU / 18.0).sin_cos();
        [c * 24.0, 0.4, s * 24.0]
    }
}

fn target(i: usize, form: usize, clk: f32, ph: f32) -> V3 {
    let ring = i >= 30;
    let row = if ring { 0 } else { i / 10 };
    let u = if ring { (i - 30) as f32 / 18.0 } else { (i % 10) as f32 / 9.0 };
    let side = 2.0 * u - 1.0;
    let a = u * TAU;
    let z = row as f32 - 1.0;
    let dir = if row == 1 { -1.0 } else { 1.0 };
    match form {
        0 => {
            let scan = ph * 16.0;
            if ring { [side * 14.0, 18.0, scan * 0.4] } else { [side * 22.0, 0.0, scan + z * 3.0] }
        }
        1 => {
            let (s, c) = (clk * 0.18 + a + row as f32 * 2.1).sin_cos();
            if ring { [c * 5.0, 24.0, s * 5.0] } else { [c * 11.0, 0.0, s * 11.0] }
        }
        2 => {
            let wave = (clk * 0.22 + u * 5.0 + row as f32 * 1.3).sin();
            let r = 24.0 * (0.7 - 0.3 * wave);
            if ring {
                [a.cos() * r, 22.0, a.sin() * r]
            } else {
                [side * 26.0 + wave * 14.0, 0.0, z * 12.0 + (clk * 0.17 + u * 3.0).cos() * 8.0]
            }
        }
        3 => {
            if ring {
                [ph * 6.0, 17.0, 0.0]
            } else {
                [side * dir * 20.0, 0.0, z * 14.0 + side * 10.0]
            }
        }
        4 => {
            let (s, c) = (a + clk * 0.05).sin_cos();
            if ring {
                [c * 14.0, 20.0, s * 14.0]
            } else {
                [(clk * 0.13 + u * 0.7).sin() * 20.0 * dir, 0.0, z * 16.0 + side * 4.0]
            }
        }
        _ => {
            if ring {
                [-a.cos() * 22.0, 14.0, -a.sin() * 22.0]
            } else {
                [-side * 22.0, 0.0, z * 12.0 + ph * 6.0]
            }
        }
    }
}
pub struct Lightstorm {
    rig: CamRig,
    beats: BeatClock,
    travel: ClkAcc,
    form: Option<usize>,
    start: f32,
    from: [V3; 48],
    aim: [V3; 48],
    old_col: [V3; 48],
    colour: [V3; 48],
    form_bars: f32,
    sweep: f32,
    beam_width: f32,
    cone_amt: f32,
    hue_off: f32,
    haze_amt: f32,
    zoom: f32,
}

impl Default for Lightstorm {
    fn default() -> Self {
        Self {
            rig: Default::default(),
            beats: Default::default(),
            travel: Default::default(),
            form: Default::default(),
            start: Default::default(),
            from: [[0.0; 3]; 48],
            aim: [[0.0; 3]; 48],
            old_col: [[0.0; 3]; 48],
            colour: [[0.0; 3]; 48],
            form_bars: 4.0,
            sweep: 1.0,
            beam_width: 1.0,
            cone_amt: 1.0,
            hue_off: 0.0,
            haze_amt: 1.0,
            zoom: 1.0,
        }
    }
}

impl Show for Lightstorm {
    fn shader(&self) -> &'static str {
        "stage.wgsl"
    }

    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("formbars", "Formation bars", 1.0, 16.0, 4.0),
            param("sweep", "Sweep speed", 0.0, 3.0, 1.0),
            param("beamwidth", "Beam width", 0.3, 2.5, 1.0),
            param("coneamt", "Beam haze", 0.0, 2.0, 1.0),
            param("hueoff", "Colour", 0.0, 1.0, 0.0),
            param("hazeamt", "Haze", 0.0, 3.0, 1.0),
            param("zoom", "Camera distance", 0.5, 2.0, 1.0),
        ]
    }

    fn set_params(&mut self, v: &[f32]) {
        if let [form_bars, sweep, beam_width, cone_amt, hue_off, haze_amt, zoom] = *v {
            self.form_bars = form_bars;
            self.sweep = sweep;
            self.beam_width = beam_width;
            self.cone_amt = cone_amt;
            self.hue_off = hue_off;
            self.haze_amt = haze_amt;
            self.zoom = zoom;
        }
    }

    fn build(&mut self) -> Vec<MeshData> {
        vec![mesh::plane(120.0, 36.0), mesh::quad_up(1.0, 1.0)]
    }

    fn cut_in(&mut self) {
        self.rig.snap();
        self.beats = BeatClock::default();
        self.form = None;
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        let (tn, imp) = (rx.tension, rx.impact);
        let b = rx.cam_beat;
        let a = (b * TAU / 128.0).sin();
        let r = 55.0 - 4.0 * tn + 3.0 * (b * TAU / 64.0).sin();
        let y = 7.0 - 2.0 * tn + 1.2 * (b * TAU / 48.0).sin();
        let want = [a.sin() * r, y, -a.cos() * r];
        out.cam = stage::orbit(&mut self.rig, rx, dt, want, 10.0, self.zoom, 48.0);
        out.cam.pos[1] = out.cam.pos[1].max(3.0);
        out.beam_depth = [11.0, 23.0, 25.0, 40.0];

        let beat = self.beats.step(rx.beat_s);
        let form = (beat / (4.0 * self.form_bars.round().max(1.0))).floor().rem_euclid(6.0) as usize % 6;
        if self.form != Some(form) {
            self.from = self.aim;
            self.old_col = self.colour;
            self.start = if self.form.is_none() { beat - 1.0 } else { beat };
            self.form = Some(form);
        }
        let mix = smooth01(beat - self.start);
        let clk = self.travel.step(rx.clk, self.sweep) * 1.6;
        let phase = beat * TAU / 64.0;
        let spread = (1.0 + 0.9 * imp) * (1.0 + 0.22 * rx.kick) * (0.85 + 0.35 * rx.mid_fast);
        let iris = (0.55 + 0.4 * rx.bass_slow + 0.9 * rx.bass_fast + 0.5 * imp) * self.beam_width;
        let drama = (1.0 - 0.5 * tn) * (1.0 + 1.6 * imp);
        let hue = self.hue_off + 0.1 * form as f32 + 0.03 * phase.sin();
        for i in 0..48 {
            let p = head(i);
            let [x, y, z] = target(i, form, clk, (phase * 2.0).sin());
            let mut goal = lerp3([x * spread, y, z * spread], [0.0, 16.0, 0.0], tn * 0.55);
            // Fit the actual floor intercept, even when tension lifts
            // the aim. Ease into a 35 m radius so a drop can't sweep a
            // pool under the eye. The up-lights use the same bound aloft.
            if i < 30 {
                let t = p[1] / (p[1] - goal[1]);
                goal = lerp3(p, goal, t);
                goal[1] = 0.0;
            }
            let excess = (goal[0].hypot(goal[2]) - 27.0).max(0.0);
            let scale = (27.0 + excess / (1.0 + excess / 8.0)) / (27.0 + excess);
            goal[0] *= scale;
            goal[2] *= scale;
            // Each bank always points into its own hemisphere, so
            // interpolating direction cannot take a head through zero.
            let d = norm(lerp3(self.from[i], norm(sub(goal, p)), mix));
            self.aim[i] = d;
            let band = if i < 30 { (i / 10) as f32 * 0.09 } else { 0.3 };
            let col = lerp3(self.old_col[i], pal.hue(hue + band + (i % 10) as f32 * 0.012), mix);
            self.colour[i] = col;
            let distance = if d[1] < 0.0 { (-p[1] / d[1]).min(90.0) } else { 90.0 };
            let end = add(p, mul(d, distance));
            let down = i < 30;
            let keep = if i % 3 == 0 { 0.35 } else { 0.0 };
            let level = (1.0 - 0.85 * rx.calm).max(keep).max(0.6 * tn) * drama;
            let cone = BeamStyle {
                spread: 0.012 + 0.008 * iris,
                core: 6.0,
                smoke: 0.55,
                fade: if down { 0.95 } else { 0.5 },
                hot: 0.0,
            };
            let core =
                BeamStyle { spread: 0.0012, core: 40.0, smoke: 0.75, fade: if down { 0.95 } else { 0.55 }, hot: 0.2 };
            stage::beam(
                out,
                p,
                end,
                0.12 * iris,
                col,
                level * 0.16 * self.cone_amt * (0.55 + 0.45 * rx.intensity),
                cone,
            );
            stage::beam(out, p, end, 0.025, col, level * (0.9 + 0.5 * rx.bass_slow) * (0.6 + 0.6 * rx.intensity), core);
            if down {
                // A grazing shaft stretches its pool towards the lens.
                // Keep the long radius at least 10 m clear too.
                let reach = stage::beam_fade(out.cam.pos, p, end);
                let clearance = (out.cam.pos[0] - end[0]).hypot(out.cam.pos[2] - end[2]);
                let incidence = (-d[1]).max(0.35);
                let size = (2.2 + distance * 0.07 * iris).min(2.0 * (clearance - 10.0).max(0.0) * incidence);
                let yaw = d[0].atan2(d[2]).to_degrees();
                out.draws.push(Draw {
                    mesh: 1,
                    add: true,
                    xf: Xf::trs([end[0], 0.04, end[2]], euler(0.0, yaw, 0.0), [size, 1.0, size / incidence]),
                    p: [6.0, 0.0, 0.0, 0.0],
                    e: [col[0], col[1], col[2], 0.55 * level * reach],
                });
            }
        }
        out.mirror_floor(0.0, 140.0, 0.22);
        stage::haze(
            out,
            rx,
            pal,
            0,
            [
                ([0.0, 10.0, 18.0], 0.0, 0.10 * self.haze_amt),
                ([0.0, 10.0, 4.0], 0.17, 0.07 * self.haze_amt),
                ([0.0, 10.0, -14.0], 0.34, 0.05 * self.haze_amt),
            ],
        );
    }
}
