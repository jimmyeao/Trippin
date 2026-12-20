//! Shared GPU resources behind the "2026" scene tier:
//!
//! - `Statics`: a tileable 64³ RGBA8 3D noise volume (Perlin fbm + Worley
//!   octaves, baked at startup) and a 64² void-and-cluster blue-noise tile,
//!   plus a Repeat sampler for them. Bound at group(0) bindings 4-6 — see
//!   `noise3()` / `blue()` in common.wgsl. One texture fetch replaces ~8 hash
//!   noise evaluations, which is what makes volumetrics affordable on an M2.
//! - `Bloom`: a dual-filter down/up chain (Jimenez "next-gen post" style:
//!   13-tap downsample with a Karis average on the first pass, 3×3 tent
//!   upsample added back up the chain). Its half-res result is bound at
//!   binding 7 for present.wgsl. Scenes opt in with `// @bloom <amount>` in
//!   their header, so older scenes render exactly as before.

pub const NOISE3_SIZE: u32 = 64;
pub const BLUE_SIZE: u32 = 64;
const BLOOM_LEVELS: usize = 6;

pub struct Statics {
    pub native_maps: crate::native3d::maps::Cache,
    _noise3: wgpu::Texture,
    pub noise3_view: wgpu::TextureView,
    _blue: wgpu::Texture,
    pub blue_view: wgpu::TextureView,
    pub repeat: wgpu::Sampler,
    /// External frame (a Spout sender such as the Unity stage) — fixed
    /// EXT_W x EXT_H so bind groups never need rebuilding; black until a
    /// frame arrives. Sampled by `ext_tex` in common.wgsl.
    pub ext: wgpu::Texture,
    pub ext_view: wgpu::TextureView,
    /// Video clip frames (`video.rs`): two VID_W x VID_H slots stacked
    /// vertically, so playback can blend between consecutive frames.
    /// Sampled by `vid()` in common.wgsl. Its own texture, so the Unity
    /// engine and a video scene never overwrite each other.
    pub vid: wgpu::Texture,
    pub vid_view: wgpu::TextureView,
    /// The track playing now ("Artist - Title"), a coverage mask drawn
    /// from the left edge (`upload_title`), for type scenes: `title_tex` /
    /// `title_mask()` in common.wgsl. Fixed size, so bind groups never
    /// need rebuilding.
    pub title: wgpu::Texture,
    pub title_view: wgpu::TextureView,
    /// The logo scene's image (`logo_tex` / `logo()` in common.wgsl):
    /// LOGO_N square, the image fitted inside with transparent padding,
    /// straight alpha. Fixed size, so bind groups never need rebuilding;
    /// starts as the Trippin logo (`upload_logo`).
    pub logo: wgpu::Texture,
    pub logo_view: wgpu::TextureView,
    /// The webcam's newest frame (`cam_tex` / `cam()` in common.wgsl),
    /// VID_W x VID_H: its own texture, so a video scene and the camera
    /// layer never overwrite each other. Black until a camera sends frames.
    pub cam: wgpu::Texture,
    pub cam_view: wgpu::TextureView,
    /// Photosensitive-safe limiter state (`Lum` in present.wgsl): the
    /// allowed average luminance, the gain present applies, on, rise rate.
    /// Written by `fs_lum` each frame while on; `set_safe` writes it from
    /// the CPU when the switch changes.
    pub lum: wgpu::Buffer,
}

/// `Lum` in present.wgsl: `[ref, gain, on, rate]`. `ref` < 0 makes the
/// next `fs_lum` start from the frame it sees.
pub fn lum_init(on: bool) -> [f32; 4] {
    [-1.0, 1.0, if on { 1.0 } else { 0.0 }, SAFE_RISE_PER_S]
}

/// Photosensitive-safe: the frame's average luminance (linear, 0..1) may
/// rise at most this much a second. WCAG 2.3.1 counts a flash as a swing
/// of 0.1 or more; at 0.3/s that takes a third of a second, so even an
/// instant fall and a capped rise make at most three flashes a second.
pub const SAFE_RISE_PER_S: f32 = 0.3;

pub const TITLE_W: u32 = 2048;
/// The logo texture's side (`Statics::logo`).
pub const LOGO_N: u32 = 512;
/// Mip levels on the camera texture (1280x720 down to 160x90): the
/// rotoscope finds its outlines on a blurred copy, so only the big shapes
/// get ink (traced at full size, hair and skin texture scribbled the face).
pub const CAM_MIPS: u32 = 4;

/// Bytes in the camera texture's whole mip chain.
pub fn cam_chain_len() -> usize {
    (0..CAM_MIPS).map(|i| ((VID_W >> i) * (VID_H >> i) * 4) as usize).sum()
}

/// A VID_W x VID_H RGBA frame and its smaller levels (2x2 box filter),
/// concatenated: what `Statics::upload_cam` takes. Built on the camera
/// thread, off the render loop.
pub fn cam_mips(level0: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(cam_chain_len());
    out.extend_from_slice(level0);
    let (mut w, mut h) = (VID_W as usize, VID_H as usize);
    let mut start = 0usize;
    for _ in 1..CAM_MIPS {
        let (nw, nh) = (w / 2, h / 2);
        let mut next = vec![0u8; nw * nh * 4];
        {
            let src = &out[start..start + w * h * 4];
            for y in 0..nh {
                for x in 0..nw {
                    for c in 0..4 {
                        let i = |xx: usize, yy: usize| src[(yy * w + xx) * 4 + c] as u32;
                        let v = i(2 * x, 2 * y) + i(2 * x + 1, 2 * y) + i(2 * x, 2 * y + 1) + i(2 * x + 1, 2 * y + 1);
                        next[(y * nw + x) * 4 + c] = ((v + 2) / 4) as u8;
                    }
                }
            }
        }
        start = out.len();
        out.extend_from_slice(&next);
        (w, h) = (nw, nh);
    }
    out
}

/// The Trippin logo (the app icon), for the logo scene with no image set.
pub fn app_logo() -> image::RgbaImage {
    image::load_from_memory(include_bytes!("../logo.png"))
        .map(|i| i.to_rgba8())
        .unwrap_or_else(|_| image::RgbaImage::new(1, 1))
}

/// `img` fitted inside a LOGO_N square (aspect kept, centred, transparent
/// padding), as RGBA bytes.
pub fn logo_pixels(img: &image::RgbaImage) -> Vec<u8> {
    let n = LOGO_N;
    let (w, h) = (img.width().max(1), img.height().max(1));
    let k = n as f32 / w.max(h) as f32;
    let (fw, fh) = (((w as f32 * k).round() as u32).clamp(1, n), ((h as f32 * k).round() as u32).clamp(1, n));
    let small = image::imageops::resize(img, fw, fh, image::imageops::FilterType::Triangle);
    let mut out = image::RgbaImage::new(n, n);
    image::imageops::overlay(&mut out, &small, ((n - fw) / 2) as i64, ((n - fh) / 2) as i64);
    out.into_raw()
}
pub const TITLE_H: u32 = 160;

pub const EXT_W: u32 = 1920;
pub const EXT_H: u32 = 1080;
pub const VID_W: u32 = 1280;
pub const VID_H: u32 = 720;

impl Statics {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let t0 = std::time::Instant::now();
        let n = NOISE3_SIZE;
        let noise3 = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("noise3"),
            size: wgpu::Extent3d {
                width: n,
                height: n,
                depth_or_array_layers: n,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &noise3,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &bake_noise3(n as usize),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(n * 4),
                rows_per_image: Some(n),
            },
            wgpu::Extent3d {
                width: n,
                height: n,
                depth_or_array_layers: n,
            },
        );
        let b = BLUE_SIZE;
        let blue = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("blue noise"),
            size: wgpu::Extent3d {
                width: b,
                height: b,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &blue,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &bake_blue(b as usize),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(b),
                rows_per_image: Some(b),
            },
            wgpu::Extent3d {
                width: b,
                height: b,
                depth_or_array_layers: 1,
            },
        );
        let repeat = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("repeat"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        println!("Noise volumes baked in {:.0} ms", t0.elapsed().as_secs_f64() * 1000.0);
        let ext = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("external frame"),
            size: wgpu::Extent3d {
                width: EXT_W,
                height: EXT_H,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let vid = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("video frames"),
            size: wgpu::Extent3d {
                width: VID_W,
                height: VID_H * 2,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let title = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("title"),
            size: wgpu::Extent3d {
                width: TITLE_W,
                height: TITLE_H,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let logo = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("logo"),
            size: wgpu::Extent3d {
                width: LOGO_N,
                height: LOGO_N,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let cam = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("camera"),
            size: wgpu::Extent3d {
                width: VID_W,
                height: VID_H,
                depth_or_array_layers: 1,
            },
            mip_level_count: CAM_MIPS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let me = Self {
            native_maps: Default::default(),
            noise3_view: noise3.create_view(&Default::default()),
            _noise3: noise3,
            blue_view: blue.create_view(&Default::default()),
            _blue: blue,
            repeat,
            ext_view: ext.create_view(&Default::default()),
            ext,
            vid_view: vid.create_view(&Default::default()),
            vid,
            title_view: title.create_view(&Default::default()),
            title,
            logo_view: logo.create_view(&Default::default()),
            logo,
            cam_view: cam.create_view(&Default::default()),
            cam,
            lum: {
                let b = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("safe lum"),
                    size: 16,
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                queue.write_buffer(&b, 0, bytemuck::cast_slice(&lum_init(false)));
                b
            },
        };
        me.upload_logo(queue, &app_logo());
        me
    }

    /// Put a webcam frame into the camera texture: its whole mip chain
    /// (`cam_mips`), or just VID_W x VID_H RGBA (the chain is built here).
    pub fn upload_cam(&self, queue: &wgpu::Queue, rgba: &[u8]) {
        let built;
        let chain = if rgba.len() == cam_chain_len() {
            rgba
        } else if rgba.len() == (VID_W * VID_H * 4) as usize {
            built = cam_mips(rgba);
            &built
        } else {
            return;
        };
        self.write_cam_levels(queue, chain, CAM_MIPS);
    }

    /// Wake Print uses the full-size colour and matte together. Don't
    /// stage three extra textures that its shader never reads.
    pub fn upload_cam_base(&self, queue: &wgpu::Queue, rgba: &[u8]) {
        if rgba.len() >= (VID_W * VID_H * 4) as usize {
            self.write_cam_levels(queue, rgba, 1);
        }
    }

    fn write_cam_levels(&self, queue: &wgpu::Queue, chain: &[u8], levels: u32) {
        let mut start = 0usize;
        for i in 0..levels {
            let (w, h) = (VID_W >> i, VID_H >> i);
            let n = (w * h * 4) as usize;
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.cam,
                    mip_level: i,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &chain[start..start + n],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w * 4),
                    rows_per_image: Some(h),
                },
                wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
            start += n;
        }
    }

    /// Put an image into the logo texture (fitted, see `logo_pixels`).
    pub fn upload_logo(&self, queue: &wgpu::Queue, img: &image::RgbaImage) {
        let px = logo_pixels(img);
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.logo,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &px,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(LOGO_N * 4),
                rows_per_image: Some(LOGO_N),
            },
            wgpu::Extent3d {
                width: LOGO_N,
                height: LOGO_N,
                depth_or_array_layers: 1,
            },
        );
    }

    /// Draw a rasterised line into the title texture (left-aligned,
    /// vertically centred; clipped to fit) and return the fraction of the
    /// width it covers, which shaders get as `u.look4.w`.
    pub fn upload_title(&self, queue: &wgpu::Queue, bmp: &crate::text::TextBitmap) -> f32 {
        let mut px = vec![0u8; (TITLE_W * TITLE_H) as usize];
        let f = blit_title(&mut px, bmp, 0, TITLE_H as usize);
        self.write_title(queue, &px);
        f
    }

    /// Put text into the title texture and return its `u.look4.w`. One
    /// line fills the texture, as `upload_title`. Two lines ("a\nb", for
    /// the scenes in `TWO_LINE_SCENES`) go one in each half, and look4.w
    /// packs both widths: the first line's share in its fraction (at most
    /// 0.999), the second's in thousandths in its whole part (at least 1),
    /// so a shader tells the two apart by `floor(w) > 0`.
    pub fn upload_title_text(&self, queue: &wgpu::Queue, text: &str) -> f32 {
        let Some((a, b)) = text.split_once('\n') else {
            return title_bitmap(text).map_or(0.0, |b| self.upload_title(queue, &b));
        };
        let half = (TITLE_H / 2) as usize;
        let mut px = vec![0u8; (TITLE_W * TITLE_H) as usize];
        let min = 1.0 / TITLE_W as f32;
        let fa = fit_bitmap(a, 66.0, TITLE_H / 2).map_or(min, |m| blit_title(&mut px, &m, 0, half));
        let fb = fit_bitmap(b, 66.0, TITLE_H / 2).map_or(min, |m| blit_title(&mut px, &m, half, half));
        self.write_title(queue, &px);
        fa.min(0.999) + (fb * 1000.0).round().max(1.0)
    }

    fn write_title(&self, queue: &wgpu::Queue, px: &[u8]) {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.title,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            px,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(TITLE_W),
                rows_per_image: Some(TITLE_H),
            },
            wgpu::Extent3d {
                width: TITLE_W,
                height: TITLE_H,
                depth_or_array_layers: 1,
            },
        );
    }
}

/// Scenes that draw two lines from the title texture (`upload_title_text`):
/// the drone shows spell one line, fly about, then spell the other.
pub const TWO_LINE_SCENES: [&str; 2] = ["drone_title", "drone_xmas"];

/// Copy a bitmap into rows `y0..y0+rows` of a title-texture buffer (left
/// aligned, centred in those rows, clipped) and return the width share.
fn blit_title(px: &mut [u8], bmp: &crate::text::TextBitmap, y0: usize, rows: usize) -> f32 {
    let w = TITLE_W as usize;
    let bw = (bmp.width as usize).min(w);
    let bh = (bmp.height as usize).min(rows);
    let top = y0 + (rows - bh) / 2;
    for y in 0..bh {
        let src = &bmp.mask[y * bmp.width as usize..y * bmp.width as usize + bw];
        px[(top + y) * w..(top + y) * w + bw].copy_from_slice(src);
    }
    (bw as f32 / w as f32).max(1.0 / w as f32)
}

/// Rasterise the title line to fit the title texture: 110 px cap height,
/// smaller for a long line so it never clips.
pub fn title_bitmap(text: &str) -> Option<crate::text::TextBitmap> {
    fit_bitmap(text, 110.0, TITLE_H)
}

/// Rasterise text at `px`, shrunk to fit the texture's width and `max_h`.
fn fit_bitmap(text: &str, px: f32, max_h: u32) -> Option<crate::text::TextBitmap> {
    let bmp = crate::text::rasterize(text, px)?;
    if bmp.width <= TITLE_W - 8 && bmp.height <= max_h {
        return Some(bmp);
    }
    let k = ((TITLE_W - 8) as f32 / bmp.width as f32).min(max_h as f32 / bmp.height as f32);
    crate::text::rasterize(text, px * k * 0.98)
}

// ---- 3D noise bake -------------------------------------------------------

fn hash3(x: i32, y: i32, z: i32, salt: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343)
        ^ (y as u32).wrapping_mul(0xd816_3841)
        ^ (z as u32).wrapping_mul(0xcb1a_b31f)
        ^ salt.wrapping_mul(0x1656_67b1);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^ (h >> 15)
}

fn unit(h: u32) -> f32 {
    (h >> 8) as f32 / (1u32 << 24) as f32
}

/// Tileable gradient (Perlin) noise with period `per` lattice cells, ~-1..1.
fn perlin(p: [f32; 3], per: i32, salt: u32) -> f32 {
    let i = [p[0].floor(), p[1].floor(), p[2].floor()];
    let f = [p[0] - i[0], p[1] - i[1], p[2] - i[2]];
    let w = f.map(|t| t * t * t * (t * (t * 6.0 - 15.0) + 10.0));
    let mut acc = [0.0f32; 8];
    for (k, a) in acc.iter_mut().enumerate() {
        let o = [(k & 1) as i32, ((k >> 1) & 1) as i32, ((k >> 2) & 1) as i32];
        let c = [
            (i[0] as i32 + o[0]).rem_euclid(per),
            (i[1] as i32 + o[1]).rem_euclid(per),
            (i[2] as i32 + o[2]).rem_euclid(per),
        ];
        let h = hash3(c[0], c[1], c[2], salt);
        // 12 edge gradients of a cube.
        let g: [f32; 3] = match h % 12 {
            0 => [1.0, 1.0, 0.0],
            1 => [-1.0, 1.0, 0.0],
            2 => [1.0, -1.0, 0.0],
            3 => [-1.0, -1.0, 0.0],
            4 => [1.0, 0.0, 1.0],
            5 => [-1.0, 0.0, 1.0],
            6 => [1.0, 0.0, -1.0],
            7 => [-1.0, 0.0, -1.0],
            8 => [0.0, 1.0, 1.0],
            9 => [0.0, -1.0, 1.0],
            10 => [0.0, 1.0, -1.0],
            _ => [0.0, -1.0, -1.0],
        };
        let d = [f[0] - o[0] as f32, f[1] - o[1] as f32, f[2] - o[2] as f32];
        *a = g[0] * d[0] + g[1] * d[1] + g[2] * d[2];
    }
    let lx = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let x00 = lx(acc[0], acc[1], w[0]);
    let x10 = lx(acc[2], acc[3], w[0]);
    let x01 = lx(acc[4], acc[5], w[0]);
    let x11 = lx(acc[6], acc[7], w[0]);
    lx(lx(x00, x10, w[1]), lx(x01, x11, w[1]), w[2])
}

/// Tileable Worley: 1 - distance to the nearest feature point, 0..1.
fn worley(p: [f32; 3], per: i32, salt: u32) -> f32 {
    let i = [p[0].floor(), p[1].floor(), p[2].floor()];
    let mut best = 9.0f32;
    for dz in -1..=1 {
        for dy in -1..=1 {
            for dx in -1..=1 {
                let c = [i[0] as i32 + dx, i[1] as i32 + dy, i[2] as i32 + dz];
                let h = [
                    c[0].rem_euclid(per),
                    c[1].rem_euclid(per),
                    c[2].rem_euclid(per),
                ];
                let fp = [
                    c[0] as f32 + unit(hash3(h[0], h[1], h[2], salt)),
                    c[1] as f32 + unit(hash3(h[0], h[1], h[2], salt ^ 0x9e37)),
                    c[2] as f32 + unit(hash3(h[0], h[1], h[2], salt ^ 0x7f4a)),
                ];
                let d = [p[0] - fp[0], p[1] - fp[1], p[2] - fp[2]];
                best = best.min(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]);
            }
        }
    }
    (1.0 - best.sqrt()).clamp(0.0, 1.0)
}

fn perlin_fbm(p: [f32; 3], per: i32, octaves: i32, salt: u32) -> f32 {
    let (mut v, mut a, mut f, mut norm) = (0.0, 1.0, 1.0f32, 0.0);
    for o in 0..octaves {
        v += a * perlin(p.map(|x| x * f), per * f as i32, salt + o as u32);
        norm += a;
        a *= 0.5;
        f *= 2.0;
    }
    v / norm
}

fn worley_fbm(p: [f32; 3], per: i32, salt: u32) -> f32 {
    worley(p, per, salt) * 0.625
        + worley(p.map(|x| x * 2.0), per * 2, salt + 1) * 0.25
        + worley(p.map(|x| x * 4.0), per * 4, salt + 2) * 0.125
}

/// RGBA8 volume, all channels tile with period 1 in uvw:
/// R = Perlin-Worley (billowy cloud shapes), G = Worley fbm at 4 cells,
/// B = Perlin fbm at 4 cells (smooth, 0.5-centred), A = Worley fbm at 8 cells.
fn bake_noise3(n: usize) -> Vec<u8> {
    let mut out = vec![0u8; n * n * n * 4];
    let threads = std::thread::available_parallelism().map_or(4, |c| c.get()).min(16);
    let slab = n.div_ceil(threads);
    std::thread::scope(|s| {
        for (t, chunk) in out.chunks_mut(slab * n * n * 4).enumerate() {
            s.spawn(move || {
                for (k, px) in chunk.chunks_mut(4).enumerate() {
                    let idx = t * slab * n * n + k;
                    let (x, y, z) = (idx % n, (idx / n) % n, idx / (n * n));
                    let p = [
                        (x as f32 + 0.5) / n as f32,
                        (y as f32 + 0.5) / n as f32,
                        (z as f32 + 0.5) / n as f32,
                    ];
                    let p4 = p.map(|v| v * 4.0);
                    let p8 = p.map(|v| v * 8.0);
                    let pf = perlin_fbm(p4, 4, 4, 11) * 0.5 + 0.5;
                    let w4 = worley_fbm(p4, 4, 101);
                    let w8 = worley_fbm(p8, 8, 202);
                    // Perlin-Worley: remap Perlin by Worley (Schneider 2015).
                    let pw = ((pf - (1.0 - w4)) / (1.0 - (1.0 - w4)).max(1e-3)).clamp(0.0, 1.0);
                    let pw = pw * 0.6 + pf * 0.4;
                    let smooth = perlin_fbm(p4, 4, 3, 303) * 0.5 + 0.5;
                    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                    px.copy_from_slice(&[q(pw), q(w4), q(smooth), q(w8)]);
                }
            });
        }
    });
    out
}

// ---- Blue noise (void and cluster, Ulichney 1993) -------------------------

fn bake_blue(n: usize) -> Vec<u8> {
    let len = n * n;
    let sigma = 1.9f32;
    // Toroidal Gaussian energy kernel, indexed by wrapped (dx, dy).
    let mut kern = vec![0.0f32; len];
    for dy in 0..n {
        for dx in 0..n {
            let wx = dx.min(n - dx) as f32;
            let wy = dy.min(n - dy) as f32;
            kern[dy * n + dx] = (-(wx * wx + wy * wy) / (2.0 * sigma * sigma)).exp();
        }
    }
    let mut energy = vec![0.0f32; len];
    let splat = |energy: &mut [f32], i: usize, sign: f32| {
        let (ix, iy) = (i % n, i / n);
        for y in 0..n {
            let ky = (y + n - iy) % n;
            for x in 0..n {
                let kx = (x + n - ix) % n;
                energy[y * n + x] += sign * kern[ky * n + kx];
            }
        }
    };
    let mut on = vec![false; len];
    // Initial pattern: ~10% random points.
    let mut rng = 0x1234_5678u32;
    let mut next = || {
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        rng
    };
    let initial = len / 10;
    let mut count = 0;
    while count < initial {
        let i = next() as usize % len;
        if !on[i] {
            on[i] = true;
            splat(&mut energy, i, 1.0);
            count += 1;
        }
    }
    let tightest = |on: &[bool], energy: &[f32]| {
        (0..len)
            .filter(|&i| on[i])
            .max_by(|&a, &b| energy[a].total_cmp(&energy[b]))
            .unwrap()
    };
    let largest_void = |on: &[bool], energy: &[f32]| {
        (0..len)
            .filter(|&i| !on[i])
            .min_by(|&a, &b| energy[a].total_cmp(&energy[b]))
            .unwrap()
    };
    // Relax: move the tightest cluster into the largest void until stable.
    for _ in 0..len {
        let c = tightest(&on, &energy);
        on[c] = false;
        splat(&mut energy, c, -1.0);
        let v = largest_void(&on, &energy);
        on[v] = true;
        splat(&mut energy, v, 1.0);
        if v == c {
            break;
        }
    }
    let mut rank = vec![0usize; len];
    // Phase 1: rank the initial points by removing tightest clusters.
    {
        let mut on1 = on.clone();
        let mut e1 = energy.clone();
        for r in (0..initial).rev() {
            let c = tightest(&on1, &e1);
            on1[c] = false;
            splat(&mut e1, c, -1.0);
            rank[c] = r;
        }
    }
    // Phases 2+3: fill the largest voids.
    for r in initial..len {
        let v = largest_void(&on, &energy);
        on[v] = true;
        splat(&mut energy, v, 1.0);
        rank[v] = r;
    }
    rank.iter()
        .map(|&r| ((r as f32 + 0.5) / len as f32 * 255.0) as u8)
        .collect()
}

// ---- Bloom ----------------------------------------------------------------

pub struct Bloom {
    layout: wgpu::BindGroupLayout,
    down_first: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    levels: Vec<(wgpu::Texture, wgpu::TextureView)>,
    /// `down_bgs[i]` samples level i-1 (level -1 = the scene target, rebuilt
    /// per frame since the ping-pong target alternates).
    down_bgs: Vec<wgpu::BindGroup>,
    up_bgs: Vec<wgpu::BindGroup>,
    /// The lens pass's output (lens.wgsl): the bloom pre-weighted plus every
    /// light present adds from the highlights, at the chain's top level size.
    /// This, not the chain, is what group(0) binding(7) shows present.
    post: (wgpu::Texture, wgpu::TextureView),
}

const BLOOM_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

impl Bloom {
    pub fn new(device: &wgpu::Device, w: u32, h: u32) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bloom"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("bloom"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("bloom.wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/bloom.wgsl").into()),
        });
        let make = |entry: &str, blend: Option<wgpu::BlendState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&pl),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: BLOOM_FORMAT,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let additive = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::REPLACE,
        };
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("bloom"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let mut b = Self {
            down_first: make("fs_down_first", None),
            down: make("fs_down", None),
            up: make("fs_up", Some(additive)),
            layout,
            sampler,
            levels: Vec::new(),
            down_bgs: Vec::new(),
            up_bgs: Vec::new(),
            post: Self::level_tex(device, "lens post", 1, 1),
        };
        b.resize(device, w, h);
        b
    }

    pub fn resize(&mut self, device: &wgpu::Device, w: u32, h: u32) {
        self.levels.clear();
        let (mut lw, mut lh) = (w, h);
        for i in 0..BLOOM_LEVELS {
            lw = (lw / 2).max(1);
            lh = (lh / 2).max(1);
            self.levels.push(Self::level_tex(device, &format!("bloom {i}"), lw, lh));
        }
        self.post = Self::level_tex(device, "lens post", (w / 2).max(1), (h / 2).max(1));
        // down_bgs[i] (i ≥ 1) samples level i-1; up_bgs[i] samples level i+1.
        self.down_bgs = (0..BLOOM_LEVELS)
            .map(|i| self.bg(device, &self.levels[i.saturating_sub(1)].1))
            .collect();
        self.up_bgs = (0..BLOOM_LEVELS - 1)
            .map(|i| self.bg(device, &self.levels[i + 1].1))
            .collect();
    }

    fn level_tex(device: &wgpu::Device, label: &str, w: u32, h: u32) -> (wgpu::Texture, wgpu::TextureView) {
        let t = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: BLOOM_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let v = t.create_view(&Default::default());
        (t, v)
    }

    fn bg(&self, device: &wgpu::Device, view: &wgpu::TextureView) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bloom"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        })
    }

    /// What present reads at group(0) binding(7): the lens pass's output
    /// (bloom pre-weighted + glare, flare, rays...), half res.
    pub fn view(&self) -> &wgpu::TextureView {
        &self.post.1
    }

    /// The chain's finished sum, half res: binding(7) of the lens pass's own
    /// bind groups (lens.wgsl reads it as bloom_tex).
    pub fn chain_view(&self) -> &wgpu::TextureView {
        &self.levels[0].1
    }

    /// Run the lens pass (lens.wgsl, compiled against the frame layout by
    /// the caller) into the post target. `bg` must bind `chain_view` at 7.
    pub fn lens(&self, enc: &mut wgpu::CommandEncoder, pipe: &wgpu::RenderPipeline, bg: &wgpu::BindGroup) {
        let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("lens"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.post.1,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        p.set_pipeline(pipe);
        p.set_bind_group(0, bg, &[]);
        p.draw(0..3, 0..1);
    }

    /// Record the down/up chain reading `scene` (the frame just rendered).
    pub fn encode(
        &self,
        device: &wgpu::Device,
        enc: &mut wgpu::CommandEncoder,
        scene: &wgpu::TextureView,
    ) {
        let first_bg = self.bg(device, scene);
        let pass = |enc: &mut wgpu::CommandEncoder,
                    target: &wgpu::TextureView,
                    pipe: &wgpu::RenderPipeline,
                    bg: &wgpu::BindGroup,
                    load: wgpu::LoadOp<wgpu::Color>| {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("bloom"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            p.set_pipeline(pipe);
            p.set_bind_group(0, bg, &[]);
            p.draw(0..3, 0..1);
        };
        let clear = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
        pass(enc, &self.levels[0].1, &self.down_first, &first_bg, clear);
        for i in 1..BLOOM_LEVELS {
            pass(enc, &self.levels[i].1, &self.down, &self.down_bgs[i], clear);
        }
        for i in (0..BLOOM_LEVELS - 1).rev() {
            pass(enc, &self.levels[i].1, &self.up, &self.up_bgs[i], wgpu::LoadOp::Load);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn noise_stats() {
        let n = 32;
        let v = super::bake_noise3(n);
        for c in 0..4 {
            let vals: Vec<f32> = v.chunks(4).map(|p| p[c] as f32 / 255.0).collect();
            let mean = vals.iter().sum::<f32>() / vals.len() as f32;
            let mut s = vals.clone();
            s.sort_by(f32::total_cmp);
            println!(
                "ch{c}: mean {mean:.3} p05 {:.3} p50 {:.3} p95 {:.3}",
                s[s.len() / 20],
                s[s.len() / 2],
                s[s.len() * 19 / 20]
            );
        }
    }
}
