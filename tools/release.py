"""Prepare an app release from a clean, up-to-date Windows master checkout.

    python tools/release.py X.Y.Z --dry-run
    python tools/release.py X.Y.Z

Check pinned downloads and the engine boundary before pushing the version
commit and tag. Wait for CI to stage a draft. Signing, inspection and
publication require separate approval on the trusted Windows machine.
"""

import argparse
import hashlib
import json
import re
import subprocess
import sys
import time
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REPO = "jimmyeao/Trippin"
ENGINE_RS = ROOT / "src" / "engine.rs"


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


def check_engine():
    """The separately downloaded Unity player is outside the app signing queue."""
    step("Unity engine")
    base, changed = engine_changed()
    if changed:
        sys.exit(
            "Unity changed since the pinned player. Release blocked until a reviewed "
            "engine pipeline signs TrippinStage.exe before zipping and updating the "
            "download hash. Do not upload an unsigned player."
        )
    print(f"engine v{engine_version()} is current (no Unity changes since {base[:9]})")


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
        runs = json.loads(run("gh", "run", "list", "-R", REPO, "-w", "release.yml", "--event", "push",
                              "-L", "10", "--json", "databaseId,headBranch"))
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
    attempt = json.loads(run("gh", "api", f"repos/{REPO}/actions/runs/{run_id}"))["run_attempt"]
    releases = json.loads(run("gh", "api", f"repos/{REPO}/releases?per_page=100"))
    drafts = [item for item in releases if item["tag_name"] == tag]
    if len(drafts) != 1:
        sys.exit(f"Expected exactly one draft for {tag}")
    check_draft(drafts[0], version, run_id, attempt)
    print(f"{tag} is queued for signing. Inspect signed packages in draft mode before "
          f"approving publication. Draft: {drafts[0]['html_url']}")


def check_draft(draft, version, run_id, attempt):
    marker = rf"<!-- certum-v2:{run_id}:{attempt}:[1-9][0-9]* -->"
    body = draft.get("body") or ""
    expected = {f"Trippin-macOS-{version}.pkg", f"Trippin-macOS-{version}.zip",
                f"TrippinAgent-macOS-{version}.zip"}
    assets = draft["assets"]
    if (draft["tag_name"] != f"v{version}" or not draft["draft"] or draft["prerelease"]
            or draft["author"]["login"] != "github-actions[bot]"
            or body.count("certum-v2:") != 1 or not re.search(marker, body)
            or len(assets) != len(expected)
            or {a["name"] for a in assets if a["state"] == "uploaded"} != expected):
        sys.exit("Unexpected draft state, signing marker or Mac packages. Inspect the run.")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("version")
    ap.add_argument("--dry-run", action="store_true")
    a = ap.parse_args()
    preflight(a.version)
    check_engine()
    check_downloads()
    bump_and_tag(a.version, a.dry_run)
    if not a.dry_run:
        wait_for_ci(a.version)


if __name__ == "__main__":
    main()
