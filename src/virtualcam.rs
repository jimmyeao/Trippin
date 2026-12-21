//! Windows OBS Virtual Camera producer. The registered DirectShow filter
//! consumes NV12 frames through OBS's three-slot video queue. Wire format:
//! https://github.com/obsproject/obs-studio/blob/master/plugins/win-dshow/shared-memory-queue.c
//! Only the output worker owns the writer. Never take over an existing feed.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, INVALID_HANDLE_VALUE,
};
use windows::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_ALL_ACCESS, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile,
    PAGE_READWRITE, UnmapViewOfFile,
};
use windows::Win32::System::Registry::{HKEY_CLASSES_ROOT, RRF_RT_REG_SZ, RegGetValueW};
use windows::core::{PCWSTR, w};

const DEVICE: PCWSTR = w!("OBSVirtualCamVideo");
/// Trippin owns the control label. The installed Windows driver owns the device name.
pub const LABEL: &str = "Trippin Virtual Camera";
pub const LIVE: &str = "live as OBS Virtual Camera";

fn installed() -> bool {
    let mut path = [0u16; 1024];
    let mut bytes = std::mem::size_of_val(&path) as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_CLASSES_ROOT,
            w!("CLSID\\{A3FCE0F5-3493-419F-958A-ABA1250EC20B}\\InprocServer32"),
            PCWSTR::null(),
            RRF_RT_REG_SZ,
            None,
            Some(path.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
    };
    let path = String::from_utf16_lossy(&path);
    result.is_ok() && std::path::Path::new(path.trim_end_matches('\0').trim_matches('"')).is_file()
}

#[derive(Clone, Default)]
pub struct Status(Arc<Mutex<String>>);

impl Status {
    fn set(&self, msg: &str) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = msg.to_owned();
    }

    pub fn message(&self) -> String {
        let msg = self.0.lock().unwrap_or_else(|e| e.into_inner());
        format!(
            "{LABEL} — {}",
            if msg.is_empty() {
                "starting"
            } else {
                msg.as_str()
            }
        )
    }
}

pub struct Sender {
    width: u32,
    height: u32,
    fps: u32,
    status: Status,
    retry: Instant,
    queue: Option<Queue>,
}

impl Sender {
    pub fn new(width: u32, height: u32, fps: u32, status: Status) -> Self {
        Self {
            width,
            height,
            fps,
            status,
            retry: Instant::now(),
            queue: None,
        }
    }

    pub fn send(&mut self, bgra: &[u8], stride: usize) {
        if self.queue.is_none() {
            if Instant::now() < self.retry {
                return;
            }
            self.retry = Instant::now() + Duration::from_secs(3);
            if !installed() {
                self.status
                    .set("install OBS Studio with its virtual camera driver");
                return;
            }
            match Queue::create(DEVICE, self.width, self.height, self.fps) {
                Ok(queue) => self.queue = Some(queue),
                Err(msg) => {
                    self.status.set(msg);
                    return;
                }
            }
        }
        if let Some(queue) = &mut self.queue {
            queue.write(bgra, stride);
            if queue.serial == 1 {
                self.status.set(LIVE);
            }
        }
    }
}

// Offsets in the mapped file are part of the OBS driver ABI. Rows are
// tightly packed, with a timestamp at the start of each 32-byte slot prefix.
#[repr(C)]
struct Header {
    writing: AtomicU32,
    ready: AtomicU32,
    state: AtomicU32,
    slots: [u32; 3],
    video: u32,
    width: u32,
    height: u32,
    padding: u32,
    interval_100ns: u64,
    reserved: [u32; 8],
}

const _: () = assert!(std::mem::size_of::<Header>() == 80);
const STARTING: u32 = 1;
const READY: u32 = 2;
const STOPPING: u32 = 3;
const PREFIX: usize = 32;

struct Queue {
    map: HANDLE,
    view: MEMORY_MAPPED_VIEW_ADDRESS,
    slots: [u32; 3],
    serial: u32,
    start: Instant,
    width: usize,
    nv12: Vec<u8>,
}

impl Queue {
    fn create(name: PCWSTR, width: u32, height: u32, fps: u32) -> Result<Self, &'static str> {
        if !matches!((width, height), (1280, 720) | (1920, 1080) | (3840, 2160))
            || !matches!(fps, 30 | 60)
        {
            return Err("select 720p, 1080p or 2160p at 30 or 60 fps");
        }
        let bytes = width * height * 3 / 2;
        let step = (bytes + PREFIX as u32).next_multiple_of(32);
        let slots = [96, 96 + step, 96 + 2 * step];
        let len = 96 + 3 * step;
        // CreateFileMapping reports an existing mapping even when it succeeds.
        // Check before mapping or writing a single byte, including in a race.
        unsafe {
            let map = CreateFileMappingW(INVALID_HANDLE_VALUE, None, PAGE_READWRITE, 0, len, name)
                .map_err(|_| "Windows could not open the video queue")?;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = CloseHandle(map);
                return Err("busy. Stop the other virtual camera output. Retrying…");
            }
            let view = MapViewOfFile(map, FILE_MAP_ALL_ACCESS, 0, 0, len as usize);
            if view.Value.is_null() {
                let _ = CloseHandle(map);
                return Err("Windows could not map the video queue");
            }
            view.Value.cast::<Header>().write(Header {
                writing: AtomicU32::new(0),
                ready: AtomicU32::new(0),
                state: AtomicU32::new(STARTING),
                slots,
                video: 0,
                width,
                height,
                padding: 0,
                interval_100ns: 10_000_000 / u64::from(fps),
                reserved: [0; 8],
            });
            Ok(Self {
                map,
                view,
                slots,
                serial: 0,
                start: Instant::now(),
                width: width as usize,
                nv12: vec![0; bytes as usize],
            })
        }
    }

    fn header(&self) -> &Header {
        // The mapping stays alive for the entire lifetime of this writer.
        unsafe { &*self.view.Value.cast::<Header>() }
    }

    fn write(&mut self, bgra: &[u8], stride: usize) {
        to_nv12(bgra, stride, self.width, &mut self.nv12);
        self.serial = self.serial.wrapping_add(1);
        let index = self.serial;
        let offset = self.slots[(index % 3) as usize] as usize;
        let header = self.header();
        header.writing.store(index, Ordering::Release);
        // Use locally computed bounds, never offsets read back from shared memory.
        unsafe {
            let slot = self.view.Value.cast::<u8>().add(offset);
            slot.cast::<u64>()
                .write(self.start.elapsed().as_nanos() as u64);
            std::ptr::copy_nonoverlapping(self.nv12.as_ptr(), slot.add(PREFIX), self.nv12.len());
        }
        header.ready.store(index, Ordering::Release);
        header.state.store(READY, Ordering::Release);
    }
}

impl Drop for Queue {
    fn drop(&mut self) {
        self.header().state.store(STOPPING, Ordering::Release);
        unsafe {
            let _ = UnmapViewOfFile(self.view);
            let _ = CloseHandle(self.map);
        }
    }
}

// Limited-range BT.601. Average all four pixels for each interleaved chroma
// pair. GPU staging rows may carry padding, which never enters the picture.
fn to_nv12(bgra: &[u8], stride: usize, width: usize, dst: &mut [u8]) {
    let (luma, chroma) = dst.split_at_mut(dst.len() * 2 / 3);
    for (block, uv) in chroma.chunks_exact_mut(width).enumerate() {
        let top = block * stride * 2;
        let start = block * width * 2;
        for x in (0..width).step_by(2) {
            let (mut r, mut g, mut b) = (0, 0, 0);
            for row in 0..2 {
                for col in 0..2 {
                    let i = top + row * stride + 4 * (x + col);
                    let (blue, green, red) =
                        (bgra[i] as i32, bgra[i + 1] as i32, bgra[i + 2] as i32);
                    luma[start + row * width + x + col] =
                        (16 + ((66 * red + 129 * green + 25 * blue + 128) >> 8)) as u8;
                    r += red;
                    g += green;
                    b += blue;
                }
            }
            uv[x] = (128 + ((-38 * r - 74 * g + 112 * b + 512) >> 10)) as u8;
            uv[x + 1] = (128 + ((112 * r - 94 * g - 18 * b + 512) >> 10)) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colour_range_order_padding_and_chroma_average() {
        let mut out = [0; 6];
        for (pixel, yuv) in [
            ([0, 0, 0, 0], [16, 128, 128]),
            ([255, 255, 255, 255], [235, 128, 128]),
            ([0, 0, 255, 255], [82, 90, 240]),
            ([255, 0, 0, 255], [41, 240, 110]),
        ] {
            let mut row = pixel.repeat(2);
            row.extend([19; 8]);
            to_nv12(&row.repeat(2), 16, 2, &mut out);
            let [y, u, v] = yuv;
            assert_eq!(out, [y, y, y, y, u, v]);
        }
        let mix = [
            0, 0, 255, 255, 255, 0, 0, 255, 0, 0, 0, 0, 255, 255, 255, 255,
        ];
        to_nv12(&mix, 8, 2, &mut out);
        // Average RGB (127.5, 63.75, 127.5) before rounding chroma.
        assert_eq!(out, [82, 41, 16, 235, 146, 151]);
    }

    #[test]
    fn queue_abi_exclusive_writer_and_shutdown() {
        use windows::Win32::System::Memory::{FILE_MAP_READ, OpenFileMappingW};
        let id = windows::core::HSTRING::from(format!("TrippinQueueTest-{}", std::process::id()));
        let name = PCWSTR(id.as_ptr());
        let mut writer = Queue::create(name, 1280, 720, 30).unwrap();
        // Observe from a second view like the DirectShow filter. Check raw
        // offsets independently so Rust struct changes cannot hide ABI drift.
        unsafe {
            let map = OpenFileMappingW(FILE_MAP_READ.0, false, name).unwrap();
            let view = MapViewOfFile(map, FILE_MAP_READ, 0, 0, 0);
            assert!(!view.Value.is_null());
            let bytes = view.Value.cast::<u8>();
            let field = |i: usize| bytes.cast::<u32>().add(i).read_volatile();
            assert_eq!(
                (field(2), field(7), field(8), field(10)),
                (STARTING, 1280, 720, 333333)
            );
            let picture = [0, 0, 255, 255].repeat(1280 * 720);
            for index in 1..=4 {
                writer.write(&picture, 1280 * 4);
                assert_eq!((field(0), field(1), field(2)), (index, index, READY));
                let off = field(3 + (index % 3) as usize) as usize;
                assert_eq!(off, 96 + (index % 3) as usize * (1280 * 720 * 3 / 2 + 32));
                assert_eq!(bytes.add(off + 32).read(), 82);
                assert_eq!(bytes.add(off + 32 + 1280 * 720).read(), 90);
            }
            assert!(Queue::create(name, 1920, 1080, 60).is_err());
            assert_eq!(field(1), 4);
            drop(writer);
            assert_eq!(field(2), STOPPING);
            UnmapViewOfFile(view).unwrap();
            CloseHandle(map).unwrap();
        }
        assert!(Queue::create(name, 1920, 1080, 60).is_ok());
    }

    #[test]
    fn live_status_distinguishes_the_control_from_the_installed_device() {
        let status = Status::default();
        status.set(LIVE);
        assert_eq!(
            status.message(),
            "Trippin Virtual Camera — live as OBS Virtual Camera"
        );
        assert!(!crate::camera::is_obs_input(LABEL));
    }

    #[test]
    fn disabled_on_restart_and_rejects_feedback() {
        let mut s = crate::config::Settings::default();
        s.virtual_camera = true;
        let json = serde_json::to_string(&s).unwrap();
        assert!(!json.contains("virtual_camera"));
        assert!(
            !serde_json::from_str::<crate::config::Settings>(&json)
                .unwrap()
                .virtual_camera
        );
        assert!(crate::camera::is_obs_input("OBS Virtual Camera"));
        assert!(!crate::camera::is_obs_input("USB Camera"));
    }

    /// Explicit integration test only. Broadcasts test bars to the real
    /// virtual device. Never opens an input camera or microphone.
    #[test]
    #[ignore]
    fn obs_virtual_camera_bars() {
        let status = Status::default();
        let mut sender = Sender::new(1280, 720, 30, status.clone());
        let mut frame = Vec::new();
        for _ in 0..720 {
            for colour in [
                [0, 0, 255, 255],
                [0, 255, 0, 255],
                [255, 0, 0, 255],
                [255, 255, 255, 255],
            ] {
                frame.extend(colour.repeat(320));
            }
        }
        sender.send(&frame, 1280 * 4);
        assert!(sender.queue.is_some(), "{}", status.message());
        println!("Broadcasting synthetic bars");
        for _ in 0..170 {
            std::thread::sleep(Duration::from_millis(32));
            sender.send(&frame, 1280 * 4);
        }
    }
}
