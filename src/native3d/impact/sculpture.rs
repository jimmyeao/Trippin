use super::*;

// A closed, sculpted head. Latitude sets the jaw taper. Features are
// modelled on the front hemisphere only, including the lip and lid folds.
fn head(u: f32, v: f32) -> V3 {
    let a = TAU * (u - 0.5);
    let y = -(PI * v).cos();
    let r = (PI * v).sin();
    let x = r * a.sin() * (0.729 + 0.109 * y - 0.068 * (-y).max(0.));
    let h = x.abs();
    let bell = |d: f32| (-d * d).exp();
    let bump = |cx: f32, cy: f32, w: f32, b: f32| bell((h - cx) / w) * bell((y - cy) / b);
    let brow = 0.19 - 0.36 * (h - 0.28).powi(2);
    let lid = 0.025 + 1.41 * (h - 0.293).powi(2) + 0.053 * (h - 0.28);
    let lip = -0.393 - 0.024 * bell(h / 0.052) + 0.011 * bell((h - 0.071) / 0.041) + 0.13 * h * h;
    let mut depth = 0.81 * r * a.cos() + 0.10 * bell((y + 0.64) / 0.32);
    depth += a.cos().max(0.).powi(2)
        * (0.079 * bump(0.38, -0.137, 0.172, 0.147) + 0.074 * bump(0.29, brow, 0.233, 0.071)
            - 0.097 * bump(0.287, 0.086, 0.204, 0.115)
            + 0.071 * bump(0.279, lid + 0.039, 0.128, 0.057)
            - 0.022 * bump(0.29, lid, 0.167, 0.016)
            - 0.011 * bump(0.28, lid + 0.09, 0.143, 0.014)
            + 0.166 * bump(0., -0.045, 0.077, 0.207)
            + 0.18 * bump(0., -0.152, 0.092, 0.07)
            + 0.104 * bump(0.099, -0.18, 0.054, 0.045)
            - 0.064 * bump(0.077, -0.202, 0.026, 0.014)
            + 0.085 * bump(0., -0.344, 0.237, 0.164)
            + 0.017 * bump(0.042, -0.28, 0.019, 0.079)
            + 0.081 * bump(0., lip + 0.028, 0.171, 0.039)
            + 0.087 * bump(0., lip - 0.048, 0.162, 0.043)
            - 0.036 * bump(0., lip, 0.193, 0.015)
            - 0.03 * bump(0.195, -0.4, 0.043, 0.046)
            + 0.117 * bump(0., -0.643, 0.188, 0.148)
            - 0.036 * bump(0., -0.535, 0.185, 0.049)
            + 0.105 * bump(0., -0.848, 0.235, 0.12));
    [x, y, -depth]
}
pub(super) fn face() -> MeshData {
    let mut m = mesh::grid(256, 208);
    for v in &mut m.verts {
        let [u, t] = v.uv;
        v.pos = head(u, t);
        let y = t.clamp(0.001, 0.999);
        let dx = sub(head(u + 0.0004, y), head(u - 0.0004, y));
        let dy = sub(head(u, y + 0.0004), head(u, y - 0.0004));
        v.n = norm(cross(dy, dx));
    }
    m.orient()
}

// An overlapping armour plate, curved across the back and tapering at
// the tip. Coordinates run round the spine and along its tangent.
pub(super) fn scale() -> MeshData {
    let mut m = mesh::grid(12, 10);
    for v in &mut m.verts {
        let [u, t] = v.uv;
        let x = (2. * u - 1.) * (1. - 0.49 * t * t);
        v.pos = [
            x,
            0.24 - 0.21 * x * x - 0.22 * t * t,
            t - 0.5 + 0.16 * x * x,
        ];
        v.n = norm([0.42 * x, 1., 0.44 * t]);
    }
    m.orient()
}

impl Stage<'_> {
    pub(super) fn liquid(&mut self) {
        orbit(
            self.o,
            [0., 0., -0.28],
            3.86,
            0.38 * self.t.sin(),
            -0.1 + 0.09 * self.m.sin(),
        );
        let body = Xf::tr(
            ZERO,
            euler(
                -8. + 5. * self.m.sin(),
                12. * self.b.cos(),
                -5. + 4. * self.t.sin(),
            ),
        );
        self.part(SPECIAL, body, FACE, self.c, 0.);
        for side in [-1., 1.] {
            self.part(
                BALL,
                body.then(&Xf::trs(
                    [side * 0.671, -0.072, 0.055],
                    euler(0., 0., side * 12.),
                    [0.078, 0.19, 0.122],
                )),
                FACE,
                self.a,
                0.,
            );
        }
        for row in 0..2 {
            let r = 0.97 + 0.081 * row as f32 + 0.047 * self.k;
            self.part(
                RING,
                Xf::trs([0., 0.026, 0.34], I3, [r, r, 0.18]),
                LIGHT,
                mul(self.a, 1.45),
                0.,
            );
        }
        for j in 0..96 {
            let a = j as f32 * TAU / 96.;
            let h = 0.028 + 0.177 * self.rx.spec_at((0.5 + 0.48 * a.cos()).abs());
            let xf = Xf::tr(
                [0., 0.026, 0.34],
                euler(0., 0., a.to_degrees() + self.t.to_degrees()),
            );
            self.bar(
                xf.then(&Xf::trs([1.086 + 0.5 * h, 0., 0.], I3, [h, 0.009, 0.015])),
                mul(self.a, 1.5),
            );
        }
    }

    fn spine(&self, u: f32) -> V3 {
        let a = TAU * u;
        let t = self.t;
        // Upper neck sweeps sideways while the heavier tail coils below.
        let w = (u * 2.).min(1.);
        let bend = self.m.sin() * 0.16 + 0.24 * self.k;
        let x = (0.79 + bend) * (a * 1.16 + 1.27 + 0.46 * t.sin()).cos()
            + 0.43 * w * (a * 1.61 + self.b).sin();
        [
            x,
            0.92 - 2.29 * u + 0.11 * (a * 2. + self.b).sin(),
            0.34 * (a * 1.8 + self.m).cos() + 0.36 * u,
        ]
    }

    pub(super) fn serpent(&mut self) {
        orbit(
            self.o,
            ZERO,
            5.68,
            0.31 * self.t.sin(),
            0.18 + 0.073 * self.m.cos(),
        );
        for j in 0..67 {
            let u = j as f32 / 66.;
            let p = self.spine(u);
            let axis = sub(self.spine(u + 0.002), self.spine(u - 0.002));
            let frame = Xf::tr(p, look_rotation(axis, [0., 0., -1.]));
            let note = self.rx.spec_at(u);
            let r = (0.176 + 0.054 * note + 0.028 * self.k) * (1. - 0.82 * u.powi(4));
            self.solid(BEAD, frame.then(&Xf::trs(ZERO, I3, [r, r, 0.146])), DARK);
            for k in 0..9 {
                let a = k as f32 * 40. + (j % 2) as f32 * 20.;
                let joint = frame.then(&Xf::tr(ZERO, euler(0., 0., a)));
                self.part(
                    SPECIAL,
                    joint.then(&Xf::trs(
                        [0., r * 0.83, 0.],
                        euler(-9. - 18. * note, 0., 0.),
                        [r * 0.44, r * 0.74, 0.183],
                    )),
                    SCALE,
                    mix(self.c, self.a, u),
                    note,
                );
            }
        }
        let p = self.spine(0.);
        let head = Xf::tr(
            p,
            euler(
                -18. + 6. * self.m.sin(),
                -29. + 12. * self.t.sin(),
                -11. * self.b.cos(),
            ),
        );
        self.solid(
            BALL,
            head.then(&Xf::trs([0., 0.012, -0.212], I3, [0.364, 0.193, 0.47])),
            STEEL,
        );
        self.solid(
            BALL,
            head.then(&Xf::trs([0., -0.112, -0.236], I3, [0.252, 0.104, 0.419])),
            DARK,
        );
        let jaw = head.then(&Xf::tr(
            [0., -0.125, -0.014],
            euler(-5. - 12. * self.k, 0., 0.),
        ));
        self.solid(
            BALL,
            jaw.then(&Xf::trs([0., 0., -0.284], I3, [0.241, 0.052, 0.351])),
            STEEL,
        );
        let tongue = jaw.point([0., 0.03, -0.57]);
        let fork = jaw.point([0., 0.028, -0.71 - 0.14 * self.rx.mid_fast]);
        self.rod(tongue, fork, 0.012, LIGHT, self.a);
        for side in [-1., 1.] {
            // Swept brow, cheek vents and a recessed hinge below the eye.
            self.solid(
                BALL,
                head.then(&Xf::trs(
                    [side * 0.209, 0.102, -0.31],
                    euler(11., -side * 21., side * 9.),
                    [0.118, 0.082, 0.261],
                )),
                STEEL,
            );
            for k in 0..4 {
                let h = k as f32;
                self.part(
                    BLOCK,
                    head.then(&Xf::trs(
                        [side * (0.349 - 0.005 * h), 0.014, -0.17 - 0.036 * h],
                        euler(-28., 0., 0.),
                        [0.016, 0.107, 0.018],
                    )),
                    LIGHT,
                    mul(self.a, 0.58),
                    0.,
                );
            }
            let eye = head.then(&Xf::tr(
                [side * 0.246, 0.063, -0.46],
                euler(0., -side * 36., side * 21.),
            ));
            self.solid(
                BALL,
                eye.then(&Xf::trs(ZERO, I3, [0.115, 0.067, 0.065])),
                DARK,
            );
            self.part(
                BALL,
                eye.then(&Xf::trs([0., 0., -0.04], I3, [0.084, 0.043, 0.048])),
                LIGHT,
                mul(self.a, 3.),
                0.,
            );
            self.solid(
                BALL,
                eye.then(&Xf::trs([0., 0., -0.083], I3, [0.01, 0.033, 0.007])),
                DARK,
            );
            self.solid(
                BALL,
                head.then(&Xf::trs(
                    [side * 0.081, 0.018, -0.655],
                    I3,
                    [0.026, 0.016, 0.016],
                )),
                DARK,
            );
            self.rod(
                fork,
                add(fork, [0.058 * side, -0.046, -0.113]),
                0.006,
                LIGHT,
                self.a,
            );
        }
    }

    pub(super) fn hand(&mut self) {
        orbit(
            self.o,
            [0., -0.14, 0.],
            5.42,
            0.34 * self.t.sin() + 0.24,
            0.33 + 0.08 * self.m.sin(),
        );
        let grip = 0.63 * self.rx.tension + 0.12 * self.rx.bass_fast - 0.19 * self.drop;
        let centre = [0., 0.36 + 0.092 * self.m.sin() + 0.19 * self.k, -0.20];
        let energy = mix(STEEL_BLUE, self.c, 0.52);
        self.light(centre, 1.6);
        self.sphere(
            centre,
            0.326 + 0.097 * self.k - 0.11 * grip + 0.09 * self.drop,
            PLASMA,
            energy,
        );
        self.o.glow(centre, 2.35, mul(energy, 0.53));
        // Wrist enters from the lower left. Palm, thumb and four knuckles
        // have separate pivots, with the thumb opposing the four fingers.
        let palm = Xf::tr([-0.082, -0.593, 0.12], euler(2., -5., 8.));
        for j in 0..24 {
            let h = j as f32 * 0.174;
            let p = palm.point([-0.085 - 0.64 * h, -0.21 - h, 0.07]);
            self.solid(
                PIPE,
                Xf::trs(p, euler(90., 0., -25.), [0.36, 0.36, 0.214]),
                if j % 2 == 0 { STEEL } else { DARK },
            );
        }
        self.solid(
            BLOCK,
            palm.then(&Xf::trs(ZERO, I3, [1.15, 0.39, 0.91])),
            DARK,
        );
        // Tension cables and metal ribs down the forearm.
        for i in 0..12 {
            let a = TAU * i as f32 / 12.;
            let p = palm.point([-0.09 + 0.357 * a.cos(), -0.23, 0.07 + 0.357 * a.sin()]);
            let q = palm.point([-2.645 + 0.357 * a.cos(), -4.21, 0.07 + 0.357 * a.sin()]);
            self.rod(p, q, 0.023, if i % 3 == 0 { BRASS } else { DARK }, energy);
        }
        for i in 0..4 {
            let x = i as f32 * 0.28 - 0.42;
            let plate = palm.then(&Xf::t([x, 0.059, -0.48]));
            self.solid(
                BLOCK,
                plate.then(&Xf::trs(ZERO, I3, [0.207, 0.268, 0.046])),
                DARK,
            );
            for y in [-0.092, 0.092] {
                self.solid(
                    PIPE,
                    plate.then(&Xf::trs([0., y, -0.023], I3, [0.028, 0.028, 0.015])),
                    BRASS,
                );
            }
            self.solid(
                BLOCK,
                palm.then(&Xf::trs([x, 0.059, 0.01], I3, [0.25, 0.36, 0.94])),
                STEEL,
            );
            self.bar(
                palm.then(&Xf::trs([x, 0.065, -0.508], I3, [0.121, 0.042, 0.022])),
                mul(energy, 2.),
            );
        }
        for side in [-1., 1.] {
            let hinge = palm.then(&Xf::tr([side * 0.56, 0., 0.], euler(0., 90., 0.)));
            for (r, depth, mat) in [
                (0.199, 0.079, STEEL),
                (0.155, 0.095, DARK),
                (0.099, 0.104, BRASS),
                (0.055, 0.108, DARK),
            ] {
                self.solid(PIPE, hinge.then(&Xf::trs(ZERO, I3, [r, r, depth])), mat);
            }
        }
        for j in 0..5 {
            let thumb = j == 4;
            let x = j as f32 * 0.31 - 0.465;
            let base = if thumb {
                [-0.49, 0.09, -0.31]
            } else {
                [x, 0.12, 0.406]
            };
            let mut joint = palm.then(&Xf::tr(
                base,
                if thumb {
                    euler(0., -118., 0.)
                } else {
                    euler(0., -x * 18., -x * 42.)
                },
            ));
            let note = self.rx.spec_at(j as f32 * 0.213);
            let size = [0.93, 1., 0.92, 0.74, 0.77][j];
            for digit in 0..3 {
                let bend = if thumb {
                    [46., -41., -43.][digit]
                } else {
                    [9., -26., -34.][digit]
                };
                let turn = bend
                    - (grip * 17. + note * 8. - self.k * 8.) * if digit == 0 { 0.54 } else { 1. };
                joint = joint.then(&Xf::tr(ZERO, euler(turn, 0., 0.)));
                let h = [0.74, 0.607, 0.423][digit] * size;
                let r = 0.114 * size * (1. - 0.09 * digit as f32);
                self.solid(
                    PIPE,
                    joint.then(&Xf::trs(ZERO, euler(0., 90., 0.), [r, r, 2.32 * r])),
                    BRASS,
                );
                self.solid(
                    PIPE,
                    joint.then(&Xf::trs(
                        ZERO,
                        euler(0., 90., 0.),
                        [r * 0.61, r * 0.61, 2.41 * r],
                    )),
                    DARK,
                );
                self.solid(
                    BLOCK,
                    joint.then(&Xf::trs(
                        [0., h * 0.5, 0.],
                        I3,
                        [1.86 * r, h * 0.85, 1.85 * r],
                    )),
                    STEEL,
                );
                self.solid(
                    BLOCK,
                    joint.then(&Xf::trs(
                        [0., h * 0.52, -0.95 * r],
                        I3,
                        [1.62 * r, h * 0.48, 0.28 * r],
                    )),
                    DARK,
                );
                self.bar(
                    joint.then(&Xf::trs(
                        [0., h * 0.52, -1.11 * r],
                        I3,
                        [0.28 * r, h * 0.37, 0.066 * r],
                    )),
                    energy,
                );
                for side in [-1., 1.] {
                    self.solid(
                        PIPE,
                        joint.then(&Xf::trs(
                            [side * r * 0.86, h * 0.52, r * 0.41],
                            euler(90., 0., 0.),
                            [r * 0.18, r * 0.18, h * 0.69],
                        )),
                        BRASS,
                    );
                    self.solid(
                        PIPE,
                        joint.then(&Xf::trs(
                            [side * r * 1.21, 0., 0.],
                            euler(0., 90., 0.),
                            [r * 0.34, r * 0.34, 0.018],
                        )),
                        STEEL,
                    );
                }
                joint = joint.then(&Xf::t([0., h, 0.]));
            }
            self.sphere(joint.t, 0.079 * size, BRASS, energy);
            self.arc(joint.t, centre, j as f32 * 3.01, energy, 0.034);
        }
    }
}
