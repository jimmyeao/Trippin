//! CPU mesh builders, ported from the Unity kit's `GearMesh`
//! (unity/.../Scripts/GearKit.cs) so shapes match the engine's exactly.
//!
//! World space is Unity's: y up, +z forward (into the hall), left-handed.
//! Triangles are wound so the face normal (math cross product) agrees with
//! the outward normal; seen through the left-handed camera in `pass.rs`
//! that is clockwise on screen, so pipelines use `FrontFace::Cw`.

pub type V3 = [f32; 3];

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub pos: V3,
    pub n: V3,
    pub uv: [f32; 2],
}

#[derive(Clone, Debug, Default)]
pub struct MeshData {
    pub verts: Vec<Vertex>,
    pub idx: Vec<u32>,
}

pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn mul(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn len(a: V3) -> f32 {
    dot(a, a).sqrt()
}
pub fn norm(a: V3) -> V3 {
    let l = len(a);
    if l > 1e-12 { mul(a, 1.0 / l) } else { a }
}
pub fn lerp3(a: V3, b: V3, t: f32) -> V3 {
    add(a, mul(sub(b, a), t))
}

impl MeshData {
    fn push(&mut self, pos: V3, n: V3, uv: [f32; 2]) {
        self.verts.push(Vertex { pos, n, uv });
    }

    /// A quad a-b-c-d, wound so its face normal agrees with `nref`.
    fn quad(&mut self, a: u32, b: u32, c: u32, d: u32, nref: V3) {
        let p = |i: u32| self.verts[i as usize].pos;
        let mut fnrm = cross(sub(p(c), p(a)), sub(p(d), p(b)));
        if dot(fnrm, fnrm) < 1e-16 {
            fnrm = cross(sub(p(b), p(a)), sub(p(c), p(a)));
        }
        if dot(fnrm, nref) >= 0.0 {
            self.idx.extend_from_slice(&[a, b, c, a, c, d]);
        } else {
            self.idx.extend_from_slice(&[a, c, b, a, d, c]);
        }
    }

    /// Area-weighted average of how well each triangle's winding agrees with
    /// its vertices' normals: 1 when every face points out (tests).
    #[cfg(test)]
    pub fn outward_share(&self) -> f32 {
        let (mut good, mut all) = (0.0, 0.0);
        for t in self.idx.chunks(3) {
            let v = |i: usize| self.verts[t[i] as usize];
            let fnrm = cross(sub(v(1).pos, v(0).pos), sub(v(2).pos, v(0).pos));
            let a = len(fnrm);
            if a < 1e-12 {
                continue;
            }
            let n = add(add(v(0).n, v(1).n), v(2).n);
            all += a;
            if dot(fnrm, n) > 0.0 {
                good += a;
            }
        }
        if all > 0.0 { good / all } else { 1.0 }
    }
}

/// A `w` x `h` quad in the xy plane facing -z (Unity's Quad), uv 0..1 with
/// +x and +y. For additive layers, drawn from both sides.
pub fn plane(w: f32, h: f32) -> MeshData {
    let c = [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)];
    let verts = c
        .iter()
        .map(|&(x, y)| Vertex { pos: [x * w, y * h, 0.0], n: [0.0, 0.0, -1.0], uv: [x + 0.5, y + 0.5] })
        .collect();
    MeshData { verts, idx: vec![0, 3, 2, 0, 2, 1] }
}

/// Kit.GridMesh: position (u, v, 0), uv 0..1 for a shader to displace.
pub fn grid(nu: usize, nv: usize) -> MeshData {
    assert!(nu > 0 && nv > 0);
    let mut m = MeshData::default();
    for y in 0..=nv {
        for x in 0..=nu {
            let (u, v) = (x as f32 / nu as f32, y as f32 / nv as f32);
            m.push([u, v, 0.0], [0.0, 0.0, -1.0], [u, v]);
            if x < nu && y < nv {
                let a = (y * (nu + 1) + x) as u32;
                let c = a + nu as u32 + 1;
                m.idx.extend_from_slice(&[a, c, a + 1, a + 1, c, c + 1]);
            }
        }
    }
    m
}

/// A horizontal plate facing up. Split the seam (and centre) so the
/// angle interpolates locally even on the last spoke. uv = turns, radius.
pub fn polar_disc(radius: f32, segments: usize, rings: usize) -> MeshData {
    assert!(segments >= 3);
    let mut m = grid(segments, rings);
    for v in &mut m.verts {
        let [u, r] = v.uv;
        let (s, c) = (u.fract() * std::f32::consts::TAU).sin_cos();
        v.pos = [c * r * radius, 0.0, s * r * radius];
        v.n = [0.0, 1.0, 0.0];
    }
    for tri in m.idx.chunks_exact_mut(3) {
        tri.swap(1, 2);
    }
    m
}

/// A box `size` centred on the origin with edges rounded by `r` (smooth
/// normals); uv planar over the top (x, z), 0..1 across the box.
pub fn rounded_box(size: V3, r: f32, seg: usize) -> MeshData {
    let h = mul(size, 0.5);
    let r = r.min(h[0].min(h[1]).min(h[2]) * 0.99);
    let axis = |half: f32| {
        let mut a = Vec::new();
        let c = |i: usize| r * (1.0 - (i as f32 / seg as f32 * std::f32::consts::FRAC_PI_2).cos());
        for i in 0..=seg {
            a.push(-half + c(i));
        }
        for i in (0..=seg).rev() {
            a.push(half - c(i));
        }
        a
    };
    let (ax, ay, az) = (axis(h[0]), axis(h[1]), axis(h[2]));
    let inner = sub(h, [r, r, r]);
    let mut m = MeshData::default();
    let mut face = |n: V3, u: V3, v: V3, au: &[f32], av: &[f32]| {
        let b = m.verts.len() as u32;
        let habs = dot(h, [n[0].abs(), n[1].abs(), n[2].abs()]);
        for &jv in av {
            for &iu in au {
                let p = add(add(mul(n, habs), mul(u, iu)), mul(v, jv));
                let c = [
                    p[0].clamp(-inner[0], inner[0]),
                    p[1].clamp(-inner[1], inner[1]),
                    p[2].clamp(-inner[2], inner[2]),
                ];
                let d = sub(p, c);
                let nn = if dot(d, d) > 1e-12 { norm(d) } else { n };
                let q = add(c, mul(nn, r));
                m.push(q, nn, [q[0] / size[0] + 0.5, q[2] / size[2] + 0.5]);
            }
        }
        let w = au.len() as u32;
        for j in 0..av.len() as u32 - 1 {
            for i in 0..w - 1 {
                m.quad(b + j * w + i, b + j * w + i + 1, b + (j + 1) * w + i + 1, b + (j + 1) * w + i, n);
            }
        }
    };
    let (x, y, z) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
    face(y, x, z, &ax, &az);
    face(mul(y, -1.0), x, z, &ax, &az);
    face(x, z, y, &az, &ay);
    face(mul(x, -1.0), z, y, &az, &ay);
    face(z, x, y, &ax, &ay);
    face(mul(z, -1.0), x, y, &ax, &ay);
    m
}

/// A tube swept along `pts` with radius `rad` per point, capped. uv.x runs
/// round the tube, uv.y along it (0..1 by point index).
pub fn tube(pts: &[V3], rad: &[f32], sides: usize) -> MeshData {
    let n = pts.len();
    let mut m = MeshData::default();
    let t0 = norm(sub(pts[1], pts[0]));
    let up = if t0[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
    let mut nrm = norm(cross(t0, up));
    for i in 0..n {
        let t = norm(sub(pts[(i + 1).min(n - 1)], pts[i.saturating_sub(1)]));
        nrm = norm(sub(nrm, mul(t, dot(nrm, t)))); // parallel transport
        let bin = cross(t, nrm);
        for j in 0..=sides {
            let a = j as f32 / sides as f32 * std::f32::consts::TAU;
            let d = add(mul(nrm, a.cos()), mul(bin, a.sin()));
            m.push(add(pts[i], mul(d, rad[i])), d, [j as f32 / sides as f32, i as f32 / (n - 1) as f32]);
        }
    }
    let w = (sides + 1) as u32;
    for i in 0..n as u32 - 1 {
        for j in 0..sides as u32 {
            let (a, b, c, d) = (i * w + j, i * w + j + 1, (i + 1) * w + j + 1, (i + 1) * w + j);
            let nref = add(m.verts[a as usize].n, m.verts[c as usize].n);
            m.quad(a, b, c, d, nref);
        }
    }
    for e in 0..2 {
        let i = if e == 0 { 0 } else { n - 1 };
        let t = if e == 0 { norm(sub(pts[0], pts[1])) } else { norm(sub(pts[n - 1], pts[n - 2])) };
        let c0 = m.verts.len() as u32;
        m.push(pts[i], t, [0.0, 0.0]);
        for j in 0..=sides {
            let p = m.verts[i * (sides + 1) + j].pos;
            m.push(p, t, [0.0, 0.0]);
        }
        for j in 0..sides as u32 {
            let p = |k: u32| m.verts[k as usize].pos;
            let fnrm = cross(sub(p(c0 + 1 + j), p(c0)), sub(p(c0 + 2 + j), p(c0)));
            if dot(fnrm, t) >= 0.0 {
                m.idx.extend_from_slice(&[c0, c0 + 1 + j, c0 + 2 + j]);
            } else {
                m.idx.extend_from_slice(&[c0, c0 + 2 + j, c0 + 1 + j]);
            }
        }
    }
    m
}

impl MeshData {
    /// Winds every triangle so its face normal agrees with its vertices'
    /// normals (for meshes built without care for winding).
    pub fn orient(mut self) -> Self {
        for t in self.idx.chunks_mut(3) {
            let v = |i: usize| self.verts[t[i] as usize];
            let fnrm = cross(sub(v(1).pos, v(0).pos), sub(v(2).pos, v(0).pos));
            let n = add(add(v(0).n, v(1).n), v(2).n);
            if dot(fnrm, n) < 0.0 {
                t.swap(1, 2);
            }
        }
        self
    }

    /// Several meshes as one (`Mesh.CombineMeshes` with identity transforms).
    pub fn combine(parts: Vec<MeshData>) -> Self {
        let mut m = MeshData::default();
        for p in parts {
            let b = m.verts.len() as u32;
            m.verts.extend(p.verts);
            m.idx.extend(p.idx.iter().map(|i| i + b));
        }
        m
    }
}

/// `LitMesh.Sphere`: a UV sphere of radius r, faces out.
pub fn sphere(r: f32, lon: usize, lat: usize) -> MeshData {
    let mut m = MeshData::default();
    for j in 0..=lat {
        let th = std::f32::consts::PI * j as f32 / lat as f32;
        for i in 0..=lon {
            let ph = std::f32::consts::TAU * i as f32 / lon as f32;
            let d = [th.sin() * ph.cos(), th.cos(), th.sin() * ph.sin()];
            m.push(mul(d, r), d, [i as f32 / lon as f32, j as f32 / lat as f32]);
        }
    }
    let w = (lon + 1) as u32;
    for j in 0..lat as u32 {
        for i in 0..lon as u32 {
            let (a, b, c, d) = (j * w + i, j * w + i + 1, (j + 1) * w + i, (j + 1) * w + i + 1);
            m.idx.extend_from_slice(&[a, b, c, b, d, c]);
        }
    }
    m.orient()
}

/// `GearMesh.Quad`: a w x d quad in the xz plane facing +y, uv 0..1.
pub fn quad_up(w: f32, d: f32) -> MeshData {
    let up = [0.0, 1.0, 0.0];
    let verts = vec![
        Vertex { pos: [-w / 2.0, 0.0, -d / 2.0], n: up, uv: [0.0, 0.0] },
        Vertex { pos: [w / 2.0, 0.0, -d / 2.0], n: up, uv: [1.0, 0.0] },
        Vertex { pos: [-w / 2.0, 0.0, d / 2.0], n: up, uv: [0.0, 1.0] },
        Vertex { pos: [w / 2.0, 0.0, d / 2.0], n: up, uv: [1.0, 1.0] },
    ];
    MeshData { verts, idx: vec![0, 2, 1, 1, 2, 3] }.orient()
}

/// `LitMesh.Resample`: n + 1 points evenly along a polyline, so a tube's
/// uv.y is its share of the length.
pub fn resample(pts: &[V3], n: usize) -> Vec<V3> {
    let d = |a: V3, b: V3| len(sub(b, a));
    let total: f32 = pts.windows(2).map(|w| d(w[0], w[1])).sum();
    let (mut j, mut acc) = (1usize, 0.0f32);
    (0..=n)
        .map(|s| {
            let want = total * s as f32 / n as f32;
            while j < pts.len() - 1 && acc + d(pts[j - 1], pts[j]) < want {
                acc += d(pts[j - 1], pts[j]);
                j += 1;
            }
            let seg = d(pts[j - 1], pts[j]);
            let t = if seg > 1e-5 { ((want - acc) / seg).clamp(0.0, 1.0) } else { 0.0 };
            lerp3(pts[j - 1], pts[j], t)
        })
        .collect()
}

/// `LitMesh.Tube`: a tube of radius r along a polyline, resampled evenly.
pub fn lit_tube(pts: &[V3], r: f32, samples: usize, sides: usize) -> MeshData {
    let p = resample(pts, samples);
    tube(&p, &vec![r; p.len()], sides)
}

/// `LitMesh.Smooth`: Chaikin corner cutting, ends kept.
pub fn smooth(pts: &[V3], iters: usize) -> Vec<V3> {
    let mut cur = pts.to_vec();
    for _ in 0..iters {
        let mut o = vec![cur[0]];
        for w in cur.windows(2) {
            o.push(lerp3(w[0], w[1], 0.25));
            o.push(lerp3(w[0], w[1], 0.75));
        }
        o.push(*cur.last().unwrap());
        cur = o;
    }
    cur
}

/// `LitMesh.Fillet`: corners bent with about `d` metres of radius.
pub fn fillet(pts: &[V3], d: f32, iters: usize) -> Vec<V3> {
    let mut dense = vec![pts[0]];
    for i in 0..pts.len() - 1 {
        let (a, b) = (pts[i], pts[i + 1]);
        let l = len(sub(b, a));
        if l < 1e-5 {
            continue;
        }
        let e = d.min(l * 0.3) / l;
        if i > 0 {
            dense.push(lerp3(a, b, e));
        }
        if i < pts.len() - 2 {
            dense.push(lerp3(a, b, 1.0 - e));
        }
        dense.push(b);
    }
    smooth(&dense, iters)
}

/// `LitMesh.Catenary`: a cable from a to b sagging by `sag`.
pub fn catenary(a: V3, b: V3, sag: f32, n: usize) -> Vec<V3> {
    (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let mut p = lerp3(a, b, t);
            p[1] -= sag * 4.0 * t * (1.0 - t);
            p
        })
        .collect()
}

/// `LitMesh.Circle`: radius r in the xy plane from the top, clockwise, closed.
pub fn circle(r: f32, n: usize, a0: f32) -> Vec<V3> {
    (0..=n)
        .map(|i| {
            let a = (a0 - 360.0 * i as f32 / n as f32).to_radians();
            [a.cos() * r, a.sin() * r, 0.0]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn displacement_grids_face_out_and_close_the_seam() {
        let m = grid(5, 3);
        assert_eq!((m.verts.len(), m.idx.len()), (24, 90));
        assert!(m.outward_share() > 0.999);
        let disc = polar_disc(16.0, 192, 72);
        assert!(disc.outward_share() > 0.999);
        for row in disc.verts.chunks_exact(193) {
            assert_eq!(row[0].pos, row[192].pos);
            assert_eq!((row[0].uv[0], row[192].uv[0]), (0.0, 1.0));
        }
    }

    #[test]
    fn kit_meshes_face_out() {
        assert!(sphere(1.0, 24, 16).outward_share() > 0.999);
        let ring = lit_tube(&circle(2.0, 160, 90.0), 0.07, 160, 16);
        assert!(ring.outward_share() > 0.99, "{}", ring.outward_share());
        let r = resample(&[[0.0; 3], [1.0, 0.0, 0.0], [1.0, 3.0, 0.0]], 4);
        assert!((r[1][0] - 1.0).abs() < 1e-5 && (r[2][1] - 1.0).abs() < 1e-5);
    }

    #[test]
    fn rounded_box_faces_out() {
        let m = rounded_box([2.0, 1.0, 3.0], 0.1, 3);
        assert!(m.outward_share() > 0.999, "{}", m.outward_share());
        let mx = m.verts.iter().map(|v| v.pos[2]).fold(f32::MIN, f32::max);
        assert!((mx - 1.5).abs() < 1e-4);
    }

    #[test]
    fn sharp_box_faces_out() {
        let m = rounded_box([7.0, 0.2, 44.0], 0.0, 1);
        assert!(m.outward_share() > 0.999, "{}", m.outward_share());
    }

    #[test]
    fn tube_faces_out() {
        let pts: Vec<V3> = (0..20).map(|i| {
            let a = i as f32 * 0.3;
            [a.cos() * 2.0, a.sin() * 2.0, 0.0]
        }).collect();
        let m = tube(&pts, &vec![0.1; 20], 10);
        assert!(m.outward_share() > 0.99, "{}", m.outward_share());
    }
}

/// A beam's cone: apex at the origin, opening along +z to radius 1 at z = 1,
/// closed by a cap there; faces out. Scale x/y by the far radius and z by
/// the length (`lit.wgsl` mode 11 marches the light inside it).
pub fn cone(sides: usize) -> MeshData {
    let mut m = MeshData::default();
    let s2 = std::f32::consts::FRAC_1_SQRT_2;
    for i in 0..=sides {
        let a = std::f32::consts::TAU * i as f32 / sides as f32;
        let (s, c) = a.sin_cos();
        let n = [c * s2, s * s2, -s2];
        m.push([0.0, 0.0, 0.0], n, [i as f32 / sides as f32, 0.0]);
        m.push([c, s, 1.0], n, [i as f32 / sides as f32, 1.0]);
    }
    for i in 0..sides as u32 {
        let (a, b, c, d) = (2 * i, 2 * i + 1, 2 * i + 3, 2 * i + 2);
        m.idx.extend_from_slice(&[a, b, c, a, c, d]);
    }
    let centre = m.verts.len() as u32;
    m.push([0.0, 0.0, 1.0], [0.0, 0.0, 1.0], [0.5, 1.0]);
    for i in 0..=sides {
        let a = std::f32::consts::TAU * i as f32 / sides as f32;
        m.push([a.cos(), a.sin(), 1.0], [0.0, 0.0, 1.0], [i as f32 / sides as f32, 1.0]);
    }
    for i in 0..sides as u32 {
        m.idx.extend_from_slice(&[centre, centre + 1 + i, centre + 2 + i]);
    }
    m.orient()
}

/// A closed regular polygon of `n` sides and circumradius `r` in the xy
/// plane, corners rounded by about `round` (a neon outline's path), first
/// corner at `a0` degrees. Starts mid-side so every corner gets rounded.
pub fn polygon(n: usize, r: f32, a0: f32, round: f32) -> Vec<V3> {
    let c = |k: usize| {
        let a = (a0 + 360.0 * k as f32 / n as f32).to_radians();
        [a.cos() * r, a.sin() * r, 0.0]
    };
    let mid = lerp3(c(0), c(1), 0.5);
    let mut pts = vec![mid];
    for k in 1..=n {
        pts.push(c(k % n));
    }
    pts.push(mid);
    if round > 0.0 { fillet(&pts, round, 3) } else { pts }
}
