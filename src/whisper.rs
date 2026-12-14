//! Lyrics placed by ear: what Whisper hears sung in a song file, for
//! `lyrics::for_song` to put each lyric line where it is actually sung.
//!
//! The listen runs in-process (`ear.rs`: Demucs on rten, then whisper.cpp),
//! its models downloaded on first use. `TRIPPIN_WHISPER_SCRIPT` instead runs
//! the old Python helper (`tools/lyrics_whisper.py`, with
//! `TRIPPIN_WHISPER_PY` or `python`), kept to compare the two.
//!
//! The answer is cached per file (path, size and modified time) in
//! `<data dir>/lyrics/heard`, so a song is listened to once. One listen runs
//! at a time; a failed one isn't cached, so it's tried again next time.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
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

/// What a listen found: the words heard, and how loud the separated vocal
/// is (one value per `hop` s), which says *when* something is sung even
/// where the words can't be made out.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Ear {
    pub words: Vec<Heard>,
    #[serde(default)]
    pub vocal: Vec<f32>,
    #[serde(default)]
    pub hop: f64,
}

static ON: AtomicBool = AtomicBool::new(false);
/// Songs waiting for a listen (-1) or being listened to (0..1 done).
static LISTENING: Mutex<Option<HashMap<PathBuf, f32>>> = Mutex::new(None);
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// `Settings::lyrics_by_ear`, mirrored here for worker threads.
pub fn set_enabled(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

/// Placing lyrics by ear is on.
pub fn enabled() -> bool {
    ON.load(Ordering::Relaxed)
}

/// The Python helper and interpreter, when `TRIPPIN_WHISPER_SCRIPT` asks
/// for it instead of the in-process listen.
pub fn helper() -> Option<&'static (PathBuf, PathBuf)> {
    static H: OnceLock<Option<(PathBuf, PathBuf)>> = OnceLock::new();
    H.get_or_init(|| {
        let py = std::env::var_os("TRIPPIN_WHISPER_PY").map_or_else(|| PathBuf::from("python"), PathBuf::from);
        let s = PathBuf::from(std::env::var_os("TRIPPIN_WHISPER_SCRIPT")?);
        s.is_file().then_some((py, s))
    })
    .as_ref()
}

/// Is this song waiting for, or being given, a listen?
pub fn listening(path: &Path) -> bool {
    progress(path).is_some()
}

/// How far its listen is: None (not listening), negative (waiting for
/// another song's), else 0..1.
pub fn progress(path: &Path) -> Option<f32> {
    LISTENING.lock().ok().and_then(|g| g.as_ref().and_then(|s| s.get(path).copied()))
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

/// Drop the cached listen, so the next asks the helper again.
pub fn forget(path: &Path) {
    let _ = std::fs::remove_file(cache_file(path));
}

/// Already listened to (no work needed)? A listen from before the vocal
/// curve was kept counts as not done.
pub fn cached(path: &Path) -> Option<Ear> {
    let b = std::fs::read(cache_file(path)).ok()?;
    serde_json::from_slice::<Ear>(&b).ok().filter(|e| !e.vocal.is_empty() && e.hop > 0.0)
}

/// What's sung in the song at `path`: from the cache, else by listening
/// (blocks; downloads the models the first time). None: it failed.
pub fn heard(path: &Path) -> Option<Ear> {
    if let Some(w) = cached(path) {
        return Some(w);
    }
    set_listening(path, Some(-1.0));
    let res = match helper() {
        Some((py, script)) => listen(path, py, script),
        None => listen_here(path),
    };
    set_listening(path, None);
    res
}

/// The in-process listen (`ear.rs`), written to the cache.
fn listen_here(path: &Path) -> Option<Ear> {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    // Another caller may have listened while this one waited.
    if let Some(w) = cached(path) {
        return Some(w);
    }
    // Still "waiting" (a sweep in the editor) while the models download.
    let (demucs, model) = match crate::ear::ensure_models(|_| {}) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("whisper: models: {e:#}");
            return None;
        }
    };
    let p = path.to_path_buf();
    let ear = match crate::ear::listen(path, &demucs, &model, move |x| set_listening(&p, Some(x.clamp(0.0, 1.0)))) {
        Ok(ear) => ear,
        Err(e) => {
            eprintln!("whisper: {} failed: {e:#}", path.display());
            return None;
        }
    };
    let out = cache_file(path);
    let tmp = out.with_extension("part");
    let saved = out.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok())
        && serde_json::to_vec(&ear).is_ok_and(|b| std::fs::write(&tmp, b).is_ok())
        && std::fs::rename(&tmp, &out).is_ok();
    if !saved {
        eprintln!("whisper: couldn't cache the listen in {}", out.display());
    }
    Some(ear)
}

fn listen(path: &Path, py: &Path, script: &Path) -> Option<Ear> {
    use std::io::{BufRead, Read};
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    // Another caller may have listened while this one waited.
    if let Some(w) = cached(path) {
        return Some(w);
    }
    let out = cache_file(path);
    let _ = std::fs::create_dir_all(out.parent()?);
    set_listening(path, Some(0.0));
    let t = std::time::Instant::now();
    let mut cmd = std::process::Command::new(py);
    cmd.arg(script).arg(path).arg(&out);
    cmd.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).stdin(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console flash from the GUI app
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("whisper: couldn't run {}: {e}", py.display());
            return None;
        }
    };
    // stderr on its own thread, so a full pipe can't stall the helper.
    let mut err_pipe = child.stderr.take()?;
    let err_t = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = err_pipe.read_to_string(&mut s);
        s
    });
    if let Some(o) = child.stdout.take() {
        for line in std::io::BufReader::new(o).lines().map_while(Result::ok) {
            if let Some(x) = line.strip_prefix("PROGRESS ").and_then(|v| v.trim().parse::<f32>().ok()) {
                set_listening(path, Some(x.clamp(0.0, 1.0)));
            }
        }
    }
    let status = child.wait();
    let err = err_t.join().unwrap_or_default();
    match status {
        Ok(s) if s.success() => {
            eprintln!("whisper: {} listened in {:.1} s", path.display(), t.elapsed().as_secs_f64());
            cached(path)
        }
        _ => {
            let tail: Vec<&str> = err.lines().rev().take(4).collect();
            eprintln!("whisper: {} failed: {}", path.display(), tail.into_iter().rev().collect::<Vec<_>>().join(" | "));
            None
        }
    }
}

fn set_listening(path: &Path, state: Option<f32>) {
    let mut g = LISTENING.lock().unwrap_or_else(|e| e.into_inner());
    let s = g.get_or_insert_with(HashMap::new);
    match state {
        Some(x) => {
            s.insert(path.to_path_buf(), x);
        }
        None => {
            s.remove(path);
        }
    }
}
