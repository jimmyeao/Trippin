//! Show-local targets and dispatches. Each kernel binds just its own
//! inputs, so a ping-pong destination is never sampled in the same step.
use crate::render::SCENE_FORMAT;
use wgpu::{self as w, BindingResource as Res};

type Slot<'a> = (u32, Res<'a>);
fn group(d: &w::Device, layout: &w::BindGroupLayout, slots: &[Slot<'_>]) -> w::BindGroup {
    let entries = slots.iter().map(|(i, r)| w::BindGroupEntry { binding: *i, resource: r.clone() }).collect::<Vec<_>>();
    d.create_bind_group(&w::BindGroupDescriptor { label: None, layout, entries: &entries })
}

pub(super) struct Factory<'a> {
    pub d: &'a w::Device,
    sm: &'a w::ShaderModule,
    frame: &'a w::Buffer,
}
#[derive(Clone)]
pub(super) struct Step(w::ComputePipeline, w::BindGroup, [u32; 3]);
pub(super) struct Layer(w::RenderPipeline, w::BindGroup, u32, u32);
pub(super) enum Mode {
    Solid,
    Add,
    Skin,
    Lightbox,
    Filter,
    Smoke,
}
#[derive(Default)]
pub(super) struct Passes {
    pub steps: Vec<Step>,
    // Marble advances two fields together and never copies the canvas back.
    pub alternate: Option<(Step, Layer)>,
    pub layers: Vec<Layer>,
    pub chamber: Option<(w::TextureView, Vec<Layer>)>,
    depth: Option<w::BindGroup>,
    pub(super) reads_depth: bool,
}

impl Factory<'_> {
    pub fn frame(&self) -> Slot<'_> {
        (0, self.frame.as_entire_binding())
    }
    pub fn texture(&self, name: &str, [x, y, z]: [u32; 3], usage: w::TextureUsages) -> w::TextureView {
        self.d
            .create_texture(&w::TextureDescriptor {
                label: Some(name),
                size: w::Extent3d { width: x, height: y, depth_or_array_layers: z },
                dimension: if z > 1 { w::TextureDimension::D3 } else { w::TextureDimension::D2 },
                mip_level_count: 1,
                sample_count: 1,
                format: SCENE_FORMAT,
                usage: usage | w::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default())
    }
    pub fn linear(&self) -> w::Sampler {
        self.d.create_sampler(&w::SamplerDescriptor {
            min_filter: w::FilterMode::Linear,
            mag_filter: w::FilterMode::Linear,
            ..Default::default()
        })
    }
    pub fn step(&self, entry: &str, slots: &[Slot<'_>], size: [u32; 3]) -> Step {
        let p = self.d.create_compute_pipeline(&w::ComputePipelineDescriptor {
            label: Some(entry),
            layout: None,
            module: self.sm,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            cache: None,
        });
        let bg = group(self.d, &p.get_bind_group_layout(0), slots);
        Step(p, bg, size)
    }
    pub fn layer(&self, vs: &str, fs: &str, mode: Mode, slots: &[Slot<'_>], vertices: u32, count: u32) -> Layer {
        let blend = match mode {
            Mode::Smoke => Some(w::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            Mode::Add | Mode::Filter => Some(w::BlendState {
                color: w::BlendComponent {
                    operation: w::BlendOperation::Add,
                    src_factor: w::BlendFactor::One,
                    dst_factor: if matches!(mode, Mode::Filter) {
                        w::BlendFactor::SrcAlpha
                    } else {
                        w::BlendFactor::One
                    },
                },
                alpha: w::BlendComponent::REPLACE,
            }),
            _ => None,
        };
        let p = self.d.create_render_pipeline(&w::RenderPipelineDescriptor {
            label: Some(fs),
            layout: None,
            vertex: w::VertexState {
                module: self.sm,
                entry_point: Some(vs),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(w::FragmentState {
                module: self.sm,
                entry_point: Some(fs),
                compilation_options: Default::default(),
                targets: &[Some(w::ColorTargetState { format: SCENE_FORMAT, blend, write_mask: w::ColorWrites::ALL })],
            }),
            depth_stencil: (!matches!(mode, Mode::Lightbox | Mode::Filter)).then_some(w::DepthStencilState {
                format: super::pass::DEPTH,
                depth_write_enabled: Some(matches!(mode, Mode::Skin)),
                depth_compare: Some(w::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            primitive: Default::default(),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let bg = group(self.d, &p.get_bind_group_layout(0), slots);
        Layer(p, bg, vertices, count)
    }
}

impl Passes {
    pub fn new(
        name: &str,
        d: &w::Device,
        q: &w::Queue,
        s: &crate::gfx::Statics,
        sm: &w::ShaderModule,
        frame: &w::Buffer,
    ) -> anyhow::Result<Option<Self>> {
        let b = Factory { d, sm, frame };
        let mut p = Self::default();
        match name {
            "fluid" | "marble" => super::paint::build(&b, &mut p, name == "marble"),
            "kaleido" => super::kaleido::build(&b, &mut p, q, s)?,
            "lasers" => {
                super::lasers::build(&b, &mut p, s);
                p.reads_depth = true;
            }
            "laser_tunnel" => {
                // The projector shares the rig shader. The first tunnel
                // layer clips each illuminated interval to scene depth.
                let sheet = d.create_shader_module(w::ShaderModuleDescriptor {
                    label: Some("laser tunnel"),
                    source: w::ShaderSource::Wgsl(include_str!("../../shaders/native3d/laser_tunnel.wgsl").into()),
                });
                super::laser_tunnel::build(&Factory { d, sm: &sheet, frame }, &mut p, s);
                p.reads_depth = true;
            }
            "leviathan" => super::leviathan::build(&b, &mut p),
            _ => return Ok(None),
        }
        Ok(Some(p))
    }
    pub fn resize(&mut self, d: &w::Device, depth: &w::TextureView) {
        if self.reads_depth {
            self.depth = Some(group(d, &self.layers[0].0.get_bind_group_layout(1), &[(0, Res::TextureView(depth))]));
        }
    }
    pub fn prepare(&mut self, enc: &mut w::CommandEncoder) {
        if let Some((a, b)) = &mut self.alternate {
            std::mem::swap(self.steps.last_mut().unwrap(), a);
            std::mem::swap(&mut self.layers[0], b);
        }
        if !self.steps.is_empty() {
            let mut pass = enc.begin_compute_pass(&Default::default());
            for Step(pipe, bg, [x, y, z]) in &self.steps {
                pass.set_pipeline(pipe);
                pass.set_bind_group(0, bg, &[]);
                pass.dispatch_workgroups(*x, *y, *z);
            }
        }
        if let Some((view, layers)) = &self.chamber {
            let mut pass = enc.begin_render_pass(&w::RenderPassDescriptor {
                label: Some("glass chamber"),
                color_attachments: &[Some(w::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: w::Operations { load: w::LoadOp::Clear(w::Color::BLACK), store: w::StoreOp::Store },
                })],
                ..Default::default()
            });
            for l in layers {
                l.draw(&mut pass, None);
            }
        }
    }
    // Read-only attachment: the march sees opaque depth while hardware
    // still tests the scanned surfaces against precisely that depth.
    pub fn smoke(&self, enc: &mut w::CommandEncoder, target: &w::TextureView, dv: &w::TextureView) {
        let mut pass = enc.begin_render_pass(&w::RenderPassDescriptor {
            label: Some("laser smoke"),
            color_attachments: &[Some(w::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: w::Operations { load: w::LoadOp::Load, store: w::StoreOp::Store },
            })],
            depth_stencil_attachment: Some(w::RenderPassDepthStencilAttachment {
                view: dv,
                depth_ops: None,
                stencil_ops: None,
            }),
            ..Default::default()
        });
        self.draw(&mut pass);
    }
    pub fn draw(&self, pass: &mut w::RenderPass<'_>) {
        for (i, l) in self.layers.iter().enumerate() {
            l.draw(pass, if i == 0 { self.depth.as_ref() } else { None });
        }
    }
}
impl Layer {
    fn draw(&self, pass: &mut w::RenderPass<'_>, depth: Option<&w::BindGroup>) {
        pass.set_pipeline(&self.0);
        pass.set_bind_group(0, &self.1, &[]);
        if let Some(bg) = depth {
            pass.set_bind_group(1, bg, &[]);
        }
        pass.draw(0..self.2, 0..self.3);
    }
}
