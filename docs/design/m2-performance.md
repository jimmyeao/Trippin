# M2 performance

**Latest local result** — all five scenes met the 1.3 ms target in the 1080p six-scene run. Highlands has the least headroom. M2 Pro timings after the changes remain unmeasured.

| Scene | M2 Pro before | 5070 Ti before | Round 1 automatic | Round 2 local |
|---|---:|---:|---:|---:|
| `highlands` | 61.96 | 6.02 | 1.81 | **1.24** |
| `fireworks` | 25.13 | 2.17 | 0.90 | **0.83** |
| `block_tunnel` | 21.65 | 1.91 | 1.00 | **0.95** |
| `christmas` | 18.74 | 1.60 | 0.84 | **0.82** |
| `wire_terrain` | 18.69 | 1.78 | 0.84 | **0.82** |
| `neon_coaster` (control) | — | — | 1.02 | 0.96 |

Times in ms/frame. Only Highlands changed in round 2. Differences elsewhere show run-to-run variation.

## Round 1

Four scenes are below 1.3 ms/frame on the RTX 5070 Ti. **Highlands is at 1.67 ms** with its original ridge silhouettes, lighting and fog. I kept the full terrain detail under the agreed ~2 ms exception. The M2 Pro still needs a repeat run to establish which scenes meet 16.6 ms there.

All times are ms/frame at 1920×1080 with `--snap-bench 120`. The first two columns of timings are the supplied master results. The last two are local Vulkan runs on the same six-scene list before and after the edits.

| Scene | M2 Pro before | 5070 Ti before | Local before | Local after |
|---|---:|---:|---:|---:|
| `highlands` | 61.96 | 6.02 | 6.22 | **1.67** |
| `fireworks` | 25.13 | 2.17 | 2.16 | **0.81** |
| `block_tunnel` | 21.65 | 1.91 | 1.93 | **0.94** |
| `christmas` | 18.74 | 1.60 | 1.59 | **0.78** |
| `wire_terrain` | 18.69 | 1.78 | 1.86 | **0.86** |
| `neon_coaster` (unchanged control) | — | — | 1.03 | 0.98 |

### Where the time went

- **Highlands** evaluated 16 noise samples at each of up to 56 march positions. The valley wall and bass-dependent maximum ridge height now rule out empty space first. Partial octave sums bound the remaining height from above and below. Only uncertain samples need the rest. The flat corridor skips mountain noise and adjacent noise corners share a row hash. The original step sequence, five-octave fields, five bisections and normal samples stay intact. Substituting a different noise volume would change the route's skyline.
- **Fireworks** evaluated 64 sparks per active shell even behind both skylines and underwater. Opaque pixels skip the sky while the shoreline blend, reflections and trails still run. Fixed groups of eight share shell parameters and sum light before applying colour. Burst timing, kick size, crackle and window shimmer use the same signals.
- **Block Tunnel** searched nine boxes per step and repeated that search six times for the normal. Three rows now share each column's axes, and each row shares its hash seed across columns. Comparing squared distances needs just one box square root per search. Normal probes retain signed distances. The original hit lookup still supplies the tile ID, edge coordinates and depth. Travel, step-count shading and both colour modes stay in place.
- **Christmas** recomputed bulb hashes and interpolated a variable spectrum band inside a 110-iteration loop. Eleven fixed strands of ten let the compiler fold the bulb constants. Fixed spectrum reads and vector selects preserve each bulb's two-bin interpolation. The 60-light garland, star, snow and beat wave are unchanged.
- **Wire Terrain** marched the five-octave terrain even on clear sky rays. At maximum ridge height the distance minus the hit tolerance is linear along the ray. It starts positive, so a positive value at the far plane rules out the entire march. Possible hits keep the original steps, grid, bass contour and camera turns.

### Metal and image checks

The five shaders and the shared helpers they call have no run-time array indexing on these paths. The general spectrum and waveform helpers in `common.wgsl` index uniform arrays. Christmas now selects constant lanes and Fireworks reads the fixed bins for 0.5 and 0.85 directly. No shared shader or Neon Coaster code changed.

Compared sunset renders at 9, 20 and 31 seconds from the same track offset against both the 480×270 review PNGs and fresh 960×540 pre-edit captures. No visible changes in the five scenes. Across the 15 review frames, only three pixels differed by more than five levels in any RGB channel. At 960×540, Wire Terrain and the Neon Coaster control matched exactly. Highlands, Christmas and Fireworks differed by at most one level. Block Tunnel had 11 pixels over five levels across its three frames, consistent with small rounding changes at grazing edges. The older review images of Neon Coaster predate its city changes, so the fresh captures are the control.

The 12-second real-track run at 320×180 matched all four published reactivity measures for every edited scene to the precision in the review TSV. The automatic run confirmed the release build, all shaders and 379 tests passed, with three ignored.

## Round 2

The 18 automatic PNGs matched the local round 1 renders pixel for pixel. Rechecking against the review frames showed no visible regression in any edited scene.

**Highlands** measured 1.81 ms/frame on the automatic run. It was the only scene above 1.3. Two changes target the shading cost after a hit.

- Keep the march, full-detail hit test and camera height. Sample the midpoint and the relevant quarter of the crossing interval at full detail. Use their slope to estimate the crossing, constrained to that half of the interval and rounded up on the original 32-step depth grid. A flat or reversed slope falls back to the centre of the outer quarter.
- For the four lighting normal probes, retain all five broad octaves and the bass-driven ridge term. Use the mean of the last two octaves for the fine scree and valley floor fields. This slightly filters surface shading while preserving the silhouette, material colours, mist and audio inputs.

Highlands took **1.29 ms alone and 1.24 ms in the six-scene run**. At 9, 20 and 31 seconds the ridges, snow, sky and valley haze still matched by eye. Mean absolute RGB differences from the 960×540 pre-edit frames were 0.20, 0.16 and 0.21 levels out of 255. The 480×270 review checks were within the same range. Motion remained 0.0063, beat 1.04× and kick correlation 0.04. Loudness correlation moved from 0.06 to 0.07.

Local release build and shader validation passed. 372 tests passed, three were ignored and the seven socket tests blocked by the sandbox were left to the automatic run.
