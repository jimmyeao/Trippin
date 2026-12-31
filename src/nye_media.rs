//! Indexed video keeps venue time independent of the audio and video clocks.
//! Decode off-thread. Each orientation has a small read-ahead queue and a
//! cached first frame for every numeral and midnight, even after a late wake.
use crate::{
    gfx::{VID_H as H, VID_W as W},
    video::Clip,
};
use ab_glyph::{Font, FontVec, ScaleFont, point};
use anyhow::{Result, ensure};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
};

pub fn path(folder: &str, vertical: bool) -> PathBuf {
    let file = if vertical {
        "NYE-Alice-Portrait.tvid"
    } else {
        "NYE-Alice-Landscape.tvid"
    };
    if !folder.is_empty() {
        return PathBuf::from(folder).join(file);
    }
    let installed = crate::config::data_dir().join("nye").join(file);
    if installed.is_file() {
        installed
    } else {
        PathBuf::from("snaps/Alice-NYE").join(file)
    }
}

// The portrait master is packed clockwise to fit the standard video slot.
fn pixel(x: u32, y: u32, vertical: bool) -> usize {
    (if vertical {
        x * W + W - 1 - y
    } else {
        y * W + x
    }) as usize
        * 4
}

struct Gold(Vec<(usize, [u8; 3], u8)>);
impl Gold {
    fn new(year: i32, vertical: bool) -> Result<Self> {
        let local = [
            r"C:\Windows\Fonts\BOD_B.TTF",
            "/System/Library/Fonts/Supplemental/Georgia Bold.ttf",
        ]
        .into_iter()
        .find_map(|file| FontVec::try_from_vec(std::fs::read(file).ok()?).ok());
        let font = local
            .as_ref()
            .or_else(|| crate::text::font())
            .ok_or_else(|| anyhow::anyhow!("Missing year font"))?;
        let (cx, cy, height) = if vertical {
            (360., 745., 158.)
        } else {
            (640., 453., 220.)
        };
        let zero = font.glyph_id('0').with_scale(256.);
        let cap = font
            .outline_glyph(zero)
            .map_or(165., |g| g.px_bounds().height());
        let scale = font.as_scaled(height * 256. / cap.max(1.));
        let ids: Vec<_> = year
            .to_string()
            .chars()
            .map(|c| scale.glyph_id(c))
            .collect();
        let mut left = cx - ids.iter().map(|&id| scale.h_advance(id)).sum::<f32>() * 0.5;
        let mut face = vec![];
        let mut shade = vec![];
        let (w, h) = if vertical { (H, W) } else { (W, H) };
        for id in ids {
            let glyph = id.with_scale_and_position(scale.scale(), point(left, cy + height * 0.5));
            left += scale.h_advance(id);
            let Some(outline) = font.outline_glyph(glyph) else {
                continue;
            };
            let bounds = outline.px_bounds();
            outline.draw(|x, y, a| {
                let (x, y) = (
                    bounds.min.x as i32 + x as i32,
                    bounds.min.y as i32 + y as i32,
                );
                if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 - 6 {
                    return;
                }
                let (x, y) = (x as u32, y as u32);
                let t = ((y as f32 - cy) / height + 0.5).clamp(0., 1.);
                let gold = (t * 12.56).cos() * 0.5 + 0.5;
                let rgb = [
                    234 + (21. * gold) as u8,
                    169 + (76. * gold) as u8,
                    78 + (128. * gold) as u8,
                ];
                shade.push((pixel(x, y + 5, vertical), [22, 9, 8], (a * 230.) as u8));
                shade.push((pixel(x, y + 3, vertical), [118, 68, 26], (a * 255.) as u8));
                face.push((pixel(x, y, vertical), rgb, (a * 255.) as u8));
            });
        }
        ensure!(!face.is_empty(), "Could not draw the year");
        shade.extend(face);
        Ok(Self(shade))
    }

    fn draw(&self, rgba: &mut [u8]) {
        for &(offset, color, alpha) in &self.0 {
            for (dst, src) in rgba[offset..offset + 3].iter_mut().zip(color) {
                *dst =
                    ((*dst as u16 * (255 - alpha as u16) + src as u16 * alpha as u16) / 255) as u8;
            }
        }
    }
}

type Frame = Arc<Vec<u8>>;
enum Message {
    Ready(Vec<Frame>),
    Frame(usize, Frame),
    Failed(String),
}

pub struct Decoder {
    rx: mpsc::Receiver<Message>,
    wanted: Arc<AtomicUsize>,
    keys: Vec<Frame>,
    pending: Option<(usize, Frame)>,
    current: Option<(usize, Frame)>,
}

impl Decoder {
    pub fn start(file: PathBuf, year: i32, vertical: bool) -> Self {
        let (tx, rx) = mpsc::sync_channel(6);
        let wanted = Arc::new(AtomicUsize::new(0));
        let request = wanted.clone();
        std::thread::spawn(move || {
            let run = || -> Result<()> {
                let clip = Clip::open(&file)?;
                ensure!(
                    clip.frames() == 1200 && clip.fps == 60.,
                    "Expected a 20 second 60 fps master"
                );
                let year = Gold::new(year, vertical)?;
                let decode = |i| -> Result<Frame> {
                    let mut pixels = clip.decode(i)?;
                    if i >= 600 {
                        year.draw(&mut pixels);
                    }
                    Ok(Arc::new(pixels))
                };
                let keys = (0..=10)
                    .map(|s| decode(s * 60))
                    .collect::<Result<Vec<_>>>()?;
                if tx.send(Message::Ready(keys)).is_err() {
                    return Ok(());
                }
                let mut i = 0;
                loop {
                    i = i.max(request.load(Ordering::Relaxed));
                    if i >= 1200 || tx.send(Message::Frame(i, decode(i)?)).is_err() {
                        break;
                    }
                    i += 1;
                }
                Ok(())
            };
            if let Err(e) = run() {
                let _ = tx.send(Message::Failed(format!("{e:#}")));
            }
        });
        Self {
            rx,
            wanted,
            keys: vec![],
            pending: None,
            current: None,
        }
    }

    pub fn ready(&self) -> bool {
        !self.keys.is_empty()
    }

    pub fn poll(&mut self, i: usize) -> Result<()> {
        self.wanted.store(i, Ordering::Relaxed);
        loop {
            if let Some((n, _)) = &self.pending {
                if *n > i {
                    break;
                }
                self.current = self.pending.take();
            }
            match self.rx.try_recv() {
                Ok(Message::Ready(k)) => self.keys = k,
                Ok(Message::Frame(n, f)) => self.pending = Some((n, f)),
                Ok(Message::Failed(error)) => anyhow::bail!(error),
                Err(mpsc::TryRecvError::Disconnected)
                    if self.current.as_ref().is_none_or(|x| x.0 < 1199) =>
                {
                    anyhow::bail!("Countdown decoder stopped")
                }
                Err(_) => break,
            }
        }
        Ok(())
    }

    pub fn frame(&self, i: usize) -> (usize, &[u8]) {
        let second = (i / 60).min(10);
        if let Some((n, f)) = &self.current {
            if *n >= second * 60 && *n <= i {
                return (*n, f);
            }
        }
        (second * 60, &self.keys[second])
    }
}

pub fn thumbnail(frame: &[u8], vertical: bool) -> egui::ColorImage {
    let (w, h) = if vertical { (H, W) } else { (W, H) };
    let mut rgba = Vec::with_capacity((W * H / 4) as usize);
    for y in (0..h).step_by(4) {
        for x in (0..w).step_by(4) {
            let j = pixel(x, y, vertical);
            rgba.extend_from_slice(&frame[j..j + 4]);
        }
    }
    egui::ColorImage::from_rgba_unmultiplied([w as usize / 4, h as usize / 4], &rgba)
}

/// GPU regression fixture. Use the same year treatment as the live worker.
pub fn still(spec: &str, vertical: bool) -> Result<Vec<u8>> {
    let (year, index) = spec
        .split_once(':')
        .ok_or_else(|| anyhow::anyhow!("--snap-nye YEAR:FRAME"))?;
    let index: usize = index.parse()?;
    ensure!(index < 1200, "Frame must be 0 through 1199");
    let mut pixels = Clip::open(&path("", vertical))?.decode(index)?;
    if index >= 600 {
        Gold::new(year.parse()?, vertical)?.draw(&mut pixels);
    }
    Ok(pixels)
}
