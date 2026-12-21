//! Audience-side views. Fixtures are in metres and all stage geometry is fixed.
use super::super::stage::beam;
use super::*;
impl Stage<'_> {
    fn audience(&mut self, y: f32) {
        let d = 31. / self.o.aspect.clamp(0.38, 1.38);
        let sweep = 0.76 * (self.t * 3.).sin() + 0.24 * self.m.cos();
        self.o.cam = Cam {
            pos: [
                6.8 * sweep,
                3.15 + 2.05 * self.b.cos(),
                -d - 1.4 * self.m.sin(),
            ],
            look: [2.24 * sweep, y + 0.65 * self.m.sin(), 0.],
            fov: 39.,
        };
    }
    fn projector(&mut self, p: V3, q: V3, col: V3, w: f32) {
        let mount = Xf::tr(p, look_rotation(sub(q, p), [0., 1., 0.]));
        self.piece(mount, BLOCK, [0., 0., -0.26], [0.53, 0.5, 0.63], DARK, col);
        self.piece(
            mount,
            BALL,
            [0., 0., 0.05],
            [0.191, 0.191, 0.068],
            LIGHT,
            mul(col, 3.6),
        );
        self.o.glow(p, 1.85, mul(col, 0.63));
        beam(
            self.o,
            p,
            q,
            w,
            col,
            0.32,
            BeamStyle {
                core: 52.,
                smoke: 0.93,
                spread: 0.024,
                hot: 0.12,
                ..Default::default()
            },
        );
    }
    fn gantry(&mut self, p: V3, q: V3, col: V3) {
        self.strut(p, q, 0.37, 0.37, DARK, col);
        let offset = [0., 0., -0.195];
        self.rod(add(p, offset), add(q, offset), 0.04, LIGHT, col);
        for i in 0..8 {
            self.sphere(add(mix(p, q, i as f32 / 8.), offset), 0.075, STEEL, col);
        }
    }
    pub(super) fn panorama(&mut self) {
        self.audience(4.05);
        for j in 0..79 {
            let x = j as f32 / 78. - 0.5;
            let a = x * 2.35;
            let p = [a.sin() * 14., 0.4, 14. * a.cos() - 10.];
            let root = Xf::tr(p, euler(0., a.to_degrees(), 0.));
            let h = 8.1 + 2. * (a * 5.).cos();
            let note = self.rx.spec_at(2. * x.abs());
            self.piece(
                root,
                BLOCK,
                [0., h * 0.5, 0.],
                [0.397, h, 0.26],
                DARK,
                self.c,
            );
            let phase = self.b * 2. + a * 5.;
            let wave = 0.43 + 0.24 * phase.cos() + 0.12 * (3. * a + self.m).sin();
            let size = 0.08 + 0.24 * note + 0.16 * self.k;
            let col = mix(self.a, self.c, 0.5 + 0.5 * (self.t * 3. + 7. * x).cos());
            self.piece(
                root,
                BLOCK,
                [0., wave * h, -0.17],
                [0.311, size * h, 0.041],
                ENAMEL,
                col,
            );
            for sign in [-1., 1.] {
                self.piece(
                    root,
                    BLOCK,
                    [0., (wave + sign * size * 0.5) * h, -0.2],
                    [0.31, 0.14, 0.06],
                    LIGHT,
                    mul(col, 2.9),
                );
            }
            self.piece(
                root,
                BLOCK,
                [0., 0.55 * note, -0.22],
                [0.24, 0.04 + 1.1 * note, 0.03],
                LIGHT,
                self.a,
            );
            if j % 4 == 3 {
                self.projector(
                    add(p, [0., h + 0.31, 0.]),
                    [p[0] + 6. * (self.b * 2. + x * 4.).sin(), 13., -7.],
                    col,
                    0.112,
                );
            }
        }
        for j in 0..7 {
            let base = Xf::tr([0., 0.2 + 0.31 * j as f32, -1.], euler(90., 0., 0.));
            self.piece(base, BALL, ZERO, [3.1, 3.1, 0.46], DARK, self.a);
            self.rim(base, 3.11, 0., LIGHT, self.c);
        }
        self.o.mirror_floor(0., 84., 0.79);
    }
    pub(super) fn summit_array(&mut self) {
        self.audience(5.16);
        for i in 0..5 {
            let s = i as f32 - 2.;
            let x = s * 6.;
            let h = 12. - 3.24 * s.abs();
            let z = 3. * s.abs();
            for n in 0..3 {
                let top = [x, h - n as f32 * 0.96, z];
                for side in [-1., 1.] {
                    let foot = [x + side * top[1] * 0.72, 0.4, z];
                    self.gantry(foot, top, if n == 1 { self.c } else { mul(self.a, 0.46) });
                    if n == 0 {
                        for j in 0..7 {
                            let u = (j as f32 + 0.5) / 7.;
                            let p = add(mix(foot, top, u), [0., 0., -0.4]);
                            let a = self.m * 2. + u * 3. + s;
                            self.projector(
                                p,
                                [x + side * (7. * a.sin() + self.k * 4.), 14. * u + 2., -6.],
                                mix(self.a, self.c, u),
                                0.1,
                            );
                        }
                    }
                }
            }
            for j in 0..21 {
                let u = j as f32 / 20. - 0.5;
                let h = (0.07 + 0.89 * self.rx.spec_at(2. * u.abs()))
                    * (h - 3.)
                    * (1. - 1.86 * u.abs());
                self.piece(
                    Xf::default(),
                    BLOCK,
                    [x + u * 3., h * 0.5 + 0.18, z],
                    [0.083, h, 0.08],
                    LIGHT,
                    self.a,
                );
            }
        }
        self.o.mirror_floor(0., 90., 0.73);
    }
}
