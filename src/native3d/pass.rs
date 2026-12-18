//! The GPU side of a native show: its meshes, one pipeline with depth, and
//! a pass that draws the show's frame into the scene target (HDR,
//! `SCENE_FORMAT`) before the scene pass, which then layers the dancer,
//! accent and transitions on top as for any scene.

use std::path::Path;

use anyhow::{Result, anyhow};

use super::mesh::{MeshData, V3, Vertex, cross, dot, norm, sub};
use super::rx::{Drops, Feed, Rx, SpecPeak};
use super::show::{Draw, Frame, GLOBALS, MAX_DRAWS, Pal, Show};
use crate::link::SpeedClocks;
use crate::render::{SCENE_FORMAT, Uniforms};
use crate::showparams::Tweak;

const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const NEAR: f32 = 0.1;
const FAR: f32 = 900.0;

/// `// @native <show>` in a scene header: the native show it draws.
pub fn header_native(body: &str) -> Option<String> {
    body.lines().take(8).find_map(|l| {
        let i = l.find("@native")?;
        l[i + "@native".len()..].split_whitespace().next().map(str::to_string)
    })
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct FrameU {
    view_proj: [[f32; 4]; 4],
    cam: [f32; 4],
    g: [[f32; 4]; GLOBALS],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct DrawU {
    /// Rows of the 3x4 model matrix.
    m: [[f32; 4]; 3],
    /// Rows of its normal matrix.
    n: [[f32; 4]; 3],
    p: [f32; 4],
    e: [f32; 4],
}

struct GpuMesh {
    vb: wgpu::Buffer,
    ib: wgpu::Buffer,
    n: u32,
}

/// Left-handed look-at (Unity's: y up, +z forward) times a perspective
/// projection onto wgpu's clip space (depth 0..1). Column-major.
pub fn view_proj(pos: V3, look: V3, fov_deg: f32, aspect: f32) -> [[f32; 4]; 4] {
    let f = norm(sub(look, pos));
    let r = norm(cross([0.0, 1.0, 0.0], f));
    let u = cross(f, r);
    let t = 1.0 / (fov_deg.to_radians() * 0.5).tan();
    let (sx, sy) = (t / aspect, t);
    let a = FAR / (FAR - NEAR);
    let b = -NEAR * FAR / (FAR - NEAR);
    // Rows of the combined matrix: clip = M * (p, 1).
    let rows = [
        [r[0] * sx, r[1] * sx, r[2] * sx, -dot(r, pos) * sx],
        [u[0] * sy, u[1] * sy, u[2] * sy, -dot(u, pos) * sy],
        [f[0] * a, f[1] * a, f[2] * a, -dot(f, pos) * a + b],
        [f[0], f[1], f[2], -dot(f, pos)],
    ];
    std::array::from_fn(|c| std::array::from_fn(|r| rows[r][c]))
}

/// A show's meshes on the GPU (an empty one draws nothing).
fn upload(device: &wgpu::Device, meshes: Vec<MeshData>) -> Vec<GpuMesh> {
    use wgpu::util::DeviceExt;
    meshes
        .into_iter()
        .map(|m| {
            let (verts, idx) = if m.idx.is_empty() { (vec![Vertex::default(); 3], vec![0u32; 3]) } else { (m.verts, m.idx) };
            GpuMesh {
                vb: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("native3d vb"),
                    contents: bytemuck::cast_slice(&verts),
                    usage: wgpu::BufferUsages::VERTEX,
                }),
                ib: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("native3d ib"),
                    contents: bytemuck::cast_slice(&idx),
                    usage: wgpu::BufferUsages::INDEX,
                }),
                n: idx.len() as u32,
            }
        })
        .collect()
}

pub struct Native {
    pub name: String,
    show: Box<dyn Show>,
    rx: Rx,
    drops: Drops,
    peak: SpecPeak,
    frame: Frame,
    pre: wgpu::RenderPipeline,
    pipe: wgpu::RenderPipeline,
    add: wgpu::RenderPipeline,
    frame_buf: wgpu::Buffer,
    draw_buf: wgpu::Buffer,
    stride: u64,
    bg: wgpu::BindGroup,
    meshes: Vec<GpuMesh>,
    depth: Option<(wgpu::TextureView, u32, u32)>,
    /// The show was off air last frame: cut in.
    on_air_at: Option<u64>,
    /// Speed, Reactivity and the show's own knobs (`set_tweak`).
    tweak: Tweak,
    clocks: SpeedClocks,
}

impl Native {
    pub fn new(device: &wgpu::Device, shader_dir: &Path, name: &str) -> Result<Self> {
        let mut show = super::show::by_name(name).ok_or_else(|| anyhow!("no native show {name}"))?;
        let path = shader_dir.join("native3d").join(show.shader());
        let src = std::fs::read_to_string(&path).map_err(|e| anyhow!("{}: {e}", path.display()))?;
        let module = wgpu::naga::front::wgsl::parse_str(&src).map_err(|e| anyhow!(e.emit_to_string(&src)))?;
        wgpu::naga::valid::Validator::new(wgpu::naga::valid::ValidationFlags::all(), wgpu::naga::valid::Capabilities::all())
            .validate(&module)
            .map_err(|e| anyhow!(e.emit_to_string(&src)))?;

        let stride = (std::mem::size_of::<DrawU>() as u64)
            .next_multiple_of(device.limits().min_uniform_buffer_offset_alignment as u64);
        let frame_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("native3d frame"),
            size: std::mem::size_of::<FrameU>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let draw_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("native3d draws"),
            size: stride * MAX_DRAWS as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let vis = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("native3d"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: vis,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: vis,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<DrawU>() as u64),
                    },
                    count: None,
                },
            ],
        });
        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("native3d"),
            layout: &bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: frame_buf.as_entire_binding() },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &draw_buf,
                        offset: 0,
                        size: wgpu::BufferSize::new(std::mem::size_of::<DrawU>() as u64),
                    }),
                },
            ],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("native3d"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let sm = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: path.to_str(),
            source: wgpu::ShaderSource::Wgsl(src.into()),
        });
        // A depth-only pre-pass, then the lit pass shading only what's
        // visible: the floor, walls and portal frames overlap, and every
        // hidden fragment ran the whole line-light loop.
        let vb_layout = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2],
        })];
        let prim = wgpu::PrimitiveState {
            // Outward faces are clockwise through the left-handed camera.
            front_face: wgpu::FrontFace::Cw,
            cull_mode: Some(wgpu::Face::Back),
            ..Default::default()
        };
        let pre = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("native3d depth"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &sm,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &vb_layout,
            },
            primitive: prim,
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: None,
            multiview_mask: None,
            cache: None,
        });
        let add = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("native3d add"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &sm,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &vb_layout,
            },
            primitive: wgpu::PrimitiveState { cull_mode: None, ..prim },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &sm,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: SCENE_FORMAT,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent::REPLACE,
                    }),
                    write_mask: wgpu::ColorWrites::COLOR,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("native3d"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &sm,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &vb_layout,
            },
            primitive: prim,
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &sm,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: SCENE_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        if let Some(e) = pollster::block_on(scope.pop()) {
            return Err(anyhow!("{}: {e}", path.display()));
        }
        let meshes = upload(device, show.build());
        Ok(Self {
            name: name.to_string(),
            show,
            rx: Rx::default(),
            drops: Drops::default(),
            peak: SpecPeak::default(),
            frame: Frame::default(),
            pre,
            pipe,
            add,
            frame_buf,
            draw_buf,
            stride,
            bg,
            meshes,
            depth: None,
            on_air_at: None,
            tweak: Tweak::default(),
            clocks: SpeedClocks::default(),
        })
    }

    /// The sign line for a sign show (main.rs, as the Unity link's `text`).
    pub fn set_text(&mut self, t: &str) {
        self.show.set_text(t);
    }

    /// The show controls for the next frames (`showparams::tweak`).
    pub fn set_tweak(&mut self, t: &Tweak) {
        if *t != self.tweak {
            self.tweak = t.clone();
        }
    }

    /// Steps the show and draws it into `target` (w x h, `SCENE_FORMAT`).
    /// `frame_no` counts rendered frames: a gap means the show was off air,
    /// so it cuts in afresh. `speed`/`react` are its Speed and Reactivity.
    #[allow(clippy::too_many_arguments)]
    pub fn encode(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        (w, h): (u32, u32),
        u: &Uniforms,
        pal: &Pal,
        frame_no: u64,
    ) {
        let dt = u.dt.clamp(0.0, 0.25);
        // Speed re-integrates flow and the energy clocks, as the Unity
        // link does; Reactivity shapes the levels (TrippinLink.ApplyReact).
        let sped = self.clocks.apply(u, self.tweak.speed);
        let feed = Feed::from_uniforms(&sped, self.tweak.speed, self.tweak.react);
        if !self.tweak.knobs.is_empty() {
            self.show.set_params(&self.tweak.knobs);
        }
        if self.on_air_at.is_none_or(|f| f.wrapping_add(1) != frame_no) {
            self.rx.reset();
            self.show.cut_in();
        }
        self.on_air_at = Some(frame_no);
        self.drops.tick(&feed, dt);
        self.peak.tick(&feed, dt);
        self.rx.tick(&feed, &self.drops, &self.peak, dt);
        self.frame.aspect = w as f32 / h.max(1) as f32;
        self.show.frame(&self.rx, pal, dt, &mut self.frame);
        if let Some(m) = self.show.new_meshes() {
            self.meshes = upload(device, m);
        }

        if self.depth.as_ref().is_none_or(|d| d.1 != w || d.2 != h) {
            let t = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("native3d depth"),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: DEPTH,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            self.depth = Some((t.create_view(&Default::default()), w, h));
        }

        let c = self.frame.cam;
        let fu = FrameU {
            view_proj: view_proj(c.pos, c.look, c.fov, w as f32 / h.max(1) as f32),
            cam: [c.pos[0], c.pos[1], c.pos[2], u.time],
            g: self.frame.g,
        };
        queue.write_buffer(&self.frame_buf, 0, bytemuck::bytes_of(&fu));
        let draws = &self.frame.draws[..self.frame.draws.len().min(MAX_DRAWS)];
        let mut bytes = vec![0u8; self.stride as usize * draws.len()];
        for (i, d) in draws.iter().enumerate() {
            let du = DrawU { m: d.xf.rows(), n: d.xf.normal_rows(), p: d.p, e: d.e };
            let o = i * self.stride as usize;
            bytes[o..o + std::mem::size_of::<DrawU>()].copy_from_slice(bytemuck::bytes_of(&du));
        }
        if !bytes.is_empty() {
            queue.write_buffer(&self.draw_buf, 0, &bytes);
        }

        let Some((dv, _, _)) = self.depth.as_ref() else { return };
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("native3d depth"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: dv,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&self.pre);
            self.draw_all(&mut pass, draws, false);
        }
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("native3d"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: dv,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Discard }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&self.pipe);
        self.draw_all(&mut pass, draws, false);
        if draws.iter().any(|d| d.add) {
            pass.set_pipeline(&self.add);
            self.draw_all(&mut pass, draws, true);
        }
    }

    /// The draws whose `add` is `add`, each with its own uniform slot.
    fn draw_all(&self, pass: &mut wgpu::RenderPass<'_>, draws: &[Draw], add: bool) {
        for (i, d) in draws.iter().enumerate() {
            if d.add != add {
                continue;
            }
            let Some(m) = self.meshes.get(d.mesh) else { continue };
            pass.set_bind_group(0, &self.bg, &[(i as u64 * self.stride) as u32]);
            pass.set_vertex_buffer(0, m.vb.slice(..));
            pass.set_index_buffer(m.ib.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..m.n, 0, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(m: &[[f32; 4]; 4], p: V3) -> [f32; 4] {
        std::array::from_fn(|r| m[0][r] * p[0] + m[1][r] * p[1] + m[2][r] * p[2] + m[3][r])
    }

    #[test]
    fn camera_looks_down_plus_z_with_x_right_and_y_up() {
        let m = view_proj([0.0, 0.0, 0.0], [0.0, 0.0, 10.0], 60.0, 1.0);
        let ahead = apply(&m, [0.0, 0.0, 10.0]);
        assert!(ahead[0].abs() < 1e-5 && ahead[1].abs() < 1e-5);
        let z = ahead[2] / ahead[3];
        assert!(z > 0.0 && z < 1.0, "depth {z}");
        let right = apply(&m, [1.0, 0.0, 10.0]);
        assert!(right[0] / right[3] > 0.0, "+x is right");
        let up = apply(&m, [0.0, 1.0, 10.0]);
        assert!(up[1] / up[3] > 0.0, "+y is up");
    }
}
