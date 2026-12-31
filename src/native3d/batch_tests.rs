//! CPU-side checks of the geometry sent to the renderer. Exercise a cut
//! into every shot as well as a beat wrap with the show already on air.

use super::mesh::{len, sub};
use super::rx::Rx;
use super::show::{self, Frame, Geometry, Pal};

#[test]
fn chrome_shots_clear_the_foreground_at_minimum_camera_distance() {
    let mut rx = Rx::default();
    let pal = Pal(vec![[1.; 3]; 8]);
    for name in ["chrome_helix", "chains", "gallery_cube"] {
        let mut show = show::by_name(name).unwrap();
        let meshes = show.build();
        show.set_params(&[1., 1., 1., 0.5]);
        let mut f = Frame::default();
        for shot in 0..3 {
            show.cut_in();
            f.begin();
            rx.beat_s = 32. * shot as f32;
            rx.kick = 1.;
            show.frame(&rx, &pal, 1. / 60., &mut f);
            assert!(f.draws.iter().all(|d| d.mesh < meshes.len()));
            let [_, y, z] = f.cam.pos;
            match name {
                "chrome_helix" => assert!(y > 4.6 && y > f.cam.look[1]),
                "chains" => assert!(z <= -3.6),
                _ => assert!(z <= 0.65),
            }
        }
    }
}

#[test]
fn first_rising_frame_reaches_all_three_kick_paths() {
    use super::rx::{Drops, Feed, SpecPeak};
    use crate::render::Uniforms;
    let pal = Pal(vec![[1.; 3]; 8]);
    let dt = 1. / 60.;
    for name in ["fluid", "lasers", "leviathan"] {
        let mut show = show::by_name(name).unwrap();
        show.cut_in();
        let mut f = Frame::default();
        let (mut rx, mut drops, mut peak) = (Rx::default(), Drops::default(), SpecPeak::default());
        // The second hit comes over a non-zero floor. Exercise the
        // analyser uniform path rather than setting the Rx flags by hand.
        for i in 0..60 {
            let beat = 2. + i as f32 / 30.;
            let hit = match i % 30 {
                0 => 0.48,
                1 => 0.68,
                _ => 0.32,
            };
            let u = Uniforms {
                dt,
                beat,
                bpm: 120.,
                bar_phase: beat * 0.25,
                hits4: [hit, 0., 0., 0.],
                ..Default::default()
            };
            let feed = Feed::from_uniforms(&u, 1., 1.);
            drops.tick(&feed, dt);
            peak.tick(&feed, dt);
            rx.tick(&feed, &drops, &peak, dt);
            f.begin();
            show.frame(&rx, &pal, dt, &mut f);
            assert_eq!(rx.kick_onset, i % 30 == 0);
            if name == "fluid" {
                // The kick is the jet's push (no tank-wide turn: it swirled
                // the paint into one disc).
                assert_eq!(f.g[12][0].hypot(f.g[12][1]) > 0., rx.kick_onset);
                assert_eq!(f.g[19][0].hypot(f.g[19][1]) > 0., rx.kick_onset);
                if rx.kick_onset {
                    assert_eq!(&f.g[7][..2], &f.g[4][..2]);
                    assert_eq!(&f.g[18][..2], &f.g[5][..2]);
                    assert!(f.g[2][1] > 0.5);
                }
            } else {
                let stroke = if name == "lasers" {
                    // Outermost ray on the open fan. Read its actual
                    // direction, the same one the volume and sheets use.
                    let [x, _, z, _] = f.g[45];
                    (x.atan2(-z) / 0.6 - 1.) * 4.
                } else {
                    f.g[22][2]
                };
                match i % 30 {
                    0 => assert!(stroke > 0.7, "{name} missed onset"),
                    1 => assert!(stroke > 0.95, "{name} late peak"),
                    18 => assert!(stroke < 0.08, "{name} held too long"),
                    _ => {}
                }
            }
        }
    }
}

#[test]
fn fluid_kicks_push_once_but_deposit_dye_over_time() {
    let mut show = show::by_name("fluid").unwrap();
    let mut rx = Rx::default();
    let mut f = Frame::default();
    let pal = Pal(vec![[1.; 3]; 8]);
    rx.kick_onset = true;
    rx.clk = 4095.99;
    show.frame(&rx, &pal, 1. / 60., &mut f);
    assert!(f.g[12][0].hypot(f.g[12][1]) > 2.5);
    assert_eq!(f.g[12][2], 0.);
    assert!(f.g[7][2] < 0.09 && f.g[7][3] < 0.04);
    assert!(f.g[0][2] > (-1.0_f32 / (60. * 1.6)).exp());
    let first = f.g[12];
    let dye = f.g[14][3];
    let ink = f.g[17][3];
    let jet = f.g[4];
    rx.kick_onset = false;
    rx.clk = 0.02;
    show.frame(&rx, &pal, 1. / 60., &mut f);
    assert_eq!(f.g[12], [0.; 4]);
    assert!(f.g[17][3] > 0. && f.g[17][3] < 0.8 * ink);
    assert!((jet[0] - f.g[4][0]).abs() < 0.01);
    rx.kick_onset = true;
    rx.bass_fast = 1.;
    rx.mid_fast = 1.;
    show.frame(&rx, &pal, 1. / 60., &mut f);
    assert!(f.g[12][0].hypot(f.g[12][1]) > first[0].hypot(first[1]) * 2.);
    assert!(f.g[14][3] > dye);
}

#[test]
fn marble_inherits_unspent_area_and_keeps_the_canvas() {
    let mut show = show::by_name("marble").unwrap();
    let mut rx = Rx::default();
    let mut f = Frame::default();
    let pal = Pal(vec![[1.; 3]; 8]);
    rx.kick_onset = true;
    show.frame(&rx, &pal, 1. / 60., &mut f);
    let area = f.g[8][2];
    assert_eq!(f.g[0][2], 1.);
    rx.beat_s = 1.;
    show.frame(&rx, &pal, 1. / 60., &mut f);
    assert_eq!(f.g[0][2], 0.);
    assert_eq!(f.g[0][3], 1.);
    assert!(f.g[8][2] > area && f.g[2][2] > 0.);
    rx.dropped = true;
    show.frame(&rx, &pal, 1. / 60., &mut f);
    assert_eq!(f.g[0][3], 4.);
}

#[test]
fn kaleido_folds_the_same_chamber_over_a_beat() {
    let mut show = show::by_name("kaleido").unwrap();
    let mut rx = Rx::default();
    let mut f = Frame::default();
    let pal = Pal(vec![[1.; 3]; 8]);
    for (beat, mode) in [(31.99, 0.), (32., 0.), (32.5, 0.5), (33., 1.)] {
        rx.beat_s = beat;
        show.frame(&rx, &pal, 1. / 60., &mut f);
        assert_eq!(f.g[0][2], mode);
        let mut ids = f.g[4..114].iter().map(|g| g[3] as usize).collect::<Vec<_>>();
        ids.sort_unstable();
        assert_eq!(ids, (0..110).collect::<Vec<_>>());
    }
}

#[test]
fn lasers_keep_the_truss_fixed_and_morph_the_cone_from_the_audience() {
    let mut show = show::by_name("lasers").unwrap();
    let mut rx = Rx::default();
    let mut f = Frame::default();
    let pal = Pal(vec![[1.; 3]; 8]);
    let mut rig = None;
    for beat in [15.99, 16., 16.5, 17., 32., 48., 64., 80., 96., 112., 128., 144.] {
        f.begin();
        rx.beat_s = beat;
        rx.bass_fast = 1.;
        show.frame(&rx, &pal, 1. / 60., &mut f);
        let fixed = f.draws.iter().map(|d| d.xf).collect::<Vec<_>>();
        assert_eq!(&fixed, &*rig.get_or_insert_with(|| fixed.clone()));
        assert!(f.cam.pos[2] <= -10. && f.cam.look[2] > f.cam.pos[2]);
        if beat == 16.5 {
            assert_eq!(f.g[1][2], 0.5);
        }
        for &[x, y, z, w] in &f.g[32..116] {
            assert!((len([x, y, z]) - 1.).abs() < 1e-4 && w > 0.);
        }
    }
}

#[test]
fn laser_kick_widens_the_fan_and_steps_the_sheet_in_eighty_ms() {
    let mut show = show::by_name("lasers").unwrap();
    let mut rx = Rx::default();
    let mut f = Frame::default();
    let pal = Pal(vec![[1.; 3]; 8]);
    // Freeze both clocks on the open fan and isolate the two controls.
    rx.beat_s = 2.;
    let mut sample = |kick, onset| {
        f.begin();
        rx.kick = kick;
        rx.kick_onset = onset;
        show.frame(&rx, &pal, 0.04, &mut f);
        let [x, y, z, _] = f.g[45];
        let [lx, ly, lz, _] = f.g[32];
        // The mean slope tracks the scanner, the difference tracks
        // the hinge. Measure both on the rays sent to the GPU.
        let left = ly / lx.hypot(lz);
        let right = y / x.hypot(z);
        [x.atan2(-z), 0.5 * (left + right), right - left]
    };
    let rest = sample(0., false);
    let mid = sample(1., true);
    let end = sample(1., false);
    assert!((end[0] / rest[0] - 1.25).abs() < 1e-4);
    assert!(rest[2].abs() < 1e-4 && (end[2] - 0.32).abs() < 1e-4);
    assert!(end[1] > rest[1] + 0.02);
    assert!((mid[1] - 0.5 * (rest[1] + end[1])).abs() < 1e-4);
    assert_eq!(sample(1., false), end);
    for _ in 0..5 {
        sample(0., false);
    }
    let released = sample(0., false);
    assert!((released[0] / rest[0] - 1.).abs() < 0.015);
}

#[test]
fn eased_kick_alone_moves_every_laser_formation() {
    let mut show = show::by_name("lasers").unwrap();
    let mut rx = Rx::default();
    let mut f = Frame::default();
    let pal = Pal(vec![[1.; 3]; 8]);
    for block in 0..10 {
        rx.beat_s = 16. * block as f32 + 2.;
        let mut sample = |kick| {
            f.begin();
            rx.kick = kick;
            show.frame(&rx, &pal, 1. / 60., &mut f);
            let [x, y, z, _] = f.g[45];
            ([x, y, z], f.g[2][2])
        };
        let (rest, spread) = sample(0.);
        let (open, wide) = sample(1.);
        assert!((wide / spread - 1.25).abs() < 1e-4);
        assert!(len(sub(open, rest)) > 0.02, "stationary beam in block {block}");
    }
}

#[test]
fn colossus_skin_and_city_clear_the_closest_camera() {
    let mut show = show::by_name("colossus").unwrap();
    let meshes = show.build();
    assert_eq!(meshes[0].verts.len(), 18364);
    assert!(meshes[0].outward_share() > 0.99 && meshes[2].outward_share() > 0.99);
    show.set_params(&[2., 2., 2., 3., 0.4, 0.5]);
    let mut rx = Rx::default();
    let mut f = Frame::default();
    let pal = Pal(vec![[1.; 3]; 8]);
    for beat in [4095.98, 0., 0.5, 1.] {
        f.begin();
        rx.kick = 1.;
        rx.beat_s = beat;
        show.frame(&rx, &pal, 1. / 60., &mut f);
        assert!(f.draws.len() > 1024 && f.draws.len() < show::MAX_INSTANCES);
        assert!(f.floor.is_some() && f.beams.len() == 10);
        assert!(f.cam.pos[2] > 10.);
        assert!(f.draws.iter().all(|d| len(sub(f.cam.pos, d.xf.t)) > 10.));
        assert!(f.g[21..54].iter().flatten().all(|x| x.is_finite()));
    }
}

#[test]
fn leviathan_fits_the_side_view_without_zooming_on_the_hit() {
    let pal = Pal(vec![[1.; 3]; 8]);
    let mut scene = show::by_name("leviathan").unwrap();
    let mut rx = Rx::default();
    let mut f = Frame::default();
    scene.frame(&rx, &pal, 1. / 60., &mut f);
    let cam = f.cam;
    let vp = super::pass::view_proj(cam.pos, cam.look, cam.fov, f.aspect);
    let projected = |[x, y, z, _]: [f32; 4]| {
        let clip = |i: usize| x * vp[0][i] + y * vp[1][i] + z * vp[2][i] + vp[3][i];
        clip(0) / clip(3)
    };
    let width = (projected(f.g[32]) - projected(f.g[127])).abs() * 0.5;
    assert!((0.40..0.50).contains(&width), "width {width}");
    rx.kick_onset = true;
    scene.frame(&rx, &pal, 1. / 60., &mut f);
    assert!((cam.fov - f.cam.fov).abs() < 0.02);
    assert!(f.g[22][2] > 0.7);
}

#[test]
fn leviathan_pulse_travels_and_the_eye_clears_every_rib() {
    let mut show = show::by_name("leviathan").unwrap();
    show.set_params(&[2., 3., 2., 1., 1., 0.15, 0.5]);
    let mut rx = Rx::default();
    let mut f = Frame::default();
    let pal = Pal(vec![[1.; 3]; 8]);
    for i in 0..120 {
        if i == 0 || i == 90 {
            show.cut_in();
        }
        rx.beat_s = (4095. + i as f32 / 30.).rem_euclid(4096.);
        rx.clk = i as f32 / 30.;
        rx.kick = if i < 5 { 1. } else { 0. };
        rx.bass_fast = if i < 5 { 1. } else { 0. };
        show.frame(&rx, &pal, 1. / 60., &mut f);
        if i == 0 || i == 30 {
            assert_eq!(f.g[0][2], 0.);
            assert_eq!(f.g[22][2], 2. * rx.kick);
            assert_eq!(f.g[0][3] > 2., i == 0);
        }
        for (j, &[x, y, z, _]) in f.g[32..].iter().enumerate() {
            assert!(len(sub(f.cam.pos, [x, y, z])) > if j < 55 { 25.9 } else { 7.9 });
        }
        if i == 46 {
            assert!(f.g[127][3] > 1. && f.g[32][3] == 0.);
        }
    }
}

#[test]
fn robot_stages_keep_their_geometry_and_clearance_on_cut_and_wrap() {
    let pal = Pal(vec![[1.; 3]; 8]);
    for (id, beams) in
        [("djbot", 20), ("robot_club", 20), ("dj_battle", 16), ("assembly", 12), ("robot_rave", 17), ("robot_band", 12)]
    {
        let mut show = show::by_name(id).unwrap();
        let meshes = show.build();
        let mut rx = Rx::default();
        let mut f = Frame::default();
        let mut count = None;
        assert!(show.geometry() == Geometry::Instanced);
        for (step, beat) in [4095.99, 0.02, 0.05, 16., 32., 48., 63.99].into_iter().enumerate() {
            if step == 0 || step == 3 {
                show.cut_in();
            }
            f.begin();
            rx.beat_s = beat;
            rx.clk = beat * 0.6;
            rx.tension = (step % 2) as f32;
            rx.kick = 1. - rx.tension;
            rx.bass_fast = rx.kick;
            rx.impact = rx.kick;
            show.frame(&rx, &pal, 1. / 60., &mut f);
            assert_eq!(f.beams.len(), beams);
            assert_eq!(f.g[1][3] > 0.5, id == "robot_band", "band lighting in {id}");
            assert_eq!(f.draws.len(), *count.get_or_insert(f.draws.len()));
            assert!(f.draws.len() < show::MAX_INSTANCES);
            assert!(f.floor.is_some());
            assert!(len(sub(f.cam.look, f.cam.pos)) > 5.);
            for d in &f.draws {
                assert!(d.mesh < meshes.len());
                assert!(d.xf.rows().into_iter().flatten().all(f32::is_finite));
                assert!(len(sub(d.xf.t, f.cam.pos)) > 4., "{id} at {beat}");
            }
            if id == "robot_club" {
                assert_eq!(f.draws.iter().filter(|d| d.p[0] == 16. && d.p[3] == 0.).count(), 117);
                let actors = f
                    .draws
                    .iter()
                    .filter(|d| d.p[0] == 16. && d.p[3] == 1.)
                    .map(|d| d.p[1].to_bits())
                    .collect::<std::collections::HashSet<_>>();
                assert_eq!(actors.len(), 45);
                let mut helmets = f.draws.iter().filter(|d| d.mesh >= meshes.len() - 4);
                assert_eq!(helmets.clone().count(), 45);
                assert!(helmets.all(|d| d.p[0] == 16. && d.e[0] > 0. && d.xf.t[2] - f.cam.pos[2] > 11.));
                assert!(f.draws.iter().any(|d| d.p[0] == 16. && d.p[3] == 1. && d.e[0] > 0.9));
                assert!(f.draws.iter().filter(|d| d.p[0] == 16.).all(|d| !d.add && d.xf.t[2] - f.cam.pos[2] > 6.));
            }
        }
    }
}

#[test]
fn rave_and_band_pose_to_the_beat_even_when_the_energy_clock_drifts() {
    let pal = Pal(vec![[1.; 3]; 8]);
    for id in ["robot_rave", "robot_band"] {
        let mut s = show::by_name(id).unwrap();
        s.build();
        let mut rx = Rx::default();
        let mut f = Frame::default();
        let mut pose = |beat, clk| {
            rx.beat_s = beat;
            rx.clk = clk;
            f.begin();
            s.frame(&rx, &pal, 1. / 60., &mut f);
            f.draws.iter().filter(|d| !d.add).map(|d| d.xf).collect::<Vec<_>>()
        };
        let down = pose(8., 1.);
        assert_eq!(pose(8., 2.), down);
        assert_ne!(pose(8.5, 2.), down);
    }
}

#[test]
fn clearing_discs_keep_their_counts_as_an_impulse_crosses_the_cut() {
    let pal = Pal(vec![[1.; 3]; 8]);
    for (name, count) in [("fireflies", 1200), ("winter", 9132)] {
        let mut s = show::by_name(name).unwrap();
        assert!(s.screens() == [show::Screen::Sky, show::Screen::Cutout]);
        assert_eq!(s.images().len(), 1);
        let mut rx = Rx::default();
        let mut f = Frame::default();
        for step in 0..3 {
            f.begin();
            if step != 1 {
                s.cut_in();
            }
            rx.beat_s = if step == 0 { 4095.99 } else { 0. };
            rx.kick_onset = step == 0;
            rx.calm = 0.;
            s.frame(&rx, &pal, 1. / 60., &mut f);
            assert_eq!(f.sprites, count);
            let impulse = if name == "winter" { f.g[20][3] } else { f.g[23][3] };
            assert_eq!(impulse > 0., step != 2);
            assert_eq!(f.cam.pos[2], -2.);
        }
    }
}

#[test]
fn bubbles_splay_and_rise_even_with_pops_off() {
    let pal = Pal(vec![[1.; 3]; 8]);
    let sample = |kick: bool, bass: f32| {
        let mut s = show::by_name("bubbles").unwrap();
        s.set_params(&[40., 1., 1., 0., 1., 1.]);
        let mut rx = Rx::default();
        rx.kick_onset = kick;
        rx.kick = if kick { 0.75 } else { 0. };
        rx.bass_fast = bass;
        let mut f = Frame::default();
        f.begin();
        s.frame(&rx, &pal, 0.05, &mut f);
        assert_eq!(f.fields[0].total, 0);
        f
    };
    let rest = sample(false, 0.);
    let hit = sample(true, 0.);
    let bass = sample(false, 1.);
    assert_eq!(hit.g[0][2], rest.g[0][2]);
    assert_eq!(hit.g[1][2], 0.10);
    for i in 32..72 {
        let [x, y, z, _] = rest.g[i];
        if x.abs() > 0.01 {
            assert!((hit.g[i][0] - x) * x > 0.);
        }
        assert!(hit.g[i][1] > y && bass.g[i][1] > y);
        assert_eq!(hit.g[i][2], z);
    }
}

#[test]
fn firefly_spring_returns_home_even_with_the_envelope_held_high() {
    let pal = Pal(vec![[1.; 3]; 8]);
    let mut s = show::by_name("fireflies").unwrap();
    let mut rx = Rx::default();
    let mut f = Frame::default();
    rx.kick = 0.8;
    for step in 0..60 {
        rx.kick_onset = step == 0;
        f.begin();
        s.frame(&rx, &pal, 1. / 60., &mut f);
        if step == 5 {
            assert!(f.g[28][0] > 0.15 && f.g[28][1] > 1.2);
        }
    }
    assert!(f.g[28][0].abs() < 0.001);
    let gain = f.g[0][3];
    s.cut_in();
    rx.kick = 0.;
    f.begin();
    s.frame(&rx, &pal, 1. / 60., &mut f);
    assert_eq!(f.g[28], [0., 1., 0., 0.]);
    assert_eq!(f.g[0][3], gain);
}

#[test]
fn winter_gust_coasts_to_rest_and_bass_changes_only_the_snowfall() {
    let pal = Pal(vec![[1.; 3]; 8]);
    let mut s = show::by_name("winter").unwrap();
    s.set_params(&[1., 0., 1., 1., 1., 1.]);
    let mut sample = |kick: bool, bass: f32| {
        s.cut_in();
        let mut rx = Rx::default();
        let mut f = Frame::default();
        rx.bass_fast = bass;
        for step in 0..60 {
            rx.clk = step as f32 / 30.;
            rx.kick_onset = kick && step == 0;
            f.begin();
            s.frame(&rx, &pal, 1. / 60., &mut f);
            if kick && step == 5 {
                assert!(f.g[1][1] > 0.2 && f.g[22][1] > 0.05);
            }
        }
        f
    };
    let gust = sample(true, 0.);
    let quiet = sample(false, 0.);
    let bass = sample(false, 1.);
    assert!((gust.g[1][1] - 0.6).abs() < 0.005 && gust.g[22][1].abs() < 0.01);
    assert_eq!(quiet.g[1][1], 0.);
    assert_eq!(gust.g[27], quiet.g[27]);
    assert_eq!(bass.g[27], quiet.g[27]);
    assert_eq!(bass.sprites, quiet.sprites);
    assert!(bass.g[22][2] > quiet.g[22][2] && bass.g[22][3] > quiet.g[22][3]);
}

#[test]
fn kicks_launch_a_pair_of_reflected_meteors_or_pop_one_visible_film() {
    let pal = Pal(vec![[1.; 3]; 8]);
    for (name, count) in [("meteors", 50), ("bubbles", 140)] {
        let mut s = show::by_name(name).unwrap();
        let mut rx = Rx::default();
        rx.calm = 0.;
        rx.kick = 1.;
        let mut f = Frame::default();
        for k in 0..3 {
            f.begin();
            rx.kick_onset = k == 0;
            rx.dropped = k == 2;
            s.frame(&rx, &pal, 1. / 60., &mut f);
            let field = &f.fields[0];
            assert_eq!(field.mirror.is_some(), name == "meteors");
            match k {
                0 => assert_eq!(field.total, count),
                1 => assert_eq!(field.total, 0),
                _ => assert!(field.total > count),
            }
            if name == "bubbles" {
                assert_eq!(f.sprites, 40);
                for b in &f.g[32..96] {
                    assert!(b[2] >= 3. && b[3] <= 0.29 * (b[2] + 4.));
                }
            }
        }
    }
}

#[test]
fn fire_walks_the_valves_without_moving_nozzles_or_pulsing_exposure() {
    let pal = Pal(vec![[1.; 3]; 8]);
    let mut s = show::by_name("fire").unwrap();
    let mut rx = Rx::default();
    rx.calm = 0.;
    rx.bass_fast = 0.8;
    let mut f = Frame::default();
    for (beat, expected) in [2, 2, 4, 8].into_iter().enumerate() {
        s.cut_in();
        rx.beat_s = beat as f32;
        let mut emitted = [0u32; 2];
        for frame in 0..60 {
            f.begin();
            rx.kick_onset = frame == 0;
            s.frame(&rx, &pal, 1. / 60., &mut f);
            assert_eq!(f.g[0][2], 0.65 * (0.8 + 0.45 * rx.lum));
            if frame == 6 {
                assert_eq!(f.g[4..12].iter().filter(|j| j[2] > 2.).count(), expected);
            }
            for (i, j) in f.g[4..12].iter().enumerate() {
                assert_eq!(j[0], -14. + 4. * i as f32);
                assert_eq!(j[1], 14.);
            }
            for i in 0..2 {
                emitted[i] += f.fields[i].total;
            }
        }
        assert!(emitted[0] > 0 && emitted[1] > 0);
        assert!(f.fields[0].mirror.is_some() && f.fields[1].smoke);
    }
}

#[test]
fn booth_shots_clear_the_controls_and_leave_the_printed_panels_fixed() {
    let pal = Pal(vec![[1.0; 3]; 8]);
    for (name, maps, plates, min_y) in [("groovebox", 1, 1, 1.15), ("decks", 9, 3, 1.62), ("cdj", 5, 3, 1.92)] {
        let mut show = show::by_name(name).unwrap();
        let meshes = show.build();
        assert!(show.geometry() == Geometry::Instanced);
        assert_eq!(show.images().len(), maps);
        assert_eq!(show.mesh_map_slots(), 9);
        for m in &meshes {
            assert!(m.idx.iter().all(|&k| (k as usize) < m.verts.len()));
            assert!(m.outward_share() > 0.99);
        }
        let defs = show.params();
        let mut knobs: Vec<_> = defs.iter().map(|p| match p.id.as_str() {
            "drift" => p.max,
            "zoom" => p.min,
            _ => p.default,
        }).collect();
        let detail = defs.iter().position(|p| p.id == "detail");
        assert_eq!(detail.is_some(), name != "groovebox");
        let mut f = Frame::default();
        let mut rx = Rx::default();
        let mut base = None;
        for bar in 0..128 {
            if let Some(i) = detail { knobs[i] = if bar >= 64 { 1.0 } else { 0.0 }; }
            show.set_params(&knobs);
            let bar = bar % 64;
            rx.beat_s = bar as f32 * 4.0;
            rx.bpm = if bar < 32 { 80.0 } else { 160.0 };
            rx.bass_fast = (bar % 2) as f32;
            rx.calm = (bar / 32) as f32;
            show.cut_in();
            f.begin();
            show.frame(&rx, &pal, 1.0 / 60.0, &mut f);
            assert!(f.cam.pos[1] >= min_y - 0.001 && len(sub(f.cam.look, f.cam.pos)) > 0.7, "{name} bar {bar}");
            assert!(f.draws.iter().all(|d| d.mesh < meshes.len() && !d.add));
            let bodies: Vec<_> =
                f.draws.iter().filter(|d| d.p[0] == 0.0 && matches!(d.p[3] as i32, 1 | 2)).map(|d| d.xf).collect();
            assert_eq!(bodies.len(), plates);
            let state = (bodies, f.draws.len());
            if let Some(original) = &base {
                assert_eq!(&state, original);
            } else {
                base = Some(state);
            }
        }
    }
}

#[test]
fn booth_displays_receive_live_bands_and_match_the_six_meter_windows() {
    let pal = Pal(vec![[1.; 3]; 8]);
    let mut rx = Rx::default();
    rx.spec = std::array::from_fn(|i| i as f32 / 31.);
    rx.beat_s = 8.;
    rx.kick = 0.7;
    for name in ["decks", "cdj"] {
        let mut s = show::by_name(name).unwrap();
        s.build();
        s.cut_in();
        let mut f = Frame::default();
        f.begin();
        s.frame(&rx, &pal, 1. / 60., &mut f);
        let meters: Vec<_> = f.draws.iter().filter(|d| d.p[0] == 4.).collect();
        assert_eq!(meters.len(), 6);
        for (idx, draw) in meters.iter().enumerate() {
            assert_eq!(draw.p[1], f.g[10 + idx / 4][idx % 4]);
            assert_eq!(draw.p[2], f.g[11][2]);
        }
        if name == "cdj" {
            for (i, bin) in rx.spec.iter().enumerate() {
                assert_eq!(*bin, f.g[2 + i / 4][i % 4]);
            }
            let playing = f.draws.iter().filter(|d| d.p[0] == 7. && d.e[1] > 0.5).count();
            assert_eq!(playing, 1);
        }
    }
}

#[test]
fn mixer_hits_move_the_meters_without_moving_the_shot() {
    let pal = Pal(vec![[1.0; 3]; 8]);
    for name in ["cdj", "decks"] {
        let mut s = show::by_name(name).unwrap();
        s.build();
        let mut f = Frame::default();
        let mut rx = Rx::default();
        for beat in [8.0, 68.0] { // wide and channel close-up
            rx.beat_s = beat;
            s.cut_in();
            let mut sample = |kick| {
                rx.kick = kick;
                f.begin();
                s.frame(&rx, &pal, 1.0 / 60.0, &mut f);
                let level = f.draws.iter().filter(|d| d.p[0] == 4.0).map(|d| d.p[1]).fold(0.0, f32::max);
                (f.cam.pos, f.cam.look, level)
            };
            let rest = sample(0.0);
            let hit = sample(1.0);
            assert_eq!((rest.0, rest.1), (hit.0, hit.1));
            assert!(hit.2 > rest.2 + 0.4, "{name} at {beat}");
        }
    }
}

#[test]
fn groovebox_keys_follow_the_selected_pattern_across_beat_wrap() {
    let mut s = show::by_name("groovebox").unwrap();
    s.build();
    let pal = Pal(vec![[1.0; 3]; 8]);
    let mut f = Frame::default();
    let mut rx = Rx::default();
    let mut key = |beat| {
        rx.beat_s = beat;
        f.begin();
        s.frame(&rx, &pal, 1.0 / 60.0, &mut f);
        f.draws.iter().find(|d| (d.xf.t[0] + 1.68).abs() < 0.001 && (d.xf.t[2] + 1.51).abs() < 0.001).unwrap().xf.t[1]
    };
    let pressed = key(0.05);
    let rest = key(0.30);
    assert!((rest - pressed - 0.035).abs() < 0.001);
    assert_eq!(key(16.05), rest); // Snare on two and four.
    key(2000.0);
    key(4000.0);
    key(4095.875);
    assert_eq!(key(0.05), rest); // Pattern 256 is the offbeat hat, not the kick.
}

#[test]
fn zero_pitch_strobe_holds_while_the_record_turns() {
    let mut s = show::by_name("decks").unwrap();
    s.build();
    let pal = Pal(vec![[1.0; 3]; 8]);
    let mut f = Frame::default();
    let mut rx = Rx::default();
    rx.bpm = 124.0;
    let mut frame = || {
        f.begin();
        s.frame(&rx, &pal, 1.0 / 60.0, &mut f);
        (f.draws.iter().find(|d| d.p[0] == 1.0).unwrap().xf, f.g[24][2], f.g[25][2])
    };
    let a = frame();
    let b = frame();
    assert_ne!(a.0, b.0);
    assert_eq!(a.1, b.1);
    assert_ne!(a.2, b.2);
}

#[test]
fn cdj_starts_in_phase_and_releases_the_loop_without_a_camera_cut() {
    let mut s = show::by_name("cdj").unwrap();
    s.build();
    let pal = Pal(vec![[1.0; 3]; 8]);
    let mut f = Frame::default();
    let mut rx = Rx::default();
    rx.bpm = 126.0;
    let mut frame = |beat, calm, drop| {
        rx.beat_s = beat;
        rx.calm = calm;
        rx.dropped = drop;
        f.begin();
        s.frame(&rx, &pal, 1.0 / 60.0, &mut f);
        let mut players = [[0.0; 3]; 2];
        for d in f.draws.iter().filter(|d| d.p[0] == 7.0) {
            players[d.p[2] as usize] = [d.p[3], d.e[0], d.e[1]];
        }
        (players, f.cam.look)
    };
    let (start, look) = frame(48.0, 1.0, false);
    for beat in 49..52 {
        frame(beat as f32, 1.0, false);
    }
    assert_eq!(start[0], [80.0, 1.0, 1.0]);
    assert_eq!(frame(52.0, 1.0, false).0[0], start[0]);
    let (release, still) = frame(52.25, 0.0, true);
    assert_eq!(release[0], [80.25, 0.0, 1.0]);
    assert_eq!(still, look);
    assert_eq!(frame(95.875, 0.0, false).0[1], [0.0; 3]);
    assert_eq!(frame(96.125, 0.0, false).0[1], [0.125, 0.0, 1.0]);
}

#[test]
fn screen_shows_keep_finite_poses_and_fixed_mesh_uploads() {
    let pal = Pal(vec![[0.9, 0.3, 0.1]; 8]);
    for (name, draws, beams, maps, vertices) in [
        ("tunnel", 0, 0, 0, 0),
        ("lava", 0, 0, 0, 0),
        ("chrome", 0, 0, 2, 0),
        ("ocean", 1, 4, 0, 0),
        ("synthwave", 1, 0, 1, 0),
        ("pendulum", 1, 6, 0, 3 * 260 * 8),
        ("jellyfish", 9, 0, 0, 72 * 24 * 6),
        ("tidal_cathedral", 25, 8, 1, 0),
    ] {
        let mut s = show::by_name(name).unwrap();
        let meshes = s.build();
        let mut f = Frame::default();
        let mut rx = Rx::default();
        rx.bpm = 144.0;
        rx.spec.fill(1.0);
        rx.bass_fast = 1.0;
        rx.mid_fast = 1.0;
        rx.high_fast = 1.0;
        assert!(s.screens().contains(&show::Screen::Sky));
        assert_eq!(s.images().len(), maps, "{name}");
        assert_eq!(s.geometry() == Geometry::Screen, meshes.is_empty());
        let defs = s.params();
        assert!(defs.iter().all(|d| d.id != "speed" && d.id != "react"));
        let knobs: Vec<_> = defs.iter().map(|d| if d.id == "zoom" { d.min } else { d.max }).collect();
        s.set_params(&knobs);
        s.cut_in();
        for step in 0..32 {
            rx.clk = (4095.5 + step as f32 * 0.04) % 4096.0;
            rx.cam_beat = rx.clk;
            rx.beat_s = rx.clk;
            rx.kick_onset = step % 8 == 0;
            rx.kick = (step % 8) as f32 / 7.0;
            rx.dropped = step == 8;
            rx.impact = rx.kick;
            f.begin();
            s.frame(&rx, &pal, 1.0 / 60.0, &mut f);
            assert_eq!((f.draws.len(), f.beams.len()), (draws, beams), "{name}");
            assert!(f.g.iter().flatten().all(|v| v.is_finite()), "{name}");
            assert!(len(sub(f.cam.look, f.cam.pos)) > 0.5, "{name}");
            assert!(f.draws.iter().all(|d| d.mesh < meshes.len()));
            assert!(s.new_meshes().is_none());
            if let Some((slot, data)) = s.dynamic_mesh() {
                assert_eq!(data.len(), vertices);
                assert_eq!(data.len(), meshes[slot].verts.len());
                assert!(data.iter().all(|v| v.pos.iter().chain(&v.n).chain(&v.uv).all(|x| x.is_finite())));
                assert!(data.iter().all(|v| len(sub(v.pos, f.cam.pos)) > 5.0));
            } else {
                assert_eq!(vertices, 0);
            }
        }
    }
}

#[test]
fn chrome_keeps_the_blended_surface_inside_the_frame() {
    let pal = Pal(vec![[1.0; 3]; 8]);
    let mut rx = Rx::default();
    rx.bass_slow = 1.0;
    rx.bass_fast = 1.0;
    rx.spec.fill(1.0);
    let mut f = Frame::default();
    for aspect in [16.0 / 9.0, 9.0 / 16.0] {
        f.aspect = aspect;
        let mut s = show::by_name("chrome").unwrap();
        let knobs: Vec<_> = s.params().iter().map(|d| if d.id == "zoom" { d.min } else { d.max }).collect();
        s.set_params(&knobs);
        for step in 0..512 {
            rx.beat_s = step as f32 * 0.25;
            rx.cam_beat = rx.beat_s;
            rx.clk = rx.beat_s;
            rx.kick_onset = step % 4 == 0;
            rx.calm = if step % 128 < 64 { 1.0 } else { 0.0 };
            rx.impact = 1.0 - rx.calm;
            f.begin();
            s.frame(&rx, &pal, 0.1, &mut f);
            let vp = super::pass::view_proj(f.cam.pos, f.cam.look, f.cam.fov, aspect);
            for &[x, y, z, radius] in &f.g[20..30] {
                // Clip-space side planes pulled back into world space.
                for axis in 0..2 {
                    for sign in [-1.0, 1.0] {
                        let plane = |i: usize| vp[i][3] + sign * vp[i][axis];
                        let distance = (x * plane(0) + y * plane(1) + z * plane(2) + plane(3))
                            / len([plane(0), plane(1), plane(2)]);
                        assert!(distance > radius + 0.73 * f.g[0][1]);
                    }
                }
            }
        }
    }
}

#[test]
fn synthwave_reshapes_the_sky_without_a_camera_or_road_punch() {
    let mut s = show::by_name("synthwave").unwrap();
    let mut f = Frame::default();
    let mut rx = Rx::default();
    let pal = Pal(vec![[1.0; 3]; 8]);
    s.frame(&rx, &pal, 1.0 / 60.0, &mut f);
    let (cam, road, sky) = (f.cam, f.g[0], f.g[1]);
    assert_eq!(sky[3], 1.0);
    rx.spec[10] = 1.0;
    rx.kick = 1.0;
    rx.bass_fast = 0.8;
    f.begin();
    s.frame(&rx, &pal, 1.0 / 60.0, &mut f);
    assert_eq!((f.cam.pos, f.cam.look, f.cam.fov), (cam.pos, cam.look, cam.fov));
    assert_eq!(f.g[0], road);
    assert_eq!(&f.g[1][..3], &sky[..3]);
    assert!((1.04..1.07).contains(&f.g[1][3]));
    assert_eq!(f.g[2][0], rx.bass_fast);
    assert!(f.g[22][1] > 0.3);
    assert_eq!(f.g[24], [0.0; 4]);
}

#[test]
fn jellyfish_all_squeeze_and_lift_on_the_envelope() {
    let pal = Pal(vec![[1.0; 3]; 8]);
    let mut rest = show::by_name("jellyfish").unwrap();
    let mut pulse = show::by_name("jellyfish").unwrap();
    rest.build();
    pulse.build();
    let (mut a, mut b) = (Frame::default(), Frame::default());
    let mut rx = Rx::default();
    // No onset event. A steady camera and the same free swimming in
    // both runs isolate the extra thrust from the eased envelope.
    for step in 0..10 {
        a.begin();
        b.begin();
        rx.kick = 0.0;
        rest.frame(&rx, &pal, 1.0 / 60.0, &mut a);
        rx.kick = if step < 9 { 0.7 } else { 0.0 };
        pulse.frame(&rx, &pal, 1.0 / 60.0, &mut b);
        for i in 0..8 {
            let (free, hit) = (a.draws[i], b.draws[i]);
            if step < 9 {
                assert!(hit.p[1] > free.p[1] + 0.5);
            } else {
                assert_eq!(hit.p[1], free.p[1]);
                assert!(hit.xf.t[1] > free.xf.t[1] + 0.02);
            }
            assert_eq!(hit.e, free.e);
        }
    }
}

#[test]
fn flights_cap_travel_at_two_repeats_even_across_wrap() {
    let mut rx = Rx::default();
    rx.bpm = 120.0;
    let mut flight = super::scenery::Flight::default();
    let mut last = 0.0;
    for clock in [4095.8, 4095.95, 0.05, 0.2, 0.2, 350.0] {
        rx.clk = clock;
        let next = flight.step(&rx, 1.0 / 60.0, 36.0, 4.0);
        assert!((0.0..=0.267).contains(&(next - last)));
        last = next;
    }
    assert!((last - 0.8).abs() < 0.001);
}

#[test]
fn tidal_arch_and_foot_transforms_are_independent_of_the_sails() {
    let mut show = show::by_name("tidal_cathedral").unwrap();
    let pal = Pal(vec![[1.0; 3]; 8]);
    let mut frame = Frame::default();
    let mut rx = Rx::default();
    let mut capture = |rx: &Rx| {
        frame.begin();
        show.frame(rx, &pal, 1.0 / 60.0, &mut frame);
        let fixed: Vec<_> = frame.draws.iter().filter(|d| !d.add).map(|d| d.xf).collect();
        let sails: Vec<_> = frame.draws.iter().filter(|d| d.mesh == 2).map(|d| d.e[2]).collect();
        (fixed, sails, frame.beams[0].end)
    };
    let (fixed, swings, aim) = capture(&rx);
    rx.beat_s = 17.0;
    rx.kick = 1.0;
    rx.bass_fast = 1.0;
    let (after, changed, new_aim) = capture(&rx);
    assert_eq!(fixed.len(), 16);
    assert_eq!(fixed, after);
    assert_ne!(swings, changed);
    assert_ne!(aim, new_aim);
}

#[test]
fn fixed_counts_clear_the_lens_and_fit_the_uploads() {
    let mut f = Frame::default();
    let mut rx = Rx::default();
    rx.bass_fast = 1.0;
    rx.high_fast = 1.0;
    rx.mid_fast = 1.0;
    rx.bass_slow = 1.0;
    rx.spec.fill(1.0);
    rx.kick = 1.0;
    rx.bpm = 138.0;
    let pal = Pal(vec![[1.0; 3]; 8]);
    for (name, records, beams, glows) in [
        ("murmuration", 0, 0, 1500),
        ("crystals", 601, 0, 2048),
        ("fibres", 2, 0, 0),
        ("kinetic", 975, 0, 0),
        ("pixelbars", 891, 0, 0),
        ("mirrors", 293, 146, 0),
        ("lightstorm", 33, 96, 0),
    ] {
        let mut s = show::by_name(name).unwrap();
        let meshes = s.build();
        let knobs: Vec<_> = s
            .params()
            .iter()
            .map(|p| match p.id.as_str() {
                "zoom" => p.min,
                "width" if name == "crystals" => p.min,
                "formbars" => p.default,
                _ => p.max,
            })
            .collect();
        s.set_params(&knobs);
        s.cut_in();
        for step in 0..64 {
            rx.beat_s = (4080.0 + step as f32 * 4.0) % 4096.0;
            rx.cam_beat = rx.beat_s;
            rx.clk = rx.beat_s;
            rx.kick_onset = step % 4 == 0;
            rx.impact = if step % 8 == 0 { 1.0 } else { 0.0 };
            rx.tension = 1.0 - rx.impact;
            if step % 8 == 4 {
                s.cut_in();
            }
            f.begin();
            s.frame(&rx, &pal, 1.0 / 60.0, &mut f);
            assert_eq!((f.draws.len(), f.beams.len(), f.glows.len()), (records, beams, glows), "{name}");
            assert!(f.cam.pos.into_iter().all(f32::is_finite));
            assert!(f.g.iter().flatten().all(|v| v.is_finite()));
            assert!(f.beams.iter().all(|b| b.end.iter().chain(&b.colour).all(|v| v.is_finite())));
            if s.geometry() == Geometry::Strips {
                assert_eq!(f.strips, [(14, 70_400), (4, 1)]);
            } else {
                assert!(f.draws.iter().all(|d| d.mesh < meshes.len()));
            }
            for sprite in &f.glows {
                let [x, y, z, _] = sprite.centre;
                assert!(len(sub([x, y, z], f.cam.pos)) > 6.9);
            }
            if name == "crystals" {
                for d in &f.draws[..600] {
                    for v in &meshes[0].verts {
                        let p = d.xf.point(v.pos);
                        assert!(len(sub(p, f.cam.pos)) >= 6.9);
                    }
                }
            }
        }
    }
}

#[test]
fn the_supports_hold_still_while_the_figure_moves() {
    let pal = Pal(vec![[1.0; 3]; 8]);
    for (name, fixed, moving) in
        [("kinetic", &[2, 3][..], 0), ("pixelbars", &[2, 3, 4, 6][..], 0), ("mirrors", &[1, 2][..], 0)]
    {
        let mut show = show::by_name(name).unwrap();
        let mut f = Frame::default();
        let mut rx = Rx::default();
        rx.cam_beat = 0.0;
        let mut capture = |rx: &Rx| {
            f.begin();
            show.frame(rx, &pal, 1.0 / 60.0, &mut f);
            let parts =
                |ids: &[usize]| f.draws.iter().filter(|d| ids.contains(&d.mesh)).map(|d| d.xf).collect::<Vec<_>>();
            (parts(fixed), parts(&[moving]))
        };
        let (base, pose) = capture(&rx);
        rx.kick = 1.0;
        rx.spec.fill(1.0);
        rx.bass_fast = 1.0;
        rx.beat_s = 1.0;
        let (after, new_pose) = capture(&rx);
        assert!(!base.is_empty());
        assert_eq!(base, after, "{name}");
        assert_ne!(pose, new_pose, "{name}");
    }
}

#[test]
fn a_new_gear_figure_blends_for_one_beat() {
    let mut cycle = super::gear::Cycle::default();
    let order = [0, 1, 2];
    assert_eq!(cycle.step(15.75, &order).2, 1.0);
    assert_eq!(cycle.step(16.0, &order), (1, true, 0.0));
    assert_eq!(cycle.step(16.5, &order), (1, false, 0.5));
    assert_eq!(cycle.step(17.0, &order), (1, false, 1.0));
}

#[test]
fn flock_spreads_across_the_orbit_without_zooming_on_kicks() {
    let mut show = show::by_name("murmuration").unwrap();
    show.build();
    let mut f = Frame::default();
    let mut rx = Rx::default();
    let pal = Pal(vec![[1.0; 3]; 8]);
    rx.bass_slow = 0.5;
    rx.kick = 0.32;
    let mut widths = Vec::new();
    for beat in 0..128 {
        rx.beat_s = beat as f32;
        rx.cam_beat = rx.beat_s;
        rx.clk = rx.beat_s;
        show.cut_in();
        f.begin();
        show.frame(&rx, &pal, 1.0 / 60.0, &mut f);
        let cam = f.cam;
        let vp = super::pass::view_proj(cam.pos, cam.look, cam.fov, f.aspect);
        let mut x = Vec::new();
        for g in &f.glows {
            let [a, b, c, _] = g.centre;
            let clip = |i: usize| vp[0][i] * a + vp[1][i] * b + vp[2][i] * c + vp[3][i];
            assert!(clip(3) > 6.0);
            x.push(clip(0) / clip(3));
        }
        x.sort_by(f32::total_cmp);
        // Ignore the outermost one percent of sparks on either side.
        widths.push((x[1484] - x[15]) * 0.5);
        f.begin();
        rx.kick = 1.0;
        show.frame(&rx, &pal, 1.0 / 60.0, &mut f);
        assert_eq!(f.cam.fov, cam.fov);
        rx.kick = 0.32;
    }
    widths.sort_by(f32::total_cmp);
    assert!((0.62..0.85).contains(&widths[64]), "median width {}", widths[64]);
}

#[test]
fn mirror_spots_move_on_the_kick_and_leave_most_tiles_dark() {
    let mut show = show::by_name("mirrors").unwrap();
    let mut f = Frame::default();
    let mut rx = Rx::default();
    let pal = Pal(vec![[1.0; 3]; 8]);
    for beat in [0.0, 16.0, 32.0, 64.0] {
        rx.beat_s = beat;
        show.cut_in();
        let mut capture = |kick| {
            f.begin();
            rx.kick = kick;
            show.frame(&rx, &pal, 1.0 / 60.0, &mut f);
            let tiles: Vec<_> = f.draws.iter().filter(|d| d.mesh == 0).collect();
            let lit = tiles.iter().filter(|d| d.e[0] > 0.25).count();
            assert!((1..36).contains(&lit), "{lit} bright tiles at beat {beat}");
            (tiles[0].xf, f.beams[0].end[1])
        };
        let rest = capture(0.0);
        let hit = capture(1.0);
        assert_ne!(rest.0, hit.0);
        assert!(hit.1 - rest.1 > 10.0); // two rows in gear units
    }
}

#[test]
fn lightstorm_keeps_the_floor_pools_inside_the_orbit() {
    let mut show = show::by_name("lightstorm").unwrap();
    let mut f = Frame::default();
    let mut rx = Rx::default();
    let pal = Pal(vec![[1.0; 3]; 8]);
    rx.mid_fast = 1.0;
    rx.kick = 1.0;
    rx.impact = 1.0;
    for step in 0..400 {
        rx.beat_s = step as f32 * 0.25;
        rx.cam_beat = rx.beat_s;
        rx.clk = rx.beat_s;
        rx.tension = (rx.beat_s * 0.1).sin().abs();
        f.begin();
        assert_eq!(f.beam_depth, [0.0; 4]);
        show.frame(&rx, &pal, 0.1, &mut f);
        assert!(f.cam.pos[0].hypot(f.cam.pos[2]) >= 47.99);
        assert!(f.beam_depth[2] >= f.beam_depth[1]);
        for beam in f.beams[..60].iter().step_by(2) {
            let [x, y, z, _] = beam.end;
            assert!(x.hypot(z) <= 35.01 && y.abs() < 0.001);
        }
    }
}

#[test]
fn fibre_kick_front_catches_the_peak_and_ignores_the_slow_cooldown() {
    let mut show = show::by_name("fibres").unwrap();
    let mut f = Frame::default();
    let mut rx = Rx::default();
    let pal = Pal(vec![[1.0; 3]; 8]);
    for step in 0..16 {
        rx.kick_onset = step == 0 || step == 15;
        rx.kick = if step == 4 { 0.8 } else { 0.2 };
        f.begin();
        show.frame(&rx, &pal, 1.0 / 60.0, &mut f);
        if step == 4 {
            assert!(f.g[26][0] > 0.75 && f.g[25][0] > 0.0);
        }
    }
    assert!(f.g[25][0] < 0.0 && f.g[25][1] > 18.0);
    assert!(f.g[26][0] > 0.0 && f.g[26][1] > 0.75);
    assert!(f.g[21][0] > 0.0 && f.g[21][1] == 0.0);
    show.cut_in();
    f.begin();
    rx.kick_onset = false;
    show.frame(&rx, &pal, 1.0 / 60.0, &mut f);
    assert_eq!(f.g[26], [0.0; 4]);
}
