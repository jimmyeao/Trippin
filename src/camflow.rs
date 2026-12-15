//! The webcam's motion, for camera scenes whose particles move *with* the
//! person (camera_particles): pyramidal Lucas-Kanade optical flow on the
//! camera's smallest mip (160x90), every camera frame, on the camera thread
//! (well under a millisecond).
//!
//! The person cut-out runs at ~17 masks a second and says nothing about which
//! way anything moved, so particles chasing it jumped to wherever the new
//! mask appeared (owner: "not giving me the effect", wanting the shape to
//! *track* movement with a trail catching up). The flow says how each part
//! moved, at the camera's own rate.
//!
//! The field is written into the RGB of the camera texture's last mip level
//! (its alpha, the blurred person mask, is kept): R and G are 0.5 + v / 4,
//! v the motion in camera uv per second (+-2), stored sRGB-encoded so the
//! shader's sample reads the linear value back (`cam_flow` in
//! camera_particles.wgsl). Nothing else reads that level's colour while a
//! person-only camera scene is on air (the camera layer is off then).

use crate::gfx::{CAM_MIPS, VID_H, VID_W};

/// The flow grid: the camera texture's last mip.
pub const FW: usize = (VID_W >> (CAM_MIPS - 1)) as usize;
pub const FH: usize = (VID_H >> (CAM_MIPS - 1)) as usize;

/// Where the last mip starts in a `gfx::cam_mips` chain.
fn last_mip_start() -> usize {
    (0..CAM_MIPS - 1).map(|i| ((VID_W >> i) * (VID_H >> i) * 4) as usize).sum()
}

#[derive(Default)]
pub struct Flow {
    prev: Vec<f32>,
    /// The smoothed field, camera uv per second.
    vel: Vec<[f32; 2]>,
}

impl Flow {
    pub fn new() -> Self {
        Self::default()
    }

    /// Measure the motion since the last frame (`dt` seconds ago) and write
    /// it into the chain's last mip. The first frame writes no motion.
    pub fn apply(&mut self, chain: &mut [u8], dt: f32) {
        let start = last_mip_start();
        if chain.len() < start + FW * FH * 4 {
            return;
        }
        let px = &mut chain[start..start + FW * FH * 4];
        let cur: Vec<f32> = px
            .chunks(4)
            .map(|p| (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) / 255.0)
            .collect();
        if self.vel.len() != FW * FH {
            self.vel = vec![[0.0; 2]; FW * FH];
        }
        if self.prev.len() == cur.len() && dt > 0.0 {
            let (u, conf) = lk_pyramid_conf(&self.prev, &cur, FW, FH);
            let person: Vec<f32> = px.chunks(4).map(|p| p[3] as f32 / 255.0).collect();
            let u = spread(&u, &conf, &person, FW, FH);
            let dt = dt.clamp(1.0 / 120.0, 0.2);
            for (v, d) in self.vel.iter_mut().zip(&u) {
                let nx = (d[0] / FW as f32 / dt).clamp(-2.0, 2.0);
                let ny = (d[1] / FH as f32 / dt).clamp(-2.0, 2.0);
                // A little smoothing over frames: camera noise flickers.
                v[0] += (nx - v[0]) * 0.6;
                v[1] += (ny - v[1]) * 0.6;
            }
        }
        if std::env::var_os("TRIPPIN_FLOW_DEBUG").is_some() {
            // The mean motion where something moves, and the largest.
            let (mut sx, mut sy, mut n, mut mx) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for v in &self.vel {
                let l = (v[0] * v[0] + v[1] * v[1]).sqrt();
                mx = mx.max(l);
                if l > 0.05 {
                    sx += v[0];
                    sy += v[1];
                    n += 1.0;
                }
            }
            eprintln!("flow: {n:.0} moving, mean ({:+.3}, {:+.3}) uv/s, max {mx:.2}", sx / n.max(1.0), sy / n.max(1.0));
        }
        self.prev = cur;
        for (p, v) in px.chunks_mut(4).zip(&self.vel) {
            p[0] = srgb_byte(0.5 + v[0] / 4.0);
            p[1] = srgb_byte(0.5 + v[1] / 4.0);
            p[2] = srgb_byte(0.5);
        }
    }
}

/// A linear 0..1 value as the sRGB byte that decodes back to it.
fn srgb_byte(l: f32) -> u8 {
    let l = l.clamp(0.0, 1.0);
    let s = if l <= 0.003_130_8 { 12.92 * l } else { 1.055 * l.powf(1.0 / 2.4) - 0.055 };
    (s * 255.0 + 0.5) as u8
}

/// Half size (2x2 average; an odd last row or column is dropped).
fn down(img: &[f32], w: usize, h: usize) -> (Vec<f32>, usize, usize) {
    let (nw, nh) = (w / 2, h / 2);
    let mut o = vec![0.0; nw * nh];
    for y in 0..nh {
        for x in 0..nw {
            let i = |xx, yy| img[yy * w + xx];
            o[y * nw + x] = 0.25 * (i(2 * x, 2 * y) + i(2 * x + 1, 2 * y) + i(2 * x, 2 * y + 1) + i(2 * x + 1, 2 * y + 1));
        }
    }
    (o, nw, nh)
}

/// Box sum over a (2r+1)^2 window, as a mean (edges clamped to the image).
fn boxf(src: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let mut tmp = vec![0.0; w * h];
    for y in 0..h {
        for x in 0..w {
            let (a, b) = (x.saturating_sub(r), (x + r).min(w - 1));
            let s: f32 = src[y * w + a..=y * w + b].iter().sum();
            tmp[y * w + x] = s / (b - a + 1) as f32;
        }
    }
    let mut out = vec![0.0; w * h];
    for y in 0..h {
        let (a, b) = (y.saturating_sub(r), (y + r).min(h - 1));
        for x in 0..w {
            let mut s = 0.0;
            for yy in a..=b {
                s += tmp[yy * w + x];
            }
            out[y * w + x] = s / (b - a + 1) as f32;
        }
    }
    out
}

fn sample(img: &[f32], w: usize, h: usize, x: f32, y: f32) -> f32 {
    let x = x.clamp(0.0, (w - 1) as f32);
    let y = y.clamp(0.0, (h - 1) as f32);
    let (x0, y0) = (x.floor() as usize, y.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let a = img[y0 * w + x0] * (1.0 - fx) + img[y0 * w + x1] * fx;
    let b = img[y1 * w + x0] * (1.0 - fx) + img[y1 * w + x1] * fx;
    a * (1.0 - fy) + b * fy
}

/// One level of iterative Lucas-Kanade, refining `u` (pixels at this level).
/// Returns each pixel's confidence (the window's gradient energy).
fn lk_level(i0: &[f32], i1: &[f32], w: usize, h: usize, u: &mut [[f32; 2]]) -> Vec<f32> {
    const R: usize = 3;
    let n = w * h;
    let (mut ix, mut iy) = (vec![0.0; n], vec![0.0; n]);
    for y in 0..h {
        for x in 0..w {
            let at = |xx: usize, yy: usize| i0[yy * w + xx];
            ix[y * w + x] = 0.5 * (at((x + 1).min(w - 1), y) - at(x.saturating_sub(1), y));
            iy[y * w + x] = 0.5 * (at(x, (y + 1).min(h - 1)) - at(x, y.saturating_sub(1)));
        }
    }
    let gxx = boxf(&ix.iter().map(|v| v * v).collect::<Vec<_>>(), w, h, R);
    let gxy = boxf(&ix.iter().zip(&iy).map(|(a, b)| a * b).collect::<Vec<_>>(), w, h, R);
    let gyy = boxf(&iy.iter().map(|v| v * v).collect::<Vec<_>>(), w, h, R);
    for _ in 0..3 {
        let mut bx = vec![0.0; n];
        let mut by = vec![0.0; n];
        for y in 0..h {
            for x in 0..w {
                let k = y * w + x;
                let it = sample(i1, w, h, x as f32 + u[k][0], y as f32 + u[k][1]) - i0[k];
                bx[k] = ix[k] * it;
                by[k] = iy[k] * it;
            }
        }
        let bx = boxf(&bx, w, h, R);
        let by = boxf(&by, w, h, R);
        for k in 0..n {
            let (a, b, c) = (gxx[k], gxy[k], gyy[k]);
            let det = a * c - b * b;
            // Too little texture to tell (a flat wall, a dark shirt): leave it.
            if a + c < 2e-5 || det < 1e-10 {
                continue;
            }
            let du = -(c * bx[k] - b * by[k]) / det;
            let dv = -(-b * bx[k] + a * by[k]) / det;
            u[k][0] += du.clamp(-2.0, 2.0);
            u[k][1] += dv.clamp(-2.0, 2.0);
        }
    }
    gxx.iter().zip(&gyy).map(|(a, c)| a + c).collect()
}

/// Flow from `a` to `b` (w x h), in pixels, over a three-level pyramid
/// (an arm sweeping a screen-width a second moves ~5 px a frame here).
#[cfg(test)]
fn lk_pyramid(a: &[f32], b: &[f32], w: usize, h: usize) -> Vec<[f32; 2]> {
    lk_pyramid_conf(a, b, w, h).0
}

/// The flow and the finest level's confidence.
fn lk_pyramid_conf(a: &[f32], b: &[f32], w: usize, h: usize) -> (Vec<[f32; 2]>, Vec<f32>) {
    let mut pa = vec![(a.to_vec(), w, h)];
    let mut pb = vec![b.to_vec()];
    for _ in 0..2 {
        let (img, lw, lh) = pa.last().unwrap();
        let (na, nw, nh) = down(img, *lw, *lh);
        let (nb, _, _) = down(pb.last().unwrap(), *lw, *lh);
        pa.push((na, nw, nh));
        pb.push(nb);
    }
    let mut u: Vec<[f32; 2]> = Vec::new();
    let mut conf = Vec::new();
    let mut uw = 0;
    for lvl in (0..pa.len()).rev() {
        let (ref i0, lw, lh) = pa[lvl];
        // Up from the coarser level: twice the motion, nearest cell.
        let mut cur = vec![[0.0f32; 2]; lw * lh];
        if !u.is_empty() {
            for y in 0..lh {
                for x in 0..lw {
                    let (cx, cy) = ((x / 2).min(uw - 1), (y / 2).min(u.len() / uw - 1));
                    let c = u[cy * uw + cx];
                    cur[y * lw + x] = [c[0] * 2.0, c[1] * 2.0];
                }
            }
        }
        conf = lk_level(i0, &pb[lvl], lw, lh, &mut cur);
        u = cur;
        uw = lw;
    }
    (u, conf)
}

/// Spread the motion from where it can be measured (edges, texture) over
/// the person: a confidence- and person-weighted blur (normalised
/// convolution). Inside a plain shirt the flow reads near zero (nothing to
/// track), so particles there stayed behind; weighting by the person mask
/// keeps the still room from dragging the body's edges down.
fn spread(u: &[[f32; 2]], conf: &[f32], person: &[f32], w: usize, h: usize) -> Vec<[f32; 2]> {
    const R: usize = 6;
    let wgt: Vec<f32> = conf.iter().zip(person).map(|(c, p)| c * p * p).collect();
    let nx = boxf(&u.iter().zip(&wgt).map(|(v, c)| v[0] * c).collect::<Vec<_>>(), w, h, R);
    let ny = boxf(&u.iter().zip(&wgt).map(|(v, c)| v[1] * c).collect::<Vec<_>>(), w, h, R);
    let d = boxf(&wgt, w, h, R);
    (0..w * h)
        .map(|k| if d[k] > 1e-7 { [nx[k] / d[k], ny[k] / d[k]] } else { [0.0, 0.0] })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A textured image shifted by a few pixels reads as that shift.
    #[test]
    fn finds_a_shift() {
        let (w, h) = (FW, FH);
        let tex = |x: f32, y: f32| 0.5 + 0.25 * (x * 0.37).sin() * (y * 0.29).cos() + 0.2 * ((x + y) * 0.11).sin();
        let a: Vec<f32> = (0..w * h).map(|k| tex((k % w) as f32, (k / w) as f32)).collect();
        let (sx, sy) = (3.0, -2.0);
        let b: Vec<f32> = (0..w * h).map(|k| tex((k % w) as f32 - sx, (k / w) as f32 - sy)).collect();
        let u = lk_pyramid(&a, &b, w, h);
        let (mut mx, mut my, mut n) = (0.0, 0.0, 0.0);
        for y in 20..h - 20 {
            for x in 20..w - 20 {
                mx += u[y * w + x][0];
                my += u[y * w + x][1];
                n += 1.0;
            }
        }
        let (mx, my) = (mx / n, my / n);
        assert!((mx - sx).abs() < 0.3 && (my - sy).abs() < 0.3, "{mx} {my}");
    }

    #[test]
    fn srgb_round_trip() {
        for l in [0.0f32, 0.25, 0.5, 0.75, 1.0] {
            let s = srgb_byte(l) as f32 / 255.0;
            let back = if s <= 0.04045 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) };
            assert!((back - l).abs() < 0.01, "{l} {back}");
        }
    }
}
