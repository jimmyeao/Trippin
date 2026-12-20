# Native neon text

**Round 4 · Ready for owner review.** Leave **Unity engine link** off. Trippin now draws Neon timeline cues, sung lines and live lyrics in wgpu over 2D scenes, native 3D scenes and video. The same layer serves the app, stream output and headless snaps. Unity and its optional link remain installed where present. Text needs neither.

The release build and shader validation passed. The full automatic suite passed **373 tests** with 3 ignored. The three-line overlay added **about 0.12 ms/frame** on Void in two long 1080p runs, below the 0.3 ms target.

## What to check first in the app

1. **Readability.** With Unity off and the sunset palette selected, play a bottom Neon cue over `spectrum_3d`, then `video_club_lasers` or `clouds`. Try “There goes my mind, there goes my armor and my heart”. Look for a white centre with magenta, rose and amber around it. Check the first line against the tall bars and the last line against the bottom edge.
2. **Motion and replacement.** Switch to `void` to isolate the sign. Watch the tubes fill, the kick lift travel across the letters and the block slowly tilt. Replace a line mid-entrance, then let the next one expire. The old letters should fade without lighting further. With **Photosensitive-safe** on, the fill should continue without the initial flicker.
3. **Cue ownership.** Cut to `neon_wall_3d` during a lyric. Only the wall should spell it. Cut away and check that the old words stay gone. Try a Wave or Chrome cue and confirm it keeps its usual style.
4. **Live and stream.** Outside a timeline show, set **Lyrics** to **Every line** on a track with synced lyrics. Compare top and bottom placements using timeline cues in a portrait window with 16:9 output active. Look for stable proportions on the captured stream, including when its frame rate differs from the preview.

## Compared with Unity v24

The reference is [NeonTextLayer.cs](../../unity/TrippinStage/Assets/Trippin/Scripts/NeonTextLayer.cs). This comparison uses its source and the native renders. There was no side-by-side Unity capture.

| Feature | Native result |
| --- | --- |
| Tubes | The same Neon Wall stroke alphabet, bent into real meshes with rounded ends. A separate white core keeps the glass bright while the palette colours feed the halo. The composite gently dims the scene under the glow to keep bright footage from washing out the words. |
| Timing and colour | Each tube fills in 250 ms with a brief flicker. Starts stagger by 35 ms per letter and 120 ms per line. Line colours span palette positions 0.15 to 0.60. |
| Music | Eased kicks strengthen the glow and lift the letters in a travelling wave. The sign bobs over 16 beats and tilts up to 1.2° over 32 beats. |
| Placement | Caps aim for 12% of frame height. The block fits within 86% width and 62% height. Unity’s fixed anchors could clip three lines. Native placement moves the requested edge anchor inward just enough for a 5.5% vertical margin, including tilt, kick motion and descenders. Three lines no longer force middle placement. |
| Fade | A replacement fades the old sign in 150 ms. A release takes 400 ms. Native keeps one outgoing sign, freezes its stroke progress and emission before fading, and places it behind its replacement without shifting its projected position. |

## Final checks and cost

The ten-scene sheet covers 9, 20 and 31 seconds of the same trance passage. All 30 frames kept all three lines visible. Spectrum’s bars and Neon Hall’s trim were the toughest overlaps. The white cores stayed legible there and over Fluid and Club Lasers, with distinct coloured halos on Void. Additional renders checked the full lyric at the bottom in 9:16 and a three-line sign at the top over the bright sky in Clouds. Round 4 required no renderer changes.

**Added cost at 1920×1080**, RTX 5070 Ti, Vulkan, sunset palette and synthetic groove. Each pair uses the same scene with and without the full three-line lyric after warm-up. The values below are elapsed ms/frame. The shorter runs show how much the difference between separate runs varies.

| Scene | Round 3, 480 frames | Round 4, median of three 720-frame pairs | Round 4 range |
| --- | ---: | ---: | ---: |
| `spectrum_3d` | 0.063 | 0.079 | −0.015 to 0.153 |
| `fluid_3d` | 0.079 | 0.116 | 0.103 to 0.209 |
| `void` | 0.116 | 0.174 | 0.122 to 0.263 |

The negative sample reflects timing noise. On Void, two 3,600-frame pairs in opposite order gave **0.067 → 0.186** and **0.065 → 0.179** ms/frame, increases of **0.119** and **0.114**. These measurements exclude first-use compilation. The automatic benchmark times the entire scene with two lines. Its 7.15 ms for Club Lasers includes video decoding and uploads.

The automatic reactivity run omits the words, so Void scores zero. Repeating it with the full lyric on Void for 12 seconds at 320×180 on the real track gave **kick r 0.61** and **beat ×1.97**.

## Limits and remaining checks

- Live timeline playback, live lyric sync, captured stream output, first-cue latency and M2 performance still need hands-on verification. Automated tests cover both edge placements at full kick across 32 sway phases in 16:9 and 9:16, plus mixed window and stream sizes, style selection, wrapping, interrupted strikes and replacement depth.
- The newest active Neon cue owns the tubes. The app uses the flat text renderer for an entire cue if the stroke font cannot spell it or layer setup fails. The tube alphabet covers A–Z, digits and basic punctuation. Fire, Wave, Glitch, Pulse and Chrome retain their flat styles.
- The window and stream share a render fitted to the narrower aspect at the taller pixel height. A long line can look smaller on a wide stream with a portrait preview. The wider output centres the sign without stretching it.

## Implementation and reproduction

`src/native3d/neon_text.rs` reuses `neon_font.rs`, the native pass and mode 4 in `lit.wgsl`. Each glyph mesh is built once. Private depth, HDR and bloom targets isolate the sign from scene feedback and effects. The tube target clears alpha to one and stores the inverted white core there. `shaders/text.wgsl::fs_neon` combines it with the coloured glow during each present pass. Small previews up to 960×540 in either orientation use four samples per pixel. Idle signs skip GPU work.

`--snap-words` uses `text::wrap_lines`. A pipe forces a break and extra lines join the third. `--snap-words-pos` accepts −1 for top, 0 for middle (default) and 1 for bottom. Snaps warn about unsupported characters and draw available strokes. Neon Wall receives the text directly.

```powershell
./target/release/trippin.exe --snap void,spectrum_3d,fluid_3d --palette sunset --snap-size 1920x1080 --snap-at 3 --snap-words "THERE GOES MY MIND, THERE GOES MY ARMOR AND MY HEART" --snap-words-pos 1
./target/release/trippin.exe --snap clouds,laser_show,neon_wall_3d --palette sunset --snap-size 540x960 --snap-at 0.3,2 --snap-words "IN THIS|WHITE WAVE|OF SILENCE" --snap-words-pos -1
```
