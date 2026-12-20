# Native neon text

**Round 1** — The app and headless renderer share a wgpu tube layer. Unity can stay off. The engine and its optional link are still available.

## What to check

Try a bottom lyric over Clouds and Fluid, then cut to Neon Wall while it is still lit. The lyric should stay readable against the sky, move independently of the marbling and appear only on the wall’s sign after the cut. Try replacing the line during its entrance and then letting the last line expire.

```powershell
./target/release/trippin.exe --snap clouds,fluid_3d,neon_wall_3d --palette sunset --snap-size 1920x1080 --snap-at 0.3,2 --snap-words "IN THIS|WHITE WAVE|OF SILENCE" --snap-words-pos 1
./target/release/trippin.exe --snap laser_show --snap-size 1080x1920 --snap-words "MY|DJ|SET" --snap-words-pos -1
```

Use -1 for top, 0 for middle (default) and 1 for bottom. A pipe forces a line break. Without one, the layer balances words with `text::wrap_lines`. Extra explicit lines join the third. On Neon Wall the snap text goes directly to the scene, which controls its own layout.

## Rendering and cue ownership

- `main.rs` resolves live lyrics and timeline cues before selecting the sign. The newest active Neon cue owns the tubes. `TextState::neon` keeps it off the flat overlay through release. Fire, Wave, Glitch, Pulse and Chrome keep their SDF styles. Neon Wall clears both incoming and outgoing tubes and retains its existing whole-line and title handling.
- `Renderer::prepare_words` creates the layer on the first eligible cue. The stroke font covers Latin A–Z, digits and basic punctuation. Curly apostrophes and long dashes map to their ASCII forms. The app falls back to SDF for an entire unsupported cue or a layer setup failure. The snap flag exercises the tube renderer directly and warns about missing strokes.
- `native3d/neon_text.rs` uses the native pass with a private camera, depth buffer, HDR target and bloom chain. It builds one reusable tube mesh per glyph from Neon Wall’s `neon_font` strokes. Mode 4 in `lit.wgsl` lights the glass along its length. The layer renders after the scene and skips GPU work when idle. `text.wgsl::fs_neon` combines the hot core and coloured halo in each present pass, including the stream output. Scene feedback, echo and distortion never sample the lettering. The master fader applies to the composite.
- A 30° camera frames caps at about 12% of frame height. Scale also respects 86% width and 62% block height. Edge anchors move inward only as far as necessary to preserve a 5.5% vertical margin around the glass. The calculation reserves room for descenders, perspective, tilt, bob and kick motion. Recomputing from aspect keeps the block in frame on resize.
- Line colours interpolate between palette positions 0.15 and 0.60. Strokes fill in 250 ms, staggered 35 ms per letter and 120 ms per line. Photosensitive mode suppresses strike flicker. Eased kicks raise emission and lift letters in a travelling wave. Tilt and bob take 32 and 16 beats. One outgoing sign fades over 150 ms on replacement or 400 ms on release.

## Verification

The layout test projects tube vertices at full kick over 32 sway phases for both edges at 16:9 and 9:16. It checks horizontal fit, vertical margins and that the block stays on the requested side. Other tests cover style selection, unsupported glyphs, repositioning and release timing.

Inspected headless renders of the strike, three-line landscape and portrait placements, automatic wrapping, Neon Wall and centred words over kaleidoscope FX. Real-track checks used the sunset palette over Clouds, Fluid and Laser Show at 9, 20 and 31 seconds into the selected passage.

Paired 480-frame runs at 1920×1080 on an RTX 5070 Ti (Vulkan), synthetic groove, same three lines as above. Values are elapsed milliseconds per frame after warm-up, excluding first-use compilation.

| Scene | Without words | With words | Added |
| --- | ---: | ---: | ---: |
| `void` | 0.063 | 0.148 | 0.085 |
| `fluid_3d` | 0.202 | 0.274 | 0.072 |
| `warehouse_haze` | 0.734 | 0.803 | 0.069 |

Local release build and shader validation passed using cached Whisper libraries. All three new tests passed. Of the full suite, 362 passed, 3 were ignored and 7 socket tests failed under sandbox restrictions (remote, DDP and OSC). An unrestricted test run, live timeline and output capture checks, and M2 timing remain unverified.
