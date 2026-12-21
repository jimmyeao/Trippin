//! neon_wall_3d: `unity_neon_wall` (NeonWallShow.cs) natively. A neon sign
//! wall: real words bent in glass tube (`neon_font`) on a dark panel among
//! hanging cables, each line underlined in tube: the track playing now
//! ("Artist - Title" on lines of their own), else the DJ name, else
//! TRIPPIN; or, in a timeline show, the text cued while the sign is on air
//! (main.rs sends the same line it sends the Unity sign). The letters are
//! the only lights, so the cables and the wet floor catch them.
//!  - Shape: each line's underline is a level meter, its lit length that
//!    line's band (top line = bass). The letters stay whole and lit (a floor
//!    in quiet passages) so the words always read; a build draws the meters
//!    in, a drop lights them all, and new words write themselves in.
//!  - Motion: a wave of light sweeps across the letters on every beat, left
//!    to right for two bars, back for the next two; the camera dollies.

use std::f32::consts::PI;

use super::lit::{self, Lit, Look, h, pulse, scale3, wrap};
use super::mesh::{self, MeshData, V3, add};
use super::neon_font;
use super::rx::{Rx, follow, repeat};
use super::show::{Frame, Pal, Show};
use super::xf::Xf;
use crate::showparams::ParamDef;

const H: f32 = 0.85;
const ADV: f32 = neon_font::WIDTH * H + 0.2;
const SPACE: f32 = 0.45;
const LINE_GAP: f32 = 1.35;
const YC: f32 = 2.9;
const ZG: f32 = -0.16;
const MAX_LINES: usize = 4;
const MAX_CHARS: usize = 13;
const BINS: usize = 12;

const M_PANEL: usize = 0;
const M_FLOOR: usize = 1;
const M_DRAPES: usize = 2;
// The kit's haze sheet is 3; the words' meshes follow.
const M_FEEDS: usize = 4;
const M_LETTER0: usize = 5;

const LOOK: Look = Look { classic_a: [1.0, 0.55, 0.18], classic_b: [1.0, 0.85, 0.6], spots: [0.15, 0.65, 0.45] };

struct Letter {
    pos: V3,
    x01: f32,
    share: f32,
    delay: f32,
    underline: bool,
    band: f32,
}

pub struct NeonWall {
    lit: Lit,
    base: Vec<MeshData>,
    letters: Vec<Letter>,
    want_text: String,
    text: Option<String>,
    fresh: Option<Vec<MeshData>>,
    half_w: f32,
    top: f32,
    bottom: f32,
    kick: f32,
    swell: f32,
}

impl Default for NeonWall {
    fn default() -> Self {
        Self {
            lit: Lit::default(),
            base: Vec::new(),
            letters: Vec::new(),
            want_text: String::new(),
            text: None,
            fresh: None,
            half_w: 4.0,
            top: YC,
            bottom: YC,
            kick: 0.0,
            swell: 0.0,
        }
    }
}

/// Upper-case words wrapped into at most MAX_LINES lines; " - " starts a
/// new line. Every word is spelled: a long line widens the lines (the
/// camera frames the width) rather than losing its end.
fn wrap_text(text: &str) -> Vec<String> {
    let mut lines = wrap_at(text, MAX_CHARS);
    let mut max = MAX_CHARS + 1;
    while lines.len() > MAX_LINES && max <= 32 {
        lines = wrap_at(text, max);
        max += 1;
    }
    if lines.is_empty() {
        lines.push("TRIPPIN".into());
    }
    lines
}

fn wrap_at(text: &str, max_chars: usize) -> Vec<String> {
    let up = text.to_uppercase().replace(" – ", "\n").replace(" - ", "\n");
    let mut lines = Vec::new();
    for part in up.split('\n').filter(|p| !p.is_empty()) {
        let mut cur = String::new();
        for w in part.split(' ').map(str::trim).filter(|w| !w.is_empty()) {
            if cur.is_empty() {
                cur = w.to_string();
            } else if cur.chars().count() + 1 + w.chars().count() <= max_chars {
                cur.push(' ');
                cur.push_str(w);
            } else {
                lines.push(std::mem::replace(&mut cur, w.to_string()));
            }
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
    }
    lines
}

fn line_width(l: &str) -> f32 {
    let w: f32 = l.chars().map(|c| if c == ' ' { SPACE } else { ADV }).sum();
    (w - 0.2).max(0.0)
}

impl NeonWall {
    /// `Spell`: lays out the words and makes their meshes.
    fn spell(&mut self, text: &str) {
        self.letters.clear();
        let mut meshes: Vec<MeshData> = Vec::new();
        let mut feeds: Vec<MeshData> = Vec::new();
        let lines = wrap_text(text);
        let n_lines = lines.len();
        let y0 = YC + (n_lines - 1) as f32 * LINE_GAP * 0.5;
        self.half_w = 2.0;
        self.top = y0 + H;
        self.bottom = y0 - (n_lines - 1) as f32 * LINE_GAP;
        for (li, l) in lines.iter().enumerate() {
            let w = line_width(l);
            self.half_w = self.half_w.max(w * 0.5);
            let mut x = -w * 0.5;
            let y = y0 - li as f32 * LINE_GAP - H * 0.5;
            let lii = li as i32;
            let mut n = 0i32;
            for ch in l.chars() {
                if ch == ' ' {
                    x += SPACE;
                    continue;
                }
                let strokes = neon_font::strokes(ch);
                if !strokes.is_empty() {
                    let pos = [x, y, ZG - h(n + lii * 31, 8) * 0.03];
                    let parts: Vec<MeshData> = strokes
                        .iter()
                        .filter(|st| st.len() >= 2)
                        .map(|st| {
                            let pts: Vec<V3> = st.iter().map(|p| [p[0] * H, p[1] * H, 0.0]).collect();
                            let pts = if pts.len() > 2 { mesh::fillet(&pts, 0.05, 3) } else { pts };
                            mesh::lit_tube(&pts, 0.026, 64, 10)
                        })
                        .collect();
                    meshes.push(MeshData::combine(parts));
                    self.letters.push(Letter {
                        pos,
                        x01: 0.0,
                        share: 0.0,
                        delay: n as f32 * 0.03 + li as f32 * 0.08,
                        underline: false,
                        band: 0.0,
                    });
                    // Its feed cable, up into the dark.
                    let a = add(pos, [neon_font::WIDTH * H * 0.5, H, 0.08]);
                    let k = n + lii * 17;
                    let top = [a[0] + (h(k, 11) - 0.5) * 2.0, 7.5, -0.06];
                    feeds.push(mesh::lit_tube(&mesh::catenary(a, top, 0.5 + h(k, 13) * 0.7, 24), 0.009, 32, 6));
                }
                x += ADV;
                n += 1;
            }
            // The line's underline, in tube.
            meshes.push(mesh::lit_tube(&[[0.0; 3], [w, 0.0, 0.0]], 0.022, 64, 10));
            self.letters.push(Letter {
                pos: [-w * 0.5, y - 0.22, ZG],
                x01: 0.0,
                share: 0.0,
                delay: li as f32 * 0.08 + 0.15,
                underline: true,
                band: if n_lines > 1 { li as f32 / (n_lines - 1) as f32 } else { 0.3 },
            });
        }
        let hw = self.half_w;
        for l in &mut self.letters {
            l.x01 = ((l.pos[0] + 0.25 + hw) / (2.0 * hw)).clamp(0.0, 1.0);
            l.share = -l.delay * 3.0;
        }
        let mut all = self.base.clone();
        all.push(MeshData::combine(feeds));
        all.extend(meshes);
        self.fresh = Some(all);
    }
}

impl Show for NeonWall {
    fn shader(&self) -> &'static str {
        lit::SHADER
    }

    fn build(&mut self) -> Vec<MeshData> {
        // Loose cable runs draped across the wall, a fifth in front of the letters.
        let drapes = (0..150)
            .map(|k| {
                let x0 = (h(k, 21) - 0.5) * 20.0;
                let y0 = 0.1 + h(k, 22) * 6.2;
                let z = if h(k, 28) < 0.2 { -0.24 - h(k, 23) * 0.08 } else { -0.03 - h(k, 23) * 0.1 };
                let a = [x0, y0, z];
                let b = [x0 + (h(k, 24) - 0.5) * 5.0, y0 + (h(k, 25) - 0.5) * 1.5, z];
                mesh::lit_tube(&mesh::catenary(a, b, 0.3 + h(k, 26) * 1.2, 24), 0.007 + h(k, 27) * 0.006, 32, 6)
            })
            .collect();
        self.base = self.lit.meshes(vec![
            mesh::rounded_box([40.0, 14.0, 0.2], 0.0, 1),
            mesh::rounded_box([40.0, 0.2, 16.0], 0.0, 1),
            MeshData::combine(drapes),
        ]);
        // The words come on the first frame (`new_meshes`).
        self.base.clone()
    }

    fn new_meshes(&mut self) -> Option<Vec<MeshData>> {
        self.fresh.take()
    }

    fn set_text(&mut self, t: &str) {
        if self.want_text != t {
            self.want_text = t.to_string();
        }
    }

    fn params(&self) -> Vec<ParamDef> {
        Lit::params()
    }

    fn set_params(&mut self, v: &[f32]) {
        self.lit.set_params(v);
    }

    fn cut_in(&mut self) {
        self.lit.cut_in();
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        let dt = dt.clamp(1e-4, 1.0 / 20.0);
        self.lit.tick(rx, pal, &LOOK, dt, out);
        let want = if self.want_text.trim().is_empty() { "TRIPPIN".to_string() } else { self.want_text.trim().to_string() };
        if self.text.as_deref() != Some(want.as_str()) {
            self.spell(&want);
            self.text = Some(want);
        }
        let (b, calm) = (rx.beat_s, rx.calm);
        self.kick = rx.kick; // already a hit envelope (rx.rs): no second follow
        let glow = self.lit.knobs.glow;
        let gain = rx.gain(0.75, 1.3) * glow;
        let ph = b - b.floor();
        let bar = (b / 4.0).floor() as i32;
        let right_to_left = wrap(bar >> 1, 2) == 1;
        let accent = if repeat(b, 4.0) < 1.0 { 1.0 } else { 0.6 };
        let amp = (0.5 + 0.9 * self.kick + 0.5 * rx.bass_fast) * accent * (1.0 - calm);
        self.swell += dt * (0.12 + 0.08 * rx.lum);
        let cast = self.lit.knobs.cast;
        let (col_a, col_b) = (self.lit.col_a, self.lit.col_b);

        Lit::draw(out, M_PANEL, Xf::t([0.0, 3.0, 0.1]), lit::PANEL);
        Lit::draw(out, M_FLOOR, Xf::t([0.0, -0.3, -8.0]), lit::WET);
        Lit::draw(out, M_DRAPES, Xf::default(), lit::CABLE);
        Lit::draw(out, M_FEEDS, Xf::default(), lit::CABLE);
        let mut bins = [[0.0f32; 3]; BINS];
        for (i, l) in self.letters.iter_mut().enumerate() {
            let x = l.x01;
            let order = if right_to_left { 1.0 - x } else { x };
            let mut wave = pulse(ph, order * 0.55) * amp;
            let drift = 0.5 + 0.5 * ((self.swell - x * 0.7) * PI * 2.0).sin();
            wave += (drift * 0.8 - wave) * calm;
            let mut target = if l.underline {
                let t = 0.1 + 0.9 * (rx.spec_at(0.06 + 0.8 * l.band) * 1.5).clamp(0.0, 1.0);
                t + (0.6 - t) * calm
            } else {
                1.0
            };
            // Only the meters draw back in a build: the words must always read.
            if l.underline {
                target += (0.15 - target) * rx.tension * 0.8;
                target += (1.0 - target) * rx.impact;
            }
            // New words draw in one letter after another (share starts below zero).
            l.share = if l.share < 0.0 { l.share + dt * 3.0 } else { follow(l.share, target, 10.0, 2.5, dt) };
            let sh = l.share.clamp(0.0, 1.0);
            let mut level = (0.3 + wave) * gain * (1.0 + rx.impact * 0.8) * 2.4;
            // A floor so quiet passages never leave the words dark.
            if !l.underline {
                level = level.max(1.3 * glow);
            }
            let col = if l.underline { col_b } else { col_a };
            let lv = if l.underline { level * 0.8 } else { level };
            Lit::draw_emit(out, M_LETTER0 + i, Xf::t(l.pos), lit::NEON, Lit::emit(col, lv, sh));
            let bi = ((x * BINS as f32) as usize).min(BINS - 1);
            let add_l = scale3(col, level * cast * (0.3 + 0.7 * sh) * if l.underline { 1.5 } else { 1.0 });
            bins[bi] = add(bins[bi], add_l);
        }
        // The light thrown: one line per bin across the wall, down the text.
        for (i, c) in bins.iter().enumerate() {
            let x = -self.half_w + 2.0 * self.half_w * (i as f32 + 0.5) / BINS as f32;
            self.lit.light([x, self.bottom - 0.2, ZG - 0.05], [x, self.top, ZG - 0.05], scale3(*c, 0.25), 0.45);
        }
        self.lit.finish(out, rx, pal, 30.0, 0.004, 0.02, 0.6);

        // Shots keep the whole text in frame and readable: frontal, then
        // gentle three-quarter views from the left and from low right.
        let sb = self.lit.shot(b);
        let dolly = (self.lit.travel / 64.0 * PI * 2.0).sin();
        // Far enough back for the width *and* the height (50 degree
        // vertical lens): 4 lines are ~4.9 m tall, and fitting the width
        // alone cut the bottom line in half (M2 run, "8 DAYS OF CHRISTMAS").
        // The margin covers the three-quarter shots' offsets and the dolly.
        let tan_v = 25.0f32.to_radians().tan();
        let fit_w = (self.half_w + 0.9) / (tan_v * out.aspect);
        let fit_h = ((self.top - self.bottom) * 0.5 + 1.1) / tan_v;
        let wide_z = fit_w.max(fit_h).max(5.0);
        let mid_y = (self.top + self.bottom) * 0.5;
        let look = [0.0, mid_y, 0.0];
        let pos = match wrap(sb, 3) {
            1 => [-wide_z * 0.32 + dolly * 0.4, mid_y + 0.4, -wide_z * 1.08],
            2 => [wide_z * 0.3 + dolly * 0.4, mid_y - 0.7, -wide_z * 1.08],
            _ => [dolly * 0.5, mid_y + 0.1, -wide_z],
        };
        self.lit.camera(out, pos, look, dt, 2.0, 50.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_like_the_sign() {
        assert_eq!(wrap_text("Delerium - Silence"), vec!["DELERIUM", "SILENCE"]);
        assert_eq!(wrap_text("in this white wave i am sinking"), vec!["IN THIS WHITE", "WAVE I AM", "SINKING"]);
        assert_eq!(wrap_text("   "), vec!["TRIPPIN"]);
        // Too many lines at 13: the lines widen instead of losing words.
        let long = "one two three four five six seven eight nine ten eleven twelve thirteen fourteen";
        let l = wrap_text(long);
        assert!(l.len() <= MAX_LINES && l.join(" ") == long.to_uppercase(), "{l:?}");
    }
}
