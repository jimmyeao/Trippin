//! A miniature switching yard. Build the bridges once and pass the
//! longitudinal coordinate through to the shader as the running distance.
use super::{
    mesh::{self, MeshData, V3, cross, norm, sub},
    rx::Rx,
    show::{Cam, Draw, Frame, Pal, Show},
};
use std::f32::consts::TAU;

pub struct Switchyard;
const TRACKS: usize = 6;
const PITCH: f32 = 2.36;
const HALF_SPAN: f32 = 23.;
const STEPS: usize = 368;

fn ease(t: f32) -> f32 {
    let x = t.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

// Alternate the pairs that cross. A line passing over its neighbour
// climbs before the bend so even the outside lip clears the lower bed.
fn route(track: usize, x: f32) -> V3 {
    let mut lane = track as i32;
    let mut y = 0.27;
    for (j, centre) in [-9.0_f32, 0., 9.].into_iter().enumerate() {
        let step = if (lane + j as i32) % 2 == 0 { 1 } else { -1 };
        let next = lane + step;
        if !(0..TRACKS as i32).contains(&next) {
            continue;
        }
        let d = x - centre;
        if step > 0 {
            y += 0.97 * ease((4.35 - d.abs()) / 3.15);
        }
        if d < 3.75 {
            let z = lane as f32 + step as f32 * ease((d + 3.75) / 7.5);
            return [x, y, (z - 2.5) * PITCH];
        }
        lane = next;
    }
    [x, y, (lane as f32 - 2.5) * PITCH]
}

// Cross section from the outer lip to the sunken centre between rails.
const SIDE: [(f32, f32); 9] = [
    (0.95, -0.20),
    (0.94, 0.02),
    (0.88, 0.065),
    (0.78, 0.),
    (0.614, 0.),
    (0.596, 0.135),
    (0.51, 0.135),
    (0.49, 0.),
    (0., 0.),
];

fn viaduct(track: usize) -> MeshData {
    // Duplicate the vertices at every change in finish. The UV keeps
    // the ties and travelling light registered as the bed bends.
    let mut deck = MeshData::default();
    for sign in [-1., 1.] {
        for pair in SIDE.windows(2) {
            let mut strip = mesh::grid(STEPS, 1);
            for v in &mut strip.verts {
                let x = HALF_SPAN * (2. * v.uv[0] - 1.);
                let [_, y, z] = route(track, x);
                let (r, h) = pair[v.uv[1] as usize];
                let tangent = sub(route(track, x + 0.03), route(track, x - 0.03));
                let across = [0., pair[1].1 - pair[0].1, sign * (pair[1].0 - pair[0].0)];
                let n = norm(cross(tangent, across));
                v.n = mesh::mul(n, sign);
                v.pos = [x, y + h, z + r * sign];
                v.uv = [x, r * sign];
            }
            let base = deck.verts.len() as u32;
            deck.verts.extend(strip.verts);
            deck.idx.extend(strip.idx.into_iter().map(|i| i + base));
        }
    }
    deck.orient()
}

// Crossfade two independently travelling trains instead of changing
// velocity or skipping to a new position at the route handover.
fn direction(beat: f32, track: usize) -> f32 {
    let bar = beat.rem_euclid(64.);
    let k = (bar / 16.).floor() as usize;
    let pattern = |i: usize| match i {
        0 => (track % 2) as f32,
        1 => (track >= 3) as u8 as f32,
        2 => (1 - track % 2) as f32,
        _ => (track < 3) as u8 as f32,
    };
    let old = pattern((k + 3) % 4);
    old + (pattern(k) - old) * ease(bar % 16.)
}

impl Show for Switchyard {
    fn shader(&self) -> &'static str {
        "switchyard.wgsl"
    }

    fn build(&mut self) -> Vec<MeshData> {
        let mut m = (0..TRACKS).map(viaduct).collect::<Vec<_>>();
        m.push(mesh::quad_up(68., 48.));
        m.push(mesh::rounded_box([0.86, 0.32, 0.42], 0.06, 2));
        m
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, _dt: f32, out: &mut Frame) {
        out.cam = Cam { pos: [2.6, 22., -8.], look: [0., 0., 0.], fov: 39. };
        let swing = (TAU * rx.clk_mh / 64.).sin();
        out.g[0] = [rx.kick, rx.bass_fast, swing, 0.];
        out.draws.push(Draw::at(TRACKS, [0.; 3], [1.; 4]));
        for i in 0..TRACKS {
            let s = i as f32 / (TRACKS - 1) as f32;
            let c = pal.hue(0.23 + 0.63 * s + 0.061 * swing);
            let speed = 1.75 + 0.25 * (i % 3) as f32;
            // The stagger and the 16 m interval survive the 4096-beat wrap.
            let travel = (rx.clk * speed + 5.31 * i as f32).rem_euclid(16.);
            let mut d = Draw::at(i, [0.; 3], [0., travel, rx.spec_at(s), direction(rx.beat_s, i)]);
            d.e = [c[0] * c[0], c[1] * c[1], c[2] * c[2], 1.];
            out.draws.push(d);
        }
        for side in [-1., 1.] {
            for i in -3..=3 {
                let x = 4.5 * i as f32;
                let z = side * 7.46;
                out.draws.push(Draw::at(TRACKS + 1, [x, 0.16, z], [2.; 4]));
                out.glow([x, 0.37, z], 1.18, [1.25, 0.52, 0.17]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_bridges_clear_the_lower_rails() {
        for i in 0..TRACKS {
            assert!(viaduct(i).outward_share() > 0.999);
            for j in 0..i {
                for sample in 0..=STEPS {
                    let x = HALF_SPAN * (2. * sample as f32 / STEPS as f32 - 1.);
                    let a = route(i, x);
                    let b = route(j, x);
                    assert!((a[2] - b[2]).abs() > 2. * SIDE[0].0 || (a[1] - b[1]).abs() > 0.34);
                }
            }
        }
    }

    #[test]
    fn traffic_handover_is_continuous_at_each_cue_and_wrap() {
        for i in 0..TRACKS {
            for b in [0., 16., 32., 48., 64., 4096.] {
                let d = direction(b, i);
                assert!((d - direction(b - 0.001, i)).abs() < 0.001);
                assert!((d - direction(b + 0.001, i)).abs() < 0.001);
                assert_eq!(direction(b + 1., i), direction(b + 15., i));
            }
        }
    }
}
