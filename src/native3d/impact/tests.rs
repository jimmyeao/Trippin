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
        "panorama",
        "summit_array",
        "endless_fold",
        "heart_of_fire",
        "trefoil_cable",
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
fn downpour_splashes_between_beats_and_keeps_each_kick_at_its_contact_point() {
    let pal = Pal(vec![[0.6, 0.3, 0.2]; 8]);
    for aspect in [16. / 9., 9. / 16.] {
        let mut show = Scene::Rain.show();
        let mut out = Frame { aspect, ..Default::default() };
        let mut rx = Rx::default();
        let mut sides = [false; 2];
        for _ in 0..120 {
            out.begin();
            show.frame(&rx, &pal, 1. / 60., &mut out);
            let mut crowns = 0;
            for slot in 22..35 {
                let [x, z, age, size] = out.g[slot];
                if !(0.0..0.84).contains(&age) {
                    continue;
                }
                sides[usize::from(x > 0.)] = true;
                crowns += 1;
                let bead = out.draws.iter()
                    .find(|d| d.mesh == BEAD && d.p[1] == slot as f32).unwrap();
                let distance = (bead.xf.t[0] - x).hypot(bead.xf.t[2] - z);
                assert!(distance <= size * (0.081 + age * 1.69 / 0.84));
            }
            assert!(crowns >= 2);
        }
        assert_eq!(sides, [true, true]);
        rx.kick_onset = true;
        out.begin();
        show.frame(&rx, &pal, 0.1, &mut out);
        let first = out.g[18];
        rx.clk_bass = 12.;
        out.begin();
        show.frame(&rx, &pal, 0.1, &mut out);
        assert!(out.g[18][0] * first[0] < 0.);
        assert_eq!(out.g[19][..2], first[..2]);
        assert!(out.g[19][2] > first[2]);
        show.cut_in();
        rx.kick_onset = false;
        out.begin();
        show.frame(&rx, &pal, 0.1, &mut out);
        assert!(out.g[18..22].iter().all(|hit| hit[3] == 0.));
    }
}

#[test]
fn tracking_follows_the_long_axis_and_loops_without_a_cut() {
    for scene in [Scene::Fold, Scene::Heart, Scene::Cable, Scene::Spines] {
        for aspect in [16. / 9., 9. / 16.] {
            let mut out = Frame {
                aspect,
                ..Default::default()
            };
            let cam = out.cam;
            let mut sample = |beat: f32| {
                out.cam = cam;
                let t = TAU * beat / 64.;
                scene.tracking(&mut out, 2. * t, 2. * t);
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
