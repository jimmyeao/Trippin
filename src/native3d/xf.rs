//! Transforms for native shows: Unity's `Matrix4x4.TRS` and the rotations
//! the kit shows build (`Quaternion.Euler`, `AngleAxis`, `LookRotation`,
//! `FromToRotation`), as 3x3 matrices. The formulas are Unity's: its
//! left-handed world uses the same rotation matrices (Euler(0, 90, 0) turns
//! +z to +x), so a show's numbers carry over unchanged.

use super::mesh::{V3, add, cross, dot, len, mul, norm};

/// A rotation (or rotation and scale): rows.
pub type M3 = [[f32; 3]; 3];

pub const I3: M3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

pub fn m3_mul(a: &M3, b: &M3) -> M3 {
    std::array::from_fn(|r| std::array::from_fn(|c| (0..3).map(|k| a[r][k] * b[k][c]).sum()))
}

pub fn m3_apply(m: &M3, v: V3) -> V3 {
    [dot(m[0], v), dot(m[1], v), dot(m[2], v)]
}

fn rx(a: f32) -> M3 {
    let (s, c) = a.sin_cos();
    [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
}
fn ry(a: f32) -> M3 {
    let (s, c) = a.sin_cos();
    [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
}
fn rz(a: f32) -> M3 {
    let (s, c) = a.sin_cos();
    [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]
}

/// `Quaternion.Euler(x, y, z)` in degrees: z first, then x, then y.
pub fn euler(x: f32, y: f32, z: f32) -> M3 {
    m3_mul(&m3_mul(&ry(y.to_radians()), &rx(x.to_radians())), &rz(z.to_radians()))
}

/// `Quaternion.AngleAxis(deg, axis)`.
pub fn angle_axis(deg: f32, axis: V3) -> M3 {
    let a = norm(axis);
    let (s, c) = deg.to_radians().sin_cos();
    let t = 1.0 - c;
    let [x, y, z] = a;
    [
        [t * x * x + c, t * x * y - s * z, t * x * z + s * y],
        [t * x * y + s * z, t * y * y + c, t * y * z - s * x],
        [t * x * z - s * y, t * y * z + s * x, t * z * z + c],
    ]
}

/// From columns.
fn cols(x: V3, y: V3, z: V3) -> M3 {
    [[x[0], y[0], z[0]], [x[1], y[1], z[1]], [x[2], y[2], z[2]]]
}

/// `Quaternion.LookRotation(forward, up)`: +z onto `forward`, +y towards `up`.
pub fn look_rotation(f: V3, up: V3) -> M3 {
    let z = norm(f);
    let mut x = cross(up, z);
    if len(x) < 1e-6 {
        x = cross([1.0, 0.0, 0.0], z);
    }
    let x = norm(x);
    cols(x, cross(z, x), z)
}

/// `Quaternion.FromToRotation(a, b)`: the shortest turn from a to b.
pub fn from_to(a: V3, b: V3) -> M3 {
    let (a, b) = (norm(a), norm(b));
    let c = dot(a, b).clamp(-1.0, 1.0);
    let ax = cross(a, b);
    if len(ax) < 1e-6 {
        if c > 0.0 {
            return I3;
        }
        // Opposite: half a turn about any axis across a.
        let p = if a[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        return angle_axis(180.0, cross(a, p));
    }
    angle_axis(c.acos().to_degrees(), ax)
}

/// An affine transform (Unity's `Matrix4x4` as the shows use it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Xf {
    pub m: M3,
    pub t: V3,
}

impl Default for Xf {
    fn default() -> Self {
        Self { m: I3, t: [0.0; 3] }
    }
}

impl Xf {
    /// `Matrix4x4.Translate`.
    pub fn t(p: V3) -> Self {
        Self { m: I3, t: p }
    }

    /// `Matrix4x4.TRS(p, r, s)`.
    pub fn trs(p: V3, r: M3, s: V3) -> Self {
        let m = std::array::from_fn(|i| [r[i][0] * s[0], r[i][1] * s[1], r[i][2] * s[2]]);
        Self { m, t: p }
    }

    pub fn tr(p: V3, r: M3) -> Self {
        Self { m: r, t: p }
    }

    /// `self * o` (o applies first).
    pub fn then(&self, o: &Xf) -> Self {
        Self { m: m3_mul(&self.m, &o.m), t: add(m3_apply(&self.m, o.t), self.t) }
    }

    /// `MultiplyPoint3x4`.
    pub fn point(&self, p: V3) -> V3 {
        add(m3_apply(&self.m, p), self.t)
    }

    /// The rows of the 3x4 matrix, for the shader.
    pub fn rows(&self) -> [[f32; 4]; 3] {
        std::array::from_fn(|r| [self.m[r][0], self.m[r][1], self.m[r][2], self.t[r]])
    }

    /// Rows of the normal matrix (the cofactor matrix: the inverse
    /// transpose times the determinant; the shader normalises).
    pub fn normal_rows(&self) -> [[f32; 4]; 3] {
        let c = |j: usize| [self.m[0][j], self.m[1][j], self.m[2][j]];
        let (c0, c1, c2) = (c(0), c(1), c(2));
        // Columns of the cofactor matrix.
        let (k0, k1, k2) = (cross(c1, c2), cross(c2, c0), cross(c0, c1));
        let det = dot(c0, k0);
        let s = if det < 0.0 { -1.0 } else { 1.0 };
        let (k0, k1, k2) = (mul(k0, s), mul(k1, s), mul(k2, s));
        std::array::from_fn(|r| [k0[r], k1[r], k2[r], 0.0])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: V3, b: V3) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() < 1e-4)
    }

    #[test]
    fn rotations_match_unity() {
        // Euler(0, 90, 0) * forward = right.
        assert!(near(m3_apply(&euler(0.0, 90.0, 0.0), [0.0, 0.0, 1.0]), [1.0, 0.0, 0.0]));
        // Euler(90, 0, 0) * forward = down.
        assert!(near(m3_apply(&euler(90.0, 0.0, 0.0), [0.0, 0.0, 1.0]), [0.0, -1.0, 0.0]));
        // Euler(0, 0, 90) * right = up.
        assert!(near(m3_apply(&euler(0.0, 0.0, 90.0), [1.0, 0.0, 0.0]), [0.0, 1.0, 0.0]));
        // Order: z, then x, then y.
        let m = euler(90.0, 90.0, 0.0);
        assert!(near(m3_apply(&m, [0.0, 0.0, 1.0]), [0.0, -1.0, 0.0]));
        assert!(near(m3_apply(&m, [0.0, 1.0, 0.0]), [1.0, 0.0, 0.0]));
        let l = look_rotation([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        assert!(near(m3_apply(&l, [0.0, 0.0, 1.0]), [1.0, 0.0, 0.0]));
        assert!(near(m3_apply(&l, [0.0, 1.0, 0.0]), [0.0, 1.0, 0.0]));
        let f = from_to([0.0, -1.0, 0.0], [1.0, 0.0, 0.0]);
        assert!(near(m3_apply(&f, [0.0, -1.0, 0.0]), [1.0, 0.0, 0.0]));
        assert!(near(m3_apply(&from_to([0.0, -1.0, 0.0], [0.0, 1.0, 0.0]), [0.0, -1.0, 0.0]), [0.0, 1.0, 0.0]));
    }

    #[test]
    fn trs_composes() {
        let a = Xf::trs([1.0, 2.0, 3.0], euler(0.0, 90.0, 0.0), [2.0, 2.0, 2.0]);
        let b = Xf::t([0.0, 0.0, 1.0]);
        assert!(near(a.then(&b).point([0.0; 3]), [3.0, 2.0, 3.0]));
        let n = a.normal_rows();
        let v = [n[0][2], n[1][2], n[2][2]];
        assert!(near(norm(v), [1.0, 0.0, 0.0]));
    }
}
