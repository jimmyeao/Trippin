//! A private native show for timeline and live words. Its camera, depth and
//! bloom never enter the scene feedback pair, including on a native 3D cut.
use std::f32::consts::TAU;
use std::path::Path;

use super::mesh::{self, MeshData, V3};
use super::rx::{Rx, follow};
use super::show::{Cam, Draw, Frame, MAX_DRAWS, Pal, Show};
use super::xf::{Xf, euler};
use super::{Native, lit, neon_font};
use crate::gfx;
use crate::render::{self, Uniforms};
use crate::text::{self, TextPos};

const H: f32 = 0.85;
const ADV: f32 = neon_font::WIDTH * H + 0.20;
const SPACE: f32 = 0.45;
const GAP: f32 = 1.35;
// Include the soft glass rim around the bright 0.03-radius stroke.
const RADIUS: f32 = 0.036;
const DIST: f32 = 12.;
const FOV: f32 = 30.;
const TILT: f32 = 1.2;
const BOB: f32 = 0.04;
const HOP: f32 = 0.05;
const MARGIN: f32 = 0.055;

fn normal(c: char) -> char {
    match c {
        '’' | '‘' => '\'',
        '–' | '—' => '-',
        c if c.is_whitespace() => ' ',
        c => c.to_ascii_uppercase(),
    }
}

// Use the font as the source of truth for both mesh indices and fallback.
fn alphabet() -> &'static [char] {
    static GLYPHS: std::sync::OnceLock<Vec<char>> = std::sync::OnceLock::new();
    GLYPHS
        .get_or_init(|| ('!'..='~').filter(|c| !c.is_ascii_lowercase() && !neon_font::strokes(*c).is_empty()).collect())
}

pub fn can_spell(text: &str) -> bool {
    let mut count = 0;
    for c in text.chars().map(normal).filter(|c| *c != ' ') {
        count += 1;
        if count > MAX_DRAWS || alphabet().binary_search(&c).is_err() {
            return false;
        }
    }
    count != 0
}

pub fn accepts(spec: &text::TextSpec) -> bool {
    spec.style == text::TextStyle::Neon && can_spell(&spec.text)
}

fn glyph(c: char) -> MeshData {
    let mut parts = Vec::new();
    for stroke in neon_font::strokes(c) {
        let pts: Vec<V3> = stroke.iter().map(|p| [p[0] * H, p[1] * H, 0.]).collect();
        parts.push(if pts.len() == 2 {
            mesh::lit_tube(&pts, RADIUS, 1, 12)
        } else {
            mesh::lit_tube(&mesh::fillet(&pts, 0.05, 3), RADIUS, 64, 12)
        });
        // Round the exposed glass and seal the join on O, Q and 0. Keep
        // the far tip dark until the strike travels to that end of the tube.
        let end = pts[pts.len() - 1];
        for (tip, along) in [(pts[0], 0.), (end, 0.985)] {
            if along > 0. && mesh::len(mesh::sub(end, pts[0])) < 1e-5 {
                continue;
            }
            let mut cap = mesh::sphere(RADIUS, 12, 8);
            for v in &mut cap.verts {
                v.pos = mesh::add(v.pos, tip);
                v.uv[1] = along;
            }
            parts.push(cap);
        }
    }
    MeshData::combine(parts)
}

struct Letter {
    mesh: usize,
    pos: V3,
    delay: f32,
    colour: f32,
    emission: V3,
}

struct Sign {
    text: String,
    pos: TextPos,
    letters: Vec<Letter>,
    width: f32,
    height: f32,
    age: f32,
    fade: f32,
}

impl Sign {
    fn new(text: &str, pos: TextPos) -> Self {
        let wrapped = text::wrap_lines(text);
        let mut lines: Vec<_> = wrapped.lines().map(str::trim).filter(|s| !s.is_empty()).collect();
        // wrap_lines preserves explicit breaks. Keep any extra words on line three.
        let last;
        if lines.len() > 3 {
            last = lines[2..].join(" ");
            lines.truncate(2);
            lines.push(&last);
        }
        let gaps = lines.len().saturating_sub(1) as f32;
        let mut sign =
            Self { text: text.into(), pos, letters: Vec::new(), width: 0., height: gaps * GAP + H, age: 0., fade: 1. };
        for (i, line) in lines.iter().enumerate() {
            let width = line.chars().map(|c| if c.is_whitespace() { SPACE } else { ADV }).sum::<f32>() - 0.2;
            sign.width = sign.width.max(width);
            let mut x = -0.5 * width;
            let y = (0.5 * gaps - i as f32) * GAP - H * 0.5;
            let mut n = 0;
            for c in line.chars().map(normal) {
                if c == ' ' {
                    x += SPACE;
                    continue;
                }
                if let Ok(mesh) = alphabet().binary_search(&c) {
                    sign.letters.push(Letter {
                        mesh,
                        pos: [x, y, 0.],
                        delay: n as f32 * 0.035 + i as f32 * 0.12,
                        colour: i as f32 / gaps.max(1.),
                        emission: [0.; 3],
                    });
                }
                x += ADV;
                n += 1;
            }
        }
        sign
    }

    fn transform(&self, aspect: f32, sway: f32) -> Xf {
        let fh = 2. * DIST * (FOV.to_radians() * 0.5).tan();
        // Reserve the full motion envelope once, so the baseline never
        // pumps to accommodate a high letter. Include C/Q overhangs and commas.
        let w = self.width + 2. * (RADIUS + 0.04 * H);
        let h = self.height + 2. * (RADIUS + HOP.max(0.12 * H));
        let tilt = TILT.to_radians().sin();
        let wide = w + tilt * h;
        let tall = h + tilt * w;
        // Front of the curved tubes projects slightly larger than their axes.
        let fit = |span: f32, limit: f32| limit / (span + limit * RADIUS / DIST);
        let scale = (fh * 0.12 / H).min(fit(wide, fh * aspect * 0.86)).min(fit(tall, fh * 0.62));
        let room = fh * (0.5 - MARGIN) * (1. - scale * RADIUS / DIST) - scale * tall * 0.5 - BOB;
        let centre = (fh * 0.30).min(room.max(0.));
        let y = match self.pos {
            TextPos::Top => centre,
            TextPos::Center => 0.,
            TextPos::Bottom => -centre,
        };
        let phase = sway * TAU / 32.;
        Xf::trs([0., y + BOB * (2. * phase).sin(), 0.], euler(0., 0., TILT * phase.sin()), [scale; 3])
    }
}

#[derive(Default)]
struct Words {
    current: Option<Sign>,
    leaving: Option<Sign>,
    kick: f32,
    sway: f32,
    safe: bool,
    frame: i32,
}

impl Words {
    fn set(&mut self, cue: Option<(&str, TextPos)>) {
        let cue = cue.filter(|(t, _)| !t.trim().is_empty());
        if let (Some(s), Some((text, pos))) = (&mut self.current, cue)
            && s.text == text
        {
            s.pos = pos;
            return;
        }
        if self.current.is_some() {
            self.leaving = self.current.take();
        }
        self.current = cue.map(|(text, pos)| Sign::new(text, pos));
    }
}

impl Show for Words {
    fn shader(&self) -> &'static str {
        lit::SHADER
    }

    fn build(&mut self) -> Vec<MeshData> {
        // One immutable mesh per glyph. Cue changes only upload transforms.
        alphabet().iter().copied().map(glyph).collect()
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        out.cam = Cam { pos: [0., 0., -DIST], look: [0.; 3], fov: FOV };
        out.g[0] = [0., 0., 0., 1e5];
        let dt = dt.min(0.05);
        self.sway = (self.sway + dt * rx.bpm.max(0.2) / 60.).rem_euclid(32.);
        let a = pal.hue(0.15);
        let b = pal.hue(0.60);
        if let Some(old) = &mut self.leaving {
            old.fade -= dt / if self.current.is_some() { 0.15 } else { 0.40 };
            if old.fade <= 0. {
                self.leaving = None;
            }
        }
        if let Some(sign) = &mut self.current {
            sign.age += dt;
            for (id, l) in sign.letters.iter_mut().enumerate() {
                let mut level = 2.6 + 1.2 * self.kick;
                if !self.safe && sign.age - l.delay < 0.3 && lit::h(self.frame, id as i32 * 7 + 3) < 0.35 {
                    level *= 0.12;
                }
                l.emission = lit::scale3(lit::mix3(a, b, l.colour), level);
            }
        }
        // Release the strokes that were actually lit. Advancing the strike or
        // resampling flicker on an interrupted lyric can relight it mid-fade.
        for sign in self.current.iter().chain(&self.leaving) {
            let mut block = sign.transform(out.aspect, self.sway);
            if sign.fade < 1. {
                // Separate overlapping tubes in the depth prepass. Scale about
                // the camera so moving back a diameter leaves the image fixed.
                let dz = 2. * RADIUS;
                block = Xf::trs([0., 0., dz], super::xf::I3, [1. + dz / DIST; 3]).then(&block);
            }
            for l in &sign.letters {
                let t = sign.age - l.delay;
                if t <= 0. || out.draws.len() >= MAX_DRAWS {
                    continue;
                }
                let [r, g, b] = lit::scale3(l.emission, sign.fade);
                let mut pos = l.pos;
                let x = 0.5 + pos[0] / sign.width;
                pos[1] += HOP * self.kick * ((x * 0.8 - rx.beat_s.fract()) * TAU).sin().max(0.);
                out.draws.push(Draw {
                    mesh: l.mesh,
                    xf: block.then(&Xf::t(pos)),
                    add: false,
                    // Ask mode 4 for a separate core mask in the target's alpha.
                    p: [lit::NEON, 0., 0., 1.],
                    e: [r, g, b, (t * 4.).min(1.)],
                });
            }
        }
    }
}

struct Target {
    size: (u32, u32),
    view: wgpu::TextureView,
    bloom: gfx::Bloom,
    bg: wgpu::BindGroup,
}

impl Target {
    fn new(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, (w, h): (u32, u32)) -> Self {
        let view = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("neon words"),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: render::SCENE_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let bloom = gfx::Bloom::new(device, w, h);
        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("neon composite"),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(bloom.chain_view()) },
            ],
        });
        Self { size: (w, h), view, bloom, bg }
    }
}

// One strike and bloom for both presents. Fit the narrower aspect, at the
// taller output's pixel density. Use the configured stream size even between
// captures so a 30 Hz stream cannot change the window's layout every frame.
pub fn shared_size((w, h): (u32, u32), stream: Option<(u32, u32)>) -> (u32, u32) {
    let Some((sw, sh)) = stream else { return (w, h) };
    let height = h.max(sh);
    let width = (w * height / h).min(sw * height / sh).max(1);
    (width, height)
}

fn viewport_width((w, h): (u32, u32), (tw, th): (u32, u32)) -> f32 {
    (tw as f32 * h as f32 / th as f32).min(w as f32)
}

pub struct Layer {
    native: Native<Words>,
    layout: wgpu::BindGroupLayout,
    target: Option<Target>,
    pipe: wgpu::RenderPipeline,
    output: Option<wgpu::RenderPipeline>,
    visible: bool,
}

impl Layer {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        statics: &gfx::Statics,
        dir: &Path,
        frame_layout: &wgpu::BindGroupLayout,
        format: wgpu::TextureFormat,
    ) -> anyhow::Result<Self> {
        let native = Native::from_show(device, queue, statics, dir, "neon text", Box::<Words>::default())?;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("neon composite"),
            entries: &[0, 1].map(|binding| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }),
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("neon composite"),
            bind_group_layouts: &[Some(frame_layout), Some(&layout)],
            immediate_size: 0,
        });
        let common = std::fs::read_to_string(dir.join("common.wgsl"))?;
        let compile = |fmt| {
            render::compile_pipeline_entries(
                device,
                &common,
                &dir.join("text.wgsl"),
                &pl,
                fmt,
                Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                ("vs_main", "fs_neon"),
            )
        };
        let pipe = compile(format)?;
        let out = crate::output::OUT_FORMAT;
        let output = (out != format).then(|| compile(out)).transpose()?;
        Ok(Self { native, layout, target: None, pipe, output, visible: false })
    }

    pub fn set(&mut self, words: Option<(&str, TextPos)>, wall: bool) {
        if wall {
            // Even a fading word would double the sign on the wall.
            *self.native.show = Words::default();
        } else {
            self.native.show.set(words);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn encode(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        size: (u32, u32),
        u: &Uniforms,
        pal: &Pal,
        safe: bool,
        frame: u64,
    ) {
        let s = &mut self.native.show;
        self.visible = s.current.is_some() || s.leaving.is_some();
        if !self.visible {
            s.kick = 0.;
            return;
        }
        s.safe = safe;
        s.frame = frame as i32;
        s.kick = follow(s.kick, u.kick.clamp(0., 1.), 18., 4., u.dt.clamp(0., 0.05));
        // At small preview sizes a moving tube can be just one pixel wide.
        // Four samples per output pixel, resolved by the composite sampler.
        let (w, h) = size;
        let size = if w.max(h) <= 960 && w.min(h) <= 540 { (2 * w, 2 * h) } else { size };
        if self.target.as_ref().is_none_or(|t| t.size != size) {
            self.target = Some(Target::new(device, &self.layout, size));
        }
        let target = self.target.as_ref().unwrap();
        self.native.encode(device, queue, enc, &target.view, size, u, pal, frame);
        target.bloom.encode(device, enc, &target.view);
    }

    pub fn composite(&self, pass: &mut wgpu::RenderPass<'_>, frame: &wgpu::BindGroup, size: (u32, u32), output: bool) {
        if !self.visible {
            return;
        }
        let target = self.target.as_ref().unwrap();
        let (w, h) = (size.0 as f32, size.1 as f32);
        let width = viewport_width(size, target.size);
        // Keep the vertical anchor and centre the unstretched sign. Restore
        // the full viewport for any SDF text in the other timeline lane.
        if width < w {
            pass.set_viewport((w - width) * 0.5, 0., width, h, 0., 1.);
        }
        pass.set_pipeline(if output { self.output.as_ref().unwrap_or(&self.pipe) } else { &self.pipe });
        pass.set_bind_group(0, frame, &[]);
        pass.set_bind_group(1, &target.bg, &[]);
        pass.draw(0..3, 0..1);
        if width < w {
            pass.set_viewport(0., 0., w, h, 0., 1.);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_and_stream_share_a_sign_without_stretching_or_cropping() {
        let stream = (1920, 1080);
        for window in [(540, 960), (1080, 1920), (2560, 1080), (1024, 768), (1280, 720)] {
            assert_eq!(shared_size(window, None), window);
            let target = shared_size(window, Some(stream));
            assert_eq!(target.1, window.1.max(stream.1));
            for size in [window, stream] {
                let width = viewport_width(size, target);
                assert!(width <= size.0 as f32);
                assert!((width / size.1 as f32 - target.0 as f32 / target.1 as f32).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn only_complete_neon_cues_use_the_tubes() {
        let mut cue = text::TextSpec { text: "Don’t stop — 123!".into(), ..Default::default() };
        for style in text::TextStyle::ALL {
            cue.style = style;
            assert_eq!(accepts(&cue), style == text::TextStyle::Neon);
        }
        assert!(!can_spell("   "));
        assert!(!can_spell("ÉTÉ"));
        assert!(!can_spell(&"A".repeat(MAX_DRAWS + 1)));
    }

    #[test]
    fn full_lyric_keeps_every_letter_across_three_palette_lines() {
        let lyric = "THERE GOES MY MIND, THERE GOES MY ARMOR AND MY HEART";
        let sign = Sign::new(lyric, TextPos::Bottom);
        let lines: Vec<_> = sign.letters.chunk_by(|a, b| a.colour == b.colour).collect();
        assert_eq!(lines.len(), 3);
        for (i, line) in lines.iter().enumerate() {
            assert_eq!(line[0].colour, i as f32 * 0.5);
            assert_eq!(line[0].delay, i as f32 * 0.12);
        }
        let spelled: String = sign.letters.iter().map(|l| alphabet()[l.mesh]).collect();
        assert_eq!(spelled, lyric.replace(' ', ""));
    }

    #[test]
    fn three_lines_fit_at_either_edge_including_tilt_bounce_and_glass() {
        let mut words = Words { kick: 1., safe: true, ..Default::default() };
        let meshes = words.build();
        let mut frame = Frame::default();
        let pal = Pal(vec![[1.; 3]; 8]);
        let mut rx = Rx::default();
        for aspect in [16. / 9., 9. / 16.] {
            frame.aspect = aspect;
            let vp = super::super::pass::view_proj([0., 0., -DIST], [0.; 3], FOV, aspect);
            for pos in [TextPos::Top, TextPos::Bottom] {
                for text in ["Q\nC\nQ,", "IN THIS\nWHITE WAVE\nOF SILENCE", "CANNOT FIT THIS LONG LINE?\nIN\nFRAME,"] {
                    words.current = Some(Sign::new(text, pos));
                    let sign = words.current.as_mut().unwrap();
                    sign.age = 5.;
                    for beat in 0..32 {
                        words.sway = beat as f32;
                        rx.beat_s = beat as f32 * 0.31;
                        frame.begin();
                        words.frame(&rx, &pal, 0., &mut frame);
                        assert!(!frame.draws.is_empty());
                        let mut bounds = [1.0_f32, -1.0_f32];
                        for d in &frame.draws {
                            for v in &meshes[d.mesh].verts {
                                let [x, y, z] = d.xf.point(v.pos);
                                let clip = |i: usize| vp[0][i] * x + vp[1][i] * y + vp[2][i] * z + vp[3][i];
                                assert!(clip(0).abs() <= 0.86 * clip(3));
                                let y = clip(1) / clip(3);
                                assert!(y.abs() <= 1. - 2. * MARGIN);
                                bounds[0] = bounds[0].min(y);
                                bounds[1] = bounds[1].max(y);
                            }
                        }
                        let centre = (bounds[0] + bounds[1]) * 0.5;
                        assert!(if pos == TextPos::Top { centre > 0.25 } else { centre < -0.25 });
                    }
                }
            }
        }
    }

    #[test]
    fn interrupted_strike_only_fades_the_visible_strokes() {
        let mut words = Words::default();
        let mut f = Frame::default();
        let rx = Rx::default();
        let pal = Pal(vec![[1.; 3]; 8]);
        words.set(Some(("SILENCE", TextPos::Center)));
        words.frame(&rx, &pal, 0.05, &mut f);
        let mut last: Vec<_> = f.draws.iter().map(|d| d.e).collect();
        assert_eq!(last.len(), 2);
        words.set(None);
        words.kick = 1.;
        for i in 1..8 {
            f.begin();
            words.frame = i;
            words.frame(&rx, &pal, 0.05, &mut f);
            assert_eq!(f.draws.len(), last.len());
            for (draw, prev) in f.draws.iter().zip(&mut last) {
                assert_eq!(draw.e[3], prev[3]);
                assert!((0..3).all(|j| draw.e[j] < prev[j]));
                *prev = draw.e;
            }
        }
    }

    #[test]
    fn replacement_is_in_front_without_moving_the_old_sign_on_screen() {
        let mut words = Words::default();
        let meshes = words.build();
        let mut f = Frame::default();
        let rx = Rx::default();
        let pal = Pal(vec![[1.; 3]; 8]);
        words.set(Some(("O", TextPos::Bottom)));
        words.frame(&rx, &pal, 0.05, &mut f);
        let before = f.draws[0].xf;
        words.set(Some(("I", TextPos::Bottom)));
        words.sway = 0.;
        f.begin();
        words.frame(&rx, &pal, 0.05, &mut f);
        let [new, old] = f.draws.as_slice() else { panic!("expected both signs") };
        let far = meshes[new.mesh].verts.iter().map(|v| new.xf.point(v.pos)[2]).fold(f32::MIN, f32::max);
        for v in &meshes[old.mesh].verts {
            let a = before.point(v.pos);
            let b = old.xf.point(v.pos);
            assert!(b[2] > far);
            for i in 0..2 {
                assert!((a[i] / (DIST + a[2]) - b[i] / (DIST + b[2])).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn changing_position_keeps_the_strike_and_replacement_fades_faster() {
        let mut w = Words::default();
        let mut f = Frame::default();
        let pal = Pal(vec![[1.; 3]; 8]);
        let rx = Rx::default();
        w.set(Some(("ONE", TextPos::Top)));
        w.frame(&rx, &pal, 0.04, &mut f);
        w.set(Some(("ONE", TextPos::Bottom)));
        assert_eq!(w.current.as_ref().unwrap().age, 0.04);
        assert!(w.leaving.is_none());
        w.set(Some(("TWO", TextPos::Center)));
        for _ in 0..4 {
            w.frame(&rx, &pal, 0.05, &mut f);
        }
        assert!(w.leaving.is_none());
        for _ in 0..7 {
            w.set(None);
            w.frame(&rx, &pal, 0.05, &mut f);
        }
        assert!(w.leaving.is_some());
        w.frame(&rx, &pal, 0.05, &mut f);
        assert!(w.leaving.is_none());
    }
}
