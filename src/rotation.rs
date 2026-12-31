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
    // A long hold and a quick cut both cost one bag entry. Compare their
    // actual screen time when two scenes have equal claims in this bag.
    seconds: HashMap<String, f64>,
    reserved: Option<Vec<String>>,
    starts: u64,
    aired: Option<usize>,
    // Subject on air and the shot before it. A preview never advances these.
    motifs: [&'static str; 2],
    pool: Vec<usize>,
    style: Option<String>,
    mood: Mood,
    last_drive: Option<f64>,
    random: bool,
    pub reason: &'static str,
    rise: crate::desk::performance::Rise,
    pub building:bool,
    contrast:bool,
    variety:u8,
}

/// A recognisable subject can recur even when the file name changes.
/// Leave unrelated abstract work unclassified, particularly in small pools.
pub(crate) fn motif(id: &str, meta: &ai::SceneMeta) -> &'static str {
    match id {
        "cassini_drift" | "orbit_night" | "eclipse_3d" => "planet",
        "midnight_manta_3d" | "jellyfish_3d" | "pelagic_lace_3d" => "sea life",
        "opal_eye" | "inner_weather" => "eye",
        "fluid" | "fluid_3d" | "ink" | "black_current" | "marble_3d" => "ink",
        "aurora" | "aurora_wave" | "aurora_veil" => "aurora",
        "ocean" | "ocean_3d" | "glow_surf" | "sunset_waves" => "ocean",
        "rooftop_city" | "city_rain" | "harbour_lights" => "skyline",
        "eq_round" | "spectrum_3d" | "spectrum_rings" | "polar_bloom" => "radial spectrum",
        "led_wall" | "neon_wall_3d" | "stage_rig" | "led_chase" | "bulb_grid_3d" => "screen",
        "robot_club_3d" | "robot_rave_3d" | "robot_band_3d" | "djbot_3d" | "dj_battle_3d" => "robot",
        "fire_3d" | "fire_wall" | "fire_mandala" => "flames",
        "drone_show" | "drone_title" | "drone_xmas" => "drones",
        _ if id.starts_with("particle_") => "particle",
        "cdj_3d" | "decks_3d" => "booth",
        _ if meta.flight => "flight",
        _ if id.contains("laser") || id.contains("beam") => "beam",
        _ => ["character", "stage", "analyser"]
            .into_iter()
            .find(|t| meta.tags.contains(t))
            .unwrap_or(""),
    }
}

// Above both smaller costs combined (shared framing and a short return).
const SAME_SUBJECT: u8 = 4;

struct Candidate {
    index: usize,
    repeat: u8,
    distance: Option<f32>,
    uses: (u32, u64),
    score: u8,
    motion: u8,
    reserved: bool,
    special: bool,
    seconds: f64,
}

impl Rotation {
    /// Once per output frame. Never charge time to a preview, show or takeover.
    pub fn on_air(&mut self, id: &str, dt: f32) {
        if let Some(total) = self.seconds.get_mut(id) {
            *total += f64::from(dt);
        } else {
            self.seconds.insert(id.to_owned(), f64::from(dt));
        }
    }

    /// Only the actual breakdown exit gets a chance at a reserved shot.
    pub fn reserve_drop(&mut self, looks: &[crate::looks::SavedLook]) {
        self.reserved = Some(
            looks
                .iter()
                .filter(|l| {
                    l.variation == Some(crate::variations::Role::Drop) && l.controls.is_some()
                })
                .filter_map(|l| l.scene.clone())
                .collect(),
        );
    }

    pub fn prepare<'a>(
        &mut self,
        dir: &mut Director,
        name: impl Fn(usize) -> &'a str,
        usable: &[usize],
        f: &Features,
        s: &Settings,
        live: bool,
    ) {
        let reserved = self.reserved.take();
        dir.long_shot = false;
        dir.scene_bars = None;
        if !live || s.mode != Mode::Auto {
            self.building=false;
            self.rise=Default::default();
            self.aired = None;
            self.motifs = ["", ""];
            self.last_drive = None;
            self.reason = "";
            return;
        }
        // A kick can briefly cross both thresholds. Respond immediately
        // to the arrival but do not reshuffle the preview between kicks.
        let beat = f.beat_count as f64 + f.beat_phase as f64;
        let was_building=self.building;
        self.building=self.rise.step(beat,f.build, s.desk.studio.anticipate && s.random_order
            && !f.silent && f.calm<0.55 && !dir.landing(f));
        let driving = dir.landing(f) || f.energy > 0.6 || self.building;
        let release = !f.silent
            && self
                .last_drive
                .is_some_and(|at| (0.0..1.0).contains(&(beat - at)));
        let mood = if f.calm > 0.55 {
            Mood::Calm
        } else if f.calm < 0.3
            && (driving || (self.mood == Mood::Hot && (f.energy > 0.52 || release)))
        {
            Mood::Hot
        } else {
            Mood::Groove
        };
        if mood != Mood::Hot || f.silent {
            self.last_drive = None;
        } else if driving {
            self.last_drive = Some(beat);
        }
        let current = name(dir.scene);
        let changed = self.aired != Some(dir.scene);
        if changed {
            self.aired = Some(dir.scene);
            self.motifs = [motif(current, &ai::scene_meta(current)), self.motifs[0]];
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
        if s.random_order {
            dir.scene_bars = s.bars_for(current);
        }
        if dir.next_queued && dir.next.is_some_and(|n| usable.contains(&n)) {
            self.reason = "queued";
            return;
        }
        dir.next_queued = false;
        dir.long_shot = s.random_order
            && dir.scene_bars.is_none()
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
        self.reason = if !s.random_order {
            "in order"
        } else if self.building {
            "build"
        } else if dir.scene_bars.is_some() {
            "scene timing"
        } else if dir.long_shot {
            "8-bar shot"
        } else {
            match mood {
                Mood::Calm => "breakdown",
                Mood::Hot => "driving",
                Mood::Groove => "shuffle",
            }
        };
        let variety=(crate::desk::mix(s).variety*100.).round() as u8;
        let changed_bias=self.variety!=variety || self.contrast!=s.desk.studio.contrast;
        self.variety=variety;
        self.contrast=s.desk.studio.contrast;
        if !changed && !changed_bias && was_building==self.building
            && self.pool == usable
            && self.style == s.style
            && self.mood == mood
            && self.random == s.random_order
            && reserved.is_none()
            && dir.next.is_some_and(|n| usable.contains(&n))
        {
            return;
        }
        self.pool.clear();
        self.pool.extend_from_slice(usable);
        self.style.clone_from(&s.style);
        self.mood = mood;
        self.random = s.random_order;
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
        let from = ai::scene_meta(current);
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
            let assigned = reserved
                .as_ref()
                .is_some_and(|scenes| scenes.iter().any(|n| n == id));
            let special = assigned
                || (reserved.is_some()
                    && crate::variations::has_drop(id)
                    && s.show_params.get(id).is_none_or(|m| m.is_empty()));
            let (dist, preference) = match mood {
                Mood::Calm => ((m.energy - 0.25).abs(), 5 - motion.min(5)),
                Mood::Hot => ((m.energy - 0.75).abs(), motion),
                Mood::Groove => (0.0, 0),
            };
            let topic = motif(id, &m);
            // A booth and a stage screen are different subjects but share
            // a room. Prefer a bigger change of framing if the draw has one.
            let shared = ["stage", "flight", "analyser", "character"]
                .iter()
                .any(|tag| from.tags.contains(tag) && m.tags.contains(tag));
            // Prefer a change of both subject and framing. A confirmed
            // drop may reprise a subject after an intervening shot.
            let repeat = if !topic.is_empty() && topic == self.motifs[0] {
                SAME_SUBJECT
            } else {
                let reprise = !topic.is_empty() && topic == self.motifs[1] && !special;
                2 * u8::from(shared) + u8::from(reprise)
            };
            choices.push(Candidate {
                index: i,
                repeat,
                distance: m.rated.then_some(dist),
                uses: bag.get(id).copied().unwrap_or_default(),
                score: preference + 2 * u8::from(special),
                reserved: assigned,
                special,
                motion,
                seconds: self.seconds.get(id).copied().unwrap_or_default(),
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
        // A dark, slow, unrated shot can otherwise win a hot cut solely
        // because its subject contrasts. Keep it eligible for tiny pools.
        if mood == Mood::Hot && choices.iter().any(|c| c.motion >= 3) {
            choices.retain(|c| c.motion >= 3 || c.distance.is_some() || c.special);
        }
        let Some(round) = choices.iter().map(|c| c.uses.0).min() else {
            return;
        };
        // If the last few members of this round all repeat the same
        // subject, interleave a different one at most one round ahead.
        // The skipped shot still has first claim on the next cut. Keep
        // assigned landings in their own round and out of this exception.
        let assigned = choices.iter().any(|c| c.reserved && c.uses.0 == round);
        let contrasting = choices.iter()
            .filter(|c| c.repeat < SAME_SUBJECT && !c.reserved)
            .map(|c| c.uses.0)
            .min();
        let round = if !assigned && let Some(next) = contrasting
            && next <= round.saturating_add(1)
        {
            choices.retain(|c| c.repeat < SAME_SUBJECT && !c.reserved);
            next
        } else {
            round
        };
        choices.retain(|c| c.uses.0 == round);
        // A DJ-assigned drop Look wins ties in the current round. It
        // cannot bypass the pool, musical fit, history or usage count.
        if choices.iter().any(|c| c.reserved) {
            choices.retain(|c| c.reserved);
        }
        // Prefer fresh subjects across Style switches. Reopen the least
        // exposed half on repeat rounds, using recency to break ties.
        if choices.iter().any(|c| c.seconds == 0.) {
            choices.retain(|c| c.seconds == 0.);
        } else if round > 0 {
            choices.sort_by(|a, b| {
                a.seconds
                    .total_cmp(&b.seconds)
                    .then(a.uses.1.cmp(&b.uses.1))
            });
            choices.truncate(choices.len().div_ceil(2).max(3));
        }
        // Vary the subject within the fair, musically suitable shortlist.
        // Prefer a return after a gap to an immediate repeat. Never veto
        // the whole pool, even when every usable scene is a laser rig.
        let best_repeat = choices.iter().map(|c| c.repeat).min().unwrap_or_default();
        choices.retain(|c| c.repeat == best_repeat);
        // Variety only breaks ties after all repeat and availability rules.
        let variety = crate::desk::mix(s).variety;
        if variety < 0.4 {
            let fav = |c: &Candidate| s.favourite_scenes.iter().any(|n| n == name(c.index));
            if choices.iter().any(fav) {
                choices.retain(fav);
            }
        } else if variety > 0.6 && choices.len() > 2 {
            choices.sort_by(|a, b| a.seconds.total_cmp(&b.seconds));
            let threshold = choices[(choices.len() - 1) / 2].seconds;
            choices.retain(|c| c.seconds <= threshold);
        }
        if self.contrast && choices.len()>1 {
            let from_colour=crate::desk::studio::colours(&from.colour)&63;
            let penalty=|c:&Candidate|{
                let id=name(c.index);
                let m=ai::scene_meta(id);
                let same_colour=from_colour & crate::desk::studio::colours(&m.colour)!=0;
                let same_camera=m.flight && from.flight;
                let same_motion=m.motion.is_some() && m.motion==from.motion;
                let same_frame=["geometric","organic","space","abstract"].iter().any(|tag|m.tags.contains(tag)&&from.tags.contains(tag));
                3*u8::from(same_camera)+2*u8::from(same_colour)+u8::from(same_motion)+u8::from(same_frame)
            };
            if let Some(best)=choices.iter().map(penalty).min(){
                choices.retain(|c|penalty(c)==best);
            }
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
    fn steer_around_related_shots_without_blocking_small_pools_or_the_queue() {
        let names = ["laser_fan", "cdj_3d", "laser_show", "decks_3d", "cassini_drift"];
        let mut d = Director::new();
        let mut rot = Rotation::default();
        let mut s = Settings { mode: Mode::Auto, random_order: true, ..Default::default() };
        let f = Features { silent: false, calm: 0., energy: 0.4, ..Default::default() };
        d.scene = 0;
        rot.prepare(&mut d, |i| names[i], &[0, 1], &f, &s, true);
        d.scene = 1;
        for pool in [&[1, 2, 3, 4][..], &[1, 3, 4, 2], &[1, 4, 2, 3]] {
            rot.prepare(&mut d, |i| names[i], pool, &f, &s, true);
            assert_eq!(rot.motifs, ["booth", "beam"]);
            assert_eq!(d.next, Some(4));
        }
        rot.prepare(&mut d, |i| names[i], &[1, 2, 3], &f, &s, true);
        assert_eq!(d.next, Some(2));
        rot.prepare(&mut d, |i| names[i], &[1, 3], &f, &s, true);
        assert_eq!(d.next, Some(3));
        d.queue_next(3);
        rot.prepare(&mut d, |i| names[i], &[1, 2, 3, 4], &f, &s, true);
        assert_eq!(d.next, Some(3));
        d.next_queued = false;
        s.random_order = false;
        rot.prepare(&mut d, |i| names[i], &[1, 3, 4], &f, &s, true);
        assert_eq!(d.next, Some(3));
        rot.prepare(&mut d, |i| names[i], &[1, 3, 4], &f, &s, false);
        assert_eq!(rot.motifs, ["", ""]);
    }

    #[test]
    fn contrasting_shot_can_only_borrow_one_round_and_never_displace_a_drop_look() {
        let names = ["cdj_3d", "decks_3d", "cassini_drift"];
        let s = Settings { mode: Mode::Auto, random_order: true, ..Default::default() };
        let f = Features { silent: false, calm: 0., energy: 0.4, ..Default::default() };
        for (uses, assigned, expected) in [(1, false, 2), (2, false, 1), (1, true, 1)] {
            let mut d = Director::new();
            let mut rot = Rotation::default();
            d.scene = 0;
            rot.bags.entry((s.style.clone(), false)).or_default()
                .insert(names[2].to_owned(), (uses, 0));
            if assigned {
                rot.reserved = Some(vec![names[1].into()]);
            }
            rot.prepare(&mut d, |i| names[i], &[0, 1, 2], &f, &s, true);
            assert_eq!(d.next, Some(expected));
        }
    }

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
    fn style_switch_prefers_a_fresh_subject_but_never_forces_a_slow_drop() {
        let names = ["aurora", "ring_runner", "decks_3d"];
        let mut d = Director::new();
        let mut rot = Rotation::default();
        let mut s = Settings {
            mode: Mode::Auto,
            random_order: true,
            ..Default::default()
        };
        let mut f = Features {
            silent: false,
            energy: 0.4,
            calm: 0.,
            ..Default::default()
        };
        rot.on_air(names[1], 24.);
        rot.prepare(&mut d, |i| names[i], &[0, 1, 2], &f, &s, true);
        assert_eq!(d.next, Some(2));
        s.style = Some("house_techno".into());
        f.energy = 0.9;
        rot.prepare(&mut d, |i| names[i], &[0, 1, 2], &f, &s, true);
        assert_eq!(d.next, Some(1));
        rot.prepare(&mut d, |i| names[i], &[0, 2], &f, &s, true);
        assert_eq!(d.next, Some(2));
    }

    #[test]
    fn reserved_look_cannot_restore_a_disabled_scene_or_displace_play_next() {
        use crate::{looks::SavedLook, variations::Role};
        let names = ["aurora", "ring_runner", "tunnel_3d"];
        let mut d = Director::new();
        let mut rot = Rotation::default();
        let s = Settings::default();
        let f = Features {
            energy: 0.9,
            calm: 0.,
            silent: false,
            ..Default::default()
        };
        let looks = [SavedLook {
            scene: Some("tunnel_3d".into()),
            controls: Some(Default::default()),
            variation: Some(Role::Drop),
            ..Default::default()
        }];
        rot.reserve_drop(&looks);
        rot.prepare(&mut d, |i| names[i], &[0, 1, 2], &f, &s, true);
        assert_eq!(d.next, Some(2));
        rot.reserve_drop(&looks);
        rot.prepare(&mut d, |i| names[i], &[0, 1], &f, &s, true);
        assert_eq!(d.next, Some(1));
        d.queue_next(1);
        rot.reserve_drop(&looks);
        rot.prepare(&mut d, |i| names[i], &[0, 1, 2], &f, &s, true);
        assert_eq!(d.next, Some(1));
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
    fn between_kicks_the_preview_holds_but_breakdowns_are_immediate() {
        let names = ["aurora", "ring_runner", "spectrum_3d", "tunnel_3d"];
        let mut d = Director::new();
        let mut r = Rotation::default();
        let s = Settings {
            mode: Mode::Auto,
            random_order: true,
            ..Default::default()
        };
        let mut f = Features {
            silent: false,
            calm: 0.,
            ..Default::default()
        };
        let mut first = None;
        for tick in 0..40 {
            f.beat_count = tick / 4;
            f.beat_phase = (tick % 4) as f32 / 4.;
            f.energy = if tick % 4 == 0 { 0.7 } else { 0.33 };
            r.prepare(&mut d, |i| names[i], &[0, 1, 2, 3], &f, &s, true);
            if tick == 0 {
                first = d.next;
            }
            assert_eq!(d.next, first);
            assert_eq!(r.reason, "driving");
        }
        f.beat_count += 1;
        r.prepare(&mut d, |i| names[i], &[0, 1, 2, 3], &f, &s, true);
        assert_eq!(r.reason, "shuffle");
        f.energy = 0.7;
        r.prepare(&mut d, |i| names[i], &[0, 1, 2, 3], &f, &s, true);
        assert_eq!(r.reason, "driving");
        f.calm = 0.8;
        r.prepare(&mut d, |i| names[i], &[0, 1, 2, 3], &f, &s, true);
        assert_eq!(r.reason, "breakdown");
    }

    #[test]
    fn scene_timing_keeps_grid_and_queue_and_never_rolls_at_colour_boundary() {
        let names = ["spectrum_3d", "aurora", "decks_3d"];
        let mut s = Settings {
            mode: Mode::Auto,
            random_order: true,
            phrase_bars: 4,
            ..Default::default()
        };
        s.scene_bars.insert(names[0].into(), 16);
        let pool = [0, 1, 2];
        let mut d = Director::new();
        let mut rot = Rotation::default();
        let f = Features {
            silent: false,
            bpm: 126.,
            energy: 0.4,
            calm: 0.,
            ..Default::default()
        };
        let mut next = None;
        for beat in 0..=16 {
            rot.prepare(&mut d, |i| names[i], &pool, &f, &s, true);
            if beat == 0 {
                next = d.next;
            }
            let ev = d.update(&f, beat as f64, 0.016, &pool, &s);
            assert_eq!(ev.colour_boundary, beat == 16);
            assert!(!ev.cut && !ev.phrase);
            assert_eq!(d.next, next);
        }
        assert_eq!(d.bars_progress(4), (5, 16));
        assert_eq!(rot.starts, 1);
        assert_eq!(rot.reason, "scene timing");
        d.queue_next(2);
        for beat in 17..=32 {
            rot.prepare(&mut d, |i| names[i], &pool, &f, &s, true);
            let ev = d.update(&f, beat as f64, 0.016, &pool, &s);
            assert_eq!(ev.cut, beat == 32);
            assert!(!ev.colour_boundary);
        }
        assert_eq!(d.scene, 2);
        assert_eq!(d.phrase_anchor(), 0.);
        assert_eq!(d.scene_bars, None);
    }

    #[test]
    fn timing_can_subdivide_a_style_without_changing_ordered_or_show_playback() {
        let names = ["aurora", "spectrum_3d"];
        let mut s = Settings {
            mode: Mode::Auto,
            random_order: true,
            phrase_bars: 16,
            ..Default::default()
        };
        s.scene_bars.insert(names[0].into(), 2);
        s.scene_bars.insert(names[1].into(), u32::MAX);
        let json = serde_json::to_string(&s).unwrap();
        let mut s: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(s.bars_for(names[1]), None);
        let f = Features {
            silent: false,
            calm: 0.,
            energy: 0.4,
            bpm: 126.,
            ..Default::default()
        };
        let mut d = Director::new();
        let mut rot = Rotation::default();
        for beat in 0..=8 {
            rot.prepare(&mut d, |i| names[i], &[0, 1], &f, &s, true);
            assert_eq!(d.scene_bars, Some(2));
            assert_eq!(d.update(&f, beat as f64, 0.016, &[0, 1], &s).cut, beat == 8);
        }
        assert_eq!(d.scene, 1);
        d.cut_to(0);
        for (live, random) in [(false, true), (true, false)] {
            s.random_order = random;
            rot.prepare(&mut d, |i| names[i], &[0, 1], &f, &s, live);
            assert_eq!(d.scene_bars, None);
        }
    }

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
