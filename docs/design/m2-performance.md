# M2 performance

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

The 12-second real-track run at 320×180 matched all four published reactivity measures for every edited scene to the precision in the review TSV. The release build and shader validation passed locally. The sandbox blocked seven socket tests. The other 372 passed, with three ignored. Full-suite confirmation is pending the automatic run.
