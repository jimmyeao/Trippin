//! CPU-side checks of the geometry sent to the renderer. Exercise a cut
//! into every shot as well as a beat wrap with the show already on air.

use super::mesh::{len, sub};
use super::rx::Rx;
use super::show::{self, Frame, Geometry, Pal};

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
