//! Screen and mesh materials share the renderer's volume. Maps stay
//! resident across cuts, decoded only on first use.
use crate::gfx::Statics;
use std::sync::OnceLock;

#[derive(Clone, Copy)]
pub enum Map {
    Studio,
    Neon,
    Synth,
    Rose,
    DrumPlate,
    TTPlate,
    StartBtn,
    Slipmat,
    MixPanel,
    FxScreen,
    Label0,
    Label1,
    Label2,
    Label3,
    CdjPlate,
    CdjScreen0,
    CdjScreen1,
    Forest,
    Village,
    Dichroic,
    Stained,
    Lake,
}

#[derive(Default)]
pub struct Cache([OnceLock<Result<wgpu::TextureView, String>>; Map::Lake as usize + 1]);

fn upload(device: &wgpu::Device, queue: &wgpu::Queue, map: Map) -> image::ImageResult<wgpu::TextureView> {
    let bytes: &[u8] = match map {
        Map::Forest => include_bytes!("../../assets/native3d/HqForest.jpg"),
        Map::Village => include_bytes!("../../assets/native3d/HqVillage.jpg"),
        Map::Dichroic => include_bytes!("../../assets/native3d/HqGlassDichroic.jpg"),
        Map::Stained => include_bytes!("../../assets/native3d/HqGlassStained.jpg"),
        Map::Lake => include_bytes!("../../assets/native3d/HqLake.jpg"),
        Map::Studio => include_bytes!("../../assets/native3d/HqStudio.png"),
        Map::Neon => include_bytes!("../../assets/native3d/HqNeonRoom.png"),
        Map::Synth => include_bytes!("../../assets/native3d/HqSynthSky.png"),
        Map::Rose => include_bytes!("../../assets/native3d/TidalRose.png"),
        Map::DrumPlate => include_bytes!("../../assets/native3d/gear/GearDrumPlate.jpg"),
        Map::TTPlate => include_bytes!("../../assets/native3d/gear/GearTTPlate.jpg"),
        Map::StartBtn => include_bytes!("../../assets/native3d/gear/GearStartBtn.jpg"),
        Map::Slipmat => include_bytes!("../../assets/native3d/gear/GearSlipmat.jpg"),
        Map::MixPanel => include_bytes!("../../assets/native3d/gear/GearMixPanel.jpg"),
        Map::FxScreen => include_bytes!("../../assets/native3d/gear/GearFxScreen.png"),
        Map::Label0 => include_bytes!("../../assets/native3d/gear/GearLabel0.png"),
        Map::Label1 => include_bytes!("../../assets/native3d/gear/GearLabel1.png"),
        Map::Label2 => include_bytes!("../../assets/native3d/gear/GearLabel2.png"),
        Map::Label3 => include_bytes!("../../assets/native3d/gear/GearLabel3.png"),
        Map::CdjPlate => include_bytes!("../../assets/native3d/gear/GearCdjPlate.jpg"),
        Map::CdjScreen0 => include_bytes!("../../assets/native3d/gear/GearCdjScreen0.png"),
        Map::CdjScreen1 => include_bytes!("../../assets/native3d/gear/GearCdjScreen1.png"),
    };
    let mut img = image::load_from_memory(bytes)?.into_rgba8();
    let (w, h) = img.dimensions();
    let levels = w.max(h).ilog2() + 1;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("native3d sRGB"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    // Average in linear light. Premultiply during filtering so the black
    // outside the rose doesn't bleed into the coloured glass.
    let linear: [f32; 256] = std::array::from_fn(|i| {
        let c = i as f32 / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    });
    for level in 0..levels {
        let (w, h) = img.dimensions();
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: level,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            img.as_raw(),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        if level + 1 == levels {
            break;
        }
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        img = image::RgbaImage::from_fn(nw, nh, |x, y| {
            let mut sum = [0.0; 3];
            let mut alpha = 0.0_f32;
            let mut count = 0.0_f32;
            for j in y * h / nh..(y + 1) * h / nh {
                for i in x * w / nw..(x + 1) * w / nw {
                    let p = img.get_pixel(i, j);
                    let a = p[3] as f32;
                    for k in 0..3 {
                        sum[k] += linear[p[k] as usize] * a;
                    }
                    alpha += a;
                    count += 1.0;
                }
            }
            let [r, g, b] = sum.map(|v| {
                let c = v / alpha.max(1.0);
                let s = if c <= 0.0031308 { 12.92 * c } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
                (s * 255.0 + 0.5) as u8
            });
            image::Rgba([r, g, b, (alpha / count + 0.5) as u8])
        });
    }
    Ok(texture.create_view(&Default::default()))
}

pub(super) fn view<'a>(
    device: &wgpu::Device, queue: &wgpu::Queue, s: &'a Statics, map: Map,
) -> anyhow::Result<&'a wgpu::TextureView> {
    s.native_maps.0[map as usize]
        .get_or_init(|| upload(device, queue, map).map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| anyhow::anyhow!("native texture: {e}"))
}

pub fn group(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    s: &Statics,
    maps: &[Map],
    slots: usize,
) -> anyhow::Result<(wgpu::BindGroupLayout, wgpu::BindGroup)> {
    let mut views = vec![&s.blue_view; slots.max(2).max(maps.len())];
    for (slot, &map) in views.iter_mut().zip(maps) {
        *slot = view(device, queue, s, map)?;
    }
    let entry =
        |binding, ty| wgpu::BindGroupLayoutEntry { binding, ty, visibility: wgpu::ShaderStages::FRAGMENT, count: None };
    let tex = |view_dimension| wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension,
        multisampled: false,
    };
    let mut bindings = vec![
        entry(0, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
        entry(1, tex(wgpu::TextureViewDimension::D3)),
    ];
    // A shallow view along a panel can span several texels in depth
    // while the lettering is still resolved horizontally. Keep the
    // repeating sampler for the full-screen shows' panoramas and noise.
    let print = (slots > 0).then(|| {
        device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("native3d printed panels"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 4,
            ..Default::default()
        })
    });
    let sampler = print.as_ref().unwrap_or(&s.repeat);
    let mut entries = vec![
        wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::Sampler(sampler) },
        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&s.noise3_view) },
    ];
    for (i, view) in views.into_iter().enumerate() {
        let binding = i as u32 + 2;
        bindings.push(entry(binding, tex(wgpu::TextureViewDimension::D2)));
        entries.push(wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(view) });
    }
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("native3d maps"),
        entries: &bindings,
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("native3d maps"),
        layout: &layout,
        entries: &entries,
    });
    Ok((layout, group))
}
