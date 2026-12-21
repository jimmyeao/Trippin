use super::*;
use crate::native3d::show::{self, MAX_INSTANCES};

#[test]
fn scenes_survive_cut_drop_and_clock_wrap() {
    let pal = Pal(vec![[0.6, 0.3, 0.2]; 8]);
    for name in [
        "leviathan_engine",
        "liquid_god",
        "reactor",
        "shard_storm",
        "infinity_cathedral",
        "chrome_serpent",
        "singularity",
        "neon_downpour",
        "solar_scarab",
        "night_watch",
        "aeolian_harp",
        "regal_steel",
        "pearl_chamber",
        "jet_intake",
        "needle_drop",
        "six_stroke",
        "arc_rails",
        "wide_open",
        "grand_fan",
        "panorama",
        "crystal_ballroom",
        "scissor_lasers",
        "summit_array",
        "endless_fold",
        "heart_of_fire",
        "trefoil_cable",
        "borrowed_time",
        "spine_garden",
        "gravity_well",
    ] {
        let mut show = show::by_name(name).unwrap();
        let meshes = show.build();
        assert!(
            meshes
                .iter()
                .all(|m| m.idx.iter().all(|i| (*i as usize) < m.verts.len()))
        );
        for aspect in [16. / 9., 9. / 16.] {
            let mut out = Frame {
                aspect,
                ..Default::default()
            };
            show.cut_in();
            for i in 0..20 {
                let beat = (4094. + i as f32 * 0.5) % 4096.;
                let k = if i % 2 == 1 { 1. } else { 0. };
                let mut rx = Rx::default();
                rx.beat_s = beat;
                rx.clk = beat;
                rx.clk_mh = beat;
                rx.clk_bass = beat;
                rx.kick = k;
                rx.kick_onset = k > 0.;
                rx.tension = if i < 4 { 1. } else { 0. };
                rx.impact = 1. - rx.tension;
                rx.spec = [k; 32];
                rx.bass_fast = k;
                out.begin();
                show.frame(&rx, &pal, 1. / 60., &mut out);
                assert!(
                    out.draws.len() > 1 && out.draws.len() <= MAX_INSTANCES,
                    "{name}"
                );
                assert!(
                    out.draws.iter().all(|d| d.mesh < meshes.len()
                        && d.xf.rows().iter().flatten().all(|x| x.is_finite())),
                    "{name}"
                );
                assert!(out.g.iter().flatten().all(|x| x.is_finite()));
                if i == 4 {
                    assert!(out.g[1][1] > 0. && out.g[1][1] < 0.3);
                }
                if i == 0 {
                    assert_eq!(out.g[6], [-1.; 4]);
                }
            }
        }
    }
}

#[test]
fn tracking_follows_the_long_axis_and_loops_without_a_cut() {
    for scene in [
        Scene::Scarab,
        Scene::Owl,
        Scene::Harp,
        Scene::Crown,
        Scene::Shell,
        Scene::Jet,
        Scene::Vinyl,
        Scene::Pistons,
        Scene::Rails,
        Scene::Iris,
        Scene::Fold,
        Scene::Heart,
        Scene::Cable,
        Scene::Time,
        Scene::Spines,
    ] {
        for aspect in [16. / 9., 9. / 16.] {
            let mut out = Frame {
                aspect,
                ..Default::default()
            };
            let cam = out.cam;
            let mut sample = |beat: f32| {
                out.cam = cam;
                let t = TAU * beat / 64.;
                scene.tracking(&mut out, t, 2. * t, 2. * t);
                out.g[7]
            };
            let start = sample(0.);
            let end = sample(4096.);
            let axis = usize::from(aspect < 1.);
            let mut lo = 0_f32;
            let mut hi = 0_f32;
            for i in 0..128 {
                let shift = sample(i as f32 * 0.5);
                assert!(shift[1 - axis].abs() < 0.1);
                lo = lo.min(shift[axis]);
                hi = hi.max(shift[axis]);
            }
            assert!(hi - lo > 0.39);
            assert!(start.iter().zip(end).all(|(a, b)| (a - b).abs() < 0.001));
        }
    }
}

#[test]
fn face_and_facets_have_consistent_normals() {
    let m = sculpture::face();
    assert!(m.outward_share() > 0.999);
    assert!(m.verts.iter().all(|v| len(v.n) > 0.99));
    assert!(sculpture::scale().outward_share() > 0.999);
    assert!(fields::shard().outward_share() > 0.999);
}
