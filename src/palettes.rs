//! Named gradient palettes (WLED-style) compiled into a 256-entry LUT that
//! the GPU samples in `palette()`. Scenes never see the names — they just
//! call `palette(t)` and get whatever the user picked globally.
//!
//! A palette is a list of `(position, [r,g,b])` stops, position in 0..1,
//! interpolated linearly in sRGB. The shader ping-pong mirrors the index,
//! so non-cyclic palettes don't need their first/last stops to match.
//!
//! `AUTO` is the pseudo-palette: the render loop feeds it through [`Auto`],
//! which maps the music's mood to one of the named gradients. `ART` is the
//! other: the colours of the playing track's cover (`albumart.rs` publishes
//! them through [`set_art`]), falling back to `AUTO` while there's none.

use crate::audio::Features;

pub const LUT_SIZE: usize = 256;

/// The "pick for me" palette — a `Settings.palette` value, not a gradient.
pub const AUTO: &str = "auto";

/// "The cover's colours" — a `Settings.palette` value, not a gradient. The
/// render loop keys the live cover as `art#<serial>` (see [`is_art`]).
pub const ART: &str = "art";

pub type Lut = [u8; LUT_SIZE * 4];

/// The cover palette now playing, with the serial it was published under.
static ART_LUT: std::sync::Mutex<Option<(u64, std::sync::Arc<Lut>)>> = std::sync::Mutex::new(None);

/// Publish (or clear) the cover palette.
pub fn set_art(v: Option<(u64, std::sync::Arc<Lut>)>) {
    *ART_LUT.lock().unwrap_or_else(|e| e.into_inner()) = v;
}

/// The cover palette now playing, if any.
pub fn art() -> Option<(u64, std::sync::Arc<Lut>)> {
    ART_LUT.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// `ART`, or a live cover's key (`art#<serial>`).
pub fn is_art(name: &str) -> bool {
    name == ART || name.starts_with("art#")
}

pub struct Palette {
    pub name: &'static str,
    stops: &'static [(f32, [u8; 3])],
}

macro_rules! pal {
    ($name:literal, $(($p:expr, $c:expr)),+ $(,)?) => {
        Palette {
            name: $name,
            stops: &[$(($p, $c)),+],
        }
    };
}

pub const PALETTES: &[Palette] = &[
    // Classic sweep — closest to the old cosine palette.
    pal!(
        "rainbow",
        (0.00, [255, 0, 0]),
        (0.14, [255, 128, 0]),
        (0.28, [255, 230, 0]),
        (0.42, [0, 220, 40]),
        (0.57, [0, 160, 255]),
        (0.71, [60, 40, 255]),
        (0.85, [180, 0, 255]),
        (1.00, [255, 0, 128])
    ),
    // WLED "party": bright rainbow dips through dark valleys.
    pal!(
        "party",
        (0.00, [30, 0, 60]),
        (0.10, [255, 0, 90]),
        (0.24, [20, 0, 40]),
        (0.36, [255, 200, 0]),
        (0.50, [0, 20, 50]),
        (0.64, [0, 230, 160]),
        (0.78, [40, 0, 60]),
        (1.00, [80, 120, 255])
    ),
    pal!(
        "ocean",
        (0.00, [0, 8, 40]),
        (0.30, [0, 50, 140]),
        (0.60, [0, 160, 200]),
        (0.85, [80, 230, 220]),
        (1.00, [200, 255, 245])
    ),
    pal!(
        "forest",
        (0.00, [0, 20, 4]),
        (0.30, [0, 90, 20]),
        (0.60, [40, 190, 40]),
        (0.85, [160, 230, 60]),
        (1.00, [220, 255, 140])
    ),
    pal!(
        "sunset",
        (0.00, [30, 0, 60]),
        (0.25, [120, 10, 90]),
        (0.50, [220, 60, 40]),
        (0.75, [255, 160, 30]),
        (1.00, [255, 240, 160])
    ),
    pal!(
        "lava",
        (0.00, [10, 0, 0]),
        (0.30, [120, 10, 0]),
        (0.55, [230, 60, 0]),
        (0.78, [255, 170, 20]),
        (1.00, [255, 250, 220])
    ),
    pal!(
        "fire",
        (0.00, [0, 0, 0]),
        (0.25, [140, 0, 0]),
        (0.50, [255, 60, 0]),
        (0.75, [255, 190, 30]),
        (1.00, [255, 255, 235])
    ),
    pal!(
        "ice",
        (0.00, [0, 10, 40]),
        (0.35, [0, 90, 200]),
        (0.65, [60, 200, 255]),
        (1.00, [240, 255, 255])
    ),
    pal!(
        "breeze",
        (0.00, [0, 40, 80]),
        (0.35, [0, 160, 200]),
        (0.65, [120, 230, 220]),
        (1.00, [235, 250, 240])
    ),
    pal!(
        "cyber",
        (0.00, [10, 0, 30]),
        (0.30, [120, 0, 180]),
        (0.55, [255, 0, 160]),
        (0.80, [0, 220, 255]),
        (1.00, [140, 255, 250])
    ),
    pal!(
        "magenta",
        (0.00, [20, 0, 30]),
        (0.35, [140, 0, 120]),
        (0.70, [255, 30, 160]),
        (1.00, [255, 170, 220])
    ),
    pal!(
        "coral",
        (0.00, [40, 5, 20]),
        (0.35, [200, 60, 60]),
        (0.70, [255, 140, 110]),
        (1.00, [255, 220, 190])
    ),
    pal!(
        "autumn",
        (0.00, [30, 12, 0]),
        (0.30, [140, 50, 10]),
        (0.60, [220, 120, 20]),
        (0.85, [180, 160, 40]),
        (1.00, [240, 230, 160])
    ),
    pal!(
        "pastel",
        (0.00, [255, 175, 200]),
        (0.25, [255, 210, 170]),
        (0.50, [200, 255, 190]),
        (0.75, [170, 220, 255]),
        (1.00, [230, 190, 255])
    ),
    pal!(
        "smoke",
        (0.00, [0, 0, 0]),
        (0.40, [80, 80, 90]),
        (0.75, [190, 195, 205]),
        (1.00, [255, 255, 255])
    ),
    pal!(
        "halloween",
        (0.00, [40, 0, 50]),
        (0.30, [120, 20, 160]),
        (0.55, [255, 110, 10]),
        (0.80, [60, 10, 80]),
        (1.00, [255, 160, 40])
    ),
    pal!(
        "rift",
        (0.00, [20, 0, 50]),
        (0.40, [90, 20, 200]),
        (0.65, [0, 190, 200]),
        (1.00, [120, 255, 240])
    ),
    pal!(
        "gold",
        (0.00, [30, 15, 0]),
        (0.35, [160, 100, 20]),
        (0.70, [255, 190, 60]),
        (1.00, [255, 245, 200])
    ),
];

/// Display names for the panel dropdown, in definition order.
pub fn names() -> impl Iterator<Item = &'static str> {
    PALETTES.iter().map(|p| p.name)
}

/// Every selectable palette value — `AUTO` and `ART` first, then the named
/// gradients. For pickers and name validation; the render loop resolves the
/// two pseudo-palettes itself.
pub fn all_names() -> impl Iterator<Item = &'static str> {
    [AUTO, ART].into_iter().chain(names())
}

/// `AUTO`, `ART` or a named gradient.
pub fn is_valid(name: &str) -> bool {
    name == AUTO || name == ART || names().any(|n| n == name)
}

/// Mood → palette lists for `AUTO`. Curated to stay show-safe — the niche
/// looks (smoke, halloween, pastel, forest) are manual picks only.
const MOODS: [&[&str]; 4] = [
    // calm — drums out → cool and dark
    &["ocean", "ice", "breeze", "rift"],
    // steady groove → warm and broad
    &["rainbow", "sunset", "coral", "gold"],
    // driving or building → electric
    &["cyber", "magenta", "party", "sunset"],
    // drop / peak energy → hot
    &["fire", "lava", "party", "autumn"],
];

/// The mood bucket for the current features: 0 breakdown, 1 groove,
/// 2 driving, 3 peak. Ordered — calm wins over raw energy.
fn bucket(f: &Features) -> usize {
    if f.calm > 0.5 {
        return 0;
    }
    if f.energy > 0.72 {
        return 3;
    }
    if f.build > 0.2 || f.energy > 0.45 {
        return 2;
    }
    1
}

/// `pick` state for `AUTO`: the live palette and the hysteresis that stops
/// it flickering between moods — a LUT swap is a hard colour cut, so a new
/// mood must hold for ~2 beats and each pick lasts at least 16 beats.
pub struct Auto {
    name: &'static str,
    bucket: usize,
    /// Last distinct gradient across all moods. Styles often share names
    /// between their groove, driving and peak families.
    previous: Option<&'static str>,
    /// Rotation cursor per bucket — consecutive visits cycle its list.
    idx: [usize; 4],
    /// Beat clock when the live pick took effect.
    since: f64,
    /// Independent of mood dwell so a move cannot postpone a drop palette.
    last_move: f64,
    /// Bucket the music has moved to, and the beat it appeared on.
    cand: Option<(usize, f64)>,
}

impl Default for Auto {
    fn default() -> Self {
        Self {
            name: "rainbow",
            bucket: usize::MAX,
            idx: [0; 4],
            previous: None,
            since: f64::MIN,
            last_move: f64::MIN,
            cand: None,
        }
    }
}

impl Auto {
    /// Advance within a settled mood while a scene stays on air. At most
    /// once per eight bars. Repeated names and one-colour lists are legal.
    pub fn move_within(&mut self, f: &Features, beat: f64, over: Option<&[Vec<&'static str>; 4]>) -> bool {
        let b = bucket(f);
        if f.silent || self.bucket != b || self.cand.is_some()
            || beat - self.since < 16.0 || beat - self.last_move < 32.0 {
            return false;
        }
        if !self.advance(b, over) {
            return false;
        }
        self.last_move = beat;
        true
    }

    /// Walk the Style's order from its cursor. Prefer a third colour to
    /// bouncing straight back, but keep two-colour families cycling.
    fn advance(&mut self, b: usize, over: Option<&[Vec<&'static str>; 4]>) -> bool {
        let list = Self::family(b, over);
        let next = (1..=list.len())
            .map(|offset| (self.idx[b] + offset) % list.len())
            .filter(|&i| list[i] != self.name)
            .min_by_key(|&i| Some(list[i]) == self.previous);
        let Some(i) = next else { return false };
        self.idx[b] = i;
        self.previous = Some(self.name);
        self.name = list[i];
        true
    }

    fn family<'a>(b: usize, over: Option<&'a [Vec<&'static str>; 4]>) -> &'a [&'static str] {
        match over {
            Some(o) if !o[b].is_empty() => &o[b],
            _ => MOODS[b],
        }
    }

    /// Start on `name` (a Style change puts its family on screen immediately
    /// instead of waiting for the mood picker's hold and dwell windows).
    pub fn start_with(&mut self, name: &'static str) {
        self.name = name;
    }

    /// The palette matching this frame's mood. `beat` is the running beat
    /// clock (`f.beat_position(now)`) used for the hold/dwell windows.
    #[allow(dead_code)] // the render loop uses `pick_in`; kept for the tests and tools
    pub fn pick(&mut self, f: &Features, beat: f64) -> &'static str {
        self.pick_in(f, beat, None)
    }

    /// `pick`, with a Style's own palette family per mood (`styles::mood_palettes`).
    /// A mood whose list is empty falls back to the built-in rotation.
    pub fn pick_in(&mut self, f: &Features, beat: f64, over: Option<&[Vec<&'static str>; 4]>) -> &'static str {
        const HOLD: f64 = 2.0;
        const DWELL: f64 = 16.0;
        let b = bucket(f);
        if b == self.bucket {
            self.cand = None;
        } else if let Some((_, since)) = self.cand.filter(|(cb, _)| *cb == b) {
            if beat - since >= HOLD && beat - self.since >= DWELL {
                self.bucket = b;
                self.advance(b, over);
                self.since = beat;
                self.cand = None;
            }
        } else {
            self.cand = Some((b, beat));
        }
        self.name
    }
}

/// 256×4 RGBA bytes for the named palette (falls back to `rainbow`). `ART`
/// gives the live cover's palette, or the `AUTO` swatch with no cover.
pub fn lut(name: &str) -> [u8; LUT_SIZE * 4] {
    if is_art(name) {
        return art().map_or_else(|| lut(AUTO), |(_, l)| *l);
    }
    if name == AUTO {
        // Display LUT for the `auto` chip — cool/warm/hot thirds so the
        // swatch shows the moods it picks between.
        let mut out = lut("ocean");
        let t = LUT_SIZE / 3;
        out[t * 4..t * 8].copy_from_slice(&lut("sunset")[t * 4..t * 8]);
        out[t * 8..].copy_from_slice(&lut("fire")[t * 8..]);
        return out;
    }
    let pal = PALETTES
        .iter()
        .find(|p| p.name == name)
        .unwrap_or(&PALETTES[0]);
    lut_from_stops(pal.stops)
}

/// A LUT from `(position, colour)` stops, positions ascending in 0..1,
/// interpolated linearly in sRGB.
pub fn lut_from_stops(st: &[(f32, [u8; 3])]) -> Lut {
    let mut out = [0u8; LUT_SIZE * 4];
    if st.is_empty() {
        return out;
    }
    for i in 0..LUT_SIZE {
        let x = i as f32 / (LUT_SIZE - 1) as f32;
        // Find the enclosing stop pair.
        let hi = st.iter().position(|(p, _)| *p >= x).unwrap_or(st.len() - 1);
        let lo = hi.saturating_sub(1);
        let (p0, c0) = st[lo];
        let (p1, c1) = st[hi.min(st.len() - 1)];
        let t = if p1 > p0 { (x - p0) / (p1 - p0) } else { 0.0 }.clamp(0.0, 1.0);
        for ch in 0..3 {
            out[i * 4 + ch] = (c0[ch] as f32 + (c1[ch] as f32 - c0[ch] as f32) * t) as u8;
        }
        out[i * 4 + 3] = 255;
    }
    out
}

/// A timed fade between LUTs, for the `ART` palette: a new cover blends in
/// over about a bar instead of the hard cut a LUT swap would be.
pub struct Fade {
    from: Lut,
    to: Lut,
    cur: Lut,
    key: String,
    start: f32,
    len: f32,
    done: bool,
}

impl Fade {
    /// Start from what's on screen now.
    pub fn new(on_screen: Lut) -> Self {
        Self { from: on_screen, to: on_screen, cur: on_screen, key: String::new(), start: 0.0, len: 1.0, done: false }
    }

    pub fn current(&self) -> &Lut {
        &self.cur
    }

    /// The fade has reached its target.
    pub fn done(&self) -> bool {
        self.done
    }

    /// Aim at `key` (a new key starts a fade from what's showing, over
    /// `len` seconds). Returns the LUT to show when it changed since the
    /// last call.
    pub fn step(&mut self, key: &str, lut: impl FnOnce() -> Lut, now: f32, len: f32) -> Option<&Lut> {
        if key != self.key {
            self.key = key.to_string();
            self.from = self.cur;
            self.to = lut();
            self.start = now;
            self.len = len.max(0.01);
            self.done = false;
        }
        if self.done {
            return None;
        }
        let t = ((now - self.start) / self.len).clamp(0.0, 1.0);
        let e = t * t * (3.0 - 2.0 * t);
        for i in 0..LUT_SIZE * 4 {
            self.cur[i] = (self.from[i] as f32 + (self.to[i] as f32 - self.from[i] as f32) * e + 0.5) as u8;
        }
        self.done = t >= 1.0;
        Some(&self.cur)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_palette_builds_a_lut() {
        for p in PALETTES {
            let l = lut(p.name);
            assert_eq!(l[3], 255); // alpha
            // First and last entries equal the declared end stops.
            assert_eq!(&l[..3], &p.stops[0].1);
            assert_eq!(
                &l[(LUT_SIZE - 1) * 4..(LUT_SIZE - 1) * 4 + 3],
                &p.stops.last().unwrap().1
            );
        }
    }

    #[test]
    fn unknown_name_falls_back_to_rainbow() {
        assert_eq!(lut("nope"), lut("rainbow"));
    }

    fn feats(calm: f32, energy: f32, build: f32) -> Features {
        Features {
            calm,
            energy,
            build,
            ..Default::default()
        }
    }

    #[test]
    fn art_is_valid_and_falls_back_to_the_auto_swatch() {
        assert!(is_valid(ART));
        assert!(!is_valid("art#3"));
        assert!(is_art("art#3") && is_art(ART) && !is_art("autumn"));
        assert!(!names().any(|n| n == ART));
        // No cover published in this test binary: the auto swatch.
        if art().is_none() {
            assert_eq!(lut(ART), lut(AUTO));
        }
    }

    #[test]
    fn fade_blends_then_settles() {
        let a = lut("ocean");
        let b = lut("fire");
        let mut f = Fade::new(a);
        assert_eq!(f.step("x", || b, 0.0, 2.0).copied(), Some(a)); // starts where it was
        let mid = *f.step("x", || b, 1.0, 2.0).unwrap();
        assert!(mid != a && mid != b);
        assert_eq!(f.step("x", || b, 2.5, 2.0).copied(), Some(b));
        assert!(f.step("x", || b, 3.0, 2.0).is_none()); // settled: nothing to upload
        // A new key mid-fade starts from what's showing.
        f.step("y", || a, 4.0, 2.0);
        let m2 = *f.step("y", || a, 5.0, 2.0).unwrap();
        assert!(m2 != a && m2 != b);
    }

    #[test]
    fn auto_is_a_valid_name_but_not_a_gradient() {
        assert!(is_valid(AUTO));
        assert!(all_names().any(|n| n == AUTO));
        assert!(!names().any(|n| n == AUTO));
    }

    #[test]
    fn auto_picks_cool_palettes_in_breakdowns() {
        let mut a = Auto::default();
        let f = feats(1.0, 0.4, 0.0);
        a.pick(&f, 0.0); // mood appears
        let p = a.pick(&f, 2.0); // held 2 beats → switch
        assert!(MOODS[0].contains(&p), "breakdown picked {p}");
    }

    #[test]
    fn auto_ignores_flickering_moods() {
        let mut a = Auto::default();
        let g = feats(0.0, 0.0, 0.0);
        a.pick(&g, 0.0);
        let settled = a.pick(&g, 2.0); // groove pick
        // A one-beat energy spike is not a section change.
        a.pick(&feats(0.0, 0.9, 0.0), 3.0);
        a.pick(&g, 3.5);
        a.pick(&feats(0.0, 0.9, 0.0), 4.0);
        let p = a.pick(&feats(0.0, 0.9, 0.0), 5.0); // held only 1 beat
        assert_eq!(p, settled);
    }

    #[test]
    fn held_colours_respect_the_style_and_leave_the_drop_free() {
        let mut a = Auto::default();
        let mut f = feats(0., 0.32, 0.);
        f.silent = false;
        let mut family: [Vec<&str>; 4] = Default::default();
        family[1] = vec!["ice", "ice", "ocean"];
        a.pick_in(&f, 0., Some(&family));
        assert_eq!(a.pick_in(&f, 2., Some(&family)), "ice");
        assert!(!a.move_within(&f, 16., Some(&family)));
        assert!(a.move_within(&f, 32., Some(&family)));
        assert_eq!(a.pick_in(&f, 32., Some(&family)), "ocean");
        assert!(!a.move_within(&f, 48., Some(&family)));
        family[1] = vec!["ocean"];
        assert!(!a.move_within(&f, 64., Some(&family)));
        family[1].push("ice");
        f.silent = true;
        assert!(!a.move_within(&f, 64., Some(&family)));
        f.silent = false;
        assert!(a.move_within(&f, 64., Some(&family)));
        f.energy = 0.9;
        a.pick_in(&f, 65., Some(&family));
        assert!(MOODS[3].contains(&a.pick_in(&f, 67., Some(&family))));
    }

    #[test]
    fn shared_families_do_not_restart_on_the_colour_already_on_screen() {
        let mut a = Auto::default();
        a.start_with("cyber");
        let mut lists: [Vec<&str>; 4] = Default::default();
        lists[1] = vec!["cyber", "magenta", "party"];
        lists[2] = vec!["cyber", "magenta", "party", "sunset"];
        let groove = feats(0., 0.32, 0.);
        let driving = feats(0., 0.60, 0.);
        let mut last = "cyber";
        let mut previous = "";
        for step in 0..16 {
            let b = step % 2 + 1;
            let f = if b == 1 { &groove } else { &driving };
            let beat = step as f64 * 16.;
            assert_eq!(a.pick_in(f, beat, Some(&lists)), last);
            let next = a.pick_in(f, beat + 2., Some(&lists));
            assert!(lists[b].contains(&next));
            assert_ne!(next, last);
            assert_ne!(next, previous);
            (previous, last) = (last, next);
        }
        lists[1] = vec![last, last];
        a.pick_in(&groove, 256., Some(&lists));
        assert_eq!(a.pick_in(&groove, 258., Some(&lists)), last);
        assert_eq!(a.previous, Some(previous));
    }

    #[test]
    fn auto_respects_the_dwell() {
        let mut a = Auto::default();
        let g = feats(0.0, 0.0, 0.0);
        a.pick(&g, 0.0);
        a.pick(&g, 2.0); // groove pick lands at beat 2
        let peak = feats(0.0, 0.9, 0.0);
        a.pick(&peak, 3.0);
        // Held long enough but only 4 beats since the last switch.
        assert!(MOODS[1].contains(&a.pick(&peak, 6.0)));
        // Past the 16-beat dwell the peak pick finally lands.
        assert!(MOODS[3].contains(&a.pick(&peak, 20.0)));
    }
}

/// A palette in words, measured from its gradient (so new palettes describe
/// themselves): its main hues by share, warm or cool, and how vivid and
/// how bright. The AI show builder matches these to a song's mood.
pub fn describe(name: &str) -> String {
    let lut = lut(name);
    let mut share: Vec<(&str, f32)> = Vec::new();
    let (mut warm, mut cool, mut sat_sum, mut val_sum, mut n) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for i in (0..LUT_SIZE).step_by(4) {
        let [r, g, b] = [lut[i * 4], lut[i * 4 + 1], lut[i * 4 + 2]].map(|c| c as f32 / 255.0);
        let mx = r.max(g).max(b);
        let mn = r.min(g).min(b);
        let s = if mx > 0.0 { (mx - mn) / mx } else { 0.0 };
        let h = if mx - mn < 1e-4 {
            0.0
        } else if mx == r {
            60.0 * ((g - b) / (mx - mn)).rem_euclid(6.0)
        } else if mx == g {
            60.0 * ((b - r) / (mx - mn) + 2.0)
        } else {
            60.0 * ((r - g) / (mx - mn) + 4.0)
        };
        let label = if s < 0.2 {
            if mx > 0.75 { "white" } else if mx < 0.2 { "black" } else { "grey" }
        } else if mx < 0.12 {
            "black"
        } else {
            match h as u32 {
                0..=14 | 345..=360 => "red",
                15..=39 => "orange",
                40..=64 => "gold",
                65..=159 => "green",
                160..=199 => "cyan",
                200..=249 => "blue",
                250..=289 => "violet",
                _ => "pink",
            }
        };
        match label {
            "red" | "orange" | "gold" | "pink" => warm += 1.0,
            "green" | "cyan" | "blue" | "violet" => cool += 1.0,
            _ => {}
        }
        match share.iter_mut().find(|(l, _)| *l == label) {
            Some(e) => e.1 += 1.0,
            None => share.push((label, 1.0)),
        }
        sat_sum += s;
        val_sum += mx;
        n += 1.0;
    }
    share.sort_by(|a, b| b.1.total_cmp(&a.1));
    let hues: Vec<&str> = share.iter().filter(|(_, c)| *c / n >= 0.12).take(3).map(|(l, _)| *l).collect();
    let temp = if warm + cool < n * 0.3 {
        "neutral"
    } else if warm > cool * 2.0 {
        "warm"
    } else if cool > warm * 2.0 {
        "cool"
    } else {
        "warm and cool"
    };
    let sat = sat_sum / n;
    let val = val_sum / n;
    let vivid = if sat > 0.7 { "vivid" } else if sat > 0.4 { "rich" } else { "muted" };
    let bright = if val > 0.75 { "bright" } else if val > 0.45 { "mid" } else { "dark" };
    format!("{}; {temp}, {vivid}, {bright}", hues.join(", "))
}
