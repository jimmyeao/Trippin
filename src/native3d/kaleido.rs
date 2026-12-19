use super::{
    lit::h,
    mesh::*,
    rx::Rx,
    show::{Frame, Geometry, Pal, Show},
};

use super::{
    maps::{Map, view},
    private::{Factory, Mode, Passes},
};
const N: usize = 110;

pub fn build(b: &Factory<'_>, p: &mut Passes, q: &wgpu::Queue, s: &crate::gfx::Statics) -> anyhow::Result<()> {
    use wgpu::BindingResource::{Sampler, TextureView as T};
    let rt = b.texture("kaleidoscope", [1024, 1024, 1], wgpu::TextureUsages::RENDER_ATTACHMENT);
    let a = view(b.d, q, s, Map::Dichroic)?;
    let c = view(b.d, q, s, Map::Stained)?;
    let mirror = b.d.create_sampler(&wgpu::SamplerDescriptor {
        address_mode_u: wgpu::AddressMode::MirrorRepeat,
        address_mode_v: wgpu::AddressMode::MirrorRepeat,
        min_filter: wgpu::FilterMode::Linear,
        mag_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..Default::default()
    });
    let back = b.layer("vs_full", "fs_back", Mode::Lightbox, &[b.frame(), (1, Sampler(&mirror)), (2, T(a))], 3, 1);
    let shards = b.layer(
        "vs_shard",
        "fs_shard",
        Mode::Filter,
        &[b.frame(), (1, Sampler(&mirror)), (2, T(a)), (3, T(c))],
        84,
        N as u32,
    );
    p.layers.push(b.layer(
        "vs_full",
        "fs_fold",
        Mode::Solid,
        &[b.frame(), (1, Sampler(&b.linear())), (2, T(&rt))],
        3,
        1,
    ));
    p.chamber = Some((rt, vec![back, shards]));
    Ok(())
}

pub struct Kaleido {
    k: [f32; 8],
    prev: Option<f32>,
    turn: f32,
    roll: f32,
    velocity: f32,
    push: f32,
    order: [i32; N],
}
impl Default for Kaleido {
    fn default() -> Self {
        // The chamber looks down +Z. Axial order never changes as
        // the cloud expands, so one back-to-front sort suffices.
        let mut order: [i32; N] = std::array::from_fn(|i| i as i32);
        order.sort_unstable_by(|&a, &b| h(b, 3).total_cmp(&h(a, 3)));
        Self { k: [8., 1., 1., 1., 1., 1., 1., 0.], prev: None, turn: 0., roll: 0., velocity: 0., push: 0., order }
    }
}
impl Show for Kaleido {
    fn shader(&self) -> &'static str {
        "kaleido.wgsl"
    }
    fn geometry(&self) -> Geometry {
        Geometry::Screen
    }
    fn build(&mut self) -> Vec<MeshData> {
        Vec::new()
    }
    fn params(&self) -> Vec<crate::showparams::ParamDef> {
        use super::stage::param;
        vec![
            param("segments", "Segments", 4., 16., 8.),
            param("spin", "Spin", 0., 3., 1.),
            param("tumble", "Tumble", 0., 3., 1.),
            param("spreadAmt", "Shard spread", 0.5, 2., 1.),
            param("zoom2", "Zoom", 0.5, 2., 1.),
            param("glints", "Glints", 0., 3., 1.),
            param("split", "Colour split", 0., 3., 1.),
            param("hue", "Colour", 0., 1., 0.),
        ]
    }
    fn set_params(&mut self, v: &[f32]) {
        for (a, b) in self.k.iter_mut().zip(v) {
            *a = *b;
        }
    }
    fn cut_in(&mut self) {
        self.prev = None;
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        let [segments, spin, tumble, spread, zoom, glints, split, hue] = self.k;
        let d = super::scenery::clock_delta(&mut self.prev, rx.clk);
        let swing = (rx.phrase * 0.5).sin();
        self.turn += d * 0.06 * spin * swing;
        if rx.kick_onset && rx.calm < 0.6 {
            self.velocity += 0.8 + 0.8 * rx.bass_fast;
        }
        // The kick changes angular speed so no shard jumps on that frame.
        self.roll += d * 0.12 * tumble + self.velocity * 0.375 * dt;
        self.velocity *= (-dt * 2.5).exp();
        self.push = super::rx::follow(self.push, rx.bass_fast, 10., 3., dt);
        let t = super::lit::smooth01(rx.beat_s.rem_euclid(32.).min(1.));
        let mode = if rx.beat_s.rem_euclid(64.) < 32. { 1. - t } else { t };
        out.g[0] = [segments.round(), self.turn, mode, out.aspect];
        out.g[1] = [
            zoom * (0.9 + 0.18 * self.push) * (1. + 0.25 * rx.calm),
            split,
            rx.gain(0.8, 1.25),
            glints * (0.6 + 1.4 * rx.high_fast),
        ];
        out.g[2] =
            [self.roll, swing, spread * (1. - 0.45 * rx.calm) * (0.8 + 0.5 * self.push + 0.4 * rx.impact), rx.lum];
        out.g[3] = [rx.high_fast, 0., 0., 0.];
        for (i, &seed) in self.order.iter().enumerate() {
            let [r, g, b] = pal.hue(hue + h(seed, 22) * 0.7 + 0.1 * swing);
            out.g[4 + i] = [r, g, b, seed as f32];
        }
    }
}
