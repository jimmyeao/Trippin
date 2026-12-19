//! Pack all the show's curves into one upload and one additive draw.
//! The side count and the index buffer never change. Transport the normal
//! down each curve so a vertical tangent can't flip a tentacle inside out.
use super::mesh::{MeshData, V3, Vertex, add, cross, dot, mul, norm, sub};

#[derive(Default)]
pub struct Ribbons {
    pub vertices: Vec<Vertex>,
    sides: Vec<[f32; 2]>,
    points: Vec<Point>,
    cursor: usize,
}
#[derive(Clone, Copy, Default)]
pub struct Point {
    pub pos: V3,
    pub radius: f32,
    pub hue: f32,
    pub light: f32,
}

impl Ribbons {
    pub fn mesh(&mut self, count: usize, n: usize, sides: usize) -> MeshData {
        self.sides = (0..sides)
            .map(|j| {
                let (s, c) = (j as f32 * std::f32::consts::TAU / sides as f32).sin_cos();
                [c, s]
            })
            .collect();
        self.vertices = vec![Vertex::default(); count * n * sides];
        self.points = vec![Point::default(); n];
        let mut idx = Vec::with_capacity(count * (n - 1) * sides * 6);
        for curve in 0..count {
            for i in 0..n - 1 {
                for j in 0..sides {
                    let row = (curve * n + i) * sides;
                    let (a, b, w) = ((row + j) as u32, (row + (j + 1) % sides) as u32, sides as u32);
                    idx.extend([a, b, a + w, b, b + w, a + w]);
                }
            }
        }
        MeshData { verts: self.vertices.clone(), idx }
    }

    pub fn begin(&mut self) {
        self.cursor = 0;
    }

    pub fn curve(&mut self, mut sample: impl FnMut(f32) -> Point) {
        let end = self.points.len() - 1;
        for (i, p) in self.points.iter_mut().enumerate() {
            *p = sample(i as f32 / end as f32);
        }
        let mut normal = [0.0; 3];
        for (i, p) in self.points.iter().enumerate() {
            let tangent = norm(sub(self.points[(i + 1).min(end)].pos, self.points[i.saturating_sub(1)].pos));
            normal = sub(normal, mul(tangent, dot(tangent, normal)));
            if dot(normal, normal) < 1e-6 {
                // A continuously varying seed avoids a jump in the
                // silhouette when the first tangent crosses vertical.
                normal = cross(tangent, [0.0, 0.0, 1.0]);
                if dot(normal, normal) < 1e-6 {
                    normal = cross(tangent, [1.0, 0.0, 0.0]);
                }
            }
            normal = norm(normal);
            let bin = cross(tangent, normal);
            for &[c, s] in &self.sides {
                let dir = add(mul(normal, c), mul(bin, s));
                // Normal length carries Tube.shader's extra intensity.
                self.vertices[self.cursor] = Vertex {
                    pos: add(p.pos, mul(dir, p.radius)),
                    n: mul(dir, p.light),
                    uv: [i as f32 / end as f32, p.hue],
                };
                self.cursor += 1;
            }
        }
    }
}
