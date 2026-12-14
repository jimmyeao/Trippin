"""One release, everything in it: app, Unity engine, models.

    python tools/release.py 0.33.0 [--dry-run] [--skip-engine]

Run from a clean, up-to-date master checkout on the Windows dev box (it has
Unity with Mac build support; CI has no Unity licence). In order:

1. Engine: if the Unity project changed since the engine `src/engine.rs`
   pins was published, build the Windows and macOS players, zip them,
   publish `unity-engine-v<N+1>` (not marked latest) and pin it in
   engine.rs (RELEASE_BASE, ASSET names and checksums, ENGINE_VERSION),
   so every show and the neon text layer the code has go out with it.
2. Downloads: every release asset the app pins (engine zips, lyrics-by-ear
   models) is fetched and checked against its SHA-256: a release can't
   point at a file that isn't there.
3. App: bump Cargo.toml, commit, tag vX.Y.Z and push; release.yml builds
   the installers and publishes the release.
4. Wait for that run, then check the release has every installer and is
   GitHub's latest (the website's download buttons and the in-app update
   check both follow "latest").

Before this existed, engine and model releases were separate manual steps,
and a release went out pinned to an old engine: v0.32.1 shipped engine v23
without the neon text layer (v24) its code had.
"""

import argparse
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
import time
import urllib.request
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REPO = "jimmyeao/Trippin"
UNITY_PROJECT = ROOT / "unity" / "TrippinStage"
ENGINE_RS = ROOT / "src" / "engine.rs"
# Release installers release.yml must attach (regexes on asset names).
INSTALLERS = [r"^Trippin-Setup-.*\.exe$", r"^Trippin-macOS-.*\.pkg$", r"^Trippin-macOS-.*\.zip$",
              r"^TrippinAgent-Windows-.*\.zip$", r"^TrippinAgent-macOS-.*\.zip$"]


def run(*cmd, cwd=ROOT, capture=True, check=True):
    r = subprocess.run(cmd, cwd=cwd, capture_output=capture, text=True, encoding="utf-8", errors="replace")
    if check and r.returncode != 0:
        sys.exit(f"failed: {' '.join(map(str, cmd))}\n{(r.stderr or '') + (r.stdout or '')}")
    return (r.stdout or "").strip()


def git(*a, **k):
    return run("git", *a, **k)


def step(msg):
    print(f"\n== {msg}", flush=True)


def preflight(version):
    step("Preflight")
    if not re.fullmatch(r"\d+\.\d+\.\d+", version):
        sys.exit("version must be X.Y.Z")
    if git("rev-parse", "--abbrev-ref", "HEAD") != "master":
        sys.exit("run from master")
    if git("status", "--porcelain", "--untracked-files=no"):
        sys.exit("working tree has changes: commit or stash them first")
    git("fetch", "-q", "origin")
    if git("rev-parse", "HEAD") != git("rev-parse", "origin/master"):
        sys.exit("master isn't origin/master: pull/push first")
    if git("tag", "-l", f"v{version}"):
        sys.exit(f"v{version} already exists")
    print(f"master {git('rev-parse', '--short', 'HEAD')}, releasing v{version}")


# ---------------------------------------------------------------- engine

def engine_version():
    return int(re.search(r"pub const ENGINE_VERSION: u32 = (\d+);", ENGINE_RS.read_text(encoding="utf-8")).group(1))


def engine_changed():
    """Has the Unity project changed since the pinned engine was published?"""
    base = git("log", "-1", "--format=%H", "-G", r"pub const ENGINE_VERSION", "--", "src/engine.rs")
    paths = [f"unity/TrippinStage/{d}" for d in ("Assets", "Packages", "ProjectSettings")]
    changed = git("diff", "--name-only", base, "HEAD", "--", *paths)
    return base, [l for l in changed.splitlines() if l]


def unity_editor():
    if os.environ.get("UNITY_EDITOR"):
        return Path(os.environ["UNITY_EDITOR"])
    ver = re.search(r"m_EditorVersion: (\S+)", (UNITY_PROJECT / "ProjectSettings" / "ProjectVersion.txt").read_text()).group(1)
    exe = Path(r"C:\Program Files\Unity\Hub\Editor") / ver / "Editor" / "Unity.exe"
    if not exe.is_file():
        sys.exit(f"Unity {ver} not found at {exe} (set UNITY_EDITOR)")
    return exe


def build_player(out_dir, mac, log):
    args = [str(unity_editor()), "-batchmode", "-nographics", "-projectPath", str(UNITY_PROJECT),
            "-executeMethod", "TrippinStage.EditorTools.StageBuilder.BuildPlayer",
            "-stageOut", str(out_dir), "-logFile", str(log)]
    if mac:
        args.append("-stageMac")
    print(f"building {'macOS' if mac else 'Windows'} player (log {log}) ...", flush=True)
    t = time.time()
    r = subprocess.run(args)
    text = Path(log).read_text(encoding="utf-8", errors="replace") if Path(log).exists() else ""
    errors = [l for l in text.splitlines() if "[StageBuilder] error:" in l]
    if r.returncode != 0 or errors or "[StageBuilder] build Succeeded" not in text:
        sys.exit(f"Unity build failed ({r.returncode}):\n" + "\n".join(errors[:20] or text.splitlines()[-30:]))
    print(f"  done in {time.time() - t:.0f} s")


def zipdir(src, out, exec_prefix=None):
    """unity/zip_engine.py's packaging: no *_DoNotShip, Mac binaries +x."""
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for root, dirs, files in os.walk(src):
            dirs[:] = [d for d in dirs if not d.endswith("_DoNotShip") and d != "tour"]
            for f in files:
                if "_DoNotShip" in f:
                    continue
                p = os.path.join(root, f)
                arc = os.path.relpath(p, src).replace(os.sep, "/")
                zi = zipfile.ZipInfo.from_file(p, arc)
                zi.compress_type = zipfile.ZIP_DEFLATED
                if exec_prefix and arc.startswith(exec_prefix):
                    zi.external_attr = 0o755 << 16
                with open(p, "rb") as fh:
                    z.writestr(zi, fh.read(), zipfile.ZIP_DEFLATED, compresslevel=9)
    return hashlib.sha256(Path(out).read_bytes()).hexdigest()


def publish_engine(dry):
    step("Unity engine")
    cur = engine_version()
    base, changed = engine_changed()
    if not changed:
        print(f"engine v{cur} is current (no Unity changes since {base[:9]})")
        return False
    new = cur + 1
    print(f"engine v{cur} is behind: {len(changed)} Unity files changed since {base[:9]}, e.g.")
    for l in changed[:8]:
        print("   ", l)
    if dry:
        print(f"(dry run) would build and publish unity-engine-v{new}")
        return False
    work = Path(tempfile.mkdtemp(prefix="trippin-engine-"))
    build_player(work / "Build", False, work / "build-win.log")
    build_player(work / "BuildMac", True, work / "build-mac.log")
    win_zip, mac_zip = work / f"TrippinEngine-windows-x64-v{new}.zip", work / f"TrippinEngine-macos-v{new}.zip"
    win_sha = zipdir(work / "Build", win_zip)
    mac_sha = zipdir(work / "BuildMac", mac_zip, exec_prefix="TrippinStage.app/Contents/MacOS/")
    for z, h in ((win_zip, win_sha), (mac_zip, mac_sha)):
        print(f"  {z.name}: {z.stat().st_size / 1e6:.1f} MB sha256={h}")
    run("gh", "release", "create", f"unity-engine-v{new}", str(win_zip), str(mac_zip), "-R", REPO,
        "--title", f"Unity engine v{new}", "--latest=false", "--target", git("rev-parse", "HEAD"),
        "--notes", f"Trippin's Unity show engine v{new}, built by tools/release.py from {git('rev-parse', '--short', 'HEAD')}. "
                   "Downloaded by the app on first use; not installed by hand.")
    src = ENGINE_RS.read_text(encoding="utf-8")
    src = re.sub(r"releases/download/unity-engine-v\d+", f"releases/download/unity-engine-v{new}", src)
    src = re.sub(r'"TrippinEngine-macos-v\d+\.zip",(\s*)"[0-9a-f]*"', f'"TrippinEngine-macos-v{new}.zip",\\1"{mac_sha}"', src)
    src = re.sub(r'"TrippinEngine-windows-x64-v\d+\.zip",(\s*)"[0-9a-f]*"', f'"TrippinEngine-windows-x64-v{new}.zip",\\1"{win_sha}"', src)
    src = re.sub(r"pub const ENGINE_VERSION: u32 = \d+;", f"pub const ENGINE_VERSION: u32 = {new};", src)
    ENGINE_RS.write_bytes(src.encode("utf-8"))
    git("commit", "-q", "-am", f"Publish engine v{new}\n\nBuilt and published by tools/release.py: the Unity project had "
        f"{len(changed)} changed files since engine v{cur}.")
    # Pushed at once: the engine is public now, and a later failure must not
    # leave master pinned to the old one (a rerun then finds it current).
    git("push", "-q", "origin", "master")
    print(f"published unity-engine-v{new} and pinned it")
    return True


# ---------------------------------------------------------- downloads

def pinned_downloads():
    """(url, sha256) for every release asset the app pins."""
    out = []
    src = ENGINE_RS.read_text(encoding="utf-8")
    base = re.search(r'const RELEASE_BASE: &str = "([^"]+)"', src).group(1)
    for name, sha in re.findall(r'"(TrippinEngine-[^"]+\.zip)",\s*"([0-9a-f]{64})"', src):
        out.append((f"{base}/{name}", sha))
    ear = (ROOT / "src" / "ear.rs").read_text(encoding="utf-8")
    for key in ("DEMUCS", "WHISPER"):
        url = re.search(rf'const {key}_URL: &str = "([^"]+)"', ear).group(1)
        sha = re.search(rf'const {key}_SHA: &str = "([0-9a-f]{{64}})"', ear).group(1)
        out.append((url, sha))
    return out


def check_downloads():
    step("Pinned downloads")
    bad = []
    for url, sha in pinned_downloads():
        h = hashlib.sha256()
        try:
            req = urllib.request.Request(url, headers={"User-Agent": "trippin-release"})
            with urllib.request.urlopen(req, timeout=600) as r:
                for chunk in iter(lambda: r.read(1 << 20), b""):
                    h.update(chunk)
        except Exception as e:  # noqa: BLE001
            bad.append(f"{url}: {e}")
            continue
        ok = h.hexdigest() == sha
        print(f"  {'ok ' if ok else 'BAD'} {url.rsplit('/', 1)[-1]}")
        if not ok:
            bad.append(f"{url}: sha256 {h.hexdigest()} != pinned {sha}")
    if bad:
        sys.exit("pinned downloads are broken:\n  " + "\n  ".join(bad))


# ---------------------------------------------------------------- app

def bump_and_tag(version, dry):
    step("App release")
    cargo = ROOT / "Cargo.toml"
    text = cargo.read_text(encoding="utf-8")
    text = re.sub(r'(?m)^version\s*=\s*"[^"]*"', f'version = "{version}"', text, count=1)
    if dry:
        print(f"(dry run) would bump to {version}, tag v{version} and push")
        return
    cargo.write_bytes(text.encode("utf-8"))
    run("cargo", "metadata", "--format-version", "1", "--quiet")  # refresh Cargo.lock's version
    git("add", "Cargo.toml", "Cargo.lock")
    git("commit", "-q", "-m", f"Bump version to {version}")
    git("tag", "-a", f"v{version}", "-m", f"Trippin {version}")
    git("push", "-q", "origin", "master")
    git("push", "-q", "origin", f"v{version}")
    print(f"pushed master and v{version}")


def wait_for_ci(version):
    step("CI")
    tag = f"v{version}"
    run_id = None
    for _ in range(60):
        runs = json.loads(run("gh", "run", "list", "-R", REPO, "-w", "release.yml", "-L", "10",
                              "--json", "databaseId,headBranch"))
        run_id = next((r["databaseId"] for r in runs if r["headBranch"] == tag), None)
        if run_id:
            break
        time.sleep(10)
    if not run_id:
        sys.exit(f"no release.yml run for {tag} appeared")
    print(f"watching run {run_id} ...", flush=True)
    r = subprocess.run(["gh", "run", "watch", str(run_id), "-R", REPO, "--exit-status", "--interval", "60"],
                       cwd=ROOT, capture_output=True, text=True, encoding="utf-8", errors="replace")
    if r.returncode != 0:
        sys.exit(f"release.yml failed: gh run view {run_id} -R {REPO} --log-failed")
    rel = json.loads(run("gh", "release", "view", tag, "-R", REPO, "--json", "assets"))
    names = [a["name"] for a in rel["assets"]]
    missing = [p for p in INSTALLERS if not any(re.match(p, n) for n in names)]
    if missing:
        sys.exit(f"{tag} is missing installers: {missing} (has {names})")
    latest = json.loads(run("gh", "api", f"repos/{REPO}/releases/latest"))["tag_name"]
    if latest != tag:
        sys.exit(f"GitHub's latest release is {latest}, not {tag}: the website would serve the old one")
    print(f"{tag} is out and is the latest release: {', '.join(names)}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("version")
    ap.add_argument("--dry-run", action="store_true")
    ap.add_argument("--skip-engine", action="store_true", help="don't rebuild the engine even if Unity changed")
    a = ap.parse_args()
    preflight(a.version)
    if not a.skip_engine:
        publish_engine(a.dry_run)
    check_downloads()
    bump_and_tag(a.version, a.dry_run)
    if not a.dry_run:
        wait_for_ci(a.version)


if __name__ == "__main__":
    main()
