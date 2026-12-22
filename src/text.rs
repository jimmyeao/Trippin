//! Neon cues use native3d::neon_text when the stroke font can spell them.
//! Other `CueKind::Text` blocks rasterise their glyphs into a
//! coverage mask (ab_glyph), upload it to a per-slot GPU texture, and
//! `shaders/text.wgsl` colours/animates it in the present pass — after the
//! scene, so whole-frame FX (mirror, kaleido) don't garble the lettering.
//!
//! Two slots back the editor's two text lanes, so two strings can be on
//! screen at once. The cue's `end_kind` releases to `TextOff`, which fades
//! the slot out (see `TextState` in main.rs).

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use ab_glyph::{Font, FontVec, PxScale, ScaleFont};
use serde::{Deserialize, Serialize};

/// GPU text slots — one per text lane on the timeline.
pub const TEXT_SLOTS: usize = 2;

/// What's written on screen and how it's styled — the payload of a
/// `CueKind::Text` block.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct TextSpec {
    pub text: String,
    #[serde(default)]
    pub style: TextStyle,
    #[serde(default)]
    pub pos: TextPos,
    /// Which text lane the block rides on (0 or 1) — drives `track()`.
    #[serde(default)]
    pub lane: u8,
    /// Entrance animation — how the card comes in (block end always fades).
    #[serde(default)]
    pub anim: TextAnim,
    /// Beat-driven effect while the card is up.
    #[serde(default)]
    pub fx: TextFx,
    /// Height relative to the default (None = 1.0). Big for impact hits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<f32>,
}

/// Beat-driven text effect — runs for the card's whole life, on top of the
/// style and entrance. See `shaders/text.wgsl`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum TextFx {
    #[default]
    None,
    /// Pops bigger on every beat.
    Punch,
    /// Jolts sideways on the kicks.
    Shake,
    /// Flickers on and off on the eighth notes.
    Strobe,
    /// A wave runs through the letters on the beat.
    Bounce,
    /// Breaks into blocks that jump apart on the kicks.
    Shatter,
}

impl TextFx {
    pub const ALL: [TextFx; 6] = [
        Self::None,
        Self::Punch,
        Self::Shake,
        Self::Strobe,
        Self::Bounce,
        Self::Shatter,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::None => "no fx",
            Self::Punch => "punch",
            Self::Shake => "shake",
            Self::Strobe => "strobe",
            Self::Bounce => "bounce",
            Self::Shatter => "shatter",
        }
    }

    /// Shader-side index — keep in sync with `text.wgsl`.
    pub fn index(&self) -> f32 {
        *self as usize as f32
    }
}

/// Video-editor-style entrance animation — see `shaders/text.wgsl`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum TextAnim {
    /// Plain opacity fade-in (the previous behaviour).
    #[default]
    Fade,
    /// Slides up into place.
    Rise,
    /// Drops down into place.
    Drop,
    /// Slides in from the left.
    Slide,
    /// Pops from small to full size.
    Zoom,
    /// Left-to-right reveal with a blinking caret.
    Type,
}

impl TextAnim {
    pub const ALL: [TextAnim; 6] = [
        Self::Fade,
        Self::Rise,
        Self::Drop,
        Self::Slide,
        Self::Zoom,
        Self::Type,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::Fade => "fade",
            Self::Rise => "rise",
            Self::Drop => "drop",
            Self::Slide => "slide",
            Self::Zoom => "zoom",
            Self::Type => "type",
        }
    }

    /// Shader-side index — keep in sync with `text.wgsl`.
    pub fn index(&self) -> f32 {
        *self as usize as f32
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum TextStyle {
    #[default]
    Neon,
    Fire,
    Wave,
    Glitch,
    Pulse,
    Chrome,
}

impl TextStyle {
    pub const ALL: [TextStyle; 6] = [
        Self::Neon,
        Self::Fire,
        Self::Wave,
        Self::Glitch,
        Self::Pulse,
        Self::Chrome,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::Neon => "neon",
            Self::Fire => "fire",
            Self::Wave => "wave",
            Self::Glitch => "glitch",
            Self::Pulse => "pulse",
            Self::Chrome => "chrome",
        }
    }

    /// Shader-side index — keep in sync with `text.wgsl`.
    pub fn index(&self) -> f32 {
        *self as usize as f32
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum TextPos {
    Top,
    #[default]
    Center,
    Bottom,
}

impl TextPos {
    pub const ALL: [TextPos; 3] = [Self::Top, Self::Center, Self::Bottom];

    pub fn label(&self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Center => "middle",
            Self::Bottom => "bottom",
        }
    }

    /// Centre Y in centred coords (-1..1) — note the shaders' y axis is
    /// flipped (dancer.wgsl's `bottom = 0.98` is positive).
    pub fn y(&self) -> f32 {
        match self {
            Self::Top => -0.72,
            Self::Center => 0.0,
            Self::Bottom => 0.72,
        }
    }
}

/// One GPU slot — must match `TS` in `shaders/text.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct TextSlotU {
    /// Centre x/y + half width/height, in centred coords.
    pub quad: [f32; 4],
    /// Mask width / height; 0 = slot empty.
    pub aspect: f32,
    /// `TextStyle::index()`.
    pub style: f32,
    /// Fade envelope 0..1 (render loop animates it).
    pub opacity: f32,
    /// `u.time` when the block fired — styles animate from this.
    pub born: f32,
    /// Block length in seconds (0 = untimed) — loop styles wrap at this.
    pub life: f32,
    /// Colour seed so sibling slots don't share a hue.
    pub hue: f32,
    /// `TextAnim::index()` — entrance animation.
    pub anim: f32,
    /// `TextFx::index()` — beat-driven effect.
    pub fx: f32,
}

/// Both slots — must match `T` in `shaders/text.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct TextUniforms {
    pub slots: [TextSlotU; TEXT_SLOTS],
}

/// Live overlay state on the render thread — one per text slot.
pub struct TextState {
    pub spec: TextSpec,
    /// The native tube layer owns this cue, including its release.
    pub neon: bool,
    /// Mask aspect (w/h) at upload time.
    pub aspect: f32,
    /// Quad scale that keeps the letters their size inside the distance
    /// field's margin.
    pub grow: f32,
    /// The share of the mask's width that is letters (the rest is margin).
    pub fill_w: f32,
    /// Lines of text in the mask (the sign style wraps to up to 3).
    pub lines: f32,
    /// `u.time` the block fired.
    pub born: f32,
    /// Fade-out start, set when the block's end cue passes.
    pub out_at: Option<f32>,
}

/// A rasterised line of text — single-channel coverage (or a distance
/// field, from [`rasterize_sdf`]), coloured in shader.
pub struct TextBitmap {
    pub width: u32,
    pub height: u32,
    /// Row-major coverage, 0..=255.
    pub mask: Vec<u8>,
    /// Empty pixels round the glyphs on each side.
    pub pad: f32,
}

/// Mask pixels a distance-field value spans either side of the edge (the
/// halo and shadow reach); `SPREAD` in text.wgsl must match.
pub const SDF_SPREAD: f32 = 28.0;
/// Glyph size the distance field is drawn at.
pub const SDF_PX: f32 = 160.0;

/// `text` as a signed distance field: 0.5 on the glyph edge, rising inside
/// and falling outside by 0.5 per [`SDF_SPREAD`] pixels. Sharp at any size
/// on screen (a coverage mask stretched to a third of the frame went soft
/// and blotchy), and the shader draws real glows, outlines and shadows from
/// it.
pub fn rasterize_sdf(text: &str) -> Option<TextBitmap> {
    let b = rasterize_pad(text, SDF_PX, SDF_SPREAD + 4.0, true)?;
    let (w, h) = (b.width as usize, b.height as usize);
    let cov = |i: usize| b.mask[i] as f32 / 255.0;
    // Squared distance to the nearest pixel inside / outside the glyphs.
    let to_in = edt(w, h, |i| cov(i) >= 0.5);
    let to_out = edt(w, h, |i| cov(i) < 0.5);
    let mut mask = vec![0u8; w * h];
    for i in 0..w * h {
        let c = cov(i);
        // Full coverage comes out as 254 (the mask adds `cov * 255` as u8),
        // which read as an edge pixel everywhere inside the glyphs: the field
        // was flat inside every letter but the odd exact 255.
        let sd = if c > 0.01 && c < 0.99 {
            // An edge pixel: its coverage places the edge inside it.
            c - 0.5
        } else if c >= 0.5 {
            to_out[i].sqrt() - 0.5
        } else {
            0.5 - to_in[i].sqrt()
        };
        mask[i] = ((0.5 + sd / (2.0 * SDF_SPREAD)).clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    Some(TextBitmap { mask, ..b })
}

/// Squared Euclidean distance from every pixel to the nearest `seed` one
/// (Felzenszwalb & Huttenlocher: one exact 1-D pass per column, then per row).
fn edt(w: usize, h: usize, seed: impl Fn(usize) -> bool) -> Vec<f32> {
    const INF: f32 = 1e20;
    let mut d: Vec<f32> = (0..w * h).map(|i| if seed(i) { 0.0 } else { INF }).collect();
    let n = w.max(h);
    let (mut f, mut out) = (vec![0f32; n], vec![0f32; n]);
    let (mut v, mut z) = (vec![0usize; n], vec![0f32; n + 1]);
    let mut pass = |f: &[f32], out: &mut [f32], len: usize| {
        let mut k = 0;
        v[0] = 0;
        z[0] = -INF;
        z[1] = INF;
        for q in 1..len {
            let mut s;
            loop {
                let p = v[k];
                s = ((f[q] + (q * q) as f32) - (f[p] + (p * p) as f32)) / (2.0 * (q as f32 - p as f32));
                if s <= z[k] && k > 0 {
                    k -= 1;
                } else {
                    break;
                }
            }
            if s <= z[k] {
                // k == 0 and the new parabola wins everywhere.
                v[0] = q;
                z[0] = -INF;
                z[1] = INF;
                continue;
            }
            k += 1;
            v[k] = q;
            z[k] = s;
            z[k + 1] = INF;
        }
        k = 0;
        for q in 0..len {
            while z[k + 1] < q as f32 {
                k += 1;
            }
            let p = v[k];
            let dq = q as f32 - p as f32;
            out[q] = dq * dq + f[p];
        }
    };
    for x in 0..w {
        for y in 0..h {
            f[y] = d[y * w + x];
        }
        pass(&f[..h], &mut out[..h], h);
        for y in 0..h {
            d[y * w + x] = out[y];
        }
    }
    for y in 0..h {
        f[..w].copy_from_slice(&d[y * w..(y + 1) * w]);
        pass(&f[..w], &mut out[..w], w);
        d[y * w..(y + 1) * w].copy_from_slice(&out[..w]);
    }
    d
}

fn find_font() -> Option<PathBuf> {
    // A user-dropped `fonts/*.ttf` beside the exe (or in the repo) wins.
    let mut dirs = vec![PathBuf::from("fonts")];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            dirs.push(dir.join("fonts"));
            if let Some(contents) = dir.parent() {
                dirs.push(contents.join("Resources/fonts"));
            }
        }
    }
    dirs.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("fonts"));
    for dir in dirs {
        if let Ok(rd) = std::fs::read_dir(&dir) {
            let mut hits: Vec<PathBuf> = rd
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| {
                    p.extension().and_then(|e| e.to_str()).is_some_and(|e| {
                        e.eq_ignore_ascii_case("ttf") || e.eq_ignore_ascii_case("otf")
                    })
                })
                .collect();
            hits.sort();
            if let Some(p) = hits.into_iter().next() {
                return Some(p);
            }
        }
    }
    // Platform fallbacks — every target ships something usable.
    let candidates: &[&str] = if cfg!(target_os = "macos") {
        &[
            "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
            "/System/Library/Fonts/Supplemental/Impact.ttf",
            "/System/Library/Fonts/Helvetica.ttc",
        ]
    } else if cfg!(windows) {
        &[
            "C:\\Windows\\Fonts\\bahnschrift.ttf",
            "C:\\Windows\\Fonts\\arialbd.ttf",
            "C:\\Windows\\Fonts\\impact.ttf",
        ]
    } else {
        &[
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
            "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
        ]
    };
    candidates
        .iter()
        .map(Path::new)
        .find(|p| p.is_file())
        .map(PathBuf::from)
}

pub fn font() -> Option<&'static FontVec> {
    static FONT: OnceLock<Option<FontVec>> = OnceLock::new();
    FONT.get_or_init(|| {
        let path = find_font()?;
        let bytes = std::fs::read(&path).ok()?;
        let f = FontVec::try_from_vec(bytes).ok()?;
        eprintln!("Text: font {}", path.display());
        Some(f)
    })
    .as_ref()
}

/// The neon text layer's lines: a long line wrapped into 2 or 3 of balanced
/// length (fewest lines that keep each under `SIGN_LINE` characters, never
/// more than 3), every word kept. Text with its own line breaks is left.
pub fn wrap_lines(text: &str) -> String {
    wrap_to(text, 16)
}

/// Keep a whole sung line together in the timeline. Balance long cards
/// over up to three rows before laying out the distance field.
pub fn overlay_lines(text: &str) -> String {
    wrap_to(text, 28)
}

fn wrap_to(text: &str, columns: usize) -> String {
    let text = text.trim();
    if text.contains('\n') {
        return text.to_string();
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    let total = words.iter().map(|w| w.chars().count() + 1).sum::<usize>().saturating_sub(1);
    let lines = (1..=3).find(|n| total.div_ceil(*n) <= columns).unwrap_or(3).min(words.len().max(1));
    if lines <= 1 {
        return words.join(" ");
    }
    // Greedy against the balanced width: break once a line reaches it.
    let target = total as f32 / lines as f32;
    let mut out: Vec<String> = vec![String::new()];
    for (i, w) in words.iter().enumerate() {
        let left = words.len() - i;
        let lines_left = lines - out.len() + 1;
        let len = out.last().map_or(0, |c| c.chars().count());
        let with = len + 1 + w.chars().count();
        let room = out.len() < lines && len > 0;
        // Break when adding overshoots the target by more than stopping
        // short of it, or when the rest must start new lines.
        if room && (with as f32 - target > target - len as f32 || left < lines_left) {
            out.push(w.to_string());
        } else {
            let cur = out.last_mut().expect("one line at least");
            if !cur.is_empty() {
                cur.push(' ');
            }
            cur.push_str(w);
        }
    }
    out.join("\n")
}

/// Rasterise `text` into a coverage mask at `px` cap height. Kerning and
/// side bearings come from the font; missing glyphs are skipped.
pub fn rasterize(text: &str, px: f32) -> Option<TextBitmap> {
    rasterize_pad(text, px, (px * 0.12).ceil(), false)
}

fn rasterize_pad(text: &str, px: f32, pad: f32, fit: bool) -> Option<TextBitmap> {
    let font = font()?;
    let scaled = font.as_scaled(PxScale::from(px));
    let ascent = scaled.ascent();
    let descent = scaled.descent();
    let line_h = ascent - descent;

    // Layout pass: advance + kern, line by line ("\n" breaks a line; each
    // line is centred under the widest).
    let quote = |c: char| matches!(c, '\'' | '"' | '\u{2018}' | '\u{2019}' | '\u{201C}' | '\u{201D}');
    let mut laid: Vec<(Vec<ab_glyph::Glyph>, f32)> = Vec::new();
    for text_line in text.split('\n') {
        let mut line = Vec::new();
        let mut caret = 0.0f32;
        let mut last = None;
        let mut last_ch = ' ';
        // Bahnschrift kerns a quote deep into a capital T, so DON'T came out
        // DONT (the apostrophe hidden under the crossbar): never pull a quote
        // into its neighbour.
        for ch in text_line.trim().chars() {
            let id = scaled.glyph_id(ch);
            if let Some(l) = last {
                let k = scaled.kern(l, id);
                caret += if quote(ch) || quote(last_ch) { k.max(0.0) } else { k };
                // Even unkerned it sits flush on the T's crossbar and reads as
                // part of the T: give it air.
                if quote(last_ch) {
                    caret += px * 0.14;
                } else if quote(ch) {
                    caret += px * 0.05;
                }
            }
            last_ch = ch;
            line.push(ab_glyph::Glyph {
                id,
                scale: PxScale::from(px),
                position: ab_glyph::point(caret + scaled.h_side_bearing(id), ascent),
            });
            caret += scaled.h_advance(id);
            last = Some(id);
        }
        laid.push((line, caret));
    }
    let widest = laid.iter().map(|l| l.1).fold(0.0f32, f32::max);
    let mut glyphs = Vec::new();
    for (i, (line, w)) in laid.into_iter().enumerate() {
        let (dx, dy) = ((widest - w) * 0.5, i as f32 * line_h * 1.02);
        for mut g in line {
            g.position.x += dx;
            g.position.y += dy;
            if let Some(q) = font.outline_glyph(g) {
                glyphs.push(q);
            }
        }
    }
    if glyphs.is_empty() {
        return None;
    }
    // Tight bounds over the outlined glyphs.
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for g in &glyphs {
        let b = g.px_bounds();
        min_x = min_x.min(b.min.x);
        min_y = min_y.min(b.min.y);
        max_x = max_x.max(b.max.x);
        max_y = max_y.max(b.max.y);
    }
    let pad = pad.ceil();
    let w = ((max_x - min_x).ceil() as i32 + (pad * 2.0) as i32).max(1) as u32;
    let h = ((max_y - min_y).ceil() as i32 + (pad * 2.0) as i32).max(1) as u32;
    if w > 4096 || h > 1024 {
        // Explicit line breaks and single long words can still overflow.
        // Reduce the glyph resolution once, retaining the SDF halo width.
        if fit {
            let scale = ((4096.0 - 2.0 * pad) / (w as f32 - 2.0 * pad))
                .min((1024.0 - 2.0 * pad) / (h as f32 - 2.0 * pad));
            return rasterize_pad(text, px * scale * 0.98, pad, false);
        }
        eprintln!("Text: bitmap too big ({w}x{h}) — shorten the cue text");
        return None;
    }
    let mut mask = vec![0u8; (w * h) as usize];
    for g in &glyphs {
        let b = g.px_bounds();
        g.draw(|gx, gy, cov| {
            let x = (b.min.x + gx as f32 - min_x + pad) as i32;
            let y = (b.min.y + gy as f32 - min_y + pad) as i32;
            if x >= 0 && y >= 0 && (x as u32) < w && (y as u32) < h {
                let i = (y as u32 * w + x as u32) as usize;
                mask[i] = mask[i].saturating_add((cov * 255.0) as u8);
            }
        });
    }
    Some(TextBitmap {
        width: w,
        height: h,
        mask,
        pad,
    })
}

/// Same mask as an egui-friendly RGBA image — for the block thumbnail.
pub fn rasterize_rgba(text: &str, px: f32) -> Option<(u32, u32, Vec<u8>)> {
    let b = rasterize(text, px)?;
    let mut rgba = Vec::with_capacity((b.width * b.height * 4) as usize);
    for a in &b.mask {
        rgba.extend_from_slice(&[255, 255, 255, *a]);
    }
    Some((b.width, b.height, rgba))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apostrophe_is_drawn() {
        // The font may kern a quote under a T's crossbar, where it overlaps
        // and vanishes: the line must come out wider than without it.
        let Some(a) = rasterize("DONT", 80.0) else { return }; // no font on this box
        for t in ["DON'T", "DON\u{2019}T"] {
            let b = rasterize(t, 80.0).unwrap();
            assert!(b.width as f32 > a.width as f32 + 8.0, "{t}: {} vs {} wide", b.width, a.width);
        }
        if std::env::var("DUMP").is_ok() {
            let m = rasterize("DON'T", 80.0).unwrap();
            image::GrayImage::from_raw(m.width, m.height, m.mask).unwrap().save(std::env::temp_dir().join("cov_dont.png")).unwrap();
        }
    }

    #[test]
    fn distance_transform_is_exact() {
        // One seed in a 7x5 grid: squared distances.
        let d = edt(7, 5, |i| i == 2 * 7 + 3);
        assert_eq!(d[2 * 7 + 3], 0.0);
        assert_eq!(d[2 * 7 + 6], 9.0);
        assert_eq!(d[0], 9.0 + 4.0);
        assert_eq!(d[4 * 7 + 1], 4.0 + 4.0);
    }

    #[test]
    fn sdf_rises_inside_the_letters() {
        let Some(b) = rasterize_sdf("I") else { return }; // no font on this box
        let (w, h) = (b.width as usize, b.height as usize);
        // Margin all round, the edges far outside, the stroke's middle inside.
        assert!(b.pad >= SDF_SPREAD);
        assert_eq!(b.mask[0], 0);
        assert!(b.mask[(h / 2) * w + w / 2] > 140, "{}", b.mask[(h / 2) * w + w / 2]);
        // It falls steadily from the stroke outwards.
        let row = &b.mask[(h / 2) * w..(h / 2 + 1) * w];
        let mid = w / 2;
        assert!(row[..mid].windows(2).all(|p| p[0] <= p[1]));
    }
}
#[cfg(test)]
mod wrap_tests {
    #[test]
    fn long_overlay_cards_fit_the_mask_without_losing_words() {
        if super::font().is_none() {
            return;
        }
        let line = "WIDE WORDS AND MORE WIDE WORDS TO FILL THE SCREEN TWICE";
        let wrapped = super::overlay_lines(line);
        assert_eq!(wrapped.lines().count(), 2);
        assert_eq!(wrapped.replace('\n', " "), line);
        for words in [wrapped, "W".repeat(65)] {
            let b = super::rasterize_sdf(&words).expect("a visible card");
            assert!(b.width <= 4096 && b.height <= 1024);
            assert!(b.mask.iter().any(|&p| p > 128));
        }
    }

    #[test]
    fn long_lines_wrap_to_three_with_every_word() {
        assert_eq!(super::wrap_lines("SILENCE"), "SILENCE");
        assert_eq!(super::wrap_lines("IN THIS WHITE WAVE"), "IN THIS\nWHITE WAVE");
        let w = super::wrap_lines("AND I WANTED TO BELIEVE THAT I'D GET CAUGHT UP");
        assert_eq!(w.lines().count(), 3, "{w}");
        assert_eq!(w.replace('\n', " "), "AND I WANTED TO BELIEVE THAT I'D GET CAUGHT UP");
        // Never more than 3 lines, whatever the length.
        let long = "ONE TWO THREE FOUR FIVE SIX SEVEN EIGHT NINE TEN ELEVEN TWELVE";
        assert_eq!(super::wrap_lines(long).lines().count(), 3);
        assert_eq!(super::wrap_lines("A\nB"), "A\nB");
    }

    #[test]
    fn the_distance_field_is_deep_inside_every_letter() {
        // Full coverage rasterises as 254: it used to read as an edge pixel,
        // leaving the field flat inside the letters (0.5 px deep in an O).
        let Some(o) = super::rasterize_sdf("O") else { return }; // no font on this box
        let deepest = o.mask.iter().copied().max().unwrap_or(0) as f32 / 255.0;
        assert!((deepest - 0.5) * 2.0 * super::SDF_SPREAD > 5.0, "{deepest}");
    }
}
