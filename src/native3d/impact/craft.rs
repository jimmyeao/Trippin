//! Local-space parts for articulated sculptures and lighting fixtures.
use super::*;

// Compose the move in camera space, after orbiting, so the travel is
// measured in screen heights regardless of the sculpture's world scale.
// In a vertical stream, bank along the long axis instead.
impl Scene {
    pub(super) fn tracking(self, o: &mut Frame, t: f32, b: f32, m: f32) {
        let (x, y, depth) = match self {
            Self::Scarab => (
                0.33 * (4. * t).sin(),
                0.046 * (8. * t).cos(),
                0.08 * (1. - b.cos()),
            ),
            Self::Owl => (
                0.27 * (b + 0.44 * m.sin()).sin(),
                0.047 * m.sin(),
                0.05 * (1. + b.cos()),
            ),
            Self::Harp => (
                0.31 * (m + 0.22 * b.sin()).cos(),
                0.079 * m.sin(),
                0.046 * (1. + b.cos()),
            ),
            Self::Crown => (
                0.22 * (3. * t).sin(),
                0.056 * b.cos(),
                0.06 * (1. - m.cos()),
            ),
            Self::Shell => (
                0.38 * b.cos(),
                0.088 * (2. * b).sin(),
                0.08 * (1. + m.sin()),
            ),
            Self::Jet => (
                0.29 * (b * 2.).sin(),
                0.045 * (b * 2.).cos(),
                0.09 * (1. + b.sin()),
            ),
            Self::Vinyl => (0.24 * b.cos(), 0.054 * b.sin(), 0.04 * m.sin()),
            Self::Pistons => (
                0.27 * (2. * b).sin(),
                0.092 * (b * 2.).cos(),
                0.06 * m.sin(),
            ),
            Self::Rails => (0.21 * m.sin(), 0.062 * b.cos(), 0.053 * (1. + b.cos())),
            Self::Iris => (
                0.29 * (b + 0.51 * m.sin()).sin(),
                0.054 * (m * 2.).cos(),
                0.066 * (1. + b.sin()),
            ),
            Self::Fold => (0.32 * b.cos(), 0.084 * b.sin(), 0.082 * (1. + m.cos())),
            Self::Heart => (
                0.26 * (2. * b).sin(),
                0.06 * (4. * b).sin(),
                0.07 * (1. - m.sin()),
            ),
            Self::Cable => (
                0.31 * (m + 0.51 * b.cos()).sin(),
                0.05 * m.cos(),
                0.08 * (1. - m.cos()),
            ),
            Self::Time => (
                0.34 * (2. * t).sin(),
                0.056 * (4. * t).cos(),
                0.055 * (1. + b.cos()),
            ),
            Self::Spines => (
                0.32 * (m * 2.).cos(),
                0.052 * (4. * m).sin(),
                0.08 * (1. + m.cos()),
            ),
            _ => return,
        };
        let extra = match self {
            Self::Rails | Self::Pistons => 0.16,
            Self::Scarab | Self::Vinyl => 0.07,
            _ => 0.,
        };
        let cam = &mut o.cam;
        let axis = sub(cam.look, cam.pos);
        let forward = norm(axis);
        let right = norm(cross([0., 1., 0.], forward));
        let up = cross(forward, right);
        let half = len(axis) * (cam.fov.to_radians() * 0.5).tan();
        let wide = ((o.aspect - 1.) / 0.78).clamp(0., 1.);
        let tall = ((1. - o.aspect) / 0.44).clamp(0., 1.);
        let dx = x * wide * o.aspect;
        let dy = y * (1. - tall) + x * tall;
        let slide = mul(add(mul(right, dx), mul(up, dy)), -half);
        cam.look = add(cam.look, slide);
        cam.pos = add(
            add(cam.pos, slide),
            mul(axis, -depth - (0.07 + extra) * (1. - wide)),
        );
        o.g[7] = [dx, dy, depth, 0.];
    }
}

impl Stage<'_> {
    pub(super) fn piece(
        &mut self,
        parent: Xf,
        shape: usize,
        pos: V3,
        size: V3,
        mat: f32,
        colour: V3,
    ) {
        self.part(shape, parent.then(&Xf::trs(pos, I3, size)), mat, colour, 1.);
    }
    pub(super) fn rim(&mut self, parent: Xf, radius: f32, z: f32, mat: f32, colour: V3) {
        self.piece(
            parent,
            RING,
            [0., 0., z],
            [radius, radius, radius * 0.75],
            mat,
            colour,
        );
    }
    pub(super) fn lens(&mut self, p: V3, r: f32, col: V3) {
        self.sphere(p, r, LIGHT, mul(col, 1.75));
        self.o.glow(p, 4.8 * r, mul(col, 0.42));
    }
    pub(super) fn strut(&mut self, p: V3, q: V3, w: f32, h: f32, mat: f32, col: V3) {
        let v = sub(q, p);
        self.part(
            BLOCK,
            Xf::trs(
                mix(p, q, 0.5),
                look_rotation(v, [0., 1., 0.]),
                [w, h, len(v).max(0.001)],
            ),
            mat,
            col,
            1.,
        );
    }
}
pub(super) fn spin(j: usize, n: usize, phase: f32) -> Xf {
    Xf::tr(
        ZERO,
        euler(0., 0., 360. * j as f32 / n as f32 + phase.to_degrees()),
    )
}
