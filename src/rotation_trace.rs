//! Deterministic half-hour soak of the real director and live picker.
//! Run with cargo test --release half_hour -- --nocapture.
use super::*;
use crate::{ai, config::Fx, rotation::Rotation, styles};

#[test]
fn half_hour() {
    replay(20261231);
}

#[test]
#[ignore = "Longer rotation comparison across 16 seeds"]
fn half_hour_sweep() {
    for i in 0..16 {
        replay(20261231 + 2 * i);
    }
}

#[test]
#[ignore = "Half hour per mixer preset with rising energy and composition contrast"]
fn studio_profile_sweep() {
    for (title,mix) in crate::desk::performance::PRESETS {
        eprintln!("profile={title}");
        run(20261231,Some(mix));
    }
}

fn replay(seed:u64) {
    run(seed,None);
}

fn run(seed: u64, profile:Option<crate::desk::Mix>) {
    let names: Vec<_> = include_str!("../docs/design/playback-sample.tsv")
        .lines()
        .skip(1)
        .map(|line| line.split_once('\t').unwrap().0)
        .collect();
    let find = |name: &str| names.iter().position(|&n| n == name).unwrap();
    let mut d = Director::new();
    d.rng = seed;
    d.scene = find("laser_fan");
    let mut rotation = Rotation::default();
    let mut settings = Settings {
        mode: Mode::Auto,
        cut_on_drops: true,
        random_order: true,
        fx_auto: true,
        ..Default::default()
    };
    let base_bars=settings.phrase_bars;
    let all: Vec<_> = (0..names.len()).collect();
    let mut pool = vec![];
    let mut last_key = None;
    let mut starts = 1;
    let mut last = std::collections::HashMap::from([(d.scene, 0)]);
    let mut adjacent = 0;
    let mut consecutive = 0;
    let mut returns = 0;
    let mut previous = "";
    let mut drops = 0;
    let mut specials = 0;
    let mut missed = 0;
    let mut wrong = 0;
    let mut distances = vec![];
    let mut fx = Fx::Off;
    let mut visible = 0;
    let mut older = None;
    let mut triples = 0;
    let mut distortions = 0;
    let mut baseline = Fx::Off;
    let mut prior_streak = 0;
    let mut prior_triples = 0;
    let mut prior_distortions = 0;
    let mut queued = None;
    let mut overrides = 0;
    let mut before_finale = 0;
    let mut duration = vec![0u32; names.len()];
    let mut f = Features {
        bpm: 126.,
        silent: false,
        ..Default::default()
    };
    for tick in 0..1800 * 60 {
        let pos = tick as f64 * 126.0 / 3600.0;
        f.beat_count = pos.floor() as u64;
        f.beat_phase = pos.fract() as f32;
        let bar = (pos / 4.0) as usize;
        let section = bar % 96;
        let calm = (32..48).contains(&section) || (52..55).contains(&section);
        if profile.is_some(){
            f.build=if (26..31).contains(&section) {0.35} else {0.};
        }
        f.calm = if calm { 1. } else { 0. };
        f.groove = 1.0 - f.calm;
        f.energy = if calm {
            0.17
        } else if (48..80).contains(&section) {
            0.86
        } else {
            0.48
        };
        if tick == 60 * 60 {
            let id = find("stage_rig");
            queued = Some(id);
            d.queue_next(id);
        }
        // Recompute on a change of eligibility, as in the live render loop.
        let key = (
            bar,
            tick >= 900 * 60,
            tick >= 1740 * 60,
            d.scene,
            d.next_queued,
        );
        if last_key != Some(key) {
            last_key = Some(key);
            settings.style = Some(if tick < 900 * 60 { "dance" } else { "party" }.into());
            if profile.is_some(){settings.phrase_bars=base_bars;}
            styles::overlay(&mut settings, styles::catalog());
            if let Some(mix)=profile{
                *crate::desk::mix_mut(&mut settings)=mix;
                settings.desk.studio.anticipate=true;
                settings.desk.studio.contrast=true;
                mix.apply(&mut settings);
            }
            pool = if tick >= 1740 * 60 {
                vec![find("laser_show"), find("ring_runner")]
            } else {
                crate::director_scenes(&|i| names[i].into(), &settings, &all, calm, &d)
            };
        }
        let before = d.scene;
        if settings.auto_variations
            && settings.cut_on_drops
            && d.confirmed_drop(&f, pos)
            && d.landing(&f)
            && !d.next_queued
        {
            rotation.reserve_drop(&[]);
        }
        rotation.prepare(&mut d, |i| names[i], &pool, &f, &settings, true);
        let ev = d.update(&f, pos, 1. / 60., &pool, &settings);
        if d.next.is_none() && pool.len() > 1 {
            rotation.prepare(&mut d, |i| names[i], &pool, &f, &settings, true);
        }
        if ev.drop {
            drops += 1;
            if ev.cut && crate::variations::has_drop(names[d.scene]) {
                specials += 1;
            }
            if !ev.cut {
                missed += 1;
            }
            let meta = ai::scene_meta(names[d.scene]);
            if meta.rated && meta.energy < 0.53 {
                wrong += 1;
            }
        }
        // Play Next can deliberately retrigger the current shot. Verify
        // the exact cut, even if its subject and scene index stay the same.
        if ev.cut && let Some(n) = queued.take() {
            assert_eq!(n, d.scene);
            assert!(!d.next_queued);
            overrides += 1;
        }
        if d.scene != before {
            let from = ai::scene_meta(names[before]);
            let to = ai::scene_meta(names[d.scene]);
            let leaving = crate::rotation::motif(names[before], &from);
            let arriving = crate::rotation::motif(names[d.scene], &to);
            if !arriving.is_empty() {
                if arriving == leaving {
                    consecutive += 1;
                } else if arriving == previous {
                    returns += 1;
                }
            }
            previous = leaving;
            if ["stage", "flight", "analyser", "character"]
                .iter()
                .any(|tag| from.tags.contains(tag) && to.tags.contains(tag))
            {
                adjacent += 1;
            }
            if let Some(prev) = last.insert(d.scene, starts) {
                distances.push(starts - prev);
            }
            starts += 1;
            // Give both samplers the very same draw and destination.
            let draw = d.rand();
            baseline = Fx::random(draw, baseline, &settings.fx_auto_skip, to.clean);
            if baseline.distorts() {
                prior_distortions += 1;
                prior_streak += 1;
                if prior_streak >= 3 {
                    prior_triples += 1;
                }
            } else {
                prior_streak = 0;
            }
            let next = Fx::pick(
                draw,
                fx,
                &settings.fx_auto_skip,
                to.clean,
                older,
                ev.drop && crate::variations::has_drop(names[d.scene]),
            );
            if next.distorts() {
                distortions += 1;
                if fx.distorts() && older.is_some_and(Fx::distorts) {
                    triples += 1;
                }
            }
            older = Some(fx);
            fx = next;
            assert_eq!(fx, fx.effective(to.clean));
            if fx.effective(to.clean) != Fx::Off {
                visible += 1;
            }
        }
        if tick == 1740 * 60 {
            before_finale = duration.iter().max().unwrap() / 60;
        }
        rotation.on_air(names[d.scene], 1. / 60.);
        duration[d.scene] += 1;
    }
    distances.sort_unstable();
    let median = distances[distances.len() / 2];
    let longest = duration.iter().max().unwrap() / 60;
    eprintln!(
        "seed={seed} peak_before_finale={before_finale} starts={starts} distinct={} adjacent={adjacent} consecutive={consecutive} returns={returns} median_repeat={median} max_total_seconds={longest} drops={drops} drop_variations={specials} missed={missed} low_energy={wrong} overrides={overrides} visible_fx={visible} distortions={distortions} triples={triples} prior_distortions={prior_distortions} prior_triples={prior_triples}",
        last.len()
    );
    assert_eq!(overrides, 1);
    assert!(drops >= 18);
    assert_eq!(missed, 0);
    assert_eq!(wrong, 0);
    assert_eq!(triples, 0);
}
