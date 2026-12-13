//! Lyrics placed by ear: what Whisper hears sung in a song file, for
//! `lyrics::for_song` to put each lyric line where it is actually sung.
//!
//! A development bridge: Trippin runs `tools/lyrics_whisper.py` (Demucs
//! vocal separation, then Whisper with word timestamps) with this
//! machine's Python, found next to the app or via `TRIPPIN_WHISPER_SCRIPT`
//! (`TRIPPIN_WHISPER_PY` names the interpreter, default `python`). Nothing
//! is shipped: without the script the setting doesn't show.
//!
//! The answer is cached per file (path, size and modified time) in
//! `<data dir>/lyrics/heard`, so a song is listened to once (~10-40 s on the
//! dev GPU). One listen runs at a time; a failed one isn't cached, so it's
//! tried again next time.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

/// A word Whisper heard in the separated vocal (seconds in the file).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Heard {
    pub t0: f64,
    pub t1: f64,
    pub text: String,
    /// Whisper's word probability, 0..1.
    pub p: f32,
}

#[derive(Deserialize)]
struct Answer {
    words: Vec<Heard>,
}

static ON: AtomicBool = AtomicBool::new(false);
static LISTENING: Mutex<Option<HashSet<PathBuf>>> = Mutex::new(None);
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// `Settings::lyrics_by_ear`, mirrored here for worker threads.
pub fn set_enabled(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

/// Placing lyrics by ear is on and the helper is here.
pub fn enabled() -> bool {
    ON.load(Ordering::Relaxed) && helper().is_some()
}

/// The helper script and interpreter, if this machine has the script.
pub fn helper() -> Option<&'static (PathBuf, PathBuf)> {
    static H: OnceLock<Option<(PathBuf, PathBuf)>> = OnceLock::new();
    H.get_or_init(|| {
        let py = std::env::var_os("TRIPPIN_WHISPER_PY").map_or_else(|| PathBuf::from("python"), PathBuf::from);
        if let Some(s) = std::env::var_os("TRIPPIN_WHISPER_SCRIPT") {
            let s = PathBuf::from(s);
            return s.is_file().then_some((py, s));
        }
        let starts = [std::env::current_exe().ok(), std::env::current_dir().ok()];
        for start in starts.into_iter().flatten() {
            for dir in start.ancestors() {
                let s = dir.join("tools").join("lyrics_whisper.py");
                if s.is_file() {
                    return Some((py, s));
                }
            }
        }
        None
    })
    .as_ref()
}

/// Is this song being listened to right now?
pub fn listening(path: &Path) -> bool {
    LISTENING.lock().ok().and_then(|g| g.as_ref().map(|s| s.contains(path))).unwrap_or(false)
}

fn cache_file(path: &Path) -> PathBuf {
    let md = std::fs::metadata(path).ok();
    let len = md.as_ref().map_or(0, |m| m.len());
    let mtime = md
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs());
    let s = format!("{}|{len}|{mtime}", path.display());
    let h = s.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    crate::config::data_dir().join("lyrics").join("heard").join(format!("{h:016x}.json"))
}

/// Already listened to (no work needed)?
pub fn cached(path: &Path) -> Option<Vec<Heard>> {
    let b = std::fs::read(cache_file(path)).ok()?;
    serde_json::from_slice::<Answer>(&b).ok().map(|a| a.words)
}

/// What's sung in the song at `path`: from the cache, else by running the
/// helper (blocks for the listen). None: no helper, or it failed.
pub fn heard(path: &Path) -> Option<Vec<Heard>> {
    if let Some(w) = cached(path) {
        return Some(w);
    }
    let (py, script) = helper()?;
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    // Another caller may have listened while this one waited.
    if let Some(w) = cached(path) {
        return Some(w);
    }
    let out = cache_file(path);
    let _ = std::fs::create_dir_all(out.parent()?);
    set_listening(path, true);
    let t = std::time::Instant::now();
    let mut cmd = std::process::Command::new(py);
    cmd.arg(script).arg(path).arg(&out);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console flash from the GUI app
    }
    let res = cmd.output();
    set_listening(path, false);
    match res {
        Ok(o) if o.status.success() => {
            eprintln!("whisper: {} listened in {:.1} s", path.display(), t.elapsed().as_secs_f64());
            cached(path)
        }
        Ok(o) => {
            let err = String::from_utf8_lossy(&o.stderr);
            let tail: Vec<&str> = err.lines().rev().take(4).collect();
            eprintln!("whisper: {} failed: {}", path.display(), tail.into_iter().rev().collect::<Vec<_>>().join(" | "));
            None
        }
        Err(e) => {
            eprintln!("whisper: couldn't run {}: {e}", py.display());
            None
        }
    }
}

fn set_listening(path: &Path, on: bool) {
    let mut g = LISTENING.lock().unwrap_or_else(|e| e.into_inner());
    let s = g.get_or_insert_with(HashSet::new);
    if on {
        s.insert(path.to_path_buf());
    } else {
        s.remove(path);
    }
}
