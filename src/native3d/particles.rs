//! HqKit bursts. The CPU queues sources, never reads particles back.
//! Compute and draw share SimKit's layouts and the native camera.
use super::mesh::V3;
use super::pass::{Kind, pipeline};
use super::show::Geometry;
use crate::sim::{SimKit, Storage};
use std::collections::VecDeque;

const LIMIT: usize = 64;
type Row = [f32; 4];
type Packed = [Row; 6];

#[derive(Default, Clone, Copy)]
#[allow(dead_code)]
pub enum Shape {
    #[default]
    Sphere,
    Ring,
    Cone,
    Shell,
    Box,
}

pub struct Burst {
    pub at: V3,
    pub count: u32,
    pub shape: Shape,
    pub speed: f32,
    pub size: f32,
    pub life: f32,
    pub colour: V3,
    pub drag: f32,
    pub gravity: f32,
    pub inherit: V3,
    pub axis: V3,
    pub spread: f32,
    pub ghosts: u32,
    pub trail: f32,
    pub cone: f32,
    pub delay: f32,
}
impl Default for Burst {
    fn default() -> Self {
        Self {
            at: [0.; 3],
            count: 1,
            shape: Shape::Sphere,
            speed: 1.,
            size: 0.1,
            life: 1.,
            colour: [1.; 3],
            drag: 1.,
            gravity: 1.,
            inherit: [0.; 3],
            axis: [0., 1., 0.],
            spread: 0.15,
            ghosts: 0,
            trail: 0.25,
            cone: 0.35,
            delay: 0.,
        }
    }
}

#[derive(Default)]
pub struct Field {
    bursts: Vec<Packed>,
    lifetime: f32,
    pub total: u32,
    pub gravity: V3,
    pub gain: f32,
    pub streak: f32,
    pub crackle: f32,
    pub mirror: Option<(f32, f32)>, // water height and ripple
    pub smoke: bool,
    pub floor: Option<(f32, f32)>,
}
fn row([x, y, z]: V3, w: f32) -> Row {
    [x, y, z, w]
}
fn overflow() {
    static WARN: std::sync::Once = std::sync::Once::new();
    WARN.call_once(|| eprintln!("native3d: HQ particle field burst capacity exceeded, dropping excess"));
}
impl Field {
    pub fn clear(&mut self) {
        let mut bursts = std::mem::take(&mut self.bursts);
        bursts.clear();
        *self = Self { bursts, ..Default::default() };
    }
    pub fn burst(&mut self, b: Burst) {
        if b.count == 0 {
            return;
        }
        if self.bursts.len() >= LIMIT {
            overflow();
            return;
        }
        let ghosts = b.ghosts.min(31);
        // Include the shader's maximum lifetime jitter and the last
        // delayed ghost, so an entire batch can retire without readback.
        self.lifetime = self.lifetime.max(b.life * 1.25 + b.delay + if ghosts > 0 { b.trail } else { 0. });
        self.bursts.push([
            row(b.at, self.total as f32),
            [b.speed, b.shape as u32 as f32, b.size, b.life],
            row(b.colour, b.drag),
            row(b.inherit, b.gravity),
            row(b.axis, b.spread),
            [ghosts as f32, b.trail, b.cone, b.delay],
        ]);
        self.total = self.total.saturating_add(b.count.saturating_mul(1 + ghosts));
    }
}

struct Ring {
    gpu: Storage,
    capacity: u32,
    window: Window,
    mirror: bool,
}

// Over a long set the head will lap the ring many times. Only visit
// slots from the oldest possibly live burst through the latest write.
#[derive(Default)]
struct Window {
    head: u32,
    used: u32,
    time: f64,
    batches: VecDeque<(u32, f64)>,
}
impl Window {
    fn advance(&mut self, capacity: u32, n: u32, life: f32, dt: f32) {
        if n > 0 {
            self.batches.push_back((n, self.time + life as f64));
            self.used += n;
            self.head = (self.head + n) % capacity;
        }
        while let Some((count, end)) = self.batches.front_mut() {
            if *end <= self.time {
                self.used -= *count;
            } else if self.used > capacity {
                let lost = (self.used - capacity).min(*count);
                self.used -= lost;
                *count -= lost;
                if *count > 0 {
                    break;
                }
            } else {
                break;
            }
            self.batches.pop_front();
        }
        self.time += dt as f64;
    }
    fn spans(&self, capacity: u32) -> [std::ops::Range<u32>; 2] {
        let start = (self.head + capacity - self.used) % capacity;
        let end = start + self.used;
        [start..end.min(capacity), 0..end.saturating_sub(capacity)]
    }
}
pub struct Particles {
    rings: Vec<Ring>,
    emit: wgpu::ComputePipeline,
    integrate: wgpu::ComputePipeline,
    draw: wgpu::RenderPipeline,
}

impl Particles {
    pub fn new(device: &wgpu::Device, frame: &wgpu::BindGroupLayout, counts: &[u32]) -> Self {
        let kit = SimKit::new(device, frame);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("native3d HQ particles"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../../shaders/native3d/particles.wgsl").into()),
        });
        let kernel = |entry: &str| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&kit.compute_pl),
                module: &shader,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let rings = counts
            .iter()
            .map(|&capacity| Ring {
                gpu: Storage::new(device, &kit, 64 * capacity as u64, (4 + 6 * LIMIT) as u64 * 16),
                capacity,
                window: Window::default(),
                mirror: false,
            })
            .collect();
        let draw = pipeline(device, &kit.draw_pl, &shader, "vs_spark", Some("fs_spark"), Kind::Batch, Geometry::Screen);
        Self { rings, emit: kernel("emit"), integrate: kernel("integrate"), draw }
    }

    pub fn step(
        &mut self,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        bg: &wgpu::BindGroup,
        fields: &[Field],
        dt: f32,
        cut: bool,
    ) {
        for (ring, field) in self.rings.iter_mut().zip(fields) {
            if cut {
                enc.clear_buffer(&ring.gpu.buf, 0, None);
                ring.window = Window::default();
            }
            // Never let two emit threads own the same slot.
            let n = field.total.min(ring.capacity);
            if n < field.total {
                overflow();
            }
            let dt = dt.clamp(0.0001, 0.05);
            let head = ring.window.head;
            ring.window.advance(ring.capacity, n, field.lifetime, dt);
            let used = ring.window.used;
            if used == 0 {
                continue;
            }
            ring.mirror = field.mirror.is_some();
            let (water, ripple) = field.mirror.unwrap_or_default();
            let (floor, bounce) = field.floor.unwrap_or((-1e6, 0.));
            let ctl = [
                [head as f32, n as f32, field.bursts.len() as f32, used as f32],
                row(field.gravity, dt),
                [field.gain, field.streak, field.crackle, field.smoke as u8 as f32],
                [water, ripple, floor, bounce],
            ];
            queue.write_buffer(&ring.gpu.ctl, 0, bytemuck::cast_slice(&ctl));
            if n > 0 {
                queue.write_buffer(&ring.gpu.ctl, 64, bytemuck::cast_slice(&field.bursts));
            }
            let mut pass = enc
                .begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("HQ bursts"), timestamp_writes: None });
            pass.set_bind_group(0, bg, &[0]);
            pass.set_bind_group(1, &ring.gpu.rw, &[]);
            if n > 0 {
                pass.set_pipeline(&self.emit);
                pass.dispatch_workgroups(n.div_ceil(64), 1, 1);
            }
            pass.set_pipeline(&self.integrate);
            pass.dispatch_workgroups(used.div_ceil(128), 1, 1);
        }
    }
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, bg: &wgpu::BindGroup) {
        pass.set_pipeline(&self.draw);
        pass.set_bind_group(0, bg, &[0]);
        for ring in &self.rings {
            if ring.window.used == 0 {
                continue;
            }
            pass.set_bind_group(1, &ring.gpu.ro, &[]);
            // The second six vertices sample the same particle in water.
            let vertices = if ring.mirror { 12 } else { 6 };
            for span in ring.window.spans(ring.capacity) {
                if !span.is_empty() {
                    pass.draw(0..vertices, span);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trail_copies_share_a_burst_and_retire_after_the_last_delay() {
        let mut f = Field::default();
        f.burst(Burst { count: 2, ghosts: 3, life: 2., delay: 0.5, trail: 0.25, ..Default::default() });
        f.burst(Burst::default());
        assert_eq!(f.bursts[1][0][3], 8.);
        assert_eq!(f.total, 9);
        assert_eq!(f.lifetime, 3.25);
        assert_eq!(std::mem::size_of::<Packed>(), 96);
        f.clear();
        assert_eq!(f.total, 0);
        assert!(f.bursts.is_empty());
    }

    #[test]
    fn live_window_wraps_without_revisiting_overwritten_slots() {
        let mut w = Window::default();
        w.advance(8, 6, 0.5, 0.25);
        w.advance(8, 5, 1., 0.25);
        assert_eq!(w.spans(8), [3..8, 0..3]);
        w.advance(8, 0, 0., 0.75);
        assert_eq!(w.spans(8), [6..8, 0..3]);
        w.advance(8, 0, 0., 0.25);
        assert_eq!(w.used, 0);
    }
}
