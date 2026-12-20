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

const JOINTS: usize = 69;
const STEP: f32 = 0.098;
const PERIOD: usize = 46;

fn heading(phase: f32, bend: f32) -> f32 {
    bend * phase.sin() + 0.056 * (3. * phase).sin()
}

// Integrate the tangent over distance, never audio over time. A bend
// covers one joint per phase step. The two halves of the wave have
// opposite lateral displacement. Centre the sweep using the flat wave
// so a kick can lift the neck without pulling the head sideways.
fn slither(phase: f32, bend: f32, lift: f32) -> [V3; JOINTS] {
    let step_angle = TAU / PERIOD as f32;
    let mut p = [ZERO; JOINTS];
    p[0][1] = lift;
    let mut lateral = 0.;
    for j in 1..JOINTS {
        let distance = j as f32 * STEP;
        let yaw = heading(phase - (j as f32 - 0.5) * step_angle, bend);
        let (s, c) = yaw.sin_cos();
        if j <= PERIOD / 2 {
            lateral += STEP * s;
        }
        let height = lift * (-(distance / 0.96).powi(2)).exp();
        let dy = height - p[j - 1][1];
        let run = (STEP * STEP - dy * dy).max(0.).sqrt();
        p[j] = [p[j - 1][0] - s * run, height, p[j - 1][2] + c * run];
    }
    for q in &mut p {
        q[0] += 0.5 * lateral;
        q[2] -= 1.68;
    }
    p
}

#[test]
fn bends_travel_from_head_to_tail_without_stretching() {
    let step = TAU / PERIOD as f32;
    let horizontal = |v: V3| norm([v[0], 0., v[2]]);
    for (bend, lift) in [(1.125, 0.41), (1.315, 0.72)] {
        for i in 0..PERIOD {
            let phase = i as f32 * step;
            let now = slither(phase, bend, lift);
            let next = slither(phase + step, bend, lift);
            for j in 1..JOINTS {
                let link = sub(now[j], now[j - 1]);
                assert!((len(link) - STEP).abs() < 1e-5);
                assert!(link[2] > 0.);
                if j + 1 < JOINTS {
                    let following = sub(next[j + 1], next[j]);
                    assert!(len(sub(horizontal(link), horizontal(following))) < 1e-4);
                }
            }
        }
    }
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

    pub(super) fn serpent(&mut self) {
        // Track the animal from above and ahead. The bend travels down
        // the chain instead of a camera swing creating the motion.
        // Turn across widescreen so the full sweep of the tongue fits.
        let wide = ((self.o.aspect - 1.) / 0.75).clamp(0., 1.);
        let (s, c) = (1.12 * wide).sin_cos();
        let tilt = 0.78 + 0.055 * self.t.cos();
        let d = (8.1 - 1.65 * wide) / self.o.aspect.clamp(0.25, 1.).sqrt();
        self.o.cam = Cam {
            pos: mul([s * tilt.cos(), tilt.sin(), -c * tilt.cos()], d),
            look: ZERO,
            fov: 36.,
        };
        let phase = 8. * self.t + 0.33 * self.b.sin();
        let bend = 1.22 + 0.095 * self.m.sin();
        let lift = 0.41 + 0.22 * self.k + 0.09 * self.rx.bass_fast;
        let spine = slither(phase, bend, lift);
        for (j, &p) in spine.iter().enumerate() {
            let u = j as f32 / (JOINTS - 1) as f32;
            let axis = sub(spine[(j + 1).min(JOINTS - 1)], spine[j.saturating_sub(1)]);
            let frame = Xf::tr(p, look_rotation(axis, [0., 1., 0.]));
            let note = self.rx.spec_at(u);
            let r = (0.203 + 0.035 * note + 0.036 * self.k) * (1. - 0.89 * u.powi(3));
            self.solid(BEAD, frame.then(&Xf::trs(ZERO, I3, [r, r, 0.146])), DARK);
            for k in 0..9 {
                let a = k as f32 * 40. + (j % 2) as f32 * 20.;
                let joint = frame.then(&Xf::tr(ZERO, euler(0., 0., a)));
                self.part(
                    SPECIAL,
                    joint.then(&Xf::trs(
                        [0., r * 0.83, 0.],
                        euler(-9. - 18. * note, 0., 0.),
                        [r * 0.46, r * 0.74, 0.178],
                    )),
                    SCALE,
                    mix(self.c, self.a, u),
                    note,
                );
            }
        }
        // Lead the neck into the next bend. Local forward is -Z.
        let yaw = heading(phase + 0.24, bend);
        let head = Xf::tr(
            spine[0],
            euler(
                8. + 5. * self.m.sin() - 5. * self.k,
                -0.76 * yaw.to_degrees(),
                -8. * yaw.sin(),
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
        let flick = (0.5 + 0.5 * (3. * phase).cos()).powi(4);
        let fork = jaw.point([
            0.033 * flick * (9. * phase).sin(),
            0.028,
            -0.691 - 0.21 * flick - 0.083 * self.rx.mid_fast,
        ]);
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
}
