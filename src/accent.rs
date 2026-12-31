//! Accent layer: Auto sometimes lays a light overlay over the main scene
//! (after the blendable layers of Imaginando's VS). The overlays are their
//! own shaders in `shaders/accents/` (embers, streaks, swarm,
//! bokeh, shafts, ripples, notes, sparkles, bubbles, fireflies, petals,
//! comets, fog, spectrum, wave, halo, diffraction), built to sit
//! on top of a scene: borrowing regular scenes (comets, helix, orbiters)
//! read as odd. The renderer gives the accent its own feedback pair and
//! screen-adds its lights into the scene target under the dancer
//! (`Renderer::set_accent`, shaders/accent.wgsl). Keep each overlay cheap
//! (<= 0.2 ms at 1080p on the dev 5070 Ti). Never over `@heavy`,
//! video or flight scenes.

/// Share of cuts (while the track drives) that get an accent.
pub const CHANCE: f32 = 0.4;

fn family(name: &str) -> &str {
    match name {
        "embers" | "sparkles" | "fireflies" | "swarm" => "points",
        "comets" | "streaks" | "diffraction" => "streaks",
        "petals" | "notes" | "bubbles" => "figures",
        "fog" | "shafts" | "bokeh" => "air",
        "halo" | "ripples" => "circles",
        "spectrum" | "wave" => "sound",
        other => other,
    }
}

/// Live Auto only. A narrow selection can leave a shot bare.
fn suits(scene: &str, meta: &crate::ai::SceneMeta, name: &str) -> bool {
    let tag = |t| meta.tags.split(',').any(|s| s == t);
    if scene == "void" || scene.starts_with("camera_") || scene.starts_with("video_") || meta.flight {
        return false;
    }
    if meta.clean || matches!(scene, "cdj_3d" | "decks_3d" | "groovebox_3d") {
        return matches!(name, "fog" | "streaks" | "bokeh");
    }
    if tag("character") || matches!(scene, "opal_eye" | "inner_weather" | "sleeve_notes" | "night_press") {
        return matches!(name, "fog" | "shafts" | "bokeh" | "fireflies" | "diffraction");
    }
    if tag("space") {
        return matches!(name, "comets" | "sparkles" | "streaks" | "bokeh" | "diffraction");
    }
    if tag("analyser") || scene.starts_with("particle_") {
        return matches!(name, "bokeh" | "shafts" | "fog" | "streaks" | "diffraction");
    }
    if tag("organic") {
        return match name {
            "notes" | "spectrum" | "wave" => false,
            "petals" | "embers" => !tag("cold"),
            "bubbles" => tag("cold"),
            "ripples" => !tag("warm"),
            _ => true,
        };
    }
    true
}

/// Only successful automatic picks count. Use file stems, not positions,
/// so changing the pool cannot move history onto another layer.
#[derive(Default)]
pub struct Deck {
    counts: std::collections::HashMap<String, u32>,
    last: Option<String>,
}

impl Deck {
    pub fn pick<'a>(
        &mut self,
        scene: &str,
        meta: &crate::ai::SceneMeta,
        compiled: impl Iterator<Item = (usize, &'a str)>,
        skip: &[String],
        draw: f32,
    ) -> Option<usize> {
        let mut options: Vec<_> = compiled.filter(|(_, name)| {
            !skip.iter().any(|n| n == *name) && suits(scene, meta, name)
        }).collect();
        let rank = |name: &str| {
            let last = self.last.as_deref();
            (last == Some(name), self.counts.get(name).copied().unwrap_or_default(),
                last.is_some_and(|prev| family(prev) == family(name)))
        };
        let best = options.iter().map(|(_, n)| rank(n)).min()?;
        options.retain(|(_, n)| rank(n) == best);
        let i = ((draw * options.len() as f32) as usize).min(options.len() - 1);
        let (idx, name) = options[i];
        *self.counts.entry(name.into()).or_default() += 1;
        self.last = Some(name.into());
        Some(idx)
    }
}

#[derive(Default)]
pub struct Accent {
    /// The accent the auto-pilot wants now.
    want: Option<usize>,
    /// The accent on screen (kept while it fades out).
    show: Option<usize>,
    amt: f32,
}

impl Accent {
    pub fn active(&self) -> Option<usize> {
        self.want
    }

    /// Never carry a fading overlay onto an unrelated shot.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn on_cut(&mut self, driving: bool, roll: f32, choose: impl FnOnce() -> Option<usize>) {
        self.reset();
        if driving && roll < CHANCE {
            self.want = choose();
            self.show = self.want;
        }
    }

    /// A show's Accent cue: this overlay, now (eased in by `tick`).
    pub fn force(&mut self, idx: usize) {
        self.want = Some(idx);
        self.show = Some(idx);
    }

    /// Fade the accent out (a breakdown, Manual mode, a timeline show, the
    /// setting off).
    pub fn clear(&mut self) {
        self.want = None;
    }

    /// Ease the amount toward `amount` (or out) and return what to draw.
    pub fn tick(&mut self, dt: f32, amount: f32) -> Option<(usize, f32)> {
        let target = if self.want.is_some() { amount } else { 0.0 };
        let rate = if target > self.amt { 1.5 } else { 2.5 };
        self.amt += (target - self.amt) * (dt * rate).min(1.0);
        if self.want.is_none() && self.amt < 0.004 {
            self.amt = 0.0;
            self.show = None;
        }
        self.show.map(|i| (i, self.amt))
    }
}

/// Every overlay's name (file stem) and what it is (the first line of its
/// header comment), for the editor and the AI show builder.
pub fn catalogue() -> Vec<(String, String)> {
    layers().to_vec()
}

pub fn layers() -> &'static [(String, String)] {
    static CAT: std::sync::OnceLock<Vec<(String, String)>> = std::sync::OnceLock::new();
    CAT.get_or_init(read_catalogue)
}

fn read_catalogue() -> Vec<(String, String)> {
    let Ok(dir) = crate::render::find_shader_dir() else { return Vec::new() };
    crate::render::accent_files(&dir)
        .into_iter()
        .filter_map(|p| {
            let name = p.file_stem()?.to_string_lossy().to_string();
            let src = std::fs::read_to_string(&p).unwrap_or_default();
            let about = src
                .lines()
                .take_while(|l| l.starts_with("//"))
                .map(|l| l.trim_start_matches('/').trim())
                .filter(|l| !l.starts_with('@') && !l.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            let about = about.split(". ").next().unwrap_or("").trim_end_matches('.');
            // "Bokeh (accent layer): big, soft…": the name is already given.
            let about = about.split_once("): ").map_or(about, |(_, rest)| rest).to_string();
            Some((name, about))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_stale_layer_or_spent_pick_on_an_unaccented_cut() {
        let mut a = Accent::default();
        a.on_cut(true, 0.1, || Some(2));
        assert_eq!(a.tick(1., 0.6), Some((2, 0.6)));
        a.on_cut(false, 0.1, || panic!("breakdown"));
        assert_eq!(a.tick(0., 0.6), None);
        a.on_cut(true, CHANCE, || panic!("unchosen"));
        a.on_cut(true, 0.1, || None);
        assert_eq!(a.tick(0., 0.6), None);
        a.force(4);
        a.tick(1., 0.6);
        a.reset();
        assert_eq!(a.tick(0., 0.6), None);
    }

    #[test]
    fn exhaust_the_pool_by_name_even_across_reordering() {
        let mut deck = Deck::default();
        let meta = crate::ai::scene_meta("plasma");
        let names = ["embers", "sparkles", "wave", "bokeh"];
        let pick = |d: &mut Deck| d.pick("plasma", &meta, names.into_iter().enumerate(), &[], 0.);
        assert_eq!(pick(&mut deck), Some(0));
        assert_eq!(pick(&mut deck), Some(2));
        assert_eq!(pick(&mut deck), Some(1));
        assert_eq!(pick(&mut deck), Some(3));
        assert_eq!(deck.pick("plasma", &meta, [(8,"bokeh"), (5,"wave")].into_iter(), &[], 0.), Some(5));
        assert_eq!(deck.pick("plasma", &meta, [(5,"wave")].into_iter(), &["wave".into()], 0.), None);
        assert_eq!(deck.pick("plasma", &meta, [(5,"wave")].into_iter(), &[], 1.), Some(5));
    }

    #[test]
    fn accents_follow_the_subject() {
        for (scene, bad, good) in [
            ("laser_fan", "notes", "fog"), ("cassini_drift", "petals", "comets"),
            ("midnight_manta_3d", "spectrum", "shafts"), ("eq_bars", "wave", "bokeh"),
            ("particle_sphere", "swarm", "streaks"),
        ] {
            let meta = crate::ai::scene_meta(scene);
            assert!(!suits(scene, &meta, bad), "{scene}");
            assert!(suits(scene, &meta, good), "{scene}");
        }
    }

    #[test]
    fn replay_mixed_subjects_without_repeating_an_overlay() {
        let layers = catalogue();
        let names = || layers.iter().map(|(n, _)| n.as_str()).enumerate();
        let shots = ["laser_fan", "cassini_drift", "eq_bars", "plasma", "midnight_manta_3d",
            "opal_eye", "particle_sphere", "stage_rig", "aurora", "cdj_3d"];
        let mut repeats = [0; 2];
        let mut similar = [0; 2];
        let mut total = 0;
        for seed in 1..=16u32 {
            let mut state = seed;
            let mut rand = || {
                state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                (state >> 8) as f32 / 16777216.
            };
            let mut deck = Deck::default();
            let mut last = [None; 2];
            for shot in shots.iter().cycle().take(256) {
                let (roll, draw) = (rand(), rand());
                if roll >= CHANCE { continue; }
                let meta = crate::ai::scene_meta(shot);
                let old = (draw * layers.len() as f32) as usize;
                let new = deck.pick(shot, &meta, names(), &[], draw).unwrap();
                assert!(suits(shot, &meta, &layers[new].0));
                for (i, idx) in [old, new].into_iter().enumerate() {
                    let name = layers[idx].0.as_str();
                    repeats[i] += usize::from(last[i] == Some(name));
                    similar[i] += usize::from(last[i].is_some_and(|n| family(n) == family(name)));
                    last[i] = Some(name);
                }
                total += 1;
            }
        }
        eprintln!("{total} picks, consecutive repeats {repeats:?}, same family {similar:?}");
        assert_eq!(repeats[1], 0);
        assert!(similar[1] < similar[0]);
    }

    /// Every overlay in shaders/accents parses and validates.
    #[test]
    fn accent_overlays_validate() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("shaders");
        let common = std::fs::read_to_string(dir.join("common.wgsl")).unwrap();
        let files = crate::render::accent_files(&dir);
        assert!(files.len() >= 3, "embers, streaks, swarm");
        for f in files {
            let src = format!("{common}\n{}", std::fs::read_to_string(&f).unwrap());
            let m = wgpu::naga::front::wgsl::parse_str(&src).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::all(),
            )
            .validate(&m)
            .unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        }
    }

    #[test]
    fn fades_in_and_out_without_jumps() {
        let mut a = Accent::default();
        a.on_cut(true, 0.0, || Some(0));
        let mut last = 0.0;
        for _ in 0..240 {
            let (_, amt) = a.tick(1.0 / 60.0, 0.6).unwrap();
            assert!((amt - last).abs() < 0.03);
            last = amt;
        }
        assert!((last - 0.6).abs() < 0.01);
        a.clear();
        let mut frames = 0;
        while let Some((i, amt)) = a.tick(1.0 / 60.0, 0.6) {
            assert_eq!(i, 0, "keeps drawing the old accent while it fades");
            assert!(amt <= last + 1e-6);
            last = amt;
            frames += 1;
            assert!(frames < 600);
        }
    }
}
