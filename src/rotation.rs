//! Live Auto's preview and on-air history. A preview is a read, even if the
//! mood, enabled scenes or Style change several times before the cut.
use crate::{
    ai,
    audio::Features,
    config::{Mode, Settings},
    director::Director,
    styles,
};
use std::collections::HashMap;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Mood {
    Calm,
    #[default]
    Groove,
    Hot,
}

#[derive(Default)]
pub struct Rotation {
    // (number of starts, last start). Lowest count first gives a shuffle
    // bag without invalidating it on a pack reload or an eligibility change.
    bags: HashMap<(Option<String>, bool), HashMap<String, (u32, u64)>>,
    starts: u64,
    aired: Option<usize>,
    pool: Vec<usize>,
    style: Option<String>,
    mood: Mood,
    random: bool,
    pub reason: &'static str,
}

fn subject(id: &str, meta: &ai::SceneMeta) -> &'static str {
    match id {
        "cdj_3d" | "decks_3d" => "booth",
        "stage_rig" => "screen",
        "particle_cube" | "particle_knot" => "particle",
        _ if meta.flight => "flight",
        _ if id.contains("laser") || id.contains("beam") => "beam",
        _ => ["character", "stage", "analyser"]
            .into_iter()
            .find(|t| meta.tags.contains(t))
            .unwrap_or(""),
    }
}

struct Candidate {
    index: usize,
    distance: Option<f32>,
    uses: (u32, u64),
    score: u8,
}

impl Rotation {
    pub fn prepare<'a>(
        &mut self,
        dir: &mut Director,
        name: impl Fn(usize) -> &'a str,
        usable: &[usize],
        f: &Features,
        s: &Settings,
        live: bool,
    ) {
        dir.long_shot = false;
        if !live || s.mode != Mode::Auto {
            self.aired = None;
            self.reason = "";
            return;
        }
        let mood = if f.calm > 0.55 {
            Mood::Calm
        } else if f.calm < 0.3
            && (dir.landing(f) || f.energy > 0.6 || (self.mood == Mood::Hot && f.energy > 0.52))
        {
            Mood::Hot
        } else {
            Mood::Groove
        };
        let current = name(dir.scene);
        let changed = self.aired != Some(dir.scene);
        if changed {
            self.aired = Some(dir.scene);
            if usable.contains(&dir.scene) {
                self.starts += 1;
                let entry = self
                    .bags
                    .entry((s.style.clone(), mood == Mood::Calm))
                    .or_default()
                    .entry(current.to_owned())
                    .or_default();
                entry.0 += 1;
                entry.1 = self.starts;
            }
        }
        if dir.next_queued && dir.next.is_some_and(|n| usable.contains(&n)) {
            self.reason = "queued";
            return;
        }
        dir.next_queued = false;
        dir.long_shot = s.random_order
            && s.phrase_bars == 4
            && mood != Mood::Calm
            && matches!(
                current,
                "laser_fan"
                    | "laser_show"
                    | "laser_cavern"
                    | "stage_rig"
                    | "cdj_3d"
                    | "decks_3d"
                    | "fluid_3d"
            );
        if !changed
            && self.pool == usable
            && self.style == s.style
            && self.mood == mood
            && self.random == s.random_order
            && dir.next.is_some()
        {
            return;
        }
        self.pool.clear();
        self.pool.extend_from_slice(usable);
        self.style.clone_from(&s.style);
        self.mood = mood;
        self.random = s.random_order;
        self.reason = if !s.random_order {
            "in order"
        } else if dir.long_shot {
            "8-bar shot"
        } else {
            match mood {
                Mood::Calm => "breakdown",
                Mood::Hot => "driving",
                Mood::Groove => "shuffle",
            }
        };
        dir.next = None;
        if usable.is_empty() || usable == [dir.scene] {
            return;
        }
        let pool = if mood == Mood::Calm {
            styles::calm_candidates(usable, &|i| name(i).to_owned(), s, styles::catalog())
        } else {
            usable.to_vec()
        };
        let bag = self
            .bags
            .entry((s.style.clone(), mood == Mood::Calm))
            .or_default();
        let last = subject(current, &ai::scene_meta(current));
        let mut choices = Vec::new();
        let start = pool
            .iter()
            .position(|&n| n == dir.scene)
            .map_or(0, |i| i + 1);
        for &i in pool
            .iter()
            .cycle()
            .skip(start)
            .take(pool.len())
            .filter(|&&n| n != dir.scene)
        {
            let id = name(i);
            let m = ai::scene_meta(id);
            let motion = m.motion.unwrap_or(3);
            let (dist, preference) = match mood {
                Mood::Calm => ((m.energy - 0.25).abs(), 5 - motion.min(5)),
                Mood::Hot => ((m.energy - 0.75).abs(), motion),
                Mood::Groove => (0.0, 0),
            };
            let contrast = last.is_empty() || last != subject(id, &m);
            choices.push(Candidate {
                index: i,
                distance: m.rated.then_some(dist),
                uses: bag.get(id).copied().unwrap_or_default(),
                score: preference + 6 * u8::from(contrast),
            });
        }
        let fits = |c: &Candidate| c.distance.is_none_or(|d| d <= 0.22);
        if !s.random_order {
            dir.next = choices
                .iter()
                .find(|c| fits(c))
                .or(choices.first())
                .map(|c| c.index);
            return;
        }
        let rated = choices.iter().filter(|c| c.distance.is_some()).count();
        let good = choices
            .iter()
            .filter(|c| c.distance.is_some() && fits(c))
            .count();
        let weight = if good == 0 {
            1.0
        } else {
            good as f32 / rated as f32
        };
        let limit = if good == 0 {
            choices
                .iter()
                .filter_map(|c| c.distance)
                .fold(f32::INFINITY, f32::min)
                + 0.1
        } else {
            0.22
        };
        choices.retain(|c| c.distance.is_none_or(|d| d <= limit));
        // Relax history before musical fit. A small hot pool should never
        // send a quiet scene to a drop to finish a round.
        let fresh = |c: &Candidate| !dir.recent(c.index, pool.len());
        if choices.iter().any(fresh) {
            choices.retain(fresh);
        }
        let Some(round) = choices.iter().map(|c| c.uses.0).min() else {
            return;
        };
        choices.retain(|c| c.uses.0 == round);
        if round > 0 {
            choices.sort_unstable_by_key(|c| c.uses.1);
            choices.truncate(choices.len().div_ceil(2).max(3));
        }
        let mass = |c: &Candidate| if c.distance.is_none() { weight } else { 1.0 };
        let mut best = None;
        for _ in 0..choices.len().min(3) {
            let mut x = dir.rand() * choices.iter().map(mass).sum::<f32>();
            let k = choices
                .iter()
                .position(|c| {
                    x -= mass(c);
                    x < 0.0
                })
                .unwrap_or(choices.len() - 1);
            let pick = choices.swap_remove(k);
            if best.is_none_or(|score| pick.score > score) {
                best = Some(pick.score);
                dir.next = Some(pick.index);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_air_consumes_a_pick_and_a_drop_refits_on_the_cut_frame() {
        let names = ["aurora", "ring_runner", "orbit_night", "stage_rig"];
        let pool = [0, 1, 2, 3];
        let mut d = Director::new();
        let mut rot = Rotation::default();
        let s = Settings {
            mode: Mode::Auto,
            random_order: true,
            phrase_bars: 4,
            cut_on_drops: true,
            ..Default::default()
        };
        let mut f = Features {
            silent: false,
            energy: 0.3,
            calm: 1.0,
            bpm: 126.0,
            ..Default::default()
        };
        for i in 0..300 {
            rot.prepare(&mut d, |i| names[i], &pool, &f, &s, true);
            d.update(&f, i as f64 / 30.0, 1.0 / 60.0, &pool, &s);
        }
        assert_eq!(rot.starts, 1);
        assert_ne!(d.next, Some(1));
        f.calm = 0.0;
        rot.prepare(&mut d, |i| names[i], &pool, &f, &s, true);
        assert!(d.update(&f, 10.0, 1.0 / 60.0, &pool, &s).cut);
        assert_eq!(d.scene, 1);
        d.queue_next(2);
        rot.prepare(&mut d, |i| names[i], &pool, &f, &s, true);
        assert_eq!(d.next, Some(2));
        assert_eq!(rot.starts, 2);
    }

    #[test]
    fn full_round_before_repeats_and_singleton_holds() {
        let mut d = Director::new();
        let mut rot = Rotation::default();
        let s = Settings {
            mode: Mode::Auto,
            random_order: true,
            phrase_bars: 4,
            ..Default::default()
        };
        let f = Features {
            silent: false,
            energy: 0.4,
            calm: 0.0,
            bpm: 126.0,
            ..Default::default()
        };
        let pool: Vec<_> = (0..18).collect();
        let names: Vec<_> = pool.iter().map(|i| format!("scene_{i}")).collect();
        let mut seen = std::collections::HashSet::new();
        for _ in &pool {
            rot.prepare(&mut d, |i| &names[i], &pool, &f, &s, true);
            assert!(seen.insert(d.scene));
            d.next_scene(&pool, true);
        }
        let only = [d.scene];
        d.update(&f, 0.0, 0.01, &only, &s);
        for beat in 1..100 {
            assert!(!d.update(&f, beat as f64, 0.1, &only, &s).cut);
        }
    }
}

#[cfg(test)]
mod boundaries {
    use super::*;

    #[test]
    fn formation_holds_a_phrase_without_losing_an_operator_cut() {
        let names = ["laser_fan", "aurora", "ring_runner"];
        let pool = [0, 1, 2];
        let mut d = Director::new();
        let mut rotation = Rotation::default();
        let mut s = Settings {
            mode: Mode::Auto,
            random_order: true,
            phrase_bars: 4,
            ..Default::default()
        };
        let f = Features {
            silent: false,
            bpm: 126.,
            energy: 0.4,
            calm: 0.,
            ..Default::default()
        };
        for beat in 0..=16 {
            rotation.prepare(&mut d, |i| names[i], &pool, &f, &s, true);
            assert!(!d.update(&f, beat as f64, 0.016, &pool, &s).cut);
        }
        assert!(d.long_shot);
        assert_eq!(rotation.starts, 1);
        d.queue_next(1);
        rotation.prepare(&mut d, |i| names[i], &pool, &f, &s, true);
        assert!(!d.long_shot);
        assert!(d.update(&f, 32., 0.016, &pool, &s).cut);
        assert_eq!(d.scene, 1);
        s.random_order = false;
        rotation.prepare(&mut d, |i| names[i], &pool, &f, &s, true);
        assert_eq!(d.next, Some(2));
        for (mode, live) in [
            (Mode::Manual, true),
            (Mode::Static, true),
            (Mode::Auto, false),
        ] {
            s.mode = mode;
            d.next = Some(0);
            rotation.prepare(&mut d, |i| names[i], &pool, &f, &s, live);
            assert_eq!(d.next, Some(0));
        }
    }
}
