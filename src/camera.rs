//! Webcam as a source (Settings > Camera; `camera_*` scenes).
//!
//! Off until a camera is picked: nothing is opened, and no camera scene is
//! in rotation. With one picked, a capture thread (`nokhwa`: Media
//! Foundation on Windows, AVFoundation on macOS) keeps the newest frame,
//! fitted to the video texture's size (VID_W x VID_H, RGBA), and the render
//! loop uploads it into `vid_tex` slot 0 while a `camera_*` scene is on
//! air. `LIVE` is true while frames arrive: it gates the camera scenes and
//! lights the panel's "camera on" marker.
//!
//! macOS: the camera needs permission. `permit` asks once
//! (`nokhwa_initialize`; the app's Info.plist must carry
//! NSCameraUsageDescription and its entitlements `device.camera`), and the
//! capture thread waits for the answer before opening the camera: a session
//! started while the prompt is up opens fine and never delivers a frame.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Frames are arriving from the picked camera.
pub static LIVE: AtomicBool = AtomicBool::new(false);

/// Camera permission: 0 not answered yet, 1 granted, 2 refused (macOS;
/// always 1 elsewhere). `refused` tells the panel.
static PERM: AtomicU8 = AtomicU8::new(if cfg!(target_os = "macos") { 0 } else { 1 });

/// The OS refused camera access (macOS Privacy & Security > Camera).
pub fn refused() -> bool {
    PERM.load(Ordering::Relaxed) == 2
}

/// Something wants the person cut-out (the Person key, or the dancer as
/// you): the camera thread runs the segmentation model and puts the mask in
/// each frame's alpha (segment.rs). Set by the render loop each frame.
pub static WANT_CUTOUT: AtomicBool = AtomicBool::new(false);
/// Silhouette scenes share matte repair. A keyed layer still uses the original mask.
pub static WANT_REPAIR: AtomicBool = AtomicBool::new(false);
/// Only Wake Print can skip the mip chain. Particles carries flow in mip 3.
pub static WANT_WAKE: AtomicBool = AtomicBool::new(false);

/// The cameras found by the last `refresh_names` (human names).
static NAMES: Mutex<Vec<String>> = Mutex::new(Vec::new());
static LISTING: AtomicBool = AtomicBool::new(false);

/// The newest frame and its serial. Wake Print can send just level 0.
/// A scene change in flight is safe because upload_cam can rebuild mips.
pub type Frame = Option<(u64, Arc<Vec<u8>>)>;

pub struct Capture {
    want: Arc<Mutex<String>>,
    frame: Arc<Mutex<Frame>>,
}

impl Capture {
    /// Start the capture thread (idle until `set` names a camera).
    pub fn start() -> Self {
        let want = Arc::new(Mutex::new(String::new()));
        let frame: Arc<Mutex<Frame>> = Arc::default();
        let (w, f) = (want.clone(), frame.clone());
        std::thread::Builder::new()
            .name("camera".into())
            .spawn(move || run(w, f))
            .ok();
        Capture { want, frame }
    }

    /// The camera to capture (a name, or a part of one); "" closes it.
    pub fn set(&self, name: &str) {
        let mut w = self.want.lock().unwrap_or_else(|e| e.into_inner());
        if *w != name {
            *w = name.to_string();
        }
    }

    /// The newest frame if it's newer than `seen`.
    pub fn newer(&self, seen: u64) -> Option<(u64, Arc<Vec<u8>>)> {
        let f = self.frame.lock().unwrap_or_else(|e| e.into_inner());
        f.as_ref().filter(|(s, _)| *s != seen).cloned()
    }
}

/// The cameras found last time (`refresh_names` updates it).
pub fn names() -> Vec<String> {
    NAMES.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// List the cameras again, on a thread (the query can take a moment).
pub fn refresh_names() {
    // At most every 1.5 s (the panel asks each frame its picker is open
    // with nothing listed).
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    {
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        if last.is_some_and(|t| t.elapsed() < Duration::from_millis(1500)) {
            return;
        }
        *last = Some(Instant::now());
    }
    if LISTING.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(|| {
        let n = std::panic::catch_unwind(list).unwrap_or_default();
        *NAMES.lock().unwrap_or_else(|e| e.into_inner()) = n;
        LISTING.store(false, Ordering::Release);
    });
}

#[cfg(any(windows, target_os = "macos"))]
fn list() -> Vec<String> {
    permit();
    nokhwa::query(nokhwa::utils::ApiBackend::Auto)
        .map(|v| v.iter().map(|c| c.human_name()).collect())
        .unwrap_or_else(|e| {
            eprintln!("camera: listing failed: {e}");
            Vec::new()
        })
}

#[cfg(not(any(windows, target_os = "macos")))]
fn list() -> Vec<String> {
    Vec::new()
}

/// macOS asks for camera permission once; elsewhere nothing to do.
#[cfg(any(windows, target_os = "macos"))]
fn permit() {
    #[cfg(target_os = "macos")]
    {
        static ASKED: std::sync::Once = std::sync::Once::new();
        ASKED.call_once(|| {
            println!("camera: asking macOS for camera access");
            nokhwa::nokhwa_initialize(|ok| {
                println!("camera: access {}", if ok { "granted" } else { "refused" });
                PERM.store(if ok { 1 } else { 2 }, Ordering::Relaxed);
                if !ok {
                    eprintln!("camera: permission refused (System Settings > Privacy & Security > Camera)");
                }
            });
        });
        // Turned on in System Settings since it was refused.
        if PERM.load(Ordering::Relaxed) == 2 && nokhwa::nokhwa_check() {
            PERM.store(1, Ordering::Relaxed);
        }
    }
}

/// One control of a camera scene (Perform > scene controls). Values are
/// kept per scene in `Settings::show_params` (as the Unity show knobs are)
/// and reach the shader in `Uniforms::roto4`/`roto5.x`, in table order.
pub struct SceneParam {
    pub id: &'static str,
    pub label: &'static str,
    pub tip: &'static str,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    /// Shown as whole numbers.
    pub whole: bool,
}

const fn p(id: &'static str, label: &'static str, tip: &'static str, min: f32, max: f32, default: f32) -> SceneParam {
    SceneParam { id, label, tip, min, max, default, whole: false }
}

const OUTLINE: [SceneParam; 5] = [
    p("cam_glow", "Glow", "How bright the traced lines are", 0.0, 2.0, 1.0),
    p("cam_detail", "Detail", "Low: only the big outlines. High: finer lines (and more camera noise)", 0.0, 1.0, 0.35),
    p("cam_trails", "Trails", "How long the lines' trails last", 0.0, 0.95, 0.82),
    p("cam_ripple", "Ripple", "How much the lines ripple with the mids", 0.0, 2.0, 1.0),
    p("cam_stream", "Stream", "How fast the trails stream out from the centre", 0.0, 2.0, 1.0),
];

const KALEIDO: [SceneParam; 4] = [
    SceneParam { whole: true, ..p("cam_segments", "Segments", "How many mirrored segments", 3.0, 12.0, 8.0) },
    p("cam_zoom", "Zoom", "How far into the camera the mandala looks", 0.5, 2.0, 1.0),
    p("cam_spin", "Spin", "How fast it turns", 0.0, 2.0, 1.0),
    p("cam_palette", "Palette", "0: the camera's own colours. 1: the show's palette", 0.0, 1.0, 0.3),
];

const SLITSCAN: [SceneParam; 4] = [
    p("cam_speed", "Speed", "How fast the smear runs to the left", 0.0, 2.0, 1.0),
    p("cam_wave", "Wave", "How much the ribbons wave with the bass", 0.0, 2.0, 1.0),
    p("cam_fade", "Fade", "How quickly old ribbons fade", 0.0, 1.0, 0.3),
    p("cam_palette", "Palette", "How much ageing ribbons take the show's palette", 0.0, 1.0, 0.4),
];

const PARTICLES: [SceneParam; 6] = [
    p("cam_dissolve", "Dissolve", "How much of you breaks off as dust that drifts away and re-forms (more on kicks and in breakdowns)", 0.0, 1.0, 0.35),
    p("cam_burst", "Burst", "How hard each kick knocks the particles off your body", 0.0, 2.0, 1.0),
    p("cam_flow", "Flow", "How fast the cloud streams through your shape (the mids stir it more)", 0.0, 2.0, 1.0),
    p("cam_size", "Size", "How big each particle is", 0.5, 2.0, 1.0),
    p("cam_colour", "Colour", "0: icy white light. 1: the show's palette", 0.0, 1.0, 0.75),
    p("cam_trails", "Trails", "How long the particles' trails last", 0.0, 0.95, 0.55),
];

const FLAME: [SceneParam; 5] = [
    p("cam_height", "Height", "How tall the flames climb", 0.3, 2.0, 1.0),
    p("cam_heat", "Heat", "How fiercely the flames burn off your outline", 0.0, 2.0, 1.0),
    p("cam_turbulence", "Turbulence", "How much the mids churn the flames sideways", 0.0, 2.0, 1.0),
    p("cam_body", "Body", "0: a dark silhouette in the fire. 1: you, as the camera sees you", 0.0, 1.0, 0.5),
    p("cam_palette", "Palette", "0: real fire colours. 1: the show's palette", 0.0, 1.0, 0.0),
];

/// Camera scenes that draw only the person: they need the cut-out (MODNet)
/// running while they're on air.
pub fn needs_cutout(scene: &str) -> bool {
    matches!(scene, "camera_particles" | "camera_flame" | "camera_wake")
}

/// Camera scenes that read the camera's motion (`camflow`, in the last mip's
/// colour): the camera thread measures it while one is on air.
pub fn needs_flow(scene: &str) -> bool {
    scene == "camera_particles"
}

/// Set by the render loop while a `needs_flow` scene is on air.
pub static WANT_FLOW: AtomicBool = AtomicBool::new(false);

/// The Now Playing scene's controls (not a camera scene, but it rides the
/// same per-scene slots: the camera layer's rotoscope stands down while a
/// scene with its own controls is on air). `np_text` also picks the line
/// main.rs rasterises into the title texture.
const NOW_PLAYING: [SceneParam; 8] = [
    SceneParam { whole: true, ..p("np_text", "Text", "0: artist - title. 1: title only. 2: artist only. 3: the DJ name (Stream > Branding)", 0.0, 3.0, 0.0) },
    p("np_size", "Size", "How big the text is", 0.4, 1.6, 1.0),
    p("np_height", "Height", "Where the text sits: down (-) or up (+) from the middle", -0.7, 0.7, 0.0),
    p("np_scatter", "Scatter", "How hard each kick blows the letters apart", 0.0, 2.0, 1.0),
    p("np_dissolve", "Dissolve", "How far the text melts into a swirl at the end of each phrase (0: always readable)", 0.0, 1.0, 0.5),
    p("np_colour", "Colour", "0: white. 1: the show's palette", 0.0, 1.0, 0.7),
    p("np_wave", "Wave", "How much the letters ripple with the bass", 0.0, 2.0, 1.0),
    p("np_backdrop", "Backdrop", "How many points drift behind the text as a starfield", 0.0, 1.0, 0.5),
];

/// The id of the Now Playing scene.
pub const NOW_PLAYING_SCENE: &str = "now_playing";

/// The controls of a scene that has its own: the camera scenes and Now
/// Playing (none for others; camera_roto has the rotoscope look,
/// `Settings::roto_*`).
pub fn scene_params(scene: &str) -> &'static [SceneParam] {
    match scene {
        "camera_outline" => &OUTLINE,
        "camera_kaleido" => &KALEIDO,
        "camera_slitscan" => &SLITSCAN,
        "camera_particles" => &PARTICLES,
        "camera_flame" => &FLAME,
        NOW_PLAYING_SCENE => &NOW_PLAYING,
        _ => &[],
    }
}

/// A camera scene's saved value for `p` (its default when unset).
pub fn param_value(saved: &std::collections::BTreeMap<String, std::collections::BTreeMap<String, f32>>, scene: &str, p: &SceneParam) -> f32 {
    saved
        .get(scene)
        .and_then(|m| m.get(p.id))
        .copied()
        .filter(|v| v.is_finite())
        .unwrap_or(p.default)
        .clamp(p.min, p.max)
}

/// A scene's own controls as (roto4, roto5) for the shader (up to eight); the
/// rotoscope look's defaults for any other scene.
pub fn scene_uniforms(saved: &std::collections::BTreeMap<String, std::collections::BTreeMap<String, f32>>, scene: &str) -> ([f32; 4], [f32; 4]) {
    if scene_params(scene).is_empty() {
        return ([1.0, 0.5, 0.35, 4.0], [0.4, 0.0, 0.0, 0.0]);
    }
    let mut v = [0.0f32; 8];
    for (i, p) in scene_params(scene).iter().enumerate().take(8) {
        v[i] = param_value(saved, scene, p);
    }
    ([v[0], v[1], v[2], v[3]], [v[4], v[5], v[6], v[7]])
}

/// Fit an RGB frame into VID_W x VID_H (cover: fill, crop the overflow),
/// as RGBA.
pub fn fit(img: &image::RgbImage) -> Vec<u8> {
    use crate::gfx::{VID_H, VID_W};
    let (w, h) = (img.width().max(1), img.height().max(1));
    let rgba = image::DynamicImage::ImageRgb8(img.clone()).to_rgba8();
    if (w, h) == (VID_W, VID_H) {
        return rgba.into_raw();
    }
    let k = (VID_W as f32 / w as f32).max(VID_H as f32 / h as f32);
    let (sw, sh) = (((w as f32 * k).ceil() as u32).max(VID_W), ((h as f32 * k).ceil() as u32).max(VID_H));
    let big = image::imageops::resize(&rgba, sw, sh, image::imageops::FilterType::Triangle);
    image::imageops::crop_imm(&big, (sw - VID_W) / 2, (sh - VID_H) / 2, VID_W, VID_H)
        .to_image()
        .into_raw()
}

#[cfg(any(windows, target_os = "macos"))]
fn run(want: Arc<Mutex<String>>, frame: Arc<Mutex<Frame>>) {
    use nokhwa::pixel_format::RgbFormat;
    use nokhwa::utils::{ApiBackend, CameraFormat, FrameFormat, RequestedFormat, RequestedFormatType, Resolution};
    let mut serial = 0u64;
    let mut retry_at = Instant::now();
    loop {
        let name = want.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if name.trim().is_empty() || Instant::now() < retry_at {
            LIVE.store(false, Ordering::Relaxed);
            std::thread::sleep(Duration::from_millis(200));
            continue;
        }
        permit();
        // Wait for the permission answer (the prompt may be up), and
        // re-check now and then once refused.
        match PERM.load(Ordering::Relaxed) {
            0 => {
                std::thread::sleep(Duration::from_millis(200));
                continue;
            }
            2 => {
                retry_at = Instant::now() + Duration::from_secs(3);
                continue;
            }
            _ => {}
        }
        // Open the camera whose name matches (exact first, then a part).
        let opened = std::panic::catch_unwind(|| -> Result<nokhwa::Camera, String> {
            let cams = nokhwa::query(ApiBackend::Auto).map_err(|e| e.to_string())?;
            let pick = cams
                .iter()
                .find(|c| c.human_name() == name)
                .or_else(|| cams.iter().find(|c| c.human_name().to_lowercase().contains(&name.to_lowercase())))
                .ok_or_else(|| format!("no camera named {name:?}"))?;
            // `Closest` only matches its exact frame format: Mac cameras
            // (FaceTime HD, Continuity) offer YUYV/NV12 and no MJPEG, so an
            // MJPEG-only request never opened them. Try each in turn, then
            // whatever the camera has.
            let mut tries: Vec<RequestedFormatType> = [FrameFormat::MJPEG, FrameFormat::YUYV, FrameFormat::NV12]
                .into_iter()
                .map(|f| RequestedFormatType::Closest(CameraFormat::new(Resolution::new(1280, 720), f, 30)))
                .collect();
            tries.push(RequestedFormatType::None);
            let mut err = String::from("no usable format");
            let mut cam = None;
            for t in tries {
                match nokhwa::Camera::new(pick.index().clone(), RequestedFormat::new::<RgbFormat>(t)) {
                    Ok(c) => {
                        cam = Some(c);
                        break;
                    }
                    Err(e) => err = e.to_string(),
                }
            }
            let mut cam = cam.ok_or(err)?;
            cam.open_stream().map_err(|e| e.to_string())?;
            Ok(cam)
        });
        let mut cam = match opened {
            Ok(Ok(c)) => {
                println!("camera: {name} open ({})", c.resolution());
                c
            }
            Ok(Err(e)) => {
                eprintln!("camera: {e}");
                retry_at = Instant::now() + Duration::from_secs(3);
                continue;
            }
            Err(_) => {
                eprintln!("camera: {name}: the driver panicked");
                retry_at = Instant::now() + Duration::from_secs(3);
                continue;
            }
        };
        // Capture until the pick changes or the camera fails.
        let mut last_ok = Instant::now();
        // The cut-out worker, started the first time the cut-out is wanted.
        let mut seg: Option<crate::segment::Cutter> = None;
        // The camera's motion (camflow), while a scene wants it.
        let mut flow: Option<crate::camflow::Flow> = None;
        let mut last_frame: Option<Instant> = None;
        loop {
            if *want.lock().unwrap_or_else(|e| e.into_inner()) != name {
                break;
            }
            let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                cam.frame().ok().and_then(|b| b.decode_image::<RgbFormat>().ok())
            }))
            .ok()
            .flatten();
            match got {
                Some(img) => {
                    serial = serial.wrapping_add(1);
                    let mut level0 = fit(&img);
                    if WANT_CUTOUT.load(Ordering::Relaxed) {
                        use crate::gfx::{VID_H, VID_W};
                        seg.get_or_insert_with(crate::segment::Cutter::start).cut(
                            &mut level0,
                            VID_W as usize,
                            VID_H as usize,
                        );
                    }
                    let wants_flow = WANT_FLOW.load(Ordering::Relaxed);
                    let mut chain = if !wants_flow && WANT_WAKE.load(Ordering::Relaxed) {
                        level0
                    } else {
                        crate::gfx::cam_mips(&level0)
                    };
                    if wants_flow {
                        let now = Instant::now();
                        let dt = last_frame.map_or(0.0, |t: Instant| (now - t).as_secs_f32());
                        last_frame = Some(now);
                        flow.get_or_insert_with(crate::camflow::Flow::new).apply(&mut chain, dt);
                    } else {
                        // Start afresh next time: an old frame isn't "the last".
                        flow = None;
                        last_frame = None;
                    }
                    *frame.lock().unwrap_or_else(|e| e.into_inner()) = Some((serial, Arc::new(chain)));
                    last_ok = Instant::now();
                    LIVE.store(true, Ordering::Relaxed);
                }
                None => {
                    if last_ok.elapsed() > Duration::from_secs(2) {
                        eprintln!("camera: {name}: no frames, reopening");
                        retry_at = Instant::now() + Duration::from_secs(2);
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
        }
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cam.stop_stream()));
        LIVE.store(false, Ordering::Relaxed);
        *frame.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
fn run(_want: Arc<Mutex<String>>, _frame: Arc<Mutex<Frame>>) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silhouette_scenes_share_a_cutout_but_only_particles_needs_flow() {
        for scene in ["camera_wake", "camera_flame", "camera_particles"] {
            assert!(needs_cutout(scene));
            assert_eq!(needs_flow(scene), scene == "camera_particles");
        }
        assert!(!needs_cutout("camera_outline"));
    }

    /// Any camera size fills the video texture exactly (cropped, not
    /// stretched or letterboxed).
    #[test]
    fn fit_fills_the_video_texture() {
        use crate::gfx::{VID_H, VID_W};
        for (w, h) in [(640, 480), (1920, 1080), (1280, 720), (720, 1280)] {
            let img = image::RgbImage::from_pixel(w, h, image::Rgb([10, 200, 30]));
            let px = fit(&img);
            assert_eq!(px.len(), (VID_W * VID_H * 4) as usize, "{w}x{h}");
            assert_eq!(&px[..4], &[10, 200, 30, 255]);
        }
    }

    /// The mip chain is the full length and each level averages the last.
    #[test]
    fn mips_halve_and_average() {
        use crate::gfx::{cam_chain_len, cam_mips, VID_H, VID_W};
        let mut l0 = vec![0u8; (VID_W * VID_H * 4) as usize];
        for (i, p) in l0.chunks_mut(4).enumerate() {
            let v = if (i % VID_W as usize) % 2 == 0 { 200 } else { 100 };
            p.copy_from_slice(&[v, v, v, 255]);
        }
        let chain = cam_mips(&l0);
        assert_eq!(chain.len(), cam_chain_len());
        let l1 = &chain[l0.len()..];
        assert_eq!(&l1[..4], &[150, 150, 150, 255]);
    }
}
