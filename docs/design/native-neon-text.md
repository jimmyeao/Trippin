# Native neon text

**Round 3** — The app and headless renderer share a wgpu tube layer. Unity can stay off. The engine and its optional link are still available.

## Round 3 review

All three lines stayed inside the frame in all 30 supplied frames. The white centre and magenta, rose and amber halos held up on Void. Spectrum’s bars and the frames in Neon Hall still competed with the first line. The composite now absorbs more of the background just around the strokes. The same synthetic frame on Void was byte-identical before and after. I also checked the revised sign on Clouds and rerendered Spectrum, Neon Hall, Fluid, Pressure Lock, Club Lasers and Void with the supplied track and timing.

Two handoff details differ from `NeonTextLayer.cs`. The engine continues the strike and flicker while fading. An interrupted native sign now holds its last stroke lengths and fades from each letter’s last colour and intensity. A kick cannot light more of the outgoing word. The outgoing tubes move one diameter behind the new glass, scaled about the camera so their screen positions stay fixed. This prevents intersecting letters from cutting through their replacements in the depth pass. Entrance timing and the 150/400 ms fades are unchanged.

The window and stream now share one render at the narrower aspect and the taller pixel height. The wider display centres the sign at full viewport height. A portrait window can therefore make a long line smaller on the 16:9 stream. Its letters keep their proportions and the same vertical anchor. The stream’s configured size participates even on frames it skips.

The automatic round 2 build and shader checks passed, with 370 tests passed and 3 ignored. Its benchmark used two lines. The paired timings below use the complete three-line lyric.

### Round 3 verification

Paired 480-frame runs on the RTX 5070 Ti at 1920×1080, synthetic groove and sunset palette, in ms/frame. All three differences are below the 0.3 ms overlay budget.

| Scene | Without words | With words | Added |
| --- | ---: | ---: | ---: |
| `spectrum_3d` | 0.380 | 0.443 | 0.063 |
| `fluid_3d` | 0.200 | 0.279 | 0.079 |
| `void` | 0.059 | 0.175 | 0.116 |

Inspected the final 1080p Spectrum render and 540×960 top placement on Laser Show and Void. Neon Wall showed just its own sign. The release build and shader validation passed locally with cached Whisper libraries. 366 tests passed including all seven neon tests, 3 were ignored and 7 socket tests were filtered out for the sandbox. The new tests check interrupted strikes, projected geometry and depth on replacement, and mixed window and stream sizes. Live timeline playback, stream capture and M2 timing still need hardware checks.

## Round 2 review

The original three-line block fit all ten scenes. Spectrum’s vertical bars and highlights in Fluid and Club Lasers sometimes merged with the white strokes. The revised composite dims the background smoothly where the letters glow. It leaves the rest of the picture alone. Check `spectrum_3d` and `fluid_3d` at 9 seconds, `video_club_lasers` at 20 seconds and `void` for the isolated sign.

The tubes now have rounded ends, including a cap over the join in O, Q and 0. The private pass opts into a mode 4 variant with `p.w = 1`. RGB carries coloured gas into bloom and inverted alpha carries the white centre from the curved surface into `fs_neon`. The width of the white centre stays stable on kicks. Keep the private target’s clear alpha at one. Other lit scenes keep their existing mode 4 shading. At 960×540 or smaller in either orientation, the layer renders at twice the dimensions and resolves four samples per pixel. Full HD stays at native resolution.

Rendered the ten review scenes again at 9, 20 and 31 seconds with the same track, sunset palette and bottom lyric. Also inspected the strike and full lyric at 540×960, and tube joins at 1920×1080. A new regression test checks all letters, line delays and palette positions for the review lyric.

### Round 2 measurements

Three paired 720-frame runs at 1920×1080 on the RTX 5070 Ti, synthetic groove, with and without the full three-line review lyric. The table shows the median and range of the paired differences in ms/frame. Timing starts after warm-up. An earlier Spectrum pair taken while another track job was running spiked to +0.403 ms, so these repeats ran in isolation.

| Scene | Median added | Range |
| --- | ---: | ---: |
| `void` | 0.086 | 0.080–0.108 |
| `fluid_3d` | 0.080 | 0.075–0.083 |
| `spectrum_3d` | 0.065 | 0.056–0.074 |

Club Lasers includes CPU clip decoding and uploads. Across three 360-frame pairs it took 6.98–7.24 ms without words and 7.21–7.81 ms with them. The differences ranged from −0.029 to +0.656 ms. This timing is too variable to isolate the layer’s GPU cost.

The automatic reactivity command omitted `--snap-words`, so its zero on Void measures the empty scene. With the lyric enabled on Void, a 12-second check on the same track at 320×180 measured motion 0.0017, beat ×1.97 and kick r 0.61 before the final end-cap polish. The kick mapping stayed unchanged.

The round 2 local release build and shader validation passed with cached Whisper libraries. 363 tests passed including all four neon tests, 3 were ignored and 7 local socket tests were excluded due to sandbox restrictions.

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

## Round 1 verification

The layout test projects tube vertices at full kick over 32 sway phases for both edges at 16:9 and 9:16. It checks horizontal fit, vertical margins and that the block stays on the requested side. Other tests cover style selection, unsupported glyphs, repositioning and release timing.

Inspected headless renders of the strike, three-line landscape and portrait placements, automatic wrapping, Neon Wall and centred words over kaleidoscope FX. Real-track checks used the sunset palette over Clouds, Fluid and Laser Show at 9, 20 and 31 seconds into the selected passage.

Paired 480-frame runs at 1920×1080 on an RTX 5070 Ti (Vulkan), synthetic groove, same three lines as above. Values are elapsed milliseconds per frame after warm-up, excluding first-use compilation.

| Scene | Without words | With words | Added |
| --- | ---: | ---: | ---: |
| `void` | 0.063 | 0.148 | 0.085 |
| `fluid_3d` | 0.202 | 0.274 | 0.072 |
| `warehouse_haze` | 0.734 | 0.803 | 0.069 |

The automatic round 1 check passed the build, shader validation and 369 tests with 3 ignored.
