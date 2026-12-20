use super::*;

impl Stage<'_> {
    pub(super) fn engine(&mut self) {
        orbit(self.o, ZERO, 6.42, 0.28 * self.t.sin(), 0.17 * self.m.cos());
        let fire = mix(AMBER, self.a, 0.28);
        let sun = 0.57 + 0.13 * self.k + 0.14 * self.drop - 0.16 * self.rx.tension;
        self.light(ZERO, 1.35);
        self.sphere(ZERO, sun, SUN, fire);
        self.o.glow([0., 0., -0.51], 2.7, mul(fire, 0.35));
        // Offset hinges open in sequence. Each track carries a race on
        // either side of its armour and independent spectrum latches.
        for row in 0..3 {
            let i = row as f32;
            let sign = if row == 1 { -1. } else { 1. };
            let radius = 1.02 + 0.365 * i;
            let turn = sign * self.b + 0.42 * (self.m + i).sin();
            let tilt = 32. + 21. * (self.t * 2. + i * 2.).sin() + 14. * self.rx.tension;
            let base = Xf::tr(ZERO, euler(0., 0., 60. * i + 14. * self.t.sin())).then(&Xf::tr(
                ZERO,
                euler(tilt, 12. * (self.t + i).cos(), turn.to_degrees()),
            ));
            for side in [-1., 1.] {
                self.solid(
                    RING,
                    base.then(&Xf::trs([0., 0., side * 0.098], I3, [radius; 3])),
                    BRASS,
                );
            }
            let count = 30 + row * 10;
            for j in 0..count {
                let x = j as f32 / count as f32;
                let a = x * TAU;
                let n = self.rx.spec_at((2. * x - 1.).abs());
                let unlock = (self.k * 1.4 - 0.14 * i).clamp(0., 1.);
                let open = 0.135 * unlock + 0.115 * self.drop + 0.055 * n;
                let rail = base.then(&Xf::tr(ZERO, euler(0., 0., 360. * x)));
                self.solid(
                    BLOCK,
                    rail.then(&Xf::trs(
                        [radius + 0.5 * open, 0., 0.],
                        I3,
                        [0.04 + open, 0.061, 0.19],
                    )),
                    STEEL,
                );
                let step = radius * TAU / count as f32;
                let hub = rail.then(&Xf::tr(
                    [radius + open, 0., 0.],
                    euler(0., 0., sign * (7. + 19. * open)),
                ));
                self.solid(
                    BLOCK,
                    hub.then(&Xf::trs(ZERO, I3, [0.16, step * 0.87, 0.235])),
                    if j % 5 == 0 { BRASS } else { DARK },
                );
                let colour = mix(fire, self.c, 0.23 + 0.22 * (a + self.m).cos());
                for z in [-1., 1.] {
                    self.bar(
                        hub.then(&Xf::trs(
                            [0.012, 0., 0.12 * z],
                            I3,
                            [0.024, 0.031 + step * 0.54 * n, 0.012],
                        )),
                        mul(colour, 2.),
                    );
                }
                if j % 5 == 0 {
                    self.solid(
                        PIPE,
                        hub.then(&Xf::trs(ZERO, I3, [0.052, 0.052, 0.31])),
                        STEEL,
                    );
                    self.solid(
                        PIPE,
                        hub.then(&Xf::trs(ZERO, I3, [0.027, 0.027, 0.324])),
                        DARK,
                    );
                }
            }
        }
    }

    pub(super) fn reactor(&mut self) {
        let a = 0.36 * self.t.sin();
        orbit(self.o, ZERO, 7.21, a, 0.16 * (self.t * 2.).cos());
        let plasma = mix(self.c, STEEL_BLUE, 0.48);
        let neck = 0.25 + 0.13 * self.k + 0.12 * self.drop - 0.16 * self.rx.tension;
        self.light(ZERO, 1.22);
        self.part(
            BALL,
            Xf::trs(ZERO, I3, [neck, 1.86, neck]),
            PLASMA,
            plasma,
            0.,
        );
        for side in [-1., 1.] {
            // The upper and lower stacks feed into ribbed conduits
            // which continue beyond the edges of a portrait frame.
            let up = euler(90., 0., 0.);
            self.solid(
                PIPE,
                Xf::trs([0., side * 4.8, 0.], up, [1.21, 1.21, 5.65]),
                DARK,
            );
            for j in 0..16 {
                let y = side * (2.26 + j as f32 * 0.24);
                self.solid(RING, Xf::trs([0., y, 0.], up, [1.22, 1.22, 1.52]), STEEL);
            }
            for j in 0..6 {
                let x = j as f32 / 5.;
                let y = side * (0.81 + 0.164 * j as f32 - 0.23 * self.rx.tension + 0.13 * self.k);
                let r = 0.72 + 0.69 * x + 0.14 * self.rx.spec_at(x);
                for (dy, mat) in [(0., BRASS), (0.037, LIGHT), (0.083, DARK)] {
                    self.part(
                        RING,
                        Xf::trs(
                            [0., y + dy * side, 0.],
                            euler(90., 0., 0.),
                            [r, r, if mat == LIGHT { 0.52 } else { 1.48 }],
                        ),
                        mat,
                        mul(AMBER, 2.),
                        0.,
                    );
                }
            }
            for j in 0..18 {
                let a = TAU * j as f32 / 18. + self.t * side;
                let p = [1.47 * a.cos(), side * 1.95, 1.47 * a.sin()];
                self.solid(
                    BLOCK,
                    Xf::trs(p, euler(0., -a.to_degrees(), 0.), [0.62, 0.41, 0.43]),
                    STEEL,
                );
            }
            for j in 0..5 {
                let x = j as f32;
                let angle = x * TAU / 5. + side * self.b;
                let start = [
                    (0.72 + 0.14 * self.rx.spec_at(0.)) * angle.cos(),
                    side * (0.81 - 0.23 * self.rx.tension + 0.13 * self.k),
                    (0.72 + 0.14 * self.rx.spec_at(0.)) * angle.sin(),
                ];
                self.arc(
                    start,
                    [0., 0.26 * (self.m + x).sin(), 0.],
                    x + side,
                    plasma,
                    0.046,
                );
            }
            for j in 0..6 {
                let z = j as f32 * 1.4 - 1.;
                let x = side * (2.57 + 0.24 * (3. * z).cos());
                self.solid(BLOCK, Xf::trs([x, 0., z], I3, [0.45, 14., 0.68]), DARK);
                for d in [-0.14, 0.14] {
                    self.bar(
                        Xf::trs([x + d, 0., z - 0.35], I3, [0.03, 4.2, 0.035]),
                        mul(plasma, 1.45),
                    );
                }
            }
        }
        self.o.glow([0., 0., -0.21], 3.5, mul(plasma, 0.46));
        self.solid(PLANE, Xf::trs([0., 0., -1.6], I3, [8., 7., 1.]), HAZE);
    }

    pub(super) fn cathedral(&mut self) {
        let t = self.t;
        let y = 2.05 + 0.74 * (t * 2.).cos();
        self.o.cam = Cam {
            pos: [1.84 * t.sin(), y, -9. + 2.6 * t.cos()],
            look: [0., 2.85, 13.],
            fov: 54.,
        };
        let beat = self.rx.beat_s.rem_euclid(64.);
        let blend = (beat % 16.).min(1.);
        let blend = blend * blend * (3. - 2. * blend);
        // Interpolate four beam targets, never the structure itself.
        for j in 0..17 {
            let u = j as f32;
            let z = 3.35 * u - 2.;
            let note = self.rx.spec_at(u / 17.);
            let colour = mix(self.a, self.c, 0.5 + 0.5 * (self.m - u * 0.46).sin());
            let height = 1.35 + 4.8 * note + 3.6 * self.k;
            for side in [-1., 1.] {
                for k in 0..3 {
                    let x = side * (6.1 + 0.63 * k as f32);
                    let depth = z - 0.45 * k as f32;
                    self.solid(
                        BLOCK,
                        Xf::trs([x, 8., depth], I3, [0.61, 16., 1.36]),
                        BASALT,
                    );
                }
                let offset = side * (4.05 + 0.63 * (u * 0.53).cos());
                self.solid(
                    BLOCK,
                    Xf::trs([offset, 7.1, z], I3, [0.75, 10., 0.98]),
                    DARK,
                );
                self.bar(
                    Xf::trs(
                        [offset, 2.16 + 0.5 * height, z - 0.5],
                        I3,
                        [0.22 + 0.16 * self.k, height, 0.036],
                    ),
                    mul(colour, 3.6),
                );
                self.bar(
                    Xf::trs([offset, 2.1, z], I3, [0.78, 0.085, 1.01]),
                    mul(colour, 3.),
                );
                let source = [offset, 2.1, z];
                let landing = |idx: i32| {
                    let swing = (self.m + 0.39 * u).sin();
                    match idx.rem_euclid(4) {
                        0 => [side * (-1.7 + swing), 10., z + 5.],
                        1 => [side * 1.65, 0., z + 1. + swing],
                        2 => [side * (-3. + 0.7 * swing), 0.28, z + 3.7],
                        _ => [side * (0.72 + 0.35 * swing), 12., z + 0.2],
                    }
                };
                let idx = (beat / 16.) as i32;
                let mut dest = mix(landing(idx - 1), landing(idx), blend);
                dest[0] -= side * (2.67 * self.k + 0.73 * self.rx.bass_fast);
                dest[2] += 0.78 * self.k;
                self.o.beam(
                    source,
                    dest,
                    0.079 + 0.14 * self.k,
                    colour,
                    0.33,
                    BeamStyle {
                        spread: 0.022,
                        smoke: 0.87,
                        core: 52.,
                        hot: 0.07,
                        ..Default::default()
                    },
                );
                self.o.glow(source, 2., mul(colour, 0.74));
            }
            self.solid(BLOCK, Xf::trs([0., 12.6, z], I3, [15., 1., 1.7]), BASALT);
            self.bar(
                Xf::trs([0., 12.07, z], I3, [7.4, 0.08, 0.18]),
                mul(colour, 1.9),
            );
        }
        for j in 0..5 {
            self.part(
                RING,
                Xf::trs([0., 4., 35. + j as f32 * 2.], I3, [3.2; 3]),
                LIGHT,
                mul(self.c, 2.2),
                0.,
            );
        }
        self.o.mirror_floor(0., 130., 0.97);
        self.solid(PLANE, Xf::trs([0., 4., -3.8], I3, [12., 9., 1.]), HAZE);
    }
}
