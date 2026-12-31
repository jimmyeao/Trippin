//! Panel monitors share GPU views with egui. No synchronous readback, no
//! output sink and no changes to the live scene's simulation or uniforms.
use super::*;
const SIZE: (u32, u32) = (512, 288);

pub struct Monitor {
    pub views: [wgpu::TextureView; 2],
    pub read: [wgpu::TextureView; 2],
    pub request: Mutex<Option<(Instant, Option<usize>, crate::config::Fx)>>,
    pub ready: Mutex<Option<(Instant, Option<usize>)>>,
}

fn target(
    d: &wgpu::Device,
    format: wgpu::TextureFormat,
    size: (u32, u32),
    views: &[wgpu::TextureFormat],
) -> wgpu::Texture {
    d.create_texture(&wgpu::TextureDescriptor {
        label: Some("perform monitor"),
        size: wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_DST,
        view_formats: views,
    })
}
impl Monitor {
    pub fn new(d: &wgpu::Device, fmt: wgpu::TextureFormat) -> Arc<Self> {
        let gamma = fmt.remove_srgb_suffix();
        let textures: [_; 2] = std::array::from_fn(|_| target(d, fmt, SIZE, &[gamma]));
        Arc::new(Self {
            views: textures
                .each_ref()
                .map(|t| t.create_view(&Default::default())),
            read: textures.each_ref().map(|t| {
                t.create_view(&wgpu::TextureViewDescriptor {
                    format: Some(gamma),
                    ..Default::default()
                })
            }),
            request: Mutex::new(None),
            ready: Mutex::new(None),
        })
    }
    pub fn due(&self) -> Option<(Option<usize>, crate::config::Fx)> {
        let (_, id, fx) = (*crate::lock(&self.request))
            .filter(|(t, ..)| t.elapsed() < Duration::from_millis(500))?;
        if crate::lock(&self.ready).is_some_and(|(t, _)| t.elapsed() < Duration::from_millis(66)) {
            return None;
        }
        Some((id, fx))
    }
}

// One private decoder, with bounded requests and no waits on the render thread.
// Dropping a cue disconnects its worker even while a frame is being decoded.
struct Video {
    tex: wgpu::Texture,
    request: std::sync::mpsc::SyncSender<f32>,
    frames: std::sync::mpsc::Receiver<Vec<u8>>,
    ready: bool,
}
impl Video {
    fn new(r: &Renderer, name: &str) -> Option<Self> {
        let path = crate::video::clip_path(name)?;
        let (request, times) = std::sync::mpsc::sync_channel::<f32>(1);
        let (sender, frames) = std::sync::mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("cue video".into())
            .spawn(move || {
                let Ok(c) = crate::video::Clip::open(&path) else {
                    return;
                };
                if c.len() == 0 {
                    return;
                }
                for t in times {
                    let Ok(data) = c.decode((t * c.fps) as usize % c.len()) else {
                        break;
                    };
                    if sender.send(data).is_err() {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Self {
            tex: target(
                &r.device,
                r.statics.vid.format(),
                (gfx::VID_W, gfx::VID_H * 2),
                &[],
            ),
            request,
            frames,
            ready: false,
        })
    }
}

pub(super) struct Preview {
    id: usize,
    at: Instant,
    count: u64,
    uniform: wgpu::Buffer,
    views: [wgpu::TextureView; 2],
    bg: [wgpu::BindGroup; 2],
    sim: Option<crate::sim::SimBuf>,
    native: Option<crate::native3d::Native>,
    video: Option<Video>,
}
impl Preview {
    fn new(r: &Renderer, id: usize) -> Option<Self> {
        let scene = r.scenes.get(id)?;
        scene.pipeline.as_ref()?;
        let d = &r.device;
        let uniform = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("preview"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let textures = std::array::from_fn(|_| target(d, SCENE_FORMAT, SIZE, &[]));
        let video = match scene.name.strip_prefix("video_") {
            Some(name) => Some(Video::new(r, name)?),
            None => None,
        };
        let video_view = video
            .as_ref()
            .map(|v| v.tex.create_view(&Default::default()));
        let bg = Renderer::make_bind_groups(
            d,
            &r.layout,
            &uniform,
            &r.sampler,
            &textures,
            &FrameRes {
                pal: &r.pal_view,
                noise3: &r.statics.noise3_view,
                blue: &r.statics.blue_view,
                repeat: &r.statics.repeat,
                bloom: r.bloom.view(),
                ext: &r.statics.ext_view,
                vid: video_view.as_ref().unwrap_or(&r.statics.vid_view),
                title: &r.statics.title_view,
                logo: &r.statics.logo_view,
                cam: &r.statics.cam_view,
                lum: &r.statics.lum,
            },
        );
        let native = if let Some(n) = scene.native.as_ref() {
            Some(crate::native3d::Native::new(d, &r.queue, &r.statics, &r.shader_dir, n).ok()?)
        } else {
            None
        };
        let sim = scene
            .sim
            .as_ref()
            .map(|(_, _, n)| crate::sim::SimBuf::new(d, &r.sim_kit, *n));
        Some(Self {
            id,
            at: Instant::now(),
            count: 0,
            uniform,
            views: textures.map(|t| t.create_view(&Default::default())),
            bg,
            sim,
            native,
            video,
        })
    }
    fn draw(
        &mut self,
        r: &Renderer,
        enc: &mut wgpu::CommandEncoder,
        mut u: Uniforms,
        fx: crate::config::Fx,
    ) -> Option<usize> {
        let scene = &r.scenes[self.id];
        let pipeline = scene.pipeline.as_ref()?;
        let a = self.count as usize % 2;
        let b = 1 - a;
        u.res_x = SIZE.0 as f32;
        u.res_y = SIZE.1 as f32;
        u.scene_time = self.at.elapsed().as_secs_f32();
        u.dt = 1. / 15.;
        let fx = fx.effective(crate::ai::scene_meta(&scene.name).clean);
        u.fx = fx.index();
        u.fx_amt = if fx == crate::config::Fx::Off { 0. } else { 1. };
        u.look4[2] = 0.;
        u.bloom = 0.;
        u.tonemap = scene.tonemap;
        u.post4 = [0.; 4];
        u.lens4 = [0.; 4];
        u.cam4 = [0.; 4];
        u.misc4 = [0.; 4];
        u.master = 1.;
        u.flash = 0.;
        if let Some(v) = &mut self.video {
            let _ = v.request.try_send(u.scene_time);
            if let Ok(px) = v.frames.try_recv() {
                upload_video(&r.queue, &v.tex, 0, &px);
                v.ready = true;
            }
            if !v.ready {
                return None;
            }
        }
        r.queue
            .write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
        if let (Some(buf), Some((cs, _, _))) = (&mut self.sim, &scene.sim) {
            buf.step(&r.queue, enc, cs, &self.bg[a], &u, self.count == 0);
        }
        if let Some(n) = self.native.as_mut() {
            n.encode(
                &r.device,
                &r.queue,
                enc,
                &self.views[b],
                SIZE,
                &u,
                &r.native_pal,
                self.count,
            );
        } else {
            let mut pass = pass(enc, &self.views[b]);
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &self.bg[a], &[]);
            pass.draw(0..3, 0..1);
            if let Some((p, n)) = &scene.parts {
                pass.set_pipeline(p);
                pass.draw(0..3, 0..*n);
            }
            if let (Some(buf), Some((_, p, n))) = (&self.sim, &scene.sim) {
                pass.set_pipeline(p);
                pass.set_bind_group(1, buf.draw_group(), &[]);
                pass.draw(0..3, 0..*n);
            }
        }
        let mut pass = pass(enc, &r.monitor.views[1]);
        pass.set_pipeline(r.present.pipeline.as_ref()?);
        pass.set_bind_group(0, &self.bg[b], &[]);
        pass.draw(0..3, 0..1);
        self.count += 1;
        Some(self.id)
    }
}

fn pass<'a>(enc: &'a mut wgpu::CommandEncoder, view: &wgpu::TextureView) -> wgpu::RenderPass<'a> {
    enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("private preview"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    })
}
impl Renderer {
    pub(super) fn audition(
        &mut self,
        (id, fx): (Option<usize>, crate::config::Fx),
        enc: &mut wgpu::CommandEncoder,
        u: Uniforms,
    ) -> Option<usize> {
        let mut p = self
            .preview
            .take()
            .filter(|p| Some(p.id) == id)
            .or_else(|| Preview::new(self, id?))?;
        let shown = p.draw(self, enc, u, fx);
        self.preview = Some(p);
        shown
    }
}

// Only sample when the previous mapping has completed. Never wait on the GPU.
pub(super) struct Timer {
    query: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    read: wgpu::Buffer,
    busy: Arc<std::sync::atomic::AtomicBool>,
    ms: Arc<Mutex<Option<f32>>>,
}
pub(super) fn features() -> wgpu::Features {
    wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS
}
impl Timer {
    pub fn new(d: &wgpu::Device) -> Option<Self> {
        if !d.features().contains(features()) {
            return None;
        }
        let buf = |usage| {
            d.create_buffer(&wgpu::BufferDescriptor {
                label: Some("frame timer"),
                size: 16,
                usage,
                mapped_at_creation: false,
            })
        };
        Some(Self {
            query: d.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("frame timer"),
                ty: wgpu::QueryType::Timestamp,
                count: 2,
            }),
            resolve: buf(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
            read: buf(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ),
            busy: Default::default(),
            ms: Default::default(),
        })
    }
    pub fn start(&self, enc: &mut wgpu::CommandEncoder) -> bool {
        if self.busy.swap(true, Ordering::Relaxed) {
            return false;
        }
        enc.write_timestamp(&self.query, 0);
        true
    }
    pub fn end(&self, enc: &mut wgpu::CommandEncoder) {
        enc.write_timestamp(&self.query, 1);
        enc.resolve_query_set(&self.query, 0..2, &self.resolve, 0);
        enc.copy_buffer_to_buffer(&self.resolve, 0, &self.read, 0, 16);
    }
    pub fn collect(&self, q: &wgpu::Queue) {
        let (busy, ms, buf, period) = (
            self.busy.clone(),
            self.ms.clone(),
            self.read.clone(),
            q.get_timestamp_period(),
        );
        self.read
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |res| {
                if res.is_ok() {
                    if let Ok(data) = buf.slice(..).get_mapped_range() {
                        let ticks = bytemuck::cast_slice::<u8, u64>(&data);
                        let elapsed = ticks[1].saturating_sub(ticks[0]) as f32 * period / 1e6;
                        if elapsed > 0. && elapsed < 1000. {
                            let mut value = crate::lock(&ms);
                            *value =
                                Some(value.map_or(elapsed, |prev| prev * 0.75 + elapsed * 0.25));
                        }
                    }
                    buf.unmap();
                }
                busy.store(false, Ordering::Release);
            });
    }
}
impl Renderer {
    pub fn gpu_ms(&self) -> Option<f32> {
        self.gpu_timer.as_ref().and_then(|t| *crate::lock(&t.ms))
    }
}
