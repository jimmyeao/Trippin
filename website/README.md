# Trippin website

Edit the templates in `pages/`, then run `python website/build.py` from the
repository root. Commit the generated HTML alongside the sources. The
stylesheet, JavaScript and media live directly under `site/`. Serve only
that directory. Use a server with byte-range support for video seeking.

## Launch media

The 30-second film at `site/img/trippin-launch.mp4` is 1920×1080 at 60 fps.
Its English captions are in `site/img/launch.vtt`. The high-bitrate master,
voice tracks and edit project live outside the public repo. Update the track
timings in the captions whenever the edit changes.

The homepage uses a separate muted loop, `site/img/reel.mp4` (720p) or
`site/img/reel-1080p.mp4` on screens at least 1600 CSS pixels wide.
Both versions use identical cuts and fill the full width of the viewport.
Keep the scene names in `reel.json` aligned with the cuts in seconds.
The loop opens on Blade Field. Its WebP still doubles as the poster and
the reduced-motion background. The link preview uses `site/img/hero.jpg`.
Change the media version in the homepage template, site.js and build.py
when replacing cached files. The legacy `make_reel.py` renders an earlier
synthetic demo and is independent of this track-driven edit.

## Gallery

Each entry in `pages/showcase.json` lists a filename stem, display name,
filter group and image description. Add a matching WebP and silent MP4 in
`site/img/showcase/`. The first six entries appear on the homepage. The
Scenes page shows every entry. All preview clips play on request.

For new shots, use the app's headless renderer with `--snap-track` and
`--snap-track-from` to drive the visuals with the music. Keep a few seconds
of pre-roll for camera and feedback effects. Check previews at phone and
desktop sizes and verify that the film only loads after the play button is
pressed.
