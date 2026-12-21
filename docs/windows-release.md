# Release checklist

A normal build remains local. Manual Actions runs produce test artifacts
only. The only job with repository write permission creates a draft after
both hosted builds succeed for a new owner-pushed version tag. Do not use
the GitHub Publish button or distribute the unsigned Actions artifact.

## Before a release

1. Review the release commit on master. Keep master and version tags
   protected. Review and update the **local** workflow and installer pins
   after any changes to those files. Hash the Git blob of
   `.github/workflows/release.yml` and the LF-normalised bytes of
   `installer/trippin.iss` with SHA-256. Keep signing code and credentials
   outside this repository.
2. Run `actionlint .github/workflows/release.yml` and
   `python -B tools/test_release_queue.py` (Python 3.11+ and PyYAML).
3. After approval on clean Windows master, run
   `python tools/release.py X.Y.Z --dry-run`. If the checks pass and the
   release is approved, repeat without `--dry-run`. This pushes the version
   commit and tag. The helper waits for the draft and checks its contents.

## What travels to the signing machine

The Windows job uploads `certum-trippin-inputs` with paths relative to the
repository root. The trusted queue verifies the GitHub artifact digest,
the pinned Inno recipe, and the static files against the release commit.
The tag without its leading v supplies Inno's AppVersion.

| Input | Use |
| --- | --- |
| `target/release/trippin.exe` | Sign and verify before Inno |
| `agent/target/release/trippin-agent.exe` | Sign and verify once for both Inno and the portable ZIP |
| `target/release/{msvcp140,vcruntime140,vcruntime140_1}.dll` | Preserve Microsoft signatures |
| `installer/trippin.iss`, `logo.ico`, `README.md`, `shaders/`, `dancers/` | Reviewed recipe, icon and application data |

The signed installer is `Trippin-Setup-X.Y.Z.exe`. The portable
`TrippinAgent-Windows-X.Y.Z.zip` contains just `trippin-agent.exe` at its
root. The three original macOS files and generated notes remain in the
same draft. The app checks the public release list and opens the release
page. The website selects assets by filename. Neither uses an incremental
Windows updater or a separate Windows checksum manifest.

## Signing and publication are separate approvals

- Follow the private queue instructions with the repository and **exact**
  tag specified. Use draft mode first. Offline or failed work stays pending.
  Retry the same artifact after reconnecting. Stop on expired artifacts,
  changed pins, duplicate drafts or differing assets. Never overwrite a
  release asset or move a tag. The artifact retention request is 30 days.
- Unpack the staged installer without running it. Verify Windows publisher
  and timestamp for both embedded apps and the installer. Compare the
  embedded files and the portable Agent against the verified signed inputs
  byte for byte. Check the runtime files and all three Mac assets.
- Only after those checks and separate publication approval, use the
  scoped publish mode. Download the public installer, compare it against
  the verified installer, and confirm all five assets and GitHub's latest
  release. Never replace an asset after publishing.

## Separate Unity engine release

The pinned engine download is outside the application installer. A Unity
project change blocks the release helper. A future engine release needs a
separately reviewed build and signing flow for `TrippinStage.exe` before
compressing the Windows player. Leave Unity's crash handler and vendor
binaries intact. Preserve the Mac player and executable permissions.
Compute and verify the two final ZIP digests before changing the download
pins in `src/engine.rs`. Engine releases must never become the latest app
release. Existing engine and model pins remain in force.
