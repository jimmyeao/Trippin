use super::{craft::spin, *};
impl Stage<'_> {
    fn dial(&mut self, parent: Xf, r: f32, n: usize, colour: V3) {
        for j in 0..n {
            let u = j as f32 / n as f32;
            let h = 0.023
                + 0.12 * self.rx.spec_at((2. * u - 1.).abs())
                + if j % 8 == 0 { 0.06 } else { 0. };
            let f = parent.then(&spin(j, n, 0.));
            self.piece(
                f,
                BLOCK,
                [0., r + 0.5 * h, 0.],
                [0.012, h, 0.012],
                LIGHT,
                colour,
            );
        }
    }
    pub(super) fn jet_intake(&mut self) {
        orbit(self.o, ZERO, 5.74, 0.42 * self.t.sin(), 0.16 * self.b.sin());
        self.light([0., 0., -0.7], 0.36);
        for j in 0..18 {
            self.rim(
                Xf::default(),
                1.36 + 0.023 * (j as f32 * 0.34).cos(),
                -0.64 + j as f32 * 0.09,
                if j % 6 == 2 { LIGHT } else { DARK },
                self.a,
            );
        }
        self.dial(Xf::t([0., 0., -0.65]), 1.46, 152, self.a);
        for side in [-1., 1.] {
            for j in 0..24 {
                let base = spin(j, 24, side * self.b * 3.);
                let pitch = side * (26. + 33. * self.k + 8. * self.m.cos());
                let fin = base.then(&Xf::tr([0., 0.76, side * 0.28], euler(0., pitch, -12.)));
                self.piece(fin, BLOCK, ZERO, [0.214, 1.095, 0.059], STEEL, self.c);
                self.piece(
                    fin,
                    BLOCK,
                    [0.097, 0.25, -0.031],
                    [0.016, 0.56, 0.011],
                    LIGHT,
                    if side < 0. { self.a } else { self.c },
                );
            }
        }
        self.piece(
            Xf::default(),
            BALL,
            [0., 0., -0.44],
            [0.4, 0.4, 0.64],
            STEEL,
            self.c,
        );
        for j in 0..54 {
            let u = j as f32 / 54.;
            let a = u * 8. + self.b * 3.;
            let r = 0.337 * u;
            self.sphere(
                [
                    r * a.cos(),
                    r * a.sin(),
                    -0.44 - 0.64 * (1. - (r / 0.4).powi(2)).sqrt(),
                ],
                0.017,
                LIGHT,
                self.c,
            );
        }
    }
    pub(super) fn needle_drop(&mut self) {
        orbit(
            self.o,
            ZERO,
            6.26,
            0.14 * self.t.sin(),
            0.44 + 0.21 * self.m.sin(),
        );
        let deck = Xf::tr([-0.27, 0., 0.], euler(-7., 0., 0.));
        self.piece(
            deck,
            BLOCK,
            [0.26, 0., 0.24],
            [3.71, 3.22, 0.37],
            DARK,
            self.a,
        );
        let disc = deck.then(&spin(0, 1, -6. * self.t));
        self.piece(disc, BALL, ZERO, [1.43, 1.43, 0.051], VINYL, self.a);
        self.rim(deck, 1.46, 0., STEEL, self.a);
        self.piece(
            disc,
            BALL,
            [0., 0., -0.05],
            [0.405, 0.405, 0.019],
            ENAMEL,
            self.a,
        );
        self.rim(disc, 0.34, -0.068, LIGHT, self.c);
        self.piece(
            disc,
            BLOCK,
            [0., 0.19, -0.071],
            [0.27, 0.051, 0.006],
            LIGHT,
            self.a,
        );
        self.dial(disc.then(&Xf::t([0., 0., -0.062])), 0.425, 96, self.c);
        self.sphere(disc.point([0., 0., -0.084]), 0.053, STEEL, self.c);
        let base = deck.point([1.7, 0.93, -0.16]);
        let knee = deck.point([1.58, -0.34 + 0.12 * self.m.cos(), -0.24]);
        let tip = deck.point([0.92 + 0.22 * self.b.cos(), -0.52, -0.08]);
        self.piece(
            deck,
            BALL,
            [1.7, 0.93, -0.08],
            [0.25, 0.25, 0.19],
            STEEL,
            self.c,
        );
        self.rod(base, knee, 0.044, STEEL, self.a);
        self.rod(knee, tip, 0.044, STEEL, self.a);
        self.strut(mix(knee, tip, 0.67), tip, 0.165, 0.127, DARK, self.a);
        self.lens(tip, 0.025 + 0.022 * self.k, self.a);
        for j in 0..12 {
            let u = j as f32 / 11.;
            self.piece(
                deck,
                BLOCK,
                [1.79, -1.29 + u * 0.81, -0.01],
                [0.11 + 0.25 * self.rx.spec_at(u), 0.031, 0.04],
                LIGHT,
                mix(self.a, self.c, u),
            );
        }
    }
    pub(super) fn six_stroke(&mut self) {
        orbit(
            self.o,
            ZERO,
            6.07,
            0.57 * self.t.cos(),
            0.25 + 0.13 * self.m.cos(),
        );
        self.rod([-2., -0.74, 0.], [2., -0.74, 0.], 0.1, STEEL, self.a);
        for j in 0..6 {
            let x = (j as f32 - 2.5) * 0.641;
            let a = self.b * 5. + j as f32 * TAU / 3.;
            let pin = [x, -0.74 + 0.29 * a.sin(), 0.29 * a.cos()];
            // Solve the slider height for a rigid connecting rod.
            let y = pin[1] + (1.07 - pin[2] * pin[2]).sqrt();
            self.strut(pin, [x, y, 0.], 0.111, 0.127, BRASS, self.c);
            for s in [-1., 1.] {
                let p = add(pin, [s * 0.14, 0., 0.]);
                self.rod(p, [x + s * 0.14, -0.74, 0.], 0.111, STEEL, self.a);
                self.sphere(p, 0.147, DARK, self.c);
            }
            self.rod(
                add(pin, [-0.16, 0., 0.]),
                add(pin, [0.16, 0., 0.]),
                0.097,
                STEEL,
                self.a,
            );
            let head = Xf::tr([x, y, 0.], euler(90., 0., 0.));
            for i in 0..14 {
                self.rim(
                    head,
                    0.247,
                    -0.017 * i as f32,
                    if i == 9 { LIGHT } else { STEEL },
                    self.a,
                );
            }
            self.piece(
                head,
                BALL,
                [0., 0., -0.22],
                [0.245, 0.245, 0.055],
                DARK,
                self.a,
            );
            let h = 0.1
                + (0.48 * self.k + 0.22 * self.rx.spec_at(j as f32 / 6.)) * (0.68 - 0.32 * a.sin());
            self.piece(
                head,
                BALL,
                [0., 0., -0.23 - h * 0.48],
                [0.19, 0.19, h * 0.62],
                PLASMA,
                self.a,
            );
            self.o.glow([x, y + 0.36, 0.], h * 1.7, mul(self.a, 0.67));
        }
    }
    pub(super) fn arc_rails(&mut self) {
        orbit(self.o, ZERO, 5.88, 0.51 * self.t.sin(), 0.17 * self.b.sin());
        for side in [-1., 1.] {
            for j in 0..2 {
                let x = side * (1.14 + j as f32 * 0.59);
                let z = j as f32 * 0.87;
                self.rod([x, -1.46, z], [x, 1.36, z], 0.098, STEEL, self.a);
                for i in 0..22 {
                    let p = Xf::tr([x, -1.31 + 0.123 * i as f32, z], euler(90., 0., 0.));
                    self.piece(
                        p,
                        BALL,
                        ZERO,
                        [0.216, 0.216, 0.054],
                        if i % 4 == 0 { ENAMEL } else { STEEL },
                        self.a,
                    );
                    if i % 4 == 0 {
                        self.rim(p, 0.216, 0., LIGHT, self.a);
                    }
                }
                for h in [-1.38, 1.38] {
                    self.sphere([x, h, z], 0.19, BRASS, self.c);
                }
            }
        }
        for j in 0..4 {
            let f = j as f32;
            let y = (self.m * 2. + f * 1.57).sin() * 0.94;
            let start = [-1.14, y, 0.];
            let end = [1.14, 0.96 * (self.m * 2. + f * 1.57 + 0.83).sin(), 0.];
            let mid = [
                0.33 * (self.b * 3. + f).sin(),
                y + 0.39 * self.k * (f * 2.).cos(),
                -0.27 - 0.49 * self.k,
            ];
            self.arc(start, mid, f, self.a, 0.072);
            self.arc(mid, end, f + 2., self.c, 0.064);
            self.lens(start, 0.054, self.c);
            self.lens(end, 0.054, self.c);
            self.arc(mid, mix(mid, end, 0.55), f + 4., self.a, 0.026);
            if j == 0 {
                self.light(mid, 0.84);
            }
        }
    }
    pub(super) fn wide_open(&mut self) {
        orbit(self.o, ZERO, 5.62, 0.26 * self.t.sin(), 0.13 * self.m.sin());
        let root = Xf::default();
        self.piece(root, BALL, [0., 0., 0.26], [1.2, 1.2, 0.39], OPTIC, self.a);
        for j in 0..12 {
            let r = 1.067 + 0.047 * j as f32;
            self.rim(
                root,
                r,
                -0.28 - 0.02 * j as f32,
                if j % 5 == 0 { STEEL } else { DARK },
                self.c,
            );
        }
        let iris =
            (0.29 + 0.44 * self.k + 0.12 * self.rx.bass_fast + 0.082 * self.m.sin()).min(0.9);
        for j in 0..24 {
            let hinge = spin(j, 24, self.t).then(&Xf::t([0., 1., -0.213]));
            let blade = hinge.then(&Xf::tr(ZERO, euler(0., -8., iris.asin().to_degrees())));
            self.piece(
                blade,
                BLOCK,
                [0., -0.4, 0.],
                [0.321, 1.42, 0.029],
                STEEL,
                self.c,
            );
            self.piece(
                blade,
                BLOCK,
                [-0.154, -0.4, -0.016],
                [0.009, 1.34, 0.014],
                LIGHT,
                self.a,
            );
            self.sphere(hinge.point([0., 0., -0.048]), 0.036, BRASS, self.c);
        }
        self.dial(
            spin(0, 1, -self.m).then(&Xf::t([0., 0., -0.54])),
            1.24,
            144,
            self.c,
        );
    }
}
