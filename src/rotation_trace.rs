//! Deterministic half-hour soak of the real director and live picker.
//! Run with cargo test --release half_hour -- --nocapture.
use super::*;
use crate::{ai, config::Fx, rotation::Rotation, styles};

#[test]
fn half_hour() {
    let names: Vec<_> = include_str!("../docs/design/playback-sample.tsv")
        .lines()
        .skip(1)
        .map(|line| line.split_once('\t').unwrap().0)
        .collect();
    let find = |name: &str| names.iter().position(|&n| n == name).unwrap();
    let mut d = Director::new();
    d.rng = 20261231;
    d.scene = find("laser_fan");
    let mut rotation = Rotation::default();
    let mut settings = Settings {
        mode: Mode::Auto,
        cut_on_drops: true,
        random_order: true,
        fx_auto: true,
        ..Default::default()
    };
    let all: Vec<_> = (0..names.len()).collect();
    let mut pool = vec![];
    let mut last_key = None;
    let mut starts = 1;
    let mut last = std::collections::HashMap::from([(d.scene, 0)]);
    let mut adjacent = 0;
    let mut drops = 0;
    let mut missed = 0;
    let mut wrong = 0;
    let mut distances = vec![];
    let mut fx = Fx::Off;
    let mut visible = 0;
    let mut queued = None;
    let mut overrides = 0;
    let mut duration = vec![0u32; names.len()];
    let mut f = Features {
        bpm: 126.,
        silent: false,
        ..Default::default()
    };
    for tick in 0..1800 * 60 {
        let pos = tick as f64 * 126.0 / 3600.0;
        let bar = (pos / 4.0) as usize;
        let section = bar % 96;
        let calm = (32..48).contains(&section) || (52..55).contains(&section);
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
            styles::overlay(&mut settings, styles::catalog());
            pool = if tick >= 1740 * 60 {
                vec![find("laser_show"), find("ring_runner")]
            } else {
                crate::director_scenes(&|i| names[i].into(), &settings, &all, calm, &d)
            };
        }
        let before = d.scene;
        rotation.prepare(&mut d, |i| names[i], &pool, &f, &settings, true);
        let ev = d.update(&f, pos, 1. / 60., &pool, &settings);
        if d.next.is_none() && pool.len() > 1 {
            rotation.prepare(&mut d, |i| names[i], &pool, &f, &settings, true);
        }
        if ev.drop {
            drops += 1;
            if !ev.cut {
                missed += 1;
            }
            let meta = ai::scene_meta(names[d.scene]);
            if meta.rated && meta.energy < 0.53 {
                wrong += 1;
            }
        }
        if d.scene != before {
            if let Some(n) = queued.take() {
                assert_eq!(n, d.scene);
                overrides += 1;
            }
            let from = ai::scene_meta(names[before]);
            let to = ai::scene_meta(names[d.scene]);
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
            fx = Fx::random(d.rand(), fx, &settings.fx_auto_skip, to.clean);
            assert_eq!(fx, fx.effective(to.clean));
            if fx.effective(to.clean) != Fx::Off {
                visible += 1;
            }
        }
        duration[d.scene] += 1;
    }
    distances.sort_unstable();
    let median = distances[distances.len() / 2];
    let longest = duration.iter().max().unwrap() / 60;
    eprintln!(
        "starts={starts} distinct={} adjacent={adjacent} median_repeat={median} max_total_seconds={longest} drops={drops} missed={missed} low_energy={wrong} overrides={overrides} visible_fx={visible}",
        last.len()
    );
    assert_eq!(overrides, 1);
    assert!(drops >= 18);
    assert_eq!(missed, 0);
    assert_eq!(wrong, 0);
}
