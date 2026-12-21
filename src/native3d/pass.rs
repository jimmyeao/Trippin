//! Opaque depth pre-pass, colour, then additive light. A wet stage
//! replays the reflected part of the list through a mirrored camera
//! before shading the floor and the real objects.

use std::path::Path;

use anyhow::{Result, anyhow};

use super::mesh::{MeshData, V3, Vertex, cross, dot, norm, sub};
use super::rx::{Drops, Feed, Rx, SpecPeak};
use super::show::{Draw, Frame, GLOBALS, Geometry, MAX_DRAWS, MAX_INSTANCES, Pal, Show};
use super::stage::{Beam, Glow, MAX_BEAMS, MAX_GLOWS};
use super::show::Screen;
use crate::link::SpeedClocks;
use crate::render::{SCENE_FORMAT, Uniforms};
use crate::showparams::Tweak;

pub(super) const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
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
    // Appended so existing shaders still see their original prefix.
    ground: [f32; 4],
    beam_depth: [f32; 4],
    concrete: [f32; 4],
}

impl FrameU {
    /// Reflect the view, leaving the show's transforms, shader displacement,
    /// normals and lights in the same world. This reverses winding.
    fn mirrored(mut self, y: f32) -> Self {
        self.cam[1] = 2.0 * y - self.cam[1];
        for row in 0..4 {
            let up = self.view_proj[1][row];
            self.view_proj[3][row] += 2.0 * y * up;
            self.view_proj[1][row] = -up;
        }
        self
    }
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

// Each mesh has one shader, with material parameters per instance.
// Keep the mirror prefix intact so either view can use the same upload.
fn group_instances(frame: &mut Frame) {
    let split = frame.floor.map_or(0, |m| m.draws.min(frame.draws.len()));
    let (mirror, rest) = frame.draws.split_at_mut(split);
    for part in [mirror, rest] {
        part.sort_unstable_by_key(|d| (d.add, d.mesh));
    }
}

fn batches(draws: &[Draw], add: bool) -> impl Iterator<Item = (usize, std::ops::Range<u32>)> + '_ {
    let mut first = 0;
    draws.chunk_by(|a, b| a.mesh == b.mesh && a.add == b.add).filter_map(move |batch| {
        let range = first..first + batch.len() as u32;
        first = range.end;
        (batch[0].add == add).then_some((batch[0].mesh, range))
    })
}

/// Left-handed look-at (Unity's: y up, +z forward) times a perspective
/// projection onto wgpu's clip space (depth 0..1). Column-major.
pub fn view_proj(pos: V3, look: V3, fov_deg: f32, aspect: f32) -> [[f32; 4]; 4] {
    view_proj_up(pos, look, [0.0, 1.0, 0.0], fov_deg, aspect)
}

fn view_proj_up(pos: V3, look: V3, up: V3, fov_deg: f32, aspect: f32) -> [[f32; 4]; 4] {
    let f = norm(sub(look, pos));
    let r = norm(cross(up, f));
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
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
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

pub(super) fn pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    vs: &str,
    fs: Option<&str>,
    kind: Kind,
    geometry: Geometry,
) -> wgpu::RenderPipeline {
    let mesh = matches!(kind, Kind::Depth | Kind::Opaque | Kind::Mirror | Kind::Add | Kind::Glass);
    let vb = [Some(wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<Vertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2],
    }), Some(wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<DrawU>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &wgpu::vertex_attr_array![3 => Float32x4, 4 => Float32x4, 5 => Float32x4,
            6 => Float32x4, 7 => Float32x4, 8 => Float32x4, 9 => Float32x4, 10 => Float32x4],
    })];
    let slots = if !mesh || geometry == Geometry::Strips { 0 } else if geometry == Geometry::Instanced { 2 } else { 1 };
    let additive = matches!(kind, Kind::Add | Kind::Batch);
    let blend = if additive {
        Some(wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::REPLACE,
        })
    } else if matches!(kind, Kind::Glass | Kind::Alpha) {
        Some(wgpu::BlendState::ALPHA_BLENDING)
    } else if matches!(kind, Kind::Ground) {
        Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING)
    } else {
        None
    };
    let targets = [Some(wgpu::ColorTargetState {
        format: SCENE_FORMAT,
        blend,
        write_mask: if additive || matches!(kind, Kind::Ground) { wgpu::ColorWrites::COLOR } else { wgpu::ColorWrites::ALL },
    })];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(fs.unwrap_or("native3d depth")),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(vs),
            compilation_options: Default::default(),
            buffers: &vb[..slots],
        },
        primitive: wgpu::PrimitiveState {
            topology: if geometry == Geometry::Strips { wgpu::PrimitiveTopology::TriangleStrip } else { wgpu::PrimitiveTopology::TriangleList },
            front_face: if matches!(kind, Kind::Mirror) { wgpu::FrontFace::Ccw } else { wgpu::FrontFace::Cw },
            cull_mode: if mesh && !additive && !matches!(kind, Kind::Glass) { Some(wgpu::Face::Back) } else { None },
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(matches!(kind, Kind::Depth | Kind::Mirror | Kind::Ground | Kind::Cutout)),
            depth_compare: Some(if matches!(kind, Kind::Depth) {
                wgpu::CompareFunction::Less
            } else {
                wgpu::CompareFunction::LessEqual
            }),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: fs.map(|entry| wgpu::FragmentState {
            module: shader,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Cutout,
    Sky,
    Alpha,
    Glass,
    Depth,
    Opaque,
    Add,
    Mirror,
    Batch,
    Ground,
}

fn frame_group(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, frame: &wgpu::Buffer, draws: &wgpu::Buffer) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("native3d"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: frame.as_entire_binding() },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: draws,
                    offset: 0,
                    size: wgpu::BufferSize::new(std::mem::size_of::<DrawU>() as u64),
                }),
            },
        ],
    })
}

/// Created only for shows using a floor or billboards. Both views index
/// the same instance buffers, even at full capacity.
struct Effects {
    beams: wgpu::Buffer,
    glows: wgpu::Buffer,
    instances: wgpu::BindGroup,
    reflected: wgpu::Buffer,
    reflected_bg: wgpu::BindGroup,
    mirror: Option<wgpu::RenderPipeline>,
    beam: wgpu::RenderPipeline,
    glow: wgpu::RenderPipeline,
    ground: wgpu::RenderPipeline,
}

impl Effects {
    fn new(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, draws: &wgpu::Buffer, show: &wgpu::ShaderModule,
        geometry: Geometry, material: Option<&wgpu::PipelineLayout>) -> Self {
        let buffer = |label: &str, size: usize, usage: wgpu::BufferUsages| device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: size as u64,
            usage: usage | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let beams = buffer("native3d beams", MAX_BEAMS * std::mem::size_of::<Beam>(), wgpu::BufferUsages::STORAGE);
        let glows = buffer("native3d glows", MAX_GLOWS * std::mem::size_of::<Glow>(), wgpu::BufferUsages::STORAGE);
        let reflected = buffer("native3d reflected", std::mem::size_of::<FrameU>(), wgpu::BufferUsages::UNIFORM);
        let reflected_bg = frame_group(device, layout, &reflected, draws);
        let entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let batch = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("native3d instances"),
            entries: &[entry(0), entry(1)],
        });
        let instances = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("native3d instances"),
            layout: &batch,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: beams.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: glows.as_entire_binding() },
            ],
        });
        let mesh_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("native3d mirror"),
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("native3d billboards"),
            bind_group_layouts: &[Some(layout), Some(&batch)],
            immediate_size: 0,
        });
        let sm = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("native3d effects"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../../shaders/native3d/effects.wgsl").into()),
        });
        Self {
            beams, glows, instances, reflected, reflected_bg,
            mirror: (geometry != Geometry::Screen).then(||
                pipeline(device, material.unwrap_or(&mesh_pl), show, "vs_main", Some("fs_main"), Kind::Mirror, geometry)),
            beam: pipeline(device, &pl, &sm, "vs_beam", Some("fs_beam"), Kind::Batch, Geometry::Mesh),
            glow: pipeline(device, &pl, &sm, "vs_glow", Some("fs_glow"), Kind::Batch, Geometry::Mesh),
            ground: pipeline(device, &mesh_pl, &sm, "vs_ground", Some("fs_ground"), Kind::Ground, Geometry::Mesh),
        }
    }

    fn upload(&self, queue: &wgpu::Queue, f: &Frame, fu: FrameU) {
        if let Some(floor) = f.floor {
            queue.write_buffer(&self.reflected, 0, bytemuck::bytes_of(&fu.mirrored(floor.y)));
        }
        if !f.beams.is_empty() {
            queue.write_buffer(&self.beams, 0, bytemuck::cast_slice(&f.beams));
        }
        if !f.glows.is_empty() {
            queue.write_buffer(&self.glows, 0, bytemuck::cast_slice(&f.glows));
        }
    }

    fn batches(&self, pass: &mut wgpu::RenderPass<'_>, bg: &wgpu::BindGroup, beams: usize, glows: usize) {
        for (pipe, n) in [(&self.beam, beams), (&self.glow, glows)] {
            if n > 0 {
                pass.set_pipeline(pipe);
                pass.set_bind_group(0, bg, &[0]);
                pass.set_bind_group(1, &self.instances, &[]);
                pass.draw(0..6, 0..n as u32);
            }
        }
    }
}

struct MeshPipes {
    pre: wgpu::RenderPipeline,
    pipe: wgpu::RenderPipeline,
    add: wgpu::RenderPipeline,
}

/// Mesh colour passes can opt into the full-screen material group.
struct Screens {
    mesh_layout: Option<wgpu::PipelineLayout>,
    maps: wgpu::BindGroup,
    layers: Vec<(Screen, wgpu::RenderPipeline)>,
}

impl Screens {
    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, bg: &wgpu::BindGroup, sky: bool, sprites: u32) {
        for (layer, pipe) in &self.layers {
            if matches!(*layer, Screen::Sky | Screen::Cutout) == sky {
                pass.set_pipeline(pipe);
                pass.set_bind_group(0, bg, &[0]);
                pass.set_bind_group(1, &self.maps, &[]);
                // The foreground triangle starts at the near plane.
                // World-space overlays can supply a more precise frag_depth.
                if matches!(*layer, Screen::Cutout | Screen::Sprites) {
                    pass.draw(0..6, 0..sprites);
                } else {
                    pass.draw(0..3, if sky { 0..1 } else { 1..2 });
                }
            }
        }
    }
}

pub struct Native<S: Show + ?Sized = dyn Show> {
    pub name: String,
    pub(super) show: Box<S>,
    geometry: Geometry,
    capacity: usize,
    rx: Rx,
    drops: Drops,
    peak: SpecPeak,
    frame: Frame,
    mesh_pipes: Option<MeshPipes>,
    screens: Option<Screens>,
    particles: Option<super::particles::Particles>,
    private: Option<super::private::Passes>,
    sm: wgpu::ShaderModule,
    layout: wgpu::BindGroupLayout,
    // Pipeline errors during a live cut must not panic or retry every frame.
    effects: Option<Result<Effects>>,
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
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, statics: &crate::gfx::Statics, shader_dir: &Path, name: &str) -> Result<Self> {
        let show = super::show::by_name(name).ok_or_else(|| anyhow!("no native show {name}"))?;
        Self::from_show(device, queue, statics, shader_dir, name, show)
    }
}

impl<S: Show + ?Sized> Native<S> {
    // A layer can keep its own typed show without registering a selectable scene.
    pub(super) fn from_show(
        device: &wgpu::Device, queue: &wgpu::Queue, statics: &crate::gfx::Statics,
        shader_dir: &Path, name: &str, mut show: Box<S>,
    ) -> Result<Self> {
        let path = shader_dir.join("native3d").join(show.shader());
        let src = std::fs::read_to_string(&path).map_err(|e| anyhow!("{}: {e}", path.display()))?;
        let module = wgpu::naga::front::wgsl::parse_str(&src).map_err(|e| anyhow!(e.emit_to_string(&src)))?;
        wgpu::naga::valid::Validator::new(wgpu::naga::valid::ValidationFlags::all(), wgpu::naga::valid::Capabilities::all())
            .validate(&module)
            .map_err(|e| anyhow!(e.emit_to_string(&src)))?;

        let geometry = show.geometry();
        let counts = show.particle_counts();
        if counts.len() > 2 || counts.iter().any(|&n| n == 0 || n > crate::sim::MAX) {
            return Err(anyhow!("invalid native particle capacities for {name}: {counts:?}"));
        }
        let size = std::mem::size_of::<DrawU>() as u64;
        let (stride, capacity, usage) = if geometry == Geometry::Instanced {
            // Binding 1 stays at offset zero for the common effects layout.
            (size, MAX_INSTANCES, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::VERTEX)
        } else {
            (size.next_multiple_of(device.limits().min_uniform_buffer_offset_alignment as u64),
                MAX_DRAWS, wgpu::BufferUsages::UNIFORM)
        };
        let frame_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("native3d frame"),
            size: std::mem::size_of::<FrameU>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let draw_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("native3d draws"),
            size: stride * capacity as u64,
            usage: usage | wgpu::BufferUsages::COPY_DST,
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
        let bg = frame_group(device, &bgl, &frame_buf, &draw_buf);
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("native3d"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
        let slots = show.mesh_map_slots();
        let maps = if show.screens().is_empty() && slots == 0 { None } else {
            Some(super::maps::group(device, queue, statics, show.images(), slots)?)
        };
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let sm = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: path.to_str(),
            source: wgpu::ShaderSource::Wgsl(src.into()),
        });
        let screens = maps.map(|(layout, maps)| {
            let full = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("native3d full screen"),
                bind_group_layouts: &[Some(&bgl), Some(&layout)],
                immediate_size: 0,
            });
            let layers = show.screens().iter().map(|&layer| {
                let (fs, kind) = match layer {
                    Screen::Cutout => ("fs_sprite", Kind::Cutout),
                    Screen::Sprites => ("fs_sprite", Kind::Batch),
                    Screen::Sky => ("fs_sky", Kind::Sky),
                    Screen::Add => ("fs_add", Kind::Batch),
                    Screen::Alpha => ("fs_alpha", Kind::Alpha),
                };
                let vs = if matches!(layer, Screen::Cutout | Screen::Sprites) { "vs_sprite" } else { "vs_full" };
                (layer, pipeline(device, &full, &sm, vs, Some(fs), kind, Geometry::Mesh))
            }).collect();
            Screens { maps, layers, mesh_layout: (slots > 0).then_some(full) }
        });
        // Printed panels use the same maps as a sky. Depth still needs
        // only the instance stream and camera.
        let colour = screens.as_ref().and_then(|s| s.mesh_layout.as_ref()).unwrap_or(&pl);
        let mesh_pipes = (geometry != Geometry::Screen).then(|| MeshPipes {
            pre: pipeline(device, &pl, &sm, "vs_main", None, Kind::Depth, geometry),
            pipe: pipeline(device, colour, &sm, "vs_main", Some("fs_main"), Kind::Opaque, geometry),
            add: pipeline(device, colour, &sm, "vs_main", Some("fs_main"), if show.alpha() { Kind::Glass } else { Kind::Add }, geometry),
        });
        let particles = (!counts.is_empty()).then(|| super::particles::Particles::new(device, &bgl, counts));
        let private = super::private::Passes::new(name, device, queue, statics, &sm, &frame_buf);
        if let Some(e) = pollster::block_on(scope.pop()) {
            return Err(anyhow!("{}: {e}", path.display()));
        }
        let private = private?;
        let meshes = upload(device, show.build());
        Ok(Self {
            name: name.to_string(),
            private,
            geometry,
            capacity,
            show,
            rx: Rx::default(),
            drops: Drops::default(),
            peak: SpecPeak::default(),
            frame: Frame::default(),
            sm,
            layout: bgl,
            effects: None,
            mesh_pipes,
            screens,
            particles,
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
        let cut = self.on_air_at.is_none_or(|f| f.wrapping_add(1) != frame_no);
        if cut {
            self.rx.reset();
            self.show.cut_in();
        }
        self.on_air_at = Some(frame_no);
        self.drops.tick(&feed, dt);
        self.peak.tick(&feed, dt);
        self.rx.tick(&feed, &self.drops, &self.peak, dt);
        self.frame.begin();
        self.frame.aspect = w as f32 / h.max(1) as f32;
        self.show.frame(&self.rx, pal, dt, &mut self.frame);
        // ShaderRx logs the global feed. Trace the native path too, after
        // Reactivity, cut resets and the show's own envelope, before upload.
        if matches!(self.name.as_str(), "fluid" | "lasers" | "leviathan")
            && std::env::var_os("TRIPPIN_RX_DEBUG").is_some()
        {
            let g = &self.frame.g;
            let (channel, value) = match self.name.as_str() {
                "fluid" => ("velocity_xy_spin", g[12]),
                "lasers" => ("fan_scan_ray_xz", [g[2][0], g[2][1], g[45][0], g[45][2]]),
                _ => ("phase_amp_down_fov", [g[0][2], g[0][3], g[22][2], self.frame.cam.fov]),
            };
            eprintln!(
                "native_rx {} t={:.3} hits4.x={:.3} kick_onset={} kick={:.3} {channel}={value:.3?}",
                self.name, u.time, feed.hits4[0], self.rx.kick_onset, self.rx.kick
            );
        }
        if let Some(m) = self.show.new_meshes() {
            self.meshes = upload(device, m);
        }
        if let Some((slot, vertices)) = self.show.dynamic_mesh() {
            queue.write_buffer(&self.meshes[slot].vb, 0, bytemuck::cast_slice(vertices));
        }

        let smoke = self.private.as_ref().is_some_and(|p| p.reads_depth);
        if self.depth.as_ref().is_none_or(|d| d.1 != w || d.2 != h) {
            let t = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("native3d depth"),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: DEPTH,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | if smoke { wgpu::TextureUsages::TEXTURE_BINDING } else { wgpu::TextureUsages::empty() },
                view_formats: &[],
            });
            self.depth = Some((t.create_view(&Default::default()), w, h));
            if let Some(p) = &mut self.private {
                p.resize(device, &self.depth.as_ref().unwrap().0);
            }
        }

        let c = self.frame.cam;
        let fu = FrameU {
            view_proj: if self.frame.up == [0.0, 1.0, 0.0] {
                view_proj(c.pos, c.look, c.fov, self.frame.aspect)
            } else {
                view_proj_up(c.pos, c.look, self.frame.up, c.fov, self.frame.aspect)
            },
            cam: [c.pos[0], c.pos[1], c.pos[2], u.time],
            g: self.frame.g,
            ground: self.frame.floor.map_or([0.0, 1.0, 0.0, self.rx.flow], |m| [m.y, m.fog, m.gain, self.rx.flow]),
            beam_depth: self.frame.beam_depth,
            concrete: self.frame.floor.map_or([0.; 4], |m| m.concrete),
        };
        queue.write_buffer(&self.frame_buf, 0, bytemuck::bytes_of(&fu));
        if let Some(p) = &mut self.private { p.prepare(enc); }
        if let Some(p) = &mut self.particles {
            p.step(queue, enc, &self.bg, &self.frame.fields, dt, cut);
        }
        if self.frame.floor.is_some() || !self.frame.beams.is_empty() || !self.frame.glows.is_empty() {
            let effects = self.effects.get_or_insert_with(|| {
                let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
                let material = self.screens.as_ref().and_then(|s| s.mesh_layout.as_ref());
                let fx = Effects::new(device, &self.layout, &self.draw_buf, &self.sm, self.geometry, material);
                if let Some(e) = pollster::block_on(scope.pop()) {
                    let err = anyhow!("native3d {} (effects.wgsl): {e}", self.name);
                    eprintln!("{err}");
                    return Err(err);
                }
                Ok(fx)
            });
            if let Ok(fx) = effects {
                fx.upload(queue, &self.frame, fu);
            }
        }
        if self.frame.draws.len() > self.capacity {
            static WARN: std::sync::Once = std::sync::Once::new();
            WARN.call_once(|| eprintln!("native3d {}: {} draws exceed capacity {}, dropping excess",
                self.name, self.frame.draws.len(), self.capacity));
        }
        self.frame.draws.truncate(self.capacity);
        if self.geometry == Geometry::Instanced {
            group_instances(&mut self.frame);
        }
        let draws = &self.frame.draws[..];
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
            if let Some(p) = &self.mesh_pipes {
                pass.set_pipeline(&p.pre);
                self.draw_all(&mut pass, &self.bg, draws, false);
            }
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
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load,
                    store: if smoke { wgpu::StoreOp::Store } else { wgpu::StoreOp::Discard } }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        if let Some(s) = &self.screens { s.draw(&mut pass, &self.bg, true, self.frame.sprites); }
        // Real opaque depth already masks the reflection. Reflected solids
        // write depth for their own light, then the ground seals the floor
        // so the real additive pass cannot shine through it from below.
        if let (Some(Ok(fx)), Some(m)) = (&self.effects, self.frame.floor) {
            let reflected = &draws[..m.draws.min(draws.len())];
            if let (Some(mirror), Some(p)) = (&fx.mirror, &self.mesh_pipes)
                && !reflected.is_empty()
            {
                pass.set_pipeline(mirror);
                if let Some(s) = self.screens.as_ref().filter(|s| s.mesh_layout.is_some()) {
                    pass.set_bind_group(1, &s.maps, &[]);
                }
                self.draw_all(&mut pass, &fx.reflected_bg, reflected, false);
                pass.set_pipeline(&p.add);
                self.draw_all(&mut pass, &fx.reflected_bg, reflected, true);
            }
            fx.batches(&mut pass, &fx.reflected_bg, m.beams, m.glows);
            pass.set_pipeline(&fx.ground);
            pass.set_bind_group(0, &self.bg, &[0]);
            pass.draw(0..6, 0..1);
        }
        if let Some(p) = &self.mesh_pipes {
            pass.set_pipeline(&p.pipe);
            if let Some(s) = self.screens.as_ref().filter(|s| s.mesh_layout.is_some()) {
                pass.set_bind_group(1, &s.maps, &[]);
            }
            self.draw_all(&mut pass, &self.bg, draws, false);
            if draws.iter().any(|d| d.add) {
                pass.set_pipeline(&p.add);
                self.draw_all(&mut pass, &self.bg, draws, true);
            }
        }
        if let Some(Ok(fx)) = &self.effects {
            fx.batches(&mut pass, &self.bg, self.frame.beams.len(), self.frame.glows.len());
        }
        if let Some(s) = &self.screens { s.draw(&mut pass, &self.bg, false, self.frame.sprites); }
        if let Some(p) = &self.particles { p.draw(&mut pass, &self.bg); }
        if let Some(p) = &self.private {
            if smoke {
                drop(pass);
                p.smoke(enc, target, dv);
            } else {
                p.draw(&mut pass);
            }
        }
    }

    /// Both solid passes consume the same ranges in the packed upload.
    fn draw_all(&self, pass: &mut wgpu::RenderPass<'_>, bg: &wgpu::BindGroup, draws: &[Draw], add: bool) {
        if self.geometry == Geometry::Instanced {
            pass.set_bind_group(0, bg, &[0]);
            pass.set_vertex_buffer(1, self.draw_buf.slice(..));
            for (mesh, range) in batches(draws, add) {
                let Some(m) = self.meshes.get(mesh) else { continue };
                pass.set_vertex_buffer(0, m.vb.slice(..));
                pass.set_index_buffer(m.ib.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..m.n, 0, range);
            }
            return;
        }
        for (i, d) in draws.iter().enumerate() {
            if d.add != add {
                continue;
            }
            pass.set_bind_group(0, bg, &[(i as u64 * self.stride) as u32]);
            if self.geometry == Geometry::Strips {
                let (vertices, instances) = self.frame.strips[d.mesh];
                pass.draw(0..vertices, 0..instances);
                continue;
            }
            let Some(m) = self.meshes.get(d.mesh) else { continue };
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
    fn instance_ranges_share_the_mirrored_prefix() {
        let mut f = Frame::default();
        for mesh in [2, 1, 2, 1] {
            f.draws.push(Draw::at(mesh, [0.0; 3], [0.0; 4]));
        }
        f.mirror_floor(0.0, 120.0, 0.3);
        f.draws.push(Draw { add: true, ..Draw::at(0, [0.0; 3], [0.0; 4]) });
        group_instances(&mut f);
        let opaque: Vec<_> = batches(&f.draws, false).collect();
        assert_eq!(opaque, [(1, 0..2), (2, 2..4)]);
        let reflected = &f.draws[..f.floor.unwrap().draws];
        assert_eq!(batches(reflected, false).collect::<Vec<_>>(), opaque);
        assert_eq!(batches(&f.draws, true).collect::<Vec<_>>(), [(0, 4..5)]);
    }

    #[test]
    fn roll_changes_the_axes_but_keeps_the_ray_through_the_centre() {
        let m = view_proj_up([0.0; 3], [0.0,0.0,1.0], [1.0,0.0,0.0], 60.0, 1.0);
        let ahead = apply(&m, [0.0,0.0,4.0]);
        assert_eq!([ahead[0], ahead[1]], [0.0; 2]);
        assert!(apply(&m, [1.0,0.0,4.0])[1] > 0.0);
        assert!(apply(&m, [0.0,1.0,4.0])[0] < 0.0);
        assert_eq!(std::mem::size_of::<DrawU>(), 8 * 16);
    }

    #[test]
    fn reflected_view_matches_geometry_mirrored_about_a_raised_floor() {
        let f = FrameU {
            view_proj: view_proj([3.0, 9.0, -6.0], [0.0, 2.0, 0.0], 52.0, 1.6),
            cam: [3.0, 9.0, -6.0, 1.0],
            g: [[0.0; 4]; GLOBALS],
            ground: [0.0; 4],
            beam_depth: [0.0; 4],
            concrete: [0.; 4],
        };
        let reflected = f.mirrored(2.0);
        assert_eq!(reflected.cam, [3.0, -5.0, -6.0, 1.0]);
        for h in [2.0, 6.0] {
            let a = apply(&reflected.view_proj, [1.0, h, 3.0]);
            let b = apply(&f.view_proj, [1.0, 4.0 - h, 3.0]);
            assert!((0..4).all(|i| (a[i] - b[i]).abs() < 1e-5));
        }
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
