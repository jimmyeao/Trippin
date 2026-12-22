use super::*;

// A fractured double pyramid. Keep hard normals and barycentric UVs
// so the glass shader can light the bevel of each individual facet.
pub(super) fn shard() -> MeshData {
    let mut m = MeshData::default();
    let edge = [
        [0.48, 0., -0.13],
        [0.12, 0.4, 0.11],
        [-0.5, 0.08, -0.16],
        [-0.13, -0.44, 0.05],
    ];
    for apex in [[0.21, 0.14, 0.86], [-0.16, -0.07, -0.73]] {
        for j in 0..4 {
            let (a, b) = (edge[j], edge[(j + 1) % 4]);
            let mut n = norm(cross(sub(a, apex), sub(b, apex)));
            if mesh::dot(n, apex) < 0. {
                n = mul(n, -1.);
            }
            for (pos, uv) in [(apex, [0., 0.]), (a, [1., 0.]), (b, [0., 1.])] {
                m.idx.push(m.verts.len() as u32);
                m.verts.push(Vertex { pos, n, uv });
            }
        }
    }
    m.orient()
}

impl Stage<'_> {
    pub(super) fn shards(&mut self) {
        orbit(self.o, ZERO, 6.3, 0.33 * self.t.sin(), 0.17 * self.m.sin());
        self.light(ZERO, 1.);
        let glow = mix(self.c, STEEL_BLUE, 0.52);
        self.sphere(ZERO, 0.37 + 0.17 * self.k, PLASMA, glow);
        self.o.glow(ZERO, 2.8, mul(glow, 0.68));
        let spin = Xf::tr(ZERO, euler(17. * self.m.sin(), self.t.to_degrees(), 18.));
        let scatter = (1. - 0.87 * self.rx.calm) * (1. - 0.56 * self.rx.tension);
        for i in 0..2400 {
            let id = i as f32;
            let h = hash(i * 9);
            let s = hash(i * 9 + 1);
            let y = 2. * (id + 0.5) / 2400. - 1.;
            let a = id * 2.3999631;
            let r = (1. - y * y).sqrt();
            let dir = [r * a.cos(), y, r * a.sin()];
            let spec = self.rx.spec_at(s);
            let blast = (0.46 * self.k + 0.84 * self.drop + 0.37 * spec) * (0.32 + h);
            let radius = 0.76 + scatter * (0.19 + 1.03 * h * h) + blast + 0.11 * (a + self.b).cos();
            let p = mul(dir, radius);
            let w = 0.027 + 0.161 * s.powi(4);
            let twist = s * 360. + self.m.sin() * 24. + blast * 70.;
            let xf = spin
                .then(&Xf::tr(p, look_rotation(dir, [0., 1., 0.])))
                .then(&Xf::trs(
                    ZERO,
                    euler(
                        52. * scatter * (a + self.m + h * TAU).cos(),
                        13. * self.b.sin(),
                        twist,
                    ),
                    [w, w * 0.67, 0.081 + 0.22 * s * s + 0.109 * blast],
                ));
            self.part(SPECIAL, xf, GLASS, mix(glow, self.a, h * h), h);
        }
    }

    pub(super) fn cube(&mut self) {
        orbit(
            self.o,
            ZERO,
            7.21,
            0.35 * self.t.sin(),
            0.32 + 0.14 * self.m.cos(),
        );
        let body = Xf::tr(
            ZERO,
            euler(
                12. * self.m.sin(),
                self.t.to_degrees() + 29.,
                9. * self.b.cos(),
            ),
        );
        let cycle = 0.5 + 0.5 * (2. * self.t).cos();
        // A phrase on a steady track can still open the cube. The pulse
        // and its derivative both reach zero at the phrase boundary.
        let phase = self.rx.beat_s.rem_euclid(32.);
        let release = (PI * (phase / 6.).min(1.)).sin().powi(2);
        let blast = self
            .drop
            .max(release * 0.81 * (1. - self.rx.tension) * (1. - self.rx.calm));
        let split = 0.74 * cycle * (1. - self.rx.tension) + blast;
        self.light(ZERO, 1.4);
        for y in -6..=6 {
            let band = (y + 6) as f32 / 12.;
            let note = self.rx.spec_at(band);
            let wave = (self.m + band * TAU).sin();
            let turn = (split * (0.43 + note * 0.22) + self.k * 0.115) * wave;
            let layer = body.then(&Xf::tr(ZERO, euler(0., turn.to_degrees(), 0.)));
            let col = mix(self.a, self.c, band);
            for z in -6..=6 {
                for x in -6..=6 {
                    let p = [x as f32, y as f32, z as f32];
                    let id = ((x + 6) + 13 * (z + 6) + 169 * (y + 6)) as u32;
                    let h = hash(id);
                    let gap = 0.009 * note + 0.035 * self.k + 0.024 * split;
                    let burst = blast * h * h + 0.12 * split * note;
                    let offset = mul(p, 0.163 + gap + 0.19 * burst);
                    let angle = burst * 121.;
                    let xf = layer.then(&Xf::trs(
                        offset,
                        euler(angle * h, angle, angle * (h - 0.5)),
                        [0.157; 3],
                    ));
                    // Chase along the diagonals, with the frequency tied to the layer.
                    let chase = (0.47 * (x + z) as f32 + band * TAU - self.m * 2.).cos();
                    let power = 0.27 + 0.87 * note + 0.23 * wave + 0.22 * h + 0.44 * chase;
                    self.part(SPECIAL, xf, TILE, col, power);
                }
            }
        }
    }

    pub(super) fn rain(&mut self, clock: f64, strike: u32) {
        let width = self.o.aspect.clamp(0.4, 1.);
        let swing = 0.49 * self.t.sin() * width;
        self.o.cam = Cam {
            pos: [swing, 0.79 + 0.15 * self.t.cos(), -4.2],
            look: [swing * 0.45, 0.44, 0.],
            fov: 38.,
        };
        self.solid(
            PLANE,
            Xf::trs([0., 0., 5.], euler(90., 0., 0.), [34., 24., 1.]),
            WATER,
        );
        // Real lamps share positions with the wet surface's reflection lobes.
        for j in -5..=5 {
            let i = j as f32;
            let x = i * (1.18 + 0.17 * self.k) + 0.48 * self.b.sin();
            let col = mix(self.a, self.c, 0.5 + 0.5 * (self.m + i * 1.74).sin());
            let h = 0.7 + 0.72 * (i * 1.37).cos().abs() + self.rx.spec_at((i + 5.) / 10.);
            self.o.g[(j + 12) as usize][0] = h;
            self.bar(
                Xf::trs([x, 0.48 + h, 5.], I3, [0.093, h * 2., 0.1]),
                mul(col, 4.),
            );
            self.o.glow([x, 0.48, 4.92], 2., mul(col, 0.51));
        }
        let wind = 0.11 * self.t.sin();
        for j in 0..1400 {
            let x = (hash(j * 3) - 0.5) * 9.;
            let z = hash(j * 3 + 1) * 7.6 - 3.;
            let seed = hash(j * 3 + 2);
            let phase = (self.t / TAU * (16. + (seed * 6.).floor()) + seed).fract();
            let h = 3.4 * (1. - phase * phase);
            let p = [x + wind * h, h, z];
            let r = 0.003 + 0.009 * seed * seed;
            let col = mix(self.a, self.c, seed);
            self.part(
                SPECIAL,
                Xf::trs(
                    p,
                    euler(0., 0., -wind.to_degrees()),
                    [r, r * (1.4 + 5. * phase), r],
                ),
                DROP,
                col,
                0.,
            );
        }
        // g[18..22] are the four kick fronts. Keep the same world-space
        // origin when a newer kick pushes an older one down the queue.
        for (j, age) in self.o.g[6].into_iter().enumerate() {
            self.o.g[18 + j] = [0.; 4];
            if age >= 0. {
                let id = strike.wrapping_sub(j as u32);
                let side = if id % 2 == 0 { 1. } else { -1. };
                let across = side * (0.12 + 0.54 * width * hash(id ^ 137));
                let z = -1.28 + 2.34 * hash(id ^ 197);
                let size = (0.78 + 0.19 * hash(id ^ 463)) * width.sqrt();
                self.splash(18 + j, id, across, z, age, size);
            }
        }

        // Stagger smaller drops even between kicks. Jump across the pool
        // in coprime steps so consecutive contacts rarely overlap.
        // Each slot changes position only after its last ripple has faded.
        for j in 0..13u32 {
            let cycle = clock / 1.8 + (j as f64 + 0.63 * f64::from(hash(j + 41))) / 13.;
            let age = cycle.fract() as f32 * 1.8 - 0.48;
            let id = (cycle as u32).wrapping_mul(13).wrapping_add(j + 1000);
            let lane = (j * 5 % 13) as f32;
            let across = (lane - 6.) * 0.125 + (hash(id) - 0.5) * 0.14;
            let z = -1.96 + 4.07 * hash(id ^ 71);
            self.splash(22 + j as usize, id, across, z, age, 0.28 + 0.22 * hash(id ^ 79));
        }
    }

    fn splash(&mut self, slot: usize, id: u32, across: f32, z: f32, age: f32, scale: f32) {
        // Place impacts across the visible width at this depth. The
        // moving camera can pass them without dragging the water along.
        let half_width = (z - self.o.cam.pos[2]) * (0.5 * self.o.cam.fov).to_radians().tan();
        let x = across * half_width * self.o.aspect;
        // Ballistic flight time grows with the square root of height.
        // The wet surface uses exactly the same centre, age and scale.
        let root = scale.sqrt();
        let t = age / root;
        self.o.g[slot] = [x, z, t, scale];
        if age < 0. {
            let h = 3.4 * (1. - (1. + age / 0.48).powi(2));
            let wind = 0.11 * self.t.sin();
            let r = 0.035 * scale;
            self.part(
                SPECIAL,
                Xf::trs([x + wind * h, h, z], euler(0., 0., -wind.to_degrees()), [r, r * 4., r]),
                DROP,
                mix(self.a, self.c, hash(id)),
                0.,
            );
            return;
        }
        if t >= 0.84 {
            return;
        }
        let life = t / 0.84;
        let count = if slot < 22 { 96 } else { 44 };
        for i in 0..count {
            let h = hash(id.wrapping_mul(113).wrapping_add(i));
            let a = (i as f32 + h * 0.47) * TAU / count as f32;
            let r = scale * (0.08 + life * (1.07 + 0.62 * h));
            let height = scale * 4. * life * (1. - life) * (0.12 + 0.48 * h * h);
            let size = 0.023 * root * (1. - life) * (0.41 + 0.88 * h);
            self.part(
                BEAD,
                Xf::trs([x + r * a.cos(), height, z + r * a.sin()], I3, [size, size * 1.7, size]),
                DROP,
                mix(self.a, self.c, h),
                slot as f32,
            );
        }
    }

    pub(super) fn gravity(&mut self) {
        orbit(
            self.o,
            ZERO,
            6.35,
            0.23 * self.t.sin(),
            0.46 + 0.13 * self.m.sin(),
        );
        let well = Xf::tr(ZERO, euler(0., 0., -14. + 6. * self.t.sin()));
        self.solid(
            PLANE,
            well.then(&Xf::trs(ZERO, euler(90., 0., 0.), [3.75, 3.75, 1.])),
            DISK,
        );
        self.light(ZERO, 1.1);
        let hot = mix(AMBER, self.a, 0.22);
        self.sphere(ZERO, 0.48 + 0.08 * self.k, DARK, hot);
        self.o.glow([0., 0.05, 0.], 2.4, mul(hot, 0.55));
        for j in 0..5400 {
            let id = j as f32;
            let h = hash(j * 4);
            let s = hash(j * 4 + 1);
            let d = hash(j * 4 + 2);
            // Each winding completes an integral number of laps per clock wrap.
            let x = (s - self.t / TAU * 2.).rem_euclid(1.);
            let fade = (x * (1. - x) * 13.).clamp(0., 1.);
            let a = id % 5. * TAU / 5. + self.b + 8.4 * x + 0.74 * h;
            let note = self.rx.spec_at(h);
            let r = 0.48 + x * (2.45 - 0.41 * self.rx.bass_fast) + 0.24 * d + 0.21 * self.k;
            let height =
                (d - 0.5) * (0.083 + 0.39 * h * h + 0.26 * note) + 0.081 * (a * 2. + self.m).sin();
            let p = [r * a.cos(), height, r * a.sin()];
            let size = 0.003 + 0.013 * h * h;
            let scale = [size, size, 0.014 + 0.057 * d * d + 0.027 * note];
            let xf = well.then(&Xf::trs(
                p,
                euler(0., -a.to_degrees(), 0.),
                mul(scale, fade.max(0.001)),
            ));
            self.part(SPECIAL, xf, LAVA, mix(hot, self.c, 0.52 * x), h);
        }
    }
}
