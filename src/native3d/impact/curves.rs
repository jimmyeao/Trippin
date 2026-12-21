use super::{craft::spin, *};

impl Stage<'_> {
    pub(super) fn endless_fold(&mut self) {
        orbit(
            self.o,
            ZERO,
            5.35,
            0.35 * self.t.sin(),
            0.58 + 0.29 * self.b.cos(),
        );
        self.light(ZERO, 0.38);
        for j in 0..192 {
            let a = TAU * j as f32 / 192.;
            let base = spin(j, 192, self.t).then(&Xf::tr(
                [0., 1.15, 0.],
                euler((0.5 * a + self.b).to_degrees(), 0., 0.),
            ));
            let h = 0.64
                + 0.22 * self.rx.spec_at(0.5 + 0.5 * a.cos())
                + 0.17 * self.k
                + 0.15 * (a * 5. - self.m * 2.).sin();
            self.piece(base, BLOCK, ZERO, [0.027, h, 0.094], STEEL, self.c);
            for s in [-1., 1.] {
                let col = mix(self.a, self.c, 0.5 + s * 0.5 * (a * 0.5 + self.m).cos());
                self.piece(
                    base,
                    BLOCK,
                    [0., s * 0.47 * h, 0.],
                    [0.029, 0.06, 0.102],
                    LIGHT,
                    col,
                );
                self.piece(
                    base,
                    BLOCK,
                    [0., s * 0.32 * h, 0.],
                    [0.029, 0.18, 0.099],
                    ENAMEL,
                    col,
                );
            }
        }
    }
    pub(super) fn heart_of_fire(&mut self) {
        orbit(
            self.o,
            [0., -0.13, 0.],
            5.16,
            0.69 * self.t.sin(),
            0.26 * self.m.sin(),
        );
        let root = Xf::tr(ZERO, euler(0., 16. * self.b.cos(), 5. * self.t.cos()));
        let pulse = 0.926 + 0.223 * self.k + 0.046 * self.rx.bass_fast;
        self.sphere([0., -0.12, 0.], 0.41 * pulse, SUN, self.a);
        self.light(ZERO, 0.42);
        for j in 0..84 {
            let a = TAU * j as f32 / 84.;
            let x = 1.2 * a.sin().powi(3);
            let y = 0.076
                * (13. * a.cos() - 5. * (2. * a).cos() - 2. * (3. * a).cos() - (4. * a).cos());
            let note = self.rx.spec_at(0.5 + 0.5 * a.cos());
            for k in 0..15 {
                let b = k as f32 * PI / 15.;
                let p = root.point(mul([x * b.sin(), y * b.sin(), 0.52 * b.cos()], pulse));
                let r = 0.101 + 0.036 * note + 0.034 * self.k;
                let crystal = Xf::tr(
                    p,
                    euler(
                        a.to_degrees(),
                        b.to_degrees() + self.m.to_degrees(),
                        k as f32 * 39.,
                    ),
                );
                self.piece(
                    crystal,
                    SPECIAL,
                    ZERO,
                    [r * 1.84, r * 2.1, r * 1.55],
                    GLASS,
                    self.a,
                );
                if k == 8 {
                    self.lens(p, 0.024 + 0.029 * note, self.c);
                }
            }
        }
    }
    pub(super) fn trefoil_cable(&mut self) {
        orbit(self.o, ZERO, 5.82, 0.52 * self.m.sin(), 0.3 * self.b.sin());
        let frame = spin(0, 1, self.t);
        let knot = |a: f32| {
            frame.point(mul(
                [
                    a.sin() + 2. * (2. * a).sin(),
                    a.cos() - 2. * (2. * a).cos(),
                    -(3. * a).sin(),
                ],
                0.447,
            ))
        };
        for i in 0..312 {
            let a = TAU * i as f32 / 312.;
            let p = knot(a);
            let tangent = sub(knot(a + 0.001), knot(a - 0.001));
            let xf = Xf::tr(p, look_rotation(tangent, [0., 0., 1.]));
            let note = self.rx.spec_at(0.5 + 0.5 * a.cos());
            let r = 0.114 + 0.066 * note + 0.075 * self.k;
            self.piece(xf, BEAD, ZERO, [r, r, 0.09], STEEL, self.c);
            let wave = (0.5 + 0.5 * (a * 8. - self.m * 4.).cos()).powi(3);
            self.piece(
                xf,
                PIPE,
                ZERO,
                [r * 1.027, r * 1.027, 0.022],
                LIGHT,
                mul(mix(self.a, self.c, note), 0.04 + 1.4 * wave),
            );
        }
    }
    pub(super) fn borrowed_time(&mut self) {
        orbit(self.o, ZERO, 5.39, 0.42 * self.b.sin(), 0.11 * self.m.cos());
        let cycle = self.t / PI * 2.;
        let f = cycle.fract();
        let x = ((f - 0.82) / 0.18).clamp(0., 1.);
        let flip = x * x * (3. - 2. * x);
        let frame = spin(0, 1, PI * (cycle.floor() + flip));
        let grains = frame;
        let direction = if cycle.floor() as i32 % 2 == 0 {
            1.
        } else {
            -1.
        };
        for s in [-1., 1.] {
            let cap = frame.then(&Xf::tr([0., s * 1.22, 0.], euler(90., 0., 0.)));
            for j in 0..5 {
                self.rim(
                    cap,
                    0.81 - 0.026 * j as f32,
                    0.032 * j as f32,
                    BRASS,
                    self.a,
                );
            }
            self.piece(cap, BALL, ZERO, [0.8, 0.8, 0.073], STEEL, self.c);
            for i in 0..19 {
                let u = (i + 1) as f32 / 19.;
                let r = 0.054 + 0.59 * u * u * (3. - 2. * u);
                let band = frame.then(&Xf::tr([0., s * u * 1.16, 0.], euler(90., 0., 0.)));
                self.rim(band, r, 0., if i % 5 == 0 { BRASS } else { STEEL }, self.c);
            }
        }
        for i in 0..4 {
            let a = i as f32 * PI * 0.5 + 0.75;
            let p = frame.point([0.77 * a.sin(), 1.21, 0.77 * a.cos()]);
            self.rod(
                p,
                frame.point([0.77 * a.sin(), -1.21, 0.77 * a.cos()]),
                0.036,
                BRASS,
                self.a,
            );
        }
        // As the hourglass turns the full basin becomes the upper one.
        let progress = (f / 0.82).min(1.);
        for j in 0..1100 {
            let seed = hash(j * 3);
            let a = TAU * hash(j * 3 + 1);
            let delay = progress - seed * 0.81;
            let fall = (delay / 0.19).clamp(0., 1.);
            let y = (1. - 2. * fall) * (0.72 + 0.42 * hash(j * 3 + 2));
            let width = 0.014 + y * y * 0.41 + self.k * 0.31 * (PI * fall).sin();
            let r = width * seed.sqrt();
            let p = grains.point([r * a.cos(), direction * y, r * a.sin()]);
            self.piece(
                Xf::t(p),
                BEAD,
                ZERO,
                [0.019, 0.028, 0.019],
                LIGHT,
                mul(self.a, 0.47 + seed),
            );
        }
    }
    pub(super) fn spine_garden(&mut self) {
        orbit(self.o, ZERO, 5.5, 0.43 * self.t.cos(), 0.24);
        self.sphere(ZERO, 0.61, ENAMEL, self.a);
        for j in 0..600 {
            let u = (j as f32 + 0.5) / 600.;
            let y = 2. * u - 1.;
            let a = j as f32 * 2.399963 + self.t * 2.;
            let r = (1. - y * y).sqrt();
            let n = [a.cos() * r, y, a.sin() * r];
            let wave = 0.5 + 0.5 * (u * 24. + 3. * self.m + a * 2.).cos();
            let h = 0.78 + 0.36 * wave + 0.29 * self.rx.spec_at(u) + 0.21 * self.k;
            let c = mix(self.a, self.c, wave);
            let stem = Xf::tr(mul(n, (h + 0.57) * 0.5), look_rotation(n, [0., 1., 0.]));
            self.piece(
                stem,
                BEAD,
                ZERO,
                [0.048, 0.048, (h - 0.55) * 0.5],
                ENAMEL,
                c,
            );
            self.sphere(mul(n, h), 0.019 + 0.03 * wave, LIGHT, mul(c, 1.38));
            self.o.glow(mul(n, h), 0.21, mul(c, 0.19));
        }
    }
}
