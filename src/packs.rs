//! Effects packs: scenes shipped apart from the app (the video clip scenes
//! first). A pack is a folder, or a `.trippinpack` zip of one:
//!
//! ```text
//! pack.json          {"id","name","version","api","about"}
//! scenes/*.wgsl      scenes, compiled like the built-in ones
//! videos/*.tvid      clips for its video_* scenes (video.rs)
//! scene_tags.json    tags for its scenes (tags.rs)
//! scene_catalog.json what its scenes show, for the AI show builder (ai.rs)
//! scene_energy.json  energy for its scenes (ai.rs, `--snap-energy`)
//! ```
//!
//! Packs live in `<data dir>/packs/<id>/` (installed from the catalog or a
//! file) and, for dev builds, in `packs/` in the repo (videos git-ignored).
//! The list is read once at startup: the scene list is fixed for the run
//! (status, remote and timeline hold scene indices), so installing, removing
//! or switching a pack takes effect on the next launch.
//!
//! A pack scene whose name is already taken (built in, or an earlier pack)
//! is skipped. `api` is the version of the shader helpers a pack's scenes
//! call (`vid()` and friends in common.wgsl); packs newer than `API` are
//! refused rather than failing to compile.

use std::path::{Path, PathBuf};
use std::time::Duration;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use anyhow::{anyhow, bail, Context, Result};

/// The pack API this build provides. Bump when common.wgsl loses or changes
/// a helper packs may use.
pub const API: u32 = 3;

/// Packs on the release page. An empty checksum means not published yet.
pub struct CatalogEntry {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub size_mb: u32,
    /// Release asset name and its sha256.
    pub asset: (&'static str, &'static str),
}

const RELEASE_BASE: &str = "https://github.com/jimmyeao/Trippin/releases/download/packs-v3";

pub const CATALOG: &[CatalogEntry] = &[
    CatalogEntry {
        id: "night-city",
        name: "Night City",
        about: "Nine video scenes: night drives through a neon city and a road tunnel, flights \
                down an avenue, over the rooftops, between towers and under a bridge, a neon \
                alley and highway light trails.",
        size_mb: 307,
        asset: ("night-city-1.2.trippinpack", "44295c625e9528bfab5670156727b0c557bad9a480f143b80794d9b23f67cd9a"),
    },
    CatalogEntry {
        id: "club-nights",
        name: "Club Nights",
        about: "Four video scenes: club lasers, a club light rig, and flights over a club crowd \
                and through a warehouse rave.",
        size_mb: 105,
        asset: ("club-nights-1.2.trippinpack", "22a5dd31473cef5be5fcaf74958ba9636742ecb9ba6c14eaf37f7d320f789050"),
    },
    CatalogEntry {
        id: "liquid",
        name: "Liquid",
        about: "Three video scenes: ink blooming in water, coloured smoke and liquid chrome, \
                swirled by the music.",
        size_mb: 87,
        asset: ("liquid-1.1.trippinpack", "e52108c288427eeeefde7ddd3fcf30429d81dbdff6e9cbc8f0233b2db784e6da"),
    },
    CatalogEntry {
        id: "club-nights-2",
        name: "Club Nights 2",
        about: "Four club scenes locked to the bar: the decks, a speaker cone, an LED wall and a \
                laser tunnel. The lights flare on the kicks, fills stutter, drops scratch.",
        size_mb: 100,
        asset: ("club-nights-2-1.2.trippinpack", "e41f72f96f92b8d7979166619b36accf542ff04a5bbd3b523ccc7b0ef1102cba"),
    },
    CatalogEntry {
        id: "liquid-2",
        name: "Liquid 2",
        about: "Nine video scenes: marbled paint, oil on water, ferrofluid and a pulsing ferrofluid \
                crown, paint leaping off a speaker, a jellyfish, a powder burst, molten gold and ink \
                drops, swirled by the music.",
        size_mb: 227,
        asset: ("liquid-2-1.2.trippinpack", "b6d586e89165226bb1a8b63565faba711f12dbca14da1a0d539cc36d820f71b2"),
    },
    CatalogEntry {
        id: "dance-floor",
        name: "Dance Floor",
        about: "Nine scenes locked to the bar: a b-boy, a popper, LED poi, a solo dancer, a drummer, \
                feet on a light-up floor, and the mixer, the vinyl and the moving heads.",
        size_mb: 207,
        asset: ("dance-floor-1.2.trippinpack", "8862b4598a6d4191b9a2ce66bdfef1ce91ca4c57d8903653c989511140669468"),
    },
    // Studio (one path-traced neon hall clip) was retired: neon_hall_3d
    // draws that hall live, with no download (owner: no dependency on
    // external assets). Its release asset stays for older builds.
];

#[derive(Clone, Debug)]
pub struct Pack {
    pub id: String,
    pub name: String,
    pub version: String,
    pub about: String,
    pub dir: PathBuf,
    /// Installed under the data dir (removable), not a dev folder in the repo.
    pub installed: bool,
    /// Off in Settings: on disk, but its scenes aren't loaded.
    pub disabled: bool,
    /// Why it isn't loaded, when it isn't (`api` too new).
    pub problem: Option<String>,
    /// Other copies of the same pack later in the search order (an
    /// installed copy behind a dev folder in the repo). Their scenes are
    /// shadowed, but their clips count: the repo's packs carry no clips
    /// (git-ignored), so a dev build hid every video scene of an install.
    pub also: Vec<PathBuf>,
}

impl Pack {
    pub fn active(&self) -> bool {
        !self.disabled && self.problem.is_none()
    }

    /// Every folder this pack's clips may be in.
    pub fn clip_dirs(&self) -> impl Iterator<Item = PathBuf> + '_ {
        std::iter::once(&self.dir).chain(self.also.iter()).map(|d| d.join("videos"))
    }

    /// The clips its `video_*` scenes need that aren't on disk in any copy
    /// (a download cut short, a moved folder, files deleted by hand).
    pub fn missing_clips(&self) -> Vec<String> {
        let mut v: Vec<String> = wgsl_in(&self.dir.join("scenes"))
            .iter()
            .filter_map(|p| stem(p).strip_prefix("video_").map(str::to_string))
            .filter(|clip| !self.clip_dirs().any(|d| d.join(format!("{clip}.tvid")).is_file()))
            .collect();
        v.sort();
        v
    }
}

#[derive(serde::Deserialize)]
struct Manifest {
    id: String,
    name: String,
    #[serde(default)]
    version: serde_json::Value,
    #[serde(default = "one")]
    api: u32,
    #[serde(default)]
    about: String,
}

fn one() -> u32 {
    1
}

/// Ids switched off in Settings, set once at startup (before `all()`).
static DISABLED: OnceLock<Vec<String>> = OnceLock::new();
static PACKS: OnceLock<Vec<Pack>> = OnceLock::new();

/// The folder chosen in Settings for installed packs (`Settings::packs_dir`;
/// packs are big, so users may keep them on another drive). None = the
/// default under the data dir.
static CUSTOM_ROOT: Mutex<Option<PathBuf>> = Mutex::new(None);

pub fn init(disabled: &[String], packs_dir: &str) {
    let _ = DISABLED.set(disabled.to_vec());
    set_root(packs_dir);
}

/// Use `packs_dir` ("" = the default) for installs from now on.
pub fn set_root(packs_dir: &str) {
    *CUSTOM_ROOT.lock().unwrap_or_else(|e| e.into_inner()) =
        (!packs_dir.trim().is_empty()).then(|| PathBuf::from(packs_dir.trim()));
}

/// The chosen folder as `Settings::packs_dir` stores it ("" = default).
pub fn custom_root() -> String {
    CUSTOM_ROOT.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map_or_else(String::new, |p| p.display().to_string())
}

pub fn default_root() -> PathBuf {
    crate::config::data_dir().join("packs")
}

/// Where installed packs go.
pub fn root() -> PathBuf {
    CUSTOM_ROOT.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_else(default_root)
}

/// Every folder installed packs may be in: the chosen one, then the
/// default (packs installed before a folder was chosen keep working).
fn roots() -> Vec<PathBuf> {
    let mut v = vec![root()];
    let d = default_root();
    if !v.iter().any(|r| same_dir(r, &d)) {
        v.push(d);
    }
    v
}

fn same_dir(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// The packs folder for a folder picked in Settings: a "Trippin Packs"
/// folder inside it, so picking a drive's root never mixes packs (and
/// `tidy`'s clean-up) with the user's own folders.
pub fn folder_for(picked: &Path) -> PathBuf {
    if picked.file_name().is_some_and(|n| n == "Trippin Packs") {
        picked.to_path_buf()
    } else {
        picked.join("Trippin Packs")
    }
}

/// Is a pack with this id installed (in any packs folder)?
pub fn on_disk(id: &str) -> bool {
    valid_id(id) && roots().iter().any(|r| r.join(id).is_dir())
}

/// Pack folders in search order: dev folders in the repo first (so edits
/// show), then installed ones. The first folder with an id wins.
/// `TRIPPIN_NO_DEV_PACKS=1` leaves out the repo's, to see what an
/// installed build sees.
fn search_dirs() -> Vec<(PathBuf, bool)> {
    let mut d = Vec::new();
    if std::env::var_os("TRIPPIN_NO_DEV_PACKS").is_none() {
        d.push((Path::new(env!("CARGO_MANIFEST_DIR")).join("packs"), false));
    }
    if let Some(p) = std::env::var_os("TRIPPIN_PACKS") {
        d.insert(0, (PathBuf::from(p), false));
    }
    d.extend(roots().into_iter().map(|r| (r, true)));
    d
}

fn read_manifest(dir: &Path) -> Result<Manifest> {
    let t = std::fs::read_to_string(dir.join("pack.json")).context("no pack.json")?;
    let m: Manifest = serde_json::from_str(t.trim_start_matches('\u{feff}')).context("bad pack.json")?;
    if !valid_id(&m.id) {
        bail!("pack id {:?}: use lower-case letters, digits and dashes", m.id);
    }
    Ok(m)
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 40
        && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn version_str(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Null => "1".into(),
        other => other.to_string(),
    }
}

fn scan() -> Vec<Pack> {
    let disabled = DISABLED.get().cloned().unwrap_or_default();
    let mut out: Vec<Pack> = Vec::new();
    for (base, installed) in search_dirs() {
        let Ok(rd) = std::fs::read_dir(&base) else { continue };
        let mut dirs: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.is_dir()).collect();
        dirs.sort();
        for dir in dirs {
            let m = match read_manifest(&dir) {
                Ok(m) => m,
                Err(e) => {
                    if dir.join("pack.json").exists() {
                        eprintln!("pack {}: {e:#}", dir.display());
                    }
                    continue;
                }
            };
            if let Some(first) = out.iter_mut().find(|p| p.id == m.id) {
                first.also.push(dir);
                continue;
            }
            let problem = (m.api > API).then(|| "needs a newer Trippin".to_string());
            out.push(Pack {
                disabled: disabled.contains(&m.id),
                id: m.id,
                name: m.name,
                version: version_str(&m.version),
                about: m.about,
                dir,
                installed,
                problem,
                also: Vec::new(),
            });
        }
    }
    out
}

/// Every pack found at startup, loaded or not.
pub fn all() -> &'static [Pack] {
    PACKS.get_or_init(scan)
}

pub fn active() -> impl Iterator<Item = &'static Pack> {
    all().iter().filter(|p| p.active())
}

fn wgsl_in(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| rd.filter_map(|e| e.ok().map(|e| e.path())).collect())
        .unwrap_or_default();
    v.retain(|p| p.extension().is_some_and(|e| e == "wgsl"));
    v.sort();
    v
}

fn stem(p: &Path) -> String {
    p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Ignore obsolete player stubs left by older installations and video scenes
/// without a local clip. A dev build lists the repo’s packs,
/// which carry no clips, so every footage scene of a pack that isn't
/// installed was a black tile (owner: Trippin must not depend on packs).
pub fn scene_files(shader_dir: &Path) -> Vec<PathBuf> {
    let mut v = scene_files_all(shader_dir);
    v.retain(|p| {
        let n = stem(p);
        !n.starts_with("unity_") && n.strip_prefix("video_").is_none_or(|c| crate::video::clip_path(c).is_some())
    });
    v
}

/// Every scene file: the built-in `<shader_dir>/scenes` plus each loaded
/// pack's, sorted by name. A pack scene with a taken name is skipped (logged
/// once). `--check-shaders`, snaps and the tag tests use this.
pub fn scene_files_all(shader_dir: &Path) -> Vec<PathBuf> {
    let mut files = wgsl_in(&shader_dir.join("scenes"));
    let mut names: Vec<String> = files.iter().map(|p| stem(p)).collect();
    static WARNED: AtomicBool = AtomicBool::new(false);
    let warn = !WARNED.swap(true, Ordering::Relaxed);
    for pack in active() {
        for p in wgsl_in(&pack.dir.join("scenes")) {
            let n = stem(&p);
            if names.contains(&n) {
                if warn {
                    eprintln!("pack {}: scene {n} already exists, skipped", pack.id);
                }
                continue;
            }
            names.push(n);
            files.push(p);
        }
    }
    files.sort_by_key(|p| stem(p));
    files
}

/// Scene names, as `scene_files`.
pub fn scene_names(shader_dir: &Path) -> Vec<String> {
    scene_files(shader_dir).iter().map(|p| stem(p)).collect()
}

/// Every scene name, as `scene_files_all`.
#[cfg_attr(not(test), allow(dead_code))]
pub fn scene_names_all(shader_dir: &Path) -> Vec<String> {
    scene_files_all(shader_dir).iter().map(|p| stem(p)).collect()
}

/// The file for scene `name`, built in or from a pack.
pub fn scene_file(shader_dir: &Path, name: &str) -> Option<PathBuf> {
    let base = shader_dir.join("scenes").join(format!("{name}.wgsl"));
    if base.is_file() {
        return Some(base);
    }
    active().map(|p| p.dir.join("scenes").join(format!("{name}.wgsl"))).find(|p| p.is_file())
}

/// Which loaded pack a scene comes from (None: built in).
pub fn owner(name: &str) -> Option<&'static Pack> {
    let shader_dir = crate::render::find_shader_dir().ok()?;
    if shader_dir.join("scenes").join(format!("{name}.wgsl")).is_file() {
        return None;
    }
    active().find(|p| p.dir.join("scenes").join(format!("{name}.wgsl")).is_file())
}

// Earlier downloads shipped the clips and shaders without the AI catalogue.
// Use the descriptions from the matching release family so an old install
// doesn't have to download hundreds of MB again for a few lines of text.
fn legacy_catalog(id: &str) -> serde_json::Map<String, serde_json::Value> {
    let data = match id {
        "night-city" => include_str!("../packs/night-city/scene_catalog.json"),
        "club-nights" => include_str!("../packs/club-nights/scene_catalog.json"),
        "club-nights-2" => include_str!("../packs/club-nights-2/scene_catalog.json"),
        "dance-floor" => include_str!("../packs/dance-floor/scene_catalog.json"),
        "liquid" => include_str!("../packs/liquid/scene_catalog.json"),
        "liquid-2" => include_str!("../packs/liquid-2/scene_catalog.json"),
        _ => return Default::default(),
    };
    serde_json::from_str(data.trim_start_matches('\u{feff}')).unwrap_or_default()
}

/// A JSON object file (`scene_tags.json`, `scene_energy.json`, `scene_catalog.json`) merged from
/// the shader dir and every loaded pack: the built-in keys win.
pub fn merged_json(shader_dir: &Path, file: &str) -> serde_json::Map<String, serde_json::Value> {
    let read = |p: PathBuf| -> serde_json::Map<String, serde_json::Value> {
        std::fs::read_to_string(p)
            .ok()
            .and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok())
            .unwrap_or_default()
    };
    let mut m = read(shader_dir.join(file));
    for pack in active() {
        for (k, v) in read(pack.dir.join(file)) {
            m.entry(k).or_insert(v);
        }
        if pack.installed && file == "scene_catalog.json" {
            for (k, v) in legacy_catalog(&pack.id) {
                if !m.contains_key(&k) && pack.dir.join("scenes").join(format!("{k}.wgsl")).is_file() {
                    m.insert(k, v);
                }
            }
        }
    }
    m
}

/// Clip folders of the loaded packs (video.rs).
pub fn video_dirs() -> Vec<PathBuf> {
    active().flat_map(|p| p.clip_dirs()).collect()
}

/// Is this pack in the download catalog (so it can be fetched again)?
pub fn in_catalog(id: &str) -> bool {
    CATALOG.iter().any(|c| c.id == id && !c.asset.1.is_empty())
}

// ---- installing -------------------------------------------------------------

/// Download / install progress for the Settings card.
pub static STATUS: Mutex<String> = Mutex::new(String::new());
static BUSY: AtomicBool = AtomicBool::new(false);
/// Something was installed or removed this run: restart to load it.
pub static CHANGED: AtomicBool = AtomicBool::new(false);

fn set_status(s: String) {
    *STATUS.lock().unwrap_or_else(|e| e.into_inner()) = s;
}

pub fn busy() -> bool {
    BUSY.load(Ordering::Acquire)
}

/// Only these files are unpacked from a pack.
fn allowed(rel: &Path) -> bool {
    let top = |want: &str, ext: &str| {
        let mut c = rel.components();
        matches!(c.next(), Some(std::path::Component::Normal(d)) if d == want)
            && rel.components().count() == 2
            && rel.extension().is_some_and(|e| e == ext)
    };
    rel == Path::new("pack.json")
        || rel == Path::new("scene_tags.json")
        || rel == Path::new("scene_energy.json")
        || rel == Path::new("scene_catalog.json")
        || top("scenes", "wgsl")
        || top("videos", "tvid")
        // A clip's own hits (tools/video_beats.py): `<clip>.beats.json`.
        || (top("videos", "json") && rel.to_string_lossy().ends_with(".beats.json"))
}

/// Unpack a `.trippinpack` into `<root>/<id>`, replacing an older copy.
/// Returns the pack's name.
pub fn install_file(zip_path: &Path) -> Result<String> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(zip_path)?).context("not a pack (zip) file")?;
    // The manifest first: it names the folder.
    let m: Manifest = {
        let mut e = zip.by_name("pack.json").map_err(|_| anyhow!("no pack.json in the pack"))?;
        let mut t = String::new();
        std::io::Read::read_to_string(&mut e, &mut t)?;
        serde_json::from_str(t.trim_start_matches('\u{feff}')).context("bad pack.json")?
    };
    if !valid_id(&m.id) {
        bail!("pack id {:?} isn't valid", m.id);
    }
    if m.api > API {
        bail!("{} needs a newer Trippin (pack API {}, this build has {API})", m.name, m.api);
    }
    let root = root();
    std::fs::create_dir_all(&root)?;
    let part = root.join(format!("{}.part", m.id));
    let _ = std::fs::remove_dir_all(&part);
    std::fs::create_dir_all(&part)?;
    let mut scenes = 0;
    for i in 0..zip.len() {
        let mut e = zip.by_index(i)?;
        // enclosed_name rejects absolute paths and `..` (zip-slip).
        let Some(rel) = e.enclosed_name() else { continue };
        if e.is_dir() || !allowed(&rel) {
            continue;
        }
        scenes += rel.extension().is_some_and(|x| x == "wgsl") as usize;
        let out = part.join(&rel);
        if let Some(p) = out.parent() {
            std::fs::create_dir_all(p)?;
        }
        let mut f = std::fs::File::create(&out)?;
        std::io::copy(&mut e, &mut f)?;
    }
    if scenes == 0 {
        let _ = std::fs::remove_dir_all(&part);
        bail!("{} has no scenes", m.name);
    }
    let dest = root.join(&m.id);
    let _ = std::fs::remove_dir_all(&dest);
    std::fs::rename(&part, &dest).with_context(|| format!("installing {}", m.name))?;
    forget_thumbs(&dest);
    CHANGED.store(true, Ordering::Release);
    Ok(m.name)
}

/// Thumbnails are cached by scene name: drop a pack's, so an update shows.
fn forget_thumbs(dir: &Path) {
    let thumbs = crate::config::data_dir().join("thumbs");
    for p in wgsl_in(&dir.join("scenes")) {
        let _ = std::fs::remove_file(thumbs.join(format!("scene_{}.png", stem(&p))));
    }
}

/// Install a pack file in the background (Settings > Add pack from file).
pub fn install_file_bg(path: PathBuf) {
    if BUSY.swap(true, Ordering::AcqRel) {
        return;
    }
    set_status(format!("installing {}…", path.file_name().unwrap_or_default().to_string_lossy()));
    std::thread::Builder::new()
        .name("pack-install".into())
        .spawn(move || {
            match install_file(&path) {
                Ok(name) => set_status(format!("{name} installed: restart Trippin to load it")),
                Err(e) => set_status(format!("couldn't install: {e:#}")),
            }
            BUSY.store(false, Ordering::Release);
        })
        .ok();
}

/// Download a catalog pack and install it, in the background.
/// Download a catalog pack (checksum-verified) and install it.
pub fn install_catalog(id: &str, set: &dyn Fn(String)) -> Result<String> {
    let c = CATALOG.iter().find(|c| c.id == id).ok_or_else(|| anyhow!("no pack {id:?} in the catalog"))?;
    if c.asset.1.is_empty() {
        bail!("{} isn't published yet", c.name);
    }
    let zip = download_verified(&format!("{RELEASE_BASE}/{}", c.asset.0), c.asset, &root(), c.name, set)?;
    let r = install_file(&zip);
    let _ = std::fs::remove_file(&zip);
    r
}

pub fn install_catalog_bg(id: &str) {
    let Some(c) = CATALOG.iter().find(|c| c.id == id) else { return };
    if c.asset.1.is_empty() || BUSY.swap(true, Ordering::AcqRel) {
        return;
    }
    let (id, name) = (c.id, c.name);
    std::thread::Builder::new()
        .name("pack-dl".into())
        .spawn(move || {
            let r = install_catalog(id, &set_status);
            match r {
                Ok(name) => set_status(format!("{name} installed: restart Trippin to load it")),
                Err(e) => set_status(format!("{name}: {e:#}")),
            }
            BUSY.store(false, Ordering::Release);
        })
        .ok();
}

/// Delete an installed pack (takes effect on restart: its files may be open).
pub fn remove(id: &str) -> Result<()> {
    if !valid_id(id) {
        bail!("bad pack id");
    }
    let base = roots().into_iter().find(|r| r.join(id).is_dir()).ok_or_else(|| anyhow!("{id} isn't installed"))?;
    discard(&base, id).with_context(|| format!("removing {id}"))?;
    CHANGED.store(true, Ordering::Release);
    Ok(())
}

/// Delete `<base>/<id>`. Rename first: on Windows a clip the decoder holds
/// can't be deleted, but the folder can still move out of the way (`tidy`
/// finishes it on the next start).
fn discard(base: &Path, id: &str) -> Result<()> {
    let gone = base.join(format!("{id}.removed"));
    let _ = std::fs::remove_dir_all(&gone);
    std::fs::rename(base.join(id), &gone)?;
    let _ = std::fs::remove_dir_all(&gone);
    Ok(())
}

/// The ids of the packs installed in `base`, sorted.
fn ids_in(base: &Path) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(base) else { return Vec::new() };
    let mut ids: Vec<String> = rd
        .filter_map(|e| e.ok())
        .filter(|e| e.path().join("pack.json").is_file())
        .filter_map(|e| e.file_name().to_str().filter(|n| valid_id(n)).map(str::to_owned))
        .collect();
    ids.sort();
    ids
}

fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let dest = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_dir(&e.path(), &dest)?;
        } else {
            std::fs::copy(e.path(), &dest)?;
        }
    }
    Ok(())
}

/// Move every installed pack into `to` (None = the default folder) and
/// install there from now on (Settings > packs folder). Packs are copied
/// (the folders may be on different drives) and the old copies deleted only
/// once every copy is in place, so a failure part way loses nothing.
/// Returns how many moved; the pack list is fixed for the run, so they
/// load from the new folder on restart.
pub fn move_packs(to: Option<PathBuf>, set: &dyn Fn(String)) -> Result<usize> {
    let dest = to.clone().unwrap_or_else(default_root);
    move_between(&roots(), &dest, set, || set_root(&to.map(|p| p.display().to_string()).unwrap_or_default()))
}

/// `move_packs` from the folders `froms`; `switch` runs once every pack is
/// in `dest`, before the old copies go.
fn move_between(froms: &[PathBuf], dest: &Path, set: &dyn Fn(String), switch: impl FnOnce()) -> Result<usize> {
    std::fs::create_dir_all(&dest).with_context(|| format!("can't create {}", dest.display()))?;
    let probe = dest.join(".trippin-write-test");
    std::fs::write(&probe, b"").with_context(|| format!("can't write to {}", dest.display()))?;
    let _ = std::fs::remove_file(&probe);
    let mut found: Vec<(PathBuf, String)> = Vec::new();
    for from in froms {
        if same_dir(from, dest) {
            continue;
        }
        for id in ids_in(from) {
            if !found.iter().any(|(_, i)| *i == id) {
                found.push((from.clone(), id));
            }
        }
    }
    let part = |id: &str| dest.join(format!("{id}.part"));
    for (from, id) in &found {
        set(format!("copying {id}…"));
        let _ = std::fs::remove_dir_all(part(id));
        if let Err(e) = copy_dir(&from.join(id), &part(id)) {
            for (_, id) in &found {
                let _ = std::fs::remove_dir_all(part(id));
            }
            return Err(e).with_context(|| format!("copying {id} to {}", dest.display()));
        }
    }
    for (_, id) in &found {
        let _ = std::fs::remove_dir_all(dest.join(id));
        std::fs::rename(part(id), dest.join(id)).with_context(|| format!("moving {id}"))?;
    }
    switch();
    // A copy whose clip is open (a video scene on air) can't be deleted
    // yet: `tidy` deletes it on the next start.
    for (from, id) in &found {
        let _ = discard(from, id);
    }
    Ok(found.len())
}

/// `move_packs` in the background.
pub fn move_packs_bg(to: Option<PathBuf>) {
    if BUSY.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::Builder::new()
        .name("pack-move".into())
        .spawn(move || {
            let shown = to.clone().unwrap_or_else(default_root);
            match move_packs(to, &set_status) {
                Ok(n) => {
                    if n > 0 {
                        CHANGED.store(true, Ordering::Release);
                    }
                    set_status(format!(
                        "Packs folder: {}{}",
                        shown.display(),
                        if n > 0 { format!(" ({n} moved: restart Trippin to load them from there)") } else { String::new() }
                    ));
                }
                Err(e) => set_status(format!("couldn't move the packs: {e:#}")),
            }
            BUSY.store(false, Ordering::Release);
        })
        .ok();
}

/// Leftovers from an interrupted install or a remove that couldn't finish,
/// and old copies of packs moved to the chosen folder (`move_packs`).
pub fn tidy() {
    let main = root();
    for r in roots().iter().skip(1) {
        for id in ids_in(r) {
            if main.join(&id).join("pack.json").is_file() {
                let _ = discard(r, &id);
            }
        }
    }
    for r in roots() {
        let Ok(rd) = std::fs::read_dir(r) else { continue };
        for p in rd.filter_map(|e| e.ok().map(|e| e.path())) {
            if p.is_dir() && p.extension().is_some_and(|e| e == "part" || e == "removed") {
                let _ = std::fs::remove_dir_all(&p);
            }
        }
    }
}

/// Download `url` to `<dir>/<name>.part`, checking its sha256 on the way;
/// returns the file's path. A mismatch deletes it.
fn download_verified(
    url: &str,
    (name, sha): (&str, &str),
    dir: &Path,
    what: &str,
    set: &dyn Fn(String),
) -> Result<PathBuf> {
    use sha2::{Digest, Sha256};
    use std::io::{Read, Write};
    std::fs::create_dir_all(dir)?;
    let zip_path = dir.join(format!("{name}.part"));
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(1800)))
        .tls_config(crate::config::tls())
        .build()
        .new_agent();
    let resp = agent.get(url).call().with_context(|| format!("downloading {name}"))?;
    let total: u64 = resp
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let mut reader = resp.into_body().into_reader();
    let mut file = std::fs::File::create(&zip_path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    let mut got = 0u64;
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])?;
        hasher.update(&buf[..n]);
        got += n as u64;
        set(format!("downloading {what}… {} / {} MB", got >> 20, total >> 20));
    }
    drop(file);
    if crate::config::hex(&hasher.finalize()) != sha {
        let _ = std::fs::remove_file(&zip_path);
        return Err(anyhow!("{name}: checksum mismatch"));
    }
    Ok(zip_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A dev copy in the repo carries no clips; the installed copy behind it
    /// does. Its clips count, and only clips missing from every copy are
    /// reported.
    #[test]
    fn clips_come_from_any_copy_of_a_pack() {
        let base = std::env::temp_dir().join(format!("packs-clips-{}", std::process::id()));
        let (dev, inst) = (base.join("dev"), base.join("inst"));
        for d in [&dev, &inst] {
            std::fs::create_dir_all(d.join("scenes")).unwrap();
            std::fs::create_dir_all(d.join("videos")).unwrap();
            for c in ["a", "b"] {
                std::fs::write(d.join("scenes").join(format!("video_{c}.wgsl")), "").unwrap();
            }
        }
        std::fs::write(inst.join("videos").join("a.tvid"), "x").unwrap();
        let mut p = Pack {
            id: "t".into(),
            name: "T".into(),
            version: "1".into(),
            about: String::new(),
            dir: dev.clone(),
            installed: false,
            disabled: false,
            problem: None,
            also: Vec::new(),
        };
        assert_eq!(p.missing_clips(), vec!["a".to_string(), "b".to_string()]);
        p.also.push(inst.clone());
        assert_eq!(p.missing_clips(), vec!["b".to_string()]);
        assert!(p.clip_dirs().any(|d| d == inst.join("videos")));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn only_pack_files_are_unpacked() {
        for ok in ["pack.json", "scene_tags.json", "scene_catalog.json", "scenes/video_x.wgsl", "videos/x.tvid", "videos/x.beats.json"] {
            assert!(allowed(Path::new(ok)), "{ok}");
        }
        for bad in ["trippin.exe", "scenes/x.exe", "scenes/a/b.wgsl", "videos/x.wgsl", "common.wgsl", "x/pack.json", "videos/x.json"] {
            assert!(!allowed(Path::new(bad)), "{bad}");
        }
    }

    #[test]
    fn stale_engine_stubs_never_enter_the_scene_library() {
        let tmp = std::env::temp_dir().join(format!("trippin-stale-scenes-{}", std::process::id()));
        let scenes = tmp.join("scenes");
        std::fs::create_dir(&tmp).unwrap();
        std::fs::create_dir(&scenes).unwrap();
        for name in ["unity_stage", "native_test"] {
            std::fs::write(scenes.join(format!("{name}.wgsl")), "").unwrap();
        }
        let shown = scene_names(&tmp);
        assert!(shown.iter().any(|s| s == "native_test"));
        assert!(!shown.iter().any(|s| s.starts_with("unity_")));
        for name in ["unity_stage", "native_test"] {
            std::fs::remove_file(scenes.join(format!("{name}.wgsl"))).unwrap();
        }
        std::fs::remove_dir(scenes).unwrap();
        std::fs::remove_dir(tmp).unwrap();
    }

    /// Moving packs to another folder copies them all, then deletes the old
    /// copies; non-pack folders and leftovers are left alone.
    #[test]
    fn packs_move_to_another_folder() {
        let base = std::env::temp_dir().join(format!("packs-move-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (a, b, to) = (base.join("a"), base.join("b"), base.join("Trippin Packs"));
        for (dir, id) in [(&a, "one"), (&a, "two"), (&b, "two"), (&b, "three")] {
            std::fs::create_dir_all(dir.join(id).join("videos")).unwrap();
            std::fs::write(dir.join(id).join("pack.json"), format!("{{\"id\":\"{id}\"}}")).unwrap();
            std::fs::write(dir.join(id).join("videos").join("x.tvid"), dir.to_string_lossy().as_bytes()).unwrap();
        }
        std::fs::create_dir_all(a.join("Not A Pack")).unwrap();
        let mut switched = false;
        let n = move_between(&[a.clone(), b.clone()], &to, &|_| {}, || switched = true).unwrap();
        assert_eq!(n, 3);
        assert!(switched);
        for id in ["one", "two", "three"] {
            assert!(to.join(id).join("videos").join("x.tvid").is_file(), "{id} moved");
            assert!(!a.join(id).exists(), "{id} left in a");
        }
        // The first folder's copy wins (it's the one that was loaded); the
        // shadowed one stays.
        assert_eq!(std::fs::read_to_string(to.join("two").join("videos").join("x.tvid")).unwrap(), a.to_string_lossy());
        assert!(b.join("two").exists() && !b.join("three").exists());
        assert!(a.join("Not A Pack").is_dir());
        assert!(std::fs::read_dir(&to).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().ends_with(".part")));
        assert_eq!(folder_for(&base), to);
        assert_eq!(folder_for(&to), to);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn legacy_video_downloads_have_scene_descriptions() {
        for pack in CATALOG {
            let entries = legacy_catalog(pack.id);
            let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("packs").join(pack.id).join("scenes");
            for path in wgsl_in(&dir) {
                let name = stem(&path);
                let entry = entries.get(&name).unwrap_or_else(|| panic!("{}: missing {name}", pack.id));
                for key in ["see", "mood", "colour"] {
                    assert!(entry[key].as_str().is_some_and(|s| !s.is_empty()), "{name}: {key}");
                }
            }
        }
        assert!(legacy_catalog("unknown").is_empty());
    }

    #[test]
    fn ids_are_folder_safe() {
        assert!(valid_id("night-city"));
        for bad in ["", "..", "a/b", "Night", "a b", "x\\y"] {
            assert!(!valid_id(bad), "{bad:?}");
        }
    }

    /// Every pack in the repo has a manifest, tags for each scene, and
    /// scene names that don't collide with the built-in ones.
    #[test]
    fn repo_packs_are_well_formed() {
        let shaders = crate::render::find_shader_dir().unwrap();
        let base: Vec<String> = wgsl_in(&shaders.join("scenes")).iter().map(|p| stem(p)).collect();
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("packs");
        let mut seen: Vec<String> = Vec::new();
        for p in std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.is_dir()) {
            let m = read_manifest(&p).unwrap_or_else(|e| panic!("{}: {e:#}", p.display()));
            assert!(m.api <= API);
            let tags: serde_json::Map<String, serde_json::Value> =
                serde_json::from_str(&std::fs::read_to_string(p.join("scene_tags.json")).unwrap()).unwrap();
            for s in wgsl_in(&p.join("scenes")) {
                let n = stem(&s);
                assert!(!base.contains(&n), "{}: {n} is also built in", m.id);
                assert!(!seen.contains(&n), "{n} is in two packs");
                assert!(tags.contains_key(&n), "{}: {n} has no tags", m.id);
                seen.push(n);
            }
        }
    }
}
