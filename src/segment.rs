//! Person segmentation for the camera: who's the person, what's the room.
//!
//! Two models, both Apache 2.0, both run on rten (the same pure-Rust runtime
//! as Beat This!):
//!
//! - **MODNet** (portrait matting, ZHKKKe/MODNet, the ONNX conversion from
//!   huggingface.co/Xenova/modnet): the one we want. It knows a chair or a
//!   shelf behind you isn't you, where MediaPipe's selfie model kept the
//!   whole shelf (owner: "leaves a lot of the background behind"). 26 MB,
//!   so it's downloaded on first use to `<data dir>/models` (SHA-checked),
//!   like the beat model.
//! - **MediaPipe selfie segmentation** (landscape, 256x144; bundled in
//!   assets/, 450 kB): used until MODNet is downloaded, or if it can't be.
//!
//! The mask goes into the frame's alpha channel, so the camera texture
//! carries it (`cam_tex.a`) with no texture of its own. MODNet takes 30-60
//! ms a frame on the CPU, so the camera thread hands frames to a worker
//! (`Cutter`) and applies the newest mask it has: the camera never waits.

use anyhow::{anyhow, Context, Result};
use rten::{Model, NodeId, RunOptions, ThreadPool, Value};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::{mpsc, Arc, OnceLock};

/// The cut-out's own threads: MODNet on the app's shared 2-thread rten pool
/// took ~100 ms a frame (and would hold up the beat model); on 4 of its own
/// it was ~65 ms, on 6 ~58 ms. Built on first use, idle while the cut-out is off.
fn pool() -> Arc<ThreadPool> {
    static POOL: OnceLock<Arc<ThreadPool>> = OnceLock::new();
    POOL.get_or_init(|| {
        let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
        Arc::new(ThreadPool::with_num_threads((n / 2).clamp(2, 6)))
    })
    .clone()
}

/// The bundled fallback model (assets/; its SHA-256 is pinned by a test).
pub const SELFIE: &[u8] = include_bytes!("../assets/selfie_segmentation_landscape.onnx");
const SELFIE_W: usize = 256;
const SELFIE_H: usize = 144;

/// MODNet, pinned to a commit of the Hugging Face repo and checked by hash.
const MODNET_FILE: &str = "modnet.onnx";
const MODNET_URL: &str =
    "https://huggingface.co/Xenova/modnet/resolve/fa2fa546052fba4c08921230a26cc69a333fca12/onnx/model.onnx";
const MODNET_SHA: &str = "07c308cf0fc7e6e8b2065a12ed7fc07e1de8febb7dc7839d7b7f15dd66584df9";
/// MODNet's input size: 16:9-ish and a multiple of 32. At 320 wide it
/// picked up bits of the shelf; 384 is clean.
const MODNET_W: usize = 384;
const MODNET_H: usize = 224;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Selfie,
    Modnet,
}

impl Kind {
    fn size(self) -> (usize, usize) {
        match self {
            Kind::Selfie => (SELFIE_W, SELFIE_H),
            Kind::Modnet => (MODNET_W, MODNET_H),
        }
    }
}

/// A person mask, `w` x `h`, 0..1.
#[derive(Clone, Default)]
pub struct Mask {
    pub w: usize,
    pub h: usize,
    pub v: Vec<f32>,
}

impl Mask {
    // Join a dark torso before testing connected area, or we can lose a whole arm.
    fn repair_silhouette(&mut self, rgb: &[u8]) {
        self.bridge_shirt(rgb);
        self.remove_scraps();
    }

    fn follow(&mut self, next: &Mask, repair: bool) {
        if self.w != next.w || self.h != next.h || self.v.len() != next.v.len() {
            self.clone_from(next);
            return;
        }
        // A moving hand used to leave 40% coverage at its previous
        // position. Wake Print repeated that ghost six times. Follow
        // decisive changes quickly, retaining the damping on soft edges.
        for (p, &v) in self.v.iter_mut().zip(&next.v) {
            let delta = v - *p;
            let rate = if repair {
                0.6 + 0.31 * ((delta.abs() - 0.42) / 0.48).clamp(0., 1.)
            } else {
                0.6
            };
            *p += delta * rate;
        }
    }

    // A single piece of background mistaken for a hand turns into six
    // floating scraps in Wake Print. Keep separate people and anything
    // joined even diagonally to a substantial silhouette.
    fn remove_scraps(&mut self) {
        let (w, h) = (self.w, self.h);
        let threshold = w * h / 550;
        // Walk horizontal runs. A solid shirt needs one queue entry
        // per row instead of a nine-neighbour search at every pixel.
        let mut pending: Vec<bool> = self.v.iter().map(|&a| a >= 0.16).collect();
        let mut region = Vec::new();
        for seed in 0..self.v.len() {
            if !pending[seed] {
                continue;
            }
            region.clear();
            let mut area = 0;
            let first = take_run(&mut pending, seed, w);
            region.push(first);
            let mut cursor = 0;
            while cursor < region.len() {
                let (start, end) = region[cursor];
                cursor += 1;
                area += end - start;
                let y = start / w;
                let left = (start % w).saturating_sub(1);
                let right = (end - y * w + 1).min(w);
                for row in [y.wrapping_sub(1), y + 1] {
                    if row >= h { continue; }
                    let mut i = row * w + left;
                    while i < row * w + right {
                        if pending[i] {
                            let run = take_run(&mut pending, i, w);
                            region.push(run);
                            i = run.1;
                        } else {
                            i += 1;
                        }
                    }
                }
            }
            if area < threshold {
                for &(start, end) in &region {
                    self.v[start..end].fill(0.);
                }
            }
        }
    }

    // MODNet sometimes keeps the head and hips but loses a dark shirt
    // against backlight. Bridge only a bounded gap between substantial,
    // aligned runs. Let the original image cut the bright room back out.
    fn bridge_shirt(&mut self, rgb: &[u8]) {
        let (w, h) = (self.w, self.h);
        let mut last: Option<(usize, f32, f32)> = None;
        for y in 0..h {
            let mut start = 0;
            let mut best = (0, 0);
            for x in 0..=w {
                if x == w || self.v[y * w + x] < 0.48 {
                    if x - start > best.1 - best.0 {
                        best = (start, x);
                    }
                    start = x + 1;
                }
            }
            let width = (best.1 - best.0) as f32;
            if width < w as f32 * 0.027 {
                continue;
            }
            let centre = (best.0 + best.1) as f32 * 0.5;
            let prev = last.replace((y, centre, width));
            let Some((top, cx, span)) = prev else { continue };
            let gap = (y - top) as f32;
            if gap < 2. || gap > 0.44 * h as f32 || (centre - cx).abs() > 0.12 * w as f32 {
                continue;
            }
            for row in top + 1..y {
                let t = (row - top) as f32 / gap;
                let c = cx + (centre - cx) * t;
                // The runs at the cut can be as narrow as a neck. Ease
                // out to shoulder width early, taper back into the hips.
                let shoulder = (t * (1. - t)).sqrt() * (1.35 - 0.7 * t);
                let radius = (0.5 * (span + (width - span) * t) + 0.39 * gap * shoulder)
                    .min(0.18 * w as f32);
                for x in (c - radius) as usize..w.min((c + radius) as usize + 1) {
                    let i = row * w + x;
                    let luma = 0.30 * rgb[3 * i] as f32 + 0.55 * rgb[3 * i + 1] as f32 + 0.15 * rgb[3 * i + 2] as f32;
                    let dark = ((162. - luma) / 69.).clamp(0., 1.);
                    let edge = ((radius - (x as f32 - c).abs()) / 2.).clamp(0., 1.);
                    self.v[i] = self.v[i].max(dark * edge);
                }
            }
        }
        // A lone row of confident pixels can split the repair in two.
        // Close short vertical notches only where there's dark fabric
        // between two solid edges. Work on the model grid, before scaling.
        let rows = (h / 32).clamp(3, 8);
        for x in 0..w {
            let mut top = None;
            for y in 0..h {
                if self.v[y*w + x] < 0.66 {
                    continue;
                }
                let Some(a) = top.replace(y) else { continue };
                if y <= a + 1 || y - a > rows + 1 {
                    continue;
                }
                let support = self.v[a*w + x].min(self.v[y*w + x]);
                for row in a+1..y {
                    let i = row*w + x;
                    let lum = (rgb[i*3] as f32 + 2.*rgb[i*3+1] as f32 + rgb[i*3+2] as f32)*0.25;
                    self.v[i] = self.v[i].max(support*((169.-lum)/70.).clamp(0.,1.));
                }
            }
        }
    }
}

// Consume the complete run containing i, including any overhang beyond
// the run above or below it. End is exclusive and never wraps a row.
fn take_run(pending: &mut [bool], i: usize, w: usize) -> (usize, usize) {
    let row = i - i % w;
    let (mut start, mut end) = (i, i + 1);
    while start > row && pending[start - 1] { start -= 1; }
    while end < row + w && pending[end] { end += 1; }
    pending[start..end].fill(false);
    (start, end)
}

pub struct Segmenter {
    model: Model,
    input: NodeId,
    output: NodeId,
    kind: Kind,
    /// Last mask, for smoothing over frames (less flicker at the edges).
    prev: Mask,
}

/// Where MODNet is: the download dir, then `models/` in the working dir or
/// next to the exe.
fn modnet_path() -> Option<PathBuf> {
    let mut c = vec![crate::config::data_dir().join("models"), PathBuf::from("models")];
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.to_path_buf())) {
        c.push(dir.join("models"));
    }
    c.into_iter().map(|d| d.join(MODNET_FILE)).find(|p| p.is_file())
}

/// Download MODNet to `<data dir>/models` (blocking; checked against its
/// SHA-256).
pub fn download_modnet() -> Result<PathBuf> {
    let dir = crate::config::data_dir().join("models");
    std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    let dest = dir.join(MODNET_FILE);
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(600)))
        .tls_config(crate::config::tls())
        .build()
        .new_agent();
    let resp = agent.get(MODNET_URL).call().context("downloading the cut-out model")?;
    let mut reader = resp.into_body().into_reader();
    let tmp = dest.with_extension("part");
    let mut file = std::fs::File::create(&tmp)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = reader.read(&mut buf).context("reading the cut-out model")?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])?;
        hasher.update(&buf[..n]);
    }
    drop(file);
    if crate::config::hex(&hasher.finalize()) != MODNET_SHA {
        let _ = std::fs::remove_file(&tmp);
        return Err(anyhow!("cut-out model: checksum mismatch"));
    }
    std::fs::rename(&tmp, &dest)?;
    Ok(dest)
}

impl Segmenter {
    /// MODNet if it's on disk, else the bundled selfie model.
    pub fn new() -> Result<Self> {
        if let Some(p) = modnet_path() {
            match std::fs::read(&p).map_err(anyhow::Error::from).and_then(|b| Self::load(b, Kind::Modnet)) {
                Ok(s) => return Ok(s),
                Err(e) => eprintln!("cut-out: {}: {e:#}; using the built-in model", p.display()),
            }
        }
        Self::selfie()
    }

    /// The bundled selfie model.
    pub fn selfie() -> Result<Self> {
        Self::load(SELFIE.to_vec(), Kind::Selfie)
    }

    /// MODNet, downloading it first if needed (blocking).
    pub fn modnet() -> Result<Self> {
        let p = match modnet_path() {
            Some(p) => p,
            None => download_modnet()?,
        };
        Self::load(std::fs::read(&p)?, Kind::Modnet)
    }

    fn load(bytes: Vec<u8>, kind: Kind) -> Result<Self> {
        let model = Model::load(bytes).context("loading the segmentation model")?;
        let input = *model.input_ids().first().ok_or_else(|| anyhow!("model has no input"))?;
        let output = *model.output_ids().first().ok_or_else(|| anyhow!("model has no output"))?;
        Ok(Segmenter { model, input, output, kind, prev: Mask::default() })
    }

    pub fn is_modnet(&self) -> bool {
        self.kind == Kind::Modnet
    }

    /// Describe the model (for `--seg-test`).
    pub fn describe(&self) -> String {
        let (w, h) = self.kind.size();
        format!("{:?} at {w}x{h}", self.kind)
    }

    /// The model's input size.
    pub fn size(&self) -> (usize, usize) {
        self.kind.size()
    }

    /// The raw person mask for an RGB image at `size()`.
    pub fn run_raw(&self, rgb: &[u8]) -> Result<Mask> {
        let (w, h) = self.kind.size();
        if rgb.len() != w * h * 3 {
            return Err(anyhow!("expected {w}x{h} RGB"));
        }
        // NCHW; the selfie model takes 0..1, MODNet -1..1.
        let mut x = vec![0f32; w * h * 3];
        for i in 0..w * h {
            for c in 0..3 {
                let v = rgb[i * 3 + c] as f32 / 255.0;
                x[c * w * h + i] = match self.kind {
                    Kind::Selfie => v,
                    Kind::Modnet => v * 2.0 - 1.0,
                };
            }
        }
        let v = Value::from_shape(&[1, 3, h, w][..], x).map_err(|e| anyhow!("input tensor: {e}"))?;
        let out = self
            .model
            .run(
                vec![(self.input, (&v).into())],
                &[self.output],
                Some({
                    let mut o = RunOptions::default();
                    o.thread_pool = Some(pool());
                    o.timing = std::env::var_os("TRIPPIN_SEG_TIMING").is_some();
                    o
                }),
            )
            .map_err(|e| anyhow!("segmentation: {e}"))?;
        let t = out
            .into_iter()
            .next()
            .and_then(|o| o.into_tensor::<f32>())
            .ok_or_else(|| anyhow!("segmentation: output isn't f32"))?;
        let mut m = t.into_data();
        if m.len() < w * h {
            return Err(anyhow!("segmentation: output {} values, expected {}", m.len(), w * h));
        }
        // [1, 1, H, W] or [1, H, W, 1]: either way W*H values in row order.
        m.truncate(w * h);
        Ok(Mask { w, h, v: m })
    }

    /// The mask, smoothed with the last one: the edges settle instead of
    /// flickering, while a move still shows within a few frames.
    pub fn run(&mut self, rgb: &[u8]) -> Result<Mask> {
        let m = self.run_raw(rgb)?;
        self.prev.follow(&m, false);
        Ok(self.prev.clone())
    }

    pub fn reset_history(&mut self) {
        self.prev.v.clear();
    }

    /// Cut the person out of an RGBA image in place (blocking): the mask
    /// goes into the alpha.
    pub fn cut(&mut self, rgba: &mut [u8], iw: usize, ih: usize, repair: bool, cached: &mut Option<Mask>) -> Result<()> {
        let (w, h) = self.kind.size();
        // A looping snap clip repeats inference inputs exactly. Cache the
        // raw predictions, never the history-dependent smoothed matte.
        if cached.is_none() {
            let rgb = downscale_rgb(rgba, iw, ih, w, h);
            let mut raw = self.run_raw(&rgb)?;
            if repair {
                raw.repair_silhouette(&rgb);
            }
            *cached = Some(raw);
        }
        self.prev.follow(cached.as_ref().unwrap(), repair);
        mask_into_alpha(&self.prev, rgba, iw, ih);
        Ok(())
    }
}

/// The cut-out off the camera thread: a worker runs the model on the newest
/// frame it's handed, and `cut` applies the newest mask it has made, so a
/// 40 ms model never holds the camera up. It starts on the bundled model
/// and switches to MODNet once that's loaded (downloaded first if needed).
pub struct Cutter {
    tx: mpsc::SyncSender<(Vec<u8>, usize, usize)>,
    spare: mpsc::Receiver<Vec<u8>>,
    rx: mpsc::Receiver<Mask>,
    last: Option<Mask>,
}

impl Cutter {
    pub fn start() -> Self {
        let (tx, frx) = mpsc::sync_channel::<(Vec<u8>, usize, usize)>(1);
        let (recycle, spare) = mpsc::channel();
        let _ = recycle.send(Vec::new());
        let (mtx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("cut-out".into())
            .spawn(move || {
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| worker(frx, mtx, recycle)));
            })
            .ok();
        Cutter { tx, spare, rx, last: None }
    }

    /// Put the person mask into `rgba`'s alpha: the newest mask made, and
    /// hand this frame to the worker if it's free. Until the first mask
    /// the frame is fully cut away (nothing rather than the whole room).
    pub fn cut(&mut self, rgba: &mut [u8], iw: usize, ih: usize) {
        // One reusable buffer is also the queue slot. Don't allocate
        // and copy 3.5 MiB just to discover the worker is still busy.
        if let Ok(mut px) = self.spare.try_recv() {
            px.clear();
            px.extend_from_slice(rgba);
            let _ = self.tx.try_send((px, iw, ih));
        }
        while let Ok(m) = self.rx.try_recv() {
            self.last = Some(m);
        }
        match &self.last {
            Some(m) => mask_into_alpha(m, rgba, iw, ih),
            None => rgba.chunks_mut(4).for_each(|p| p[3] = 0),
        }
    }
}

fn worker(
    frx: mpsc::Receiver<(Vec<u8>, usize, usize)>,
    mtx: mpsc::Sender<Mask>,
    recycle: mpsc::Sender<Vec<u8>>,
) {
    // The bundled model straight away; MODNet loads (or downloads) beside it.
    let mut seg = match Segmenter::new() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("camera: cut-out unavailable: {e:#}");
            return;
        }
    };
    let (btx, brx) = mpsc::channel();
    if !seg.is_modnet() {
        std::thread::spawn(move || {
            match Segmenter::modnet() {
                Ok(s) => {
                    let _ = btx.send(s);
                }
                Err(e) => eprintln!("camera: better cut-out model unavailable: {e:#}"),
            }
        });
    }
    while let Ok((px, iw, ih)) = frx.recv() {
        if let Ok(s) = brx.try_recv() {
            seg = s;
        }
        let (w, h) = seg.size();
        dump::maybe(&seg, &px, iw, ih);
        let rgb = downscale_rgb(&px, iw, ih, w, h);
        // The model owns the small RGB input now. Capture can queue
        // another frame while inference is running.
        if recycle.send(px).is_err() {
            return;
        }
        if let Ok(mut raw) = seg.run_raw(&rgb) {
            let repair = crate::camera::WANT_REPAIR.load(std::sync::atomic::Ordering::Relaxed);
            if repair {
                raw.repair_silhouette(&rgb);
            }
            seg.prev.follow(&raw, repair);
            if mtx.send(seg.prev.clone()).is_err() {
                return;
            }
        }
    }
}

/// `TRIPPIN_SEG_DUMP=<dir>`: while the cut-out runs, save a camera frame and
/// MODNet's raw mask every 0.7 s (up to 40), to see what the model makes of
/// a real room (a smaller 256x160 input looked fine on stock footage and lost
/// the owner's arms and body at his desk). Nothing is saved without it.
mod dump {
    use super::*;
    use std::time::{Duration, Instant};

    static STATE: std::sync::Mutex<Option<(Instant, u32)>> = std::sync::Mutex::new(None);

    pub fn maybe(seg: &Segmenter, px: &[u8], iw: usize, ih: usize) {
        let Some(dir) = std::env::var_os("TRIPPIN_SEG_DUMP").map(PathBuf::from) else { return };
        if !seg.is_modnet() {
            return;
        }
        let mut st = STATE.lock().unwrap();
        let (last, n) = st.get_or_insert((Instant::now() - Duration::from_secs(9), 0));
        if *n >= 40 || last.elapsed() < Duration::from_millis(700) {
            return;
        }
        *last = Instant::now();
        let k = *n;
        *n += 1;
        let _ = std::fs::create_dir_all(&dir);
        let rgb: Vec<u8> = px.chunks(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
        let _ = image::save_buffer(dir.join(format!("{k:02}_frame.png")), &rgb, iw as u32, ih as u32, image::ColorType::Rgb8);
        let (w, h) = seg.size();
        if let Ok(m) = seg.run_raw(&downscale_rgb(px, iw, ih, w, h)) {
            let g: Vec<u8> = m.v.iter().map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8).collect();
            let _ = image::save_buffer(dir.join(format!("{k:02}_mask.png")), &g, w as u32, h as u32, image::ColorType::L8);
        }
    }
}

/// Write `mask` into the alpha channel of an RGBA image of size `ow` x
/// `oh`, scaled up bilinearly.
pub fn mask_into_alpha(mask: &Mask, rgba: &mut [u8], ow: usize, oh: usize) {
    let (w, h) = (mask.w, mask.h);
    if w == 0 || h == 0 || ow == 0 || oh == 0 || mask.v.len() < w * h || rgba.len() < ow * oh * 4 {
        return;
    }
    let m = &mask.v;
    let sx = w as f32 / ow as f32;
    let sy = h as f32 / oh as f32;
    // At 720p three or four consecutive output rows reuse each model
    // row. Keep the two horizontally interpolated rows hot in cache.
    let cols: Vec<_> = (0..ow).map(|x| {
        let fx = ((x as f32 + 0.5) * sx - 0.5).clamp(0.0, (w - 1) as f32);
        let x0 = fx as usize;
        (x0, (x0 + 1).min(w - 1), fx - x0 as f32)
    }).collect();
    let mut rows = [vec![0.0; ow], vec![0.0; ow]];
    let mut loaded = [usize::MAX; 2];
    for (y, line) in rgba.chunks_exact_mut(ow*4).take(oh).enumerate() {
        let fy = ((y as f32 + 0.5) * sy - 0.5).clamp(0.0, (h - 1) as f32);
        let y0 = fy as usize;
        let y1 = (y0 + 1).min(h - 1);
        let ty = fy - y0 as f32;
        for i in [y0, y1] {
            let slot = i % 2;
            if loaded[slot] != i {
                let src = &m[i*w..(i+1)*w];
                for (out, &(x0, x1, tx)) in rows[slot].iter_mut().zip(&cols) {
                    *out = src[x0] * (1.0 - tx) + src[x1] * tx;
                }
                loaded[slot] = i;
            }
        }
        let pair = rows[y0%2].iter().zip(&rows[y1%2]);
        for (pixel, (&a, &b)) in line.chunks_exact_mut(4).zip(pair) {
            let v = a * (1.0 - ty) + b * ty;
            pixel[3] = (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        }
    }
}

// Same pixel centres and clipped triangle as imageops. Reuse one set of
// taps for every line. For a 720p camera we need at most 11 taps per axis.
struct Triangle {
    start: usize,
    count: usize,
    weights: [f32; 12],
}

fn triangles(input: usize, output: usize) -> Vec<Triangle> {
    let scale = input as f32 / output as f32;
    (0..output)
        .map(|i| {
            let centre = (i as f32 + 0.5) * scale;
            let start = (centre - scale).floor() as usize;
            let end = ((centre + scale).ceil() as usize).min(input);
            let count = end - start;
            let mut weights = [0.; 12];
            let mut sum = 0.;
            for (j, tap) in weights[..count].iter_mut().enumerate() {
                *tap = (1.0 - (((start + j) as f32 - (centre - 0.5)) / scale).abs()).max(0.);
                sum += *tap;
            }
            for tap in &mut weights[..count] {
                *tap /= sum;
            }
            Triangle { start, count, weights }
        })
        .collect()
}

/// A `w` x `h` RGB copy of an `iw` x `ih` RGBA image (filtered down).
pub fn downscale_rgb(rgba: &[u8], iw: usize, ih: usize, w: usize, h: usize) -> Vec<u8> {
    let Some(img) = image::ImageBuffer::<image::Rgba<u8>, _>::from_raw(iw as u32, ih as u32, rgba) else {
        return vec![0; w*h*3];
    };
    if w == 0 || h == 0 || !(w..=5*w).contains(&iw) || !(h..=5*h).contains(&ih) {
        let small = image::imageops::resize(&img, w as u32, h as u32, image::imageops::FilterType::Triangle);
        return small.pixels().flat_map(|p| [p[0], p[1], p[2]]).collect();
    }
    // Keep the vertical pass in cache. No full floating-point image or
    // output alpha plane needs to cross the CPU while MODNet is running.
    let xs = triangles(iw, w);
    let stride = iw * 4;
    let mut row = vec![0f32; stride];
    let mut rgb = Vec::with_capacity(w * h * 3);
    for y in triangles(ih, h) {
        row.fill(0.);
        for (j, &weight) in y.weights[..y.count].iter().enumerate() {
            let base = (y.start + j) * stride;
            for (v, &byte) in row.iter_mut().zip(&rgba[base..base + stride]) {
                *v += weight * byte as f32;
            }
        }
        for x in &xs {
            let mut colour = [0f32; 3];
            let pixels = row[x.start * 4..].chunks_exact(4);
            for (px, &weight) in pixels.zip(&x.weights[..x.count]) {
                for c in 0..3 {
                    colour[c] += weight * px[c];
                }
            }
            rgb.extend(colour.map(|v| (v + 0.5) as u8));
        }
    }
    rgb
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wake_releases_old_hand_positions_without_changing_other_cutouts() {
        let mut normal = Mask { w: 3, h: 1, v: vec![1., 0., 0.4] };
        let mut wake = normal.clone();
        let next = Mask { w: 3, h: 1, v: vec![0., 1., 0.5] };
        normal.follow(&next, false);
        wake.follow(&next, true);
        assert!(wake.v[0] < 0.16 && wake.v[1] > 0.9);
        assert_eq!(wake.v[2], normal.v[2]);
        assert!((normal.v[0] - 0.4).abs() < 1e-6);
        wake.v.clear();
        wake.follow(&next, true);
        assert_eq!(wake.v, next.v);
    }

    #[test]
    fn wake_runs_keep_branches_linked_by_a_wider_row() {
        let mut m = Mask { w: 100, h: 100, v: vec![0.; 10000] };
        m.v[100] = 1.;
        m.v[119] = 1.;
        m.v[201..219].fill(0.7);
        m.v[300] = 1.;
        m.v[9998..].fill(1.);
        m.remove_scraps();
        assert_eq!(m.v[100] + m.v[119] + m.v[300], 3.);
        assert_eq!(m.v[201], 0.7);
        assert_eq!(m.v[9999], 0.);
    }

    #[test]
    fn cutout_reuses_one_frame_and_keeps_the_latest_mask_while_busy() {
        let (tx, frames) = mpsc::sync_channel(1);
        let (recycle, spare) = mpsc::channel();
        let (masks, rx) = mpsc::channel();
        let mut cutter = Cutter { tx, spare, rx, last: None };
        recycle.send(Vec::new()).unwrap();
        let mut px = [17, 18, 19, 255];
        cutter.cut(&mut px, 1, 1);
        assert_eq!(px[3], 0);
        let (buf, _, _) = frames.try_recv().unwrap();
        assert_eq!(buf, [17, 18, 19, 255]);
        let address = buf.as_ptr();
        masks.send(Mask { w: 1, h: 1, v: vec![0.5] }).unwrap();
        cutter.cut(&mut px, 1, 1);
        assert_eq!(px[3], 128);
        assert!(frames.try_recv().is_err());
        recycle.send(buf).unwrap();
        cutter.cut(&mut px, 1, 1);
        let (buf, _, _) = frames.try_recv().unwrap();
        assert_eq!(buf.as_ptr(), address);
        assert_eq!(buf, px);
    }

    #[test]
    fn wake_scraps_leave_diagonal_fingers_and_another_person() {
        let mut mask = Mask { w: 100, h: 100, v: vec![0.; 10000] };
        mask.v[100..125].fill(1.);
        mask.v[225] = 0.6;
        mask.v[197..200].fill(1.); // Across a row boundary from the first person.
        mask.v[9950..10000].fill(1.);
        mask.remove_scraps();
        assert_eq!(mask.v[225], 0.6);
        assert_eq!(mask.v[199], 0.);
        assert_eq!(mask.v[9999], 1.);
    }

    #[test]
    fn camera_rows_match_triangle_resize_at_both_model_ratios() {
        for (w, h) in [(MODNET_W, MODNET_H), (SELFIE_W, SELFIE_H)] {
            let (iw, ih, w, h) = (160, 90, w / 8, h / 8);
            let pixels: Vec<u8> = (0..iw * ih * 4).map(|i| (i * 53 + i / 19) as u8).collect();
            let rgb = downscale_rgb(&pixels, iw, ih, w, h);
            let img = image::RgbaImage::from_raw(iw as u32, ih as u32, pixels).unwrap();
            let reference = image::imageops::resize(
                &img, w as u32, h as u32, image::imageops::FilterType::Triangle,
            );
            assert_eq!(rgb.len(), w * h * 3);
            for (got, px) in rgb.chunks_exact(3).zip(reference.pixels()) {
                assert!((0..3).all(|c| got[c].abs_diff(px[c]) <= 1));
            }
        }
    }

    #[test]
    fn wake_connects_dark_clothing_but_leaves_bright_air_and_unbounded_gaps() {
        let mut mask = Mask { w: 100, h: 100, v: vec![0.; 10000] };
        mask.v[2038..2046].fill(1.);
        mask.v[6042..6056].fill(1.);
        let mut rgb = vec![25; 30000];
        rgb[4043 * 3..4044 * 3].fill(220);
        mask.bridge_shirt(&rgb);
        assert_eq!(mask.v[4046], 1.);
        assert_eq!(mask.v[4055], 1.);
        assert_eq!(mask.v[4043], 0.);
        assert_eq!(mask.v[4022], 0.);
        assert_eq!(mask.v[8046], 0.);
    }

    /// The bundled model is the one we checked (onnx-community's landscape
    /// selfie segmentation, downloaded 2026-11-26).
    #[test]
    fn bundled_model_is_pinned() {
        let got = crate::config::hex(&Sha256::digest(SELFIE));
        assert_eq!(got, "7a0adcfdb1715d3b0ff0f61486d8a181c33f4a208343a5abfccbc6540e872d24");
    }

    /// It loads and gives a mask of the right size in 0..1.
    #[test]
    fn model_runs() {
        let s = Segmenter::selfie().unwrap();
        let rgb = vec![128u8; SELFIE_W * SELFIE_H * 3];
        let m = s.run_raw(&rgb).unwrap();
        assert_eq!(m.v.len(), SELFIE_W * SELFIE_H);
        assert!(m.v.iter().all(|v| v.is_finite() && (-0.01..=1.01).contains(v)), "{}", s.describe());
    }

    #[test]
    fn wake_closes_short_dark_notches_without_spreading_across_light() {
        let mut mask = Mask { w: 10, h: 10, v: vec![0.; 100] };
        mask.v[32..37].fill(1.);
        mask.v[52..57].fill(1.);
        mask.v[44] = 1.;
        let mut rgb = vec![30; 300];
        rgb[45*3..46*3].fill(230);
        mask.bridge_shirt(&rgb);
        assert_eq!(mask.v[43], 1.);
        assert_eq!(mask.v[45], 0.);
        assert_eq!(mask.v[41], 0.);
    }

    #[test]
    fn scaled_matte_reuses_adjacent_rows_and_clamps_the_last() {
        let mask = Mask { w: 2, h: 3, v: vec![0.,1.,1.,0.,0.,1.] };
        let mut px = vec![0; 3*6*4];
        mask_into_alpha(&mask, &mut px, 3, 6);
        let alpha = |i: usize| px[i*4+3];
        assert_eq!([alpha(0),alpha(3),alpha(6),alpha(9),alpha(12),alpha(15)], [0,64,191,191,64,0]);
        assert_eq!(alpha(16),128);
        assert_eq!(alpha(17),255);
    }

    #[test]
    fn mask_scales_into_alpha() {
        let (w, h) = (256, 144);
        let mut v = vec![0.0; w * h];
        for y in 0..h {
            for x in w / 2..w {
                v[y * w + x] = 1.0;
            }
        }
        let mask = Mask { w, h, v };
        let (ow, oh) = (640, 360);
        let mut px = vec![9u8; ow * oh * 4];
        mask_into_alpha(&mask, &mut px, ow, oh);
        assert_eq!(px[3], 0, "left is background");
        assert_eq!(px[(10 * ow + ow - 1) * 4 + 3], 255, "right is the person");
        assert_eq!(px[0], 9, "colour untouched");
    }
}
