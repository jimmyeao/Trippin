# M2 performance

## Owner summary

**All five scenes met the 1.3 ms/frame target on the RTX 5070 Ti at 1080p.** Highlands made the largest gain, from 6.02 to 1.29 ms. It also has the least margin and is the first scene to check on the M2 Pro. The final automatic run passed the release build, shader validation and 379 tests, with three ignored.

### Frame times at 1920×1080

All times are ms/frame with `--snap-bench 120`. Before values come from the supplied master benchmarks. The final 5070 Ti column uses the automatic six-scene run.

| Scene | 5070 Ti before | 5070 Ti final | Time saved | M2 Pro before | M2 Pro estimate |
|---|---:|---:|---:|---:|---:|
| `highlands` | 6.02 | **1.29** | 79% | 61.96 | ~13.3 |
| `fireworks` | 2.17 | **0.81** | 63% | 25.13 | ~9.4 |
| `block_tunnel` | 1.91 | **0.96** | 50% | 21.65 | ~10.9 |
| `christmas` | 1.60 | **0.82** | 49% | 18.74 | ~9.6 |
| `wire_terrain` | 1.78 | **0.80** | 55% | 18.69 | ~8.4 |

**M2 Pro confirmation is outstanding.** The estimates apply each scene’s measured 5070 Ti speedup to its original M2 Pro time. All five would fit the 16.6 ms budget if those gains transfer. Metal can handle branching, register use and fixed loops differently, so these estimates cannot establish 60 fps on the Mac. The remaining check is to repeat the original release benchmark there with `trippin --snap all --snap-size 1920x1080 --snap-bench 120`. Check Highlands first, then Block Tunnel.

### What changed

- **Highlands** previously evaluated up to 16 noise samples at every march position. Bounds from the valley walls, bass-driven ridge height and partial noise sums now skip empty space. Two full-detail samples estimate the surface crossing on the original depth grid. Lighting normals average the two finest octaves of the scree and valley floor. The skyline test, camera path and broad ridges retain full detail.
- **Fireworks** skips burst calculations behind buildings and opaque water. Groups of eight sparks share shell calculations, with all 64 sparks per burst retained. Kick-driven size, high-band crackle, trails and reflections stay intact.
- **Block Tunnel** shares axes and hash seeds across nine neighbouring boxes and takes one square root for the closest box. Normal probes retain signed distances. The same tiles, glowing edges, tunnel path and audio-driven lighting remain.
- **Christmas** uses eleven fixed groups of ten bulbs so the compiler can calculate constant values ahead of time. Fixed spectrum reads preserve the interpolation between each bulb’s two bands. The garland, star, snow and beat wave are unchanged.
- **Wire Terrain** skips the entire terrain march when a ray cannot reach even the highest possible crest. Rays that could hit the ground retain the original steps, grid, bass contour and camera turns.

The Metal audit found no run-time array indexing left on the five scene paths, including the shared helpers they call. Christmas selects fixed spectrum lanes and Fireworks reads constant bins directly. Shared shaders and the Neon Coaster control were left untouched.

### Round 3 verification

Round 1 brought four scenes under budget. Only Highlands changed in round 2, dropping from 1.81 to 1.29 ms in the automatic runs. Round 3 required no shader changes.

Compared all six rows at 9, 20 and 31 seconds on the same track with the sunset palette. The 480×270 review frames and the 960×540 pre-run captures showed no visible regression in the five edited scenes. Only Highlands differed between the two automatic sheets.

- **Highlands** kept the ridge silhouettes, sun and mist. The slightly filtered lighting changed RGB values by an average of 0.16–0.21 levels out of 255 per frame against the pre-run captures.
- **Fireworks and Christmas** differed by at most one RGB level. **Block Tunnel** had 11 pixels across the three frames with a difference above five levels in any channel.
- **Wire Terrain and Neon Coaster** matched the pre-run captures pixel for pixel. The older review PNGs show a previous Neon Coaster city layout. The unchanged control measured 0.98 ms in the final run.

All five edited scenes retained their audio mappings. Motion, beat ratio and kick correlation matched the original real-track measurements to the reported precision. The only change in loudness correlation was Highlands, from 0.06 to 0.07.
