use super::{craft::spin, *};

impl Stage<'_> {
    pub(super) fn solar_scarab(&mut self) {
        orbit(
            self.o,
            [0., 0.13, 0.],
            6.42,
            0.27 * self.t.sin(),
            0.08 * self.b.sin(),
        );
        let body = Xf::tr(
            [0., -0.13 + 0.06 * self.m.sin(), 0.],
            euler(6. * self.b.sin(), 0., 6. * self.t.sin()),
        );
        let sun = body.then(&Xf::t([0., 0.99, 0.14]));
        self.sphere(sun.t, 0.285, SUN, self.c);
        self.light(sun.t, 0.68);
        for j in 0..3 {
            self.rim(sun, 0.34 + 0.045 * j as f32, 0., BRASS, self.c);
        }
        for side in [-1., 1.] {
            for row in 0..2 {
                for j in 0..16 {
                    let u = j as f32 / 15.;
                    let note = self.rx.spec_at(u);
                    let a =
                        side * (53. + 73. * u + row as f32 * 8. - 14. * self.k - 9. * self.m.sin());
                    let l = (1.83 - 0.65 * u + 0.18 * note) * (1. - 0.28 * row as f32);
                    let wing = body.then(&Xf::tr(
                        [side * 0.19, 0.22, -0.08 * row as f32],
                        euler(0., side * 17. * self.b.sin(), -a),
                    ));
                    self.piece(
                        wing,
                        BALL,
                        [0., l * 0.53, 0.],
                        [0.118, 0.53 * l, 0.058],
                        BRASS,
                        self.c,
                    );
                    self.piece(
                        wing,
                        BALL,
                        [0., l * 0.58, -0.028],
                        [0.085, 0.42 * l, 0.046],
                        ENAMEL,
                        mix(self.a, self.c, u * 0.52),
                    );
                    self.piece(
                        wing,
                        BEAD,
                        [0., l * 0.89, -0.059],
                        [0.025, 0.083, 0.015],
                        LIGHT,
                        mul(self.a, 0.3 + note),
                    );
                }
            }
            let claw = body.then(&Xf::tr([side * 0.25, 0.34, 0.], euler(0., 0., -side * 32.)));
            self.piece(
                claw,
                BALL,
                [0., 0.2, 0.],
                [0.056, 0.3, 0.061],
                BRASS,
                self.c,
            );
            self.rod(
                claw.point([0., 0.46, 0.]),
                sun.point([side * 0.3, 0., 0.]),
                0.035,
                BRASS,
                self.c,
            );
            self.piece(
                body,
                BALL,
                [side * 0.174, -0.35, -0.24],
                [0.182, 0.58, 0.17],
                ENAMEL,
                self.a,
            );
        }
        self.piece(
            body,
            BALL,
            [0., -0.31, -0.16],
            [0.39, 0.7, 0.2],
            BRASS,
            self.c,
        );
        self.piece(
            body,
            BALL,
            [0., 0.23, -0.23],
            [0.348, 0.23, 0.21],
            BRASS,
            self.c,
        );
        self.piece(
            body,
            BALL,
            [0., 0.44, -0.17],
            [0.217, 0.17, 0.17],
            DARK,
            self.a,
        );
        self.lens(body.point([0., 0.24, -0.43]), 0.073, self.a);
        for j in 0..9 {
            self.sphere(
                body.point([0., -0.065 - j as f32 * 0.093, -0.39]),
                0.035,
                BRASS,
                self.c,
            );
        }
    }
    pub(super) fn night_watch(&mut self) {
        orbit(
            self.o,
            [0., 0.13, 0.],
            6.25,
            0.32 * self.t.sin(),
            0.05 * self.m.cos(),
        );
        let head = Xf::tr(
            ZERO,
            euler(4. * self.m.cos(), 12. * self.b.sin(), 9. * self.m.sin()),
        );
        self.light([0., -0.6, -1.6], 0.35);
        for side in [-1., 1.] {
            let eye = head.then(&Xf::t([side * 0.58, 0.21, -0.12]));
            for j in 0..32 {
                let u = j as f32 / 32.;
                let a = TAU * u;
                let plume = (0.5 + 0.5 * (a + side * 0.79).cos()).powi(10);
                let len = 0.41 + 0.15 * self.rx.spec_at(u) + 0.43 * plume + 0.16 * self.k;
                let feather = eye.then(&spin(j, 32, 0.));
                self.piece(
                    feather,
                    BALL,
                    [0., 0.49 + len * 0.4, 0.11],
                    [0.093, len * 0.67, 0.115],
                    STEEL,
                    self.a,
                );
                self.piece(
                    feather,
                    BEAD,
                    [0., 0.55 + len * 0.45, 0.013],
                    [0.038, len * 0.37, 0.037],
                    ENAMEL,
                    self.a,
                );
            }
            self.piece(eye, BALL, ZERO, [0.54, 0.54, 0.21], DARK, self.c);
            for j in 0..3 {
                self.rim(eye, 0.4 + 0.06 * j as f32, -0.13, BRASS, self.c);
            }
            let pupil = eye.then(&Xf::t([0.095 * self.m.sin(), 0.044 * self.b.cos(), -0.19]));
            self.piece(pupil, BALL, ZERO, [0.316, 0.316, 0.095], ENAMEL, self.c);
            for j in 0..52 {
                let a = pupil.then(&spin(j, 52, self.t));
                self.piece(
                    a,
                    BEAD,
                    [0., 0.239, -0.066],
                    [0.009, 0.06 + 0.019 * self.k, 0.018],
                    LIGHT,
                    mul(self.c, 0.74 + 0.34 * (j as f32 * 7.).cos()),
                );
            }
            let r = 0.09 + 0.129 * self.k;
            self.piece(pupil, BALL, [0., 0., -0.088], [r, r, 0.05], DARK, self.a);
            self.sphere(pupil.point([-0.062, 0.08, -0.137]), 0.028, LIGHT, [1.; 3]);
            for j in 0..6 {
                let f = j as f32;
                let arch = head.then(&Xf::tr(
                    [side * (0.68 + 0.05 * f), 0.63 + 0.055 * f, -0.3],
                    euler(0., 0., -side * (58. - f * 4. - 8. * self.k)),
                ));
                self.piece(
                    arch,
                    BALL,
                    ZERO,
                    [0.083, 0.75, 0.081],
                    if j % 2 == 0 { BRASS } else { STEEL },
                    self.c,
                );
            }
        }
        for i in 0..11 {
            let f = i as f32;
            self.piece(
                head,
                BALL,
                [0., -0.25 - 0.076 * f, -0.3 + 0.03 * f],
                [0.69 - 0.051 * f, 0.23, 0.16],
                STEEL,
                self.a,
            );
        }
        let beak = head.then(&Xf::tr([0., -0.24, -0.46], euler(24., 0., 0.)));
        self.piece(beak, BALL, ZERO, [0.152, 0.46, 0.18], BRASS, self.c);
    }
    pub(super) fn aeolian_harp(&mut self) {
        orbit(self.o, ZERO, 5.22, 0.52 * self.t.sin(), 0.14);
        self.light([0.3, 0.6, -0.75], 0.36);
        let mut last = ZERO;
        for j in 0..=41 {
            let u = j as f32 / 41.;
            let x = -1.19 + 2.47 * u;
            let hi = [x, 0.92 + 0.28 * (TAU * u + 0.54).cos() - 0.14 * u, 0.];
            let low = [x, -1.21 + 2.23 * u, 0.];
            if j > 0 {
                self.rod(last, hi, 0.092, BRASS, self.a);
            }
            last = hi;
            self.sphere(hi, 0.098, BRASS, self.c);
            self.sphere([x, hi[1], -0.09], 0.027, STEEL, self.c);
            let note = self.rx.spec_at(u);
            let col = mix(self.c, self.a, u);
            let mut p = low;
            let mut bead = low;
            let position = 0.47 + 0.39 * (self.m * 3. - u * 5.).sin();
            for i in 1..=12 {
                let v = i as f32 / 12.;
                let sway = (0.021 + 0.21 * note + 0.27 * self.k) * (v * PI).sin();
                let a = 5. * self.m - u * 9. + v * 3.;
                let q = add(mix(low, hi, v), [sway * 0.37 * a.sin(), 0., sway * a.cos()]);
                self.rod(
                    p,
                    q,
                    0.006 + 0.006 * note,
                    LIGHT,
                    mul(col, 0.26 + 0.94 * note),
                );
                if position <= v && position > v - 1. / 12. {
                    bead = mix(p, q, 1. + 12. * (position - v));
                }
                p = q;
            }
            self.lens(bead, 0.012 + 0.027 * note + 0.021 * self.k, col);
        }
        self.rod([-1.19, -1.21, 0.], last, 0.115, BRASS, self.a);
        self.rod([-1.26, -1.24, 0.], [-1.26, 1.22, 0.], 0.105, BRASS, self.a);
        for j in 0..14 {
            self.sphere([-1.26, 1.16 - 0.18 * j as f32, 0.], 0.12, STEEL, self.c);
        }
        self.piece(
            Xf::default(),
            BLOCK,
            [-1., -1.28, 0.],
            [1., 0.18, 0.48],
            BRASS,
            self.a,
        );
    }
    pub(super) fn regal_steel(&mut self) {
        orbit(
            self.o,
            ZERO,
            5.92,
            0.31 * self.t.cos(),
            0.29 + 0.12 * self.b.sin(),
        );
        self.light([0., 0.13, 0.], 0.68);
        let base = Xf::tr([0., -0.69, 0.], euler(90., self.t.to_degrees() * 2., 0.));
        for j in 0..11 {
            self.rim(
                base,
                1. - 0.046 * (j as f32 * 0.31).sin(),
                -0.052 * j as f32,
                if j == 5 { LIGHT } else { BRASS },
                self.a,
            );
        }
        for j in 0..36 {
            let pivot = base.then(&spin(j, 36, 0.)).then(&Xf::t([0., 1., -0.26]));
            let h = 0.76
                + 0.43 * (j as f32 * TAU / 6.).cos()
                + 0.29 * self.rx.spec_at(j as f32 / 36.)
                + 0.25 * self.k;
            let point = pivot.then(&Xf::tr(ZERO, euler(9. + 14. * self.k, 0., 0.)));
            self.piece(
                point,
                BALL,
                [0., 0., -0.45 * h],
                [0.114, 0.094, 0.58 * h],
                BRASS,
                self.c,
            );
            self.piece(
                point,
                BALL,
                [0., 0.054, -0.43 * h],
                [0.054, 0.07, 0.39 * h],
                ENAMEL,
                self.a,
            );
            self.sphere(point.point([0., 0., -h]), 0.068, BRASS, self.c);
            self.piece(
                pivot,
                BALL,
                [0., 0.045, 0.],
                [0.092, 0.068, 0.113],
                ENAMEL,
                self.a,
            );
            if j % 6 == 0 {
                let gem = point.then(&Xf::tr(
                    [0., 0., -h - 0.19],
                    euler(0., 0., self.m.to_degrees() * 3.),
                ));
                self.piece(gem, SPECIAL, ZERO, [0.32, 0.32, 0.29], GLASS, self.a);
                self.o.glow(gem.t, 0.32, mul(self.a, 0.6));
            }
        }
    }
    pub(super) fn pearl_chamber(&mut self) {
        orbit(
            self.o,
            [0., -0.19, 0.],
            5.77,
            0.61 * self.t.sin(),
            0.15 * self.m.cos(),
        );
        let body = Xf::tr([-0.13, 0., 0.], euler(0., 0., 22. * self.b.sin()));
        for j in 0..114 {
            let u = j as f32 / 113.;
            let a = 12.9 * u - 1.49;
            let r = 1.17 * ((u - 1.) * 2.87).exp();
            let note = self.rx.spec_at(u);
            let p = body.then(&Xf::tr(
                [r * a.cos(), r * a.sin(), 0.],
                euler(0., 0., a.to_degrees()),
            ));
            let w = r * (0.43 + 0.095 * note + 0.064 * self.k);
            self.piece(
                p,
                BALL,
                ZERO,
                [w, 0.116 * r, 0.91 * w],
                ENAMEL,
                mix(self.c, self.a, u),
            );
            self.piece(
                p,
                BALL,
                [0., 0.044 * r, 0.],
                [w * 1.013, 0.023 * r, 0.93 * w],
                STEEL,
                self.a,
            );
            self.lens(p.point([w, 0., 0.]), r * (0.018 + 0.024 * note), self.a);
        }
        let pearl = body.point([0.94, -0.51 + 0.12 * self.m.sin(), -0.22]);
        self.sphere(pearl, 0.294 + 0.06 * self.k, DROP, self.a);
        self.light(pearl, 0.54);
        self.o.glow(pearl, 1.45, mul(self.a, 0.33));
    }
}
