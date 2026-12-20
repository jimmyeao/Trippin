# Quality scenes

## Summary

**Ten new scenes, five native 3D and five procedural.** All ten stayed between 0.16 and 0.37 ms/frame at 1080p on the RTX 5070 Ti. Kick correlation ranged from 0.48 to 0.67 on the test track. Laser Tunnel is the comparison row and predates this run.

### What to play first

1. **Black Current** is my pick for material quality. Start in a breakdown and watch the gold seam bend through the large drop as the drums return. The broad folds still read on a phone.
2. **Lyra Cascade** makes the best use of depth. On a vocal build, follow a single row of glass tips as it comes into focus and the kick lifts the whole fringe.
3. **Inner Weather** has the clearest beat response at a glance. On a steady kick, the pupil changes size while the reflection drifts independently.

For a stage look, try **Cinder Vault** for at least 16 bars to see all four beam formations. For a vertical stream, try **Roche Choir** and **Vesper Quill** first. Both reframe the subject for portrait.

| Scene ID | What you see | What the music moves | ms/frame | Kick r |
| --- | --- | --- | ---: | ---: |
| `black_current` | Glassy drops magnifying marbled ink and gold | Kick stretches the lens and tightens the eddies. Bass and mids carry the grain and folds. | 0.24 | 0.59 |
| `cathode_orchard` | Glowing coils in vintage glass valves | Each band heats a different length of wire. Kick lifts the hot ends together. | 0.21 | 0.59 |
| `cinder_vault_3d` | Suspended stone terraces over a mirrored stage | Kick opens the fan and sweeps light over fixed piers. Spectrum sets strip lengths. | 0.31 | 0.48 |
| `ember_meridian` | Solar filaments above a granular horizon | Kick stretches the arches, bass spreads their feet and the spectrum shapes the jets. | 0.29 | 0.62 |
| `escapement_3d` | A brass watch movement with ruby bearings | Kick winds the spring. Bass drives the gears and the spectrum extends the bezel marks. | 0.20 | 0.48 |
| `inner_weather` | A blue and amber iris under a curved reflection | Kick and bass dilate the pupil. Spectrum gathers the fibres as the gaze shifts. | 0.18 | 0.67 |
| `lyra_cascade_3d` | A suspended wave of glass beads | Spectrum sets the hanging lengths. Kick lifts and swings the tips as focus moves through them. | 0.37 | 0.67 |
| `pelagic_lace_3d` | A luminous core inside a porous mineral shell | Kick expands the core faster than the shell. Spectrum extends the swaying spines. | 0.19 | 0.62 |
| `roche_choir` | A banded gas giant, ice rings and a moon | Kick sends waves through the rings and shears the clouds. Bass drives the moon and weather. | 0.18 | 0.59 |
| `vesper_quill_3d` | An iridescent feather turning in a breeze | Kick bows the shaft and rolls the vanes. Spectrum lifts individual groups of barbs. | 0.16 | 0.64 |

Figures use the round 5 automatic report for unchanged scenes and the round 6 local measurements for the three refinements below. The 1080p budget is 1.3 ms/frame. Kick r measures how closely frame changes follow the kick on one passage. All ten have catalogue entries, tags and hand-set Auto energy.

**Still to check** are owner playback, M2 frame times and the final unrestricted test run. In a compressed stream, pay particular attention to Lyra’s fibres, the iris texture and the tips of Pelagic Lace. Those details are smaller than the motion carrying the beat.

## Round 1

Start with **Black Current** on a melodic passage that brings the kick back in. Look through the largest drop as the gold vein passes underneath. Then try **Escapement** on a steady four-on-the-floor section. The pink coil should tighten against the much slower brass train.

| Scene | Status | 1080p ms/frame | Kick r | Beat × | Auto energy |
| --- | --- | ---: | ---: | ---: | ---: |
| `black_current` | Built, rendered, awaiting owner review | 0.21 | 0.57 | 1.47 | 0.48 |
| `escapement_3d` | Built, rendered, awaiting owner review | 0.20 | 0.47 | 1.13 | 0.69 |

Local release measurements on the RTX 5070 Ti with Vulkan and Sunset. Timing uses 480 frames per scene at 1920×1080. Reactivity uses a separate 14-second 320×180 run of the *Silence* remix by Niels van Gogh and Thomas Gold, starting the track feed at 90 seconds. Kick r measures the correlation of frame-to-frame luminance changes with bass hits. The automatic run may sample a different passage. Both scenes are below the 0.8 ms heavy threshold. Auto energy is hand-set as in the [overnight run](new-scenes-from-research.md).

### Black Current

**Reference.** Chromosoom’s [AnalogueLiquids](https://resolume.com/footage/AnalogueLiquids) for Resolume uses tangible oils and ink. The detail worth carrying over is the difference in scale between a drop rolling across the frame and the tiny suspended particles inside its reflection. The separate band clocks and hits in the [Synesthesia research](competitor-research.md#synesthesia) suggested how to keep that motion alive between kicks.

**Design.** An original procedural macro shot in `shaders/scenes/black_current.wgsl`. Two opposing eddies fold a ribbon of palette pigment, champagne foil and fine flecks into blue-black ink. Each convex lens magnifies that same flow. Fresnel edges, a GGX highlight, reflected strip lights and a warm crescent describe its curvature. The soft shadows accumulate independently so the nearest tiny bead cannot cut a polygon out of the large drop’s shadow.

**Music.** Eased kick and bass shear the pigment, tighten the eddies and stretch the largest lens along one axis while compressing the other. The whole-mix clock carries the lenses. The bass and mid clocks separately move the grain and the folds. Watch for shimmer in the fine gold dust after stream compression.

### Escapement

**Reference.** Ghosteam’s [BeatMachines](https://resolume.com/footage/BeatMachines) for Resolume pairs precise rhythmic machinery with a restrained colour scheme. The [Resolume research](competitor-research.md#resolume-avenue-arena-and-wire) suggested separating the continuous gear drive from the transient response of the balance.

**Design.** A native 3D watch movement in `src/native3d/escapement.rs` and `shaders/native3d/escapement.wgsl`. A forked brass balance sits above a nine-turn spring and three bevelled gears. Ruby bearings, cut screw slots, circular brushing and strip reflections catch the light at different angles. The backplate receives soft wheel and spoke shadows from the same shaft positions and angles used for the meshes. The camera starts on its own path and favours the nearer bearing at the ends of the orbit.

**Music.** Eased kick winds the balance and pulls the coils inward. Fast bass adds travel, and the eased spectrum sets the length of 96 bezel marks. The smooth bass clock drives the orbit and the 48-tooth wheel. Both 32-tooth wheels turn in the opposite direction at 1.5× speed. A slower mid-band swing changes the balance’s resting angle and the strip reflection. In portrait, the central bezel stays in frame and the outer gears extend beyond the sides by design.

**Checks.** Rust tests cover tooth spacing and phase, mesh winding, and camera clearance at 128 points in the orbit for 16:9 and 9:16. Both scenes have tags, catalogue descriptions and energy entries. Both suppress only the default radial colour split so the fine edges stay intact with explicit lens settings still available. Owner playback and M2 timing remain open.

## Round 2

Try **Lyra Cascade** first on a vocal build. Look along the brightest row as the focus passes through it. For **Ember Meridian**, watch the separation between the two tallest loops just as the kick returns.

| Scene | Status | 1080p ms/frame | Kick r | Beat × | Auto energy |
| --- | --- | ---: | ---: | ---: | ---: |
| `lyra_cascade_3d` | New, rendered and measured | 0.37 | 0.65 | 1.22 | 0.55 |
| `ember_meridian` | New, rendered and measured | 0.28 | 0.61 | 1.21 | 0.71 |
| `black_current` | Refined refraction and highlights | 0.23 | 0.57 | 1.47 | 0.48 |
| `escapement_3d` | Refined bearings, rim and contact shadows | 0.20 | 0.46 | 1.13 | 0.69 |

### Lyra Cascade

Laak’s [LightLines](https://www.resolume.com/footage/lightlines) suggested using the overlap of coloured lines to describe space. Here a suspended chandelier carries 2,304 glass drops in twelve rows. Near and distant beads spread into soft discs while the in-focus row resolves into individual rims, glints and caustics. Thin reflections are filtered at screen resolution. The same native 3D curve positions each fibre and its tip.

The eased spectrum sets payout along the rail. Kick lifts and swings the fringe while bass bends its profile. Independent bass and mid clocks carry the wave, shift the focal plane and move the camera on its own arc. The rail stays fixed. The tips ease into the ends of their travel to leave room below the lowest row.

### Ember Meridian

FixPix’s [Planets](https://resolume.com/footage/Planets) suggested bringing a stellar surface close enough to see its texture. This procedural scene projects convection cells onto a rotating sphere. Above its curved horizon, multiple layers of fine strands follow arched magnetic fields. White-hot knots separate from the cooler red gas. The two outer loops have independent heights, inclinations and flow directions.

Kick stretches the main arch and bass spreads its footpoints. Spectrum bins set the height of the small jets along the horizon. The whole-mix clock steers the view, the bass clock advects plasma along the loops and the mid clock evolves the surface grain.

### Returning scenes and checks

- **Black Current** now shows an inverted return of the gold seam inside each lens. The reflected strip varies with the bead’s position and the smallest flecks soften where the flow compresses.
- **Escapement** now reveals the spindle beneath the ruby, catches light on its far facets and seats the screws in machined recesses. The front bezel casts a shadow over the rear teeth.
- **Build repair.** The automatic run stopped before rendering because CMake cached a deleted Vulkan SDK. The vendored Windows Whisper build refreshes the Vulkan discovery entries on configure. A separate stale-cache reproduction found the current SDK after the change. Local release compilation used Ninja and an installed libclang. Shader validation passed. Seven loopback socket tests still need the unrestricted runner.
- **Review basis.** Local Sunset renders at 9, 20 and 31 seconds on the same track and offset as round 1. Timings use 360 frames at 1080p on the 5070 Ti. Reactivity uses 14 seconds at 320×180. Auto energy is hand-set. No scene needed the heavy flag. Check the fine strands and solar grain after stream compression. Owner playback and M2 measurements remain open.

## Round 3

Start with **Inner Weather** as the kick returns. Watch the blue and amber fibres compress around the pupil while the window reflection moves independently. Try **Vesper Quill** in a breakdown, then bring in the bass to see the shaft bow and the highlights travel across both sides.

| Scene | Status | 1080p ms/frame | Kick r | Beat × | Auto energy |
| --- | --- | ---: | ---: | ---: | ---: |
| `inner_weather` | New, rendered and measured | 0.16 | 0.67 | 1.42 | 0.61 |
| `vesper_quill_3d` | New, rendered and measured | 0.16 | 0.64 | 1.21 | 0.39 |
| `black_current` | Refined the glass contact line | 0.24 | 0.57 | 1.47 | 0.48 |
| `ember_meridian` | Filtered fine surface detail at the horizon | 0.28 | 0.63 | 1.22 | 0.71 |
| `escapement_3d` | Relit outer teeth and textured the backplate | 0.20 | 0.44 | 1.12 | 0.69 |
| `lyra_cascade_3d` | Separated the two glass highlights | 0.36 | 0.66 | 1.22 | 0.55 |

### Inner Weather

STVinMotion’s [OrnaMental](https://resolume.com/footage/OrnaMental) in Resolume’s Eye category suggested a single hypnotic centre. The original procedural macro in `shaders/scenes/inner_weather.wgsl` builds radial bundles, branching fibres, dark pits, amber flecks and contraction furrows. The pigment stays attached to the tissue under a glossy cornea with a split softbox reflection, Fresnel rim and GGX glint.

Eased kick and bass dilate the pupil. The spectrum bunches fibres locally, with much less displacement at the edge of the pupil to keep it round. The whole-mix and mid clocks steer the gaze on separate axes. The corneal reflection has a shorter excursion, giving the two layers parallax.

### Vesper Quill

The sheen across the folds of RAW Designs’ [DeepSilk](https://resolume.com/footage/DeepSilk) suggested a material whose colour changes with the angle of the fibres. A native 3D feather in `src/native3d/vesper_quill.rs` and `shaders/native3d/vesper_quill.wgsl` carries 720 curved strips along a shared shaft. Tangent highlights cross the barbs as they twist. Neighbouring roots join to prevent dotted gaps at phone size, while groups of tips separate in the wind.

Kick bends the shaft and rolls the vanes. Eased bass adds spread and the spectrum adjusts the length and lift along each side. Separate smooth clocks drive the camera arc, twist and travelling breeze. The feather turns upright in portrait. A Rust test checks that the kick leaves the camera and strip counts alone.

### Returning scenes and checks

- **Black Current** keeps the warm focal arc inside each lens so a smaller neighbour cannot cut it short. Tiny drops lose the hard white strip before it aliases.
- **Ember Meridian** rolls off small cells as they compress towards the limb. Darker patches break up the convection under the arcs.
- **Escapement** catches a grazing light on the outer wheels. Staggered circular polishing marks pick up cool fill behind their shadows.
- **Lyra Cascade** separates the lower caustic from the upper glint and softens the aperture rings outside the focal plane.
- **Laser Tunnel** is the runner’s comparison row. Its smoke leaves a deliberate dark centre around a visible source. It stays unchanged at 0.26 ms and kick r 0.35 in the supplied report.

Local Sunset checks used the same track and offset as round 1, with frames at 9, 20 and 31 seconds, 12 seconds of reactivity at 320×180 and separate 360-frame timings at 1080p on the 5070 Ti. Both new scenes also got portrait and first-frame checks. Energy is hand-set. None requires the heavy flag. All names are original. Release build and shader validation passed. The sandbox passed 370 tests with three ignored. Seven loopback tests need the unrestricted runner. Check the fine iris fibres and feather edges under stream compression. M2 performance remains unmeasured.

## Round 4

Start with **Cinder Vault** over a drop. Follow a single bronze lip while the light travels down the ceiling and the fan opens. The stone should stay still. Then try **Roche Choir** in portrait on a slower passage. Watch the dark gaps in the rings and their shadows on the cloud deck.

| Scene | Status | 1080p ms/frame | Kick r | Beat × | Auto energy |
| --- | --- | ---: | ---: | ---: | ---: |
| `cinder_vault_3d` | New native stage, rendered and measured | 0.31 | 0.56 | 1.10 | 0.74 |
| `roche_choir` | New procedural planet, rendered and measured | 0.18 | 0.58 | 1.29 | 0.46 |
| `inner_weather` | Filtered fine fibres and refined corneal reflection | 0.17 | 0.67 | 1.40 | 0.61 |
| `lyra_cascade_3d` | Anchored the rail and kept nearer glass in frame | 0.37 | 0.66 | 1.21 | 0.55 |
| `vesper_quill_3d` | Tapered the shaft and refined the sheen on barbs | 0.15 | 0.64 | 1.21 | 0.39 |

### Cinder Vault

[HeavyM’s Olga kit](https://www.heavym.net/olga/) suggested fitting projections precisely to rigid relief. In `src/native3d/cinder_vault.rs` and `shaders/native3d/cinder_vault.wgsl`, 21 bevelled basalt tiers hang over a six-step plinth. Grazing highlights pick out the bronze trim, stone pores and fluted piers. Two depths of haze separate the central lamp from the rear wall. The wall stops at the waterline to eliminate bands from overlapping mirror geometry found in the first render.

Kick sweeps the projected masks and opens the 25 shafts. Bass extends their reach. Eased spectrum bins set the lengths of lit strips and the falloff along the shafts. Four formations change every four bars with a one-beat blend. The mid/high clock moves the masks and dust while the whole-mix clock carries the camera on a shallow arc. A regression test compares quiet and full kick at 32 positions along the path, including beam clearance.

### Roche Choir

The planetary footage in FixPix’s [Planets](https://resolume.com/footage/Planets) suggested a wide shot where the shadow defines the scale. In `shaders/scenes/roche_choir.wgsl` a side-lit gas giant casts a shadow through ice and dust. The same ring density casts stripes back onto the clouds. Analytic sphere and plane intersections handle the crossing rings and the orbiting moon. A cool atmospheric rim separates the night side from the stars. Portrait framing banks the orbit and fits the entire globe.

Kick compresses the belts into travelling waves and shears the atmospheric jets. Eased spectrum bends individual ring bands. The whole-mix clock tilts the view and advances the waves. The bass clock rotates the weather systems and moves the moon at twice their base rate.

### Review and checks

The round 3 sheet had no broken frames or threshold misses. Inner Weather now softens subpixel fibres across the angular seam and has a second cool catchlight. Lyra Cascade keeps its sway in the suspended tips. Vesper Quill has a softer root and stable tangents at the tips. Black Current’s drop reflections, Ember Meridian’s filaments and Escapement’s smaller wheels held up at full size. Those scenes and the Laser Tunnel comparison row are unchanged. No names needed changing.

Local Sunset checks used the round 1 track and offset, frames at 9, 20 and 31 seconds, 12 seconds of reactivity at 320×180 and separate 360-frame timings on the RTX 5070 Ti. Both additions also passed visual checks at cut-in and in portrait. Energy is hand-set. Neither needs the heavy flag. Release build and shader validation passed. 371 tests passed and three were ignored. Seven loopback tests failed under sandbox socket restrictions and need the unrestricted runner. Owner playback, stream compression and M2 timings remain open.

## Round 5

Try **Pelagic Lace** first. Look through a rim near the silhouette as the core swells. Then watch **Cathode Orchard** through a bass return. The centre winding picks up the low end while the outer valves follow higher bands.

| Scene | Status | 1080p ms/frame | Kick r | Beat × | Auto energy |
| --- | --- | ---: | ---: | ---: | ---: |
| `pelagic_lace_3d` | New native mesh, rendered and measured | 0.19 | 0.63 | 1.20 | 0.49 |
| `cathode_orchard` | New procedural instrument, rendered and measured | 0.20 | 0.58 | 1.18 | 0.65 |
| `cinder_vault_3d` | Separated beam banks and extended the sweep | 0.29 | 0.48 | 1.16 | 0.74 |
| `roche_choir` | Filtered outer rings and softened occultation | 0.17 | 0.59 | 1.29 | 0.46 |

### Pelagic Lace

Catmac’s [Cytology](https://resolume.com/index.php/footage/Cytology) suggested the microscope view. One drifting organism fills the focal plane. In `src/native3d/pelagic_lace.rs` an icosahedron subdivided twice gives 162 pore centres. Each opening has a raised lip and a throat that returns to a continuous inner surface. A mesh test checks the pore count and winding. The native shader layers mineral grain, grazing reflections and coloured light from a separate moving membrane against defocused particles and underwater shafts.

Eased kick expands the inner membrane faster than the casing. Bass changes the outer radius. The spectrum controls the length of 42 spines and the relief of the core. The mix clock turns the shell, the mid/high clock carries a travelling contraction and the bass clock bends the tips. Early renders exposed gaps inside the shell and spines that broke into dots. The inner surface and thicker stems address both.

### Cathode Orchard

Ghosteam’s [NeonRoom](https://resolume.com/footage/neonroom) suggested a restrained set of practical lights with reflections that explain the fixture. In `shaders/scenes/cathode_orchard.wgsl` the light comes from helical wire inside glass valves. The curved jacket magnifies the winding, with nickel supports, mica discs, threaded sockets and a dark reflecting base. Five valves fit in landscape and three in portrait. A continuous floor gradient removes seams between the reflections.

Each winding has a hot length set by three nearby eased spectrum samples. Kick and bass lift the contact front up the wire. The mid clock sends a staggered wave along the bank. The slower mix clock shifts the viewpoint, with different travel for the glass reflections, supports and background lights.

### Returning scenes and checks

- **Cinder Vault** previously reversed a whole fan through a single stripe. Two interleaved banks now keep their spacing as they change formation. A cool underside reflection follows the projection and the kick carries light farther along the piers. The architecture stays rigid.
- **Roche Choir** reduces the intensity of unresolved strands as their projected width shrinks. The far rings now disappear behind an antialiased limb.
- **Black Current**, **Ember Meridian** and **Escapement** retained legible drop edges, hot filaments and gear detail. **Inner Weather**, **Lyra Cascade** and **Vesper Quill** retained clear silhouettes and fine texture. The dark gaps in **Laser Tunnel** still separate the smoke formations. These seven rows needed no changes. The names are original.

Local checks used the round 1 track from 90 seconds, Sunset frames at 9, 20 and 31 seconds and a separate 12-second default-palette reactivity run at 320×180 to match the runner. Timings used 360 frames at 1080p on the RTX 5070 Ti. Both new scenes got first-frame and portrait checks. Energy is hand-set. Neither needs the heavy flag.

Release build and shader validation passed. 372 tests passed, three were ignored and seven loopback tests failed under sandbox socket restrictions. The unrestricted suite remains with the runner. Check the fine spines and wire turns under stream compression. M2 timing and owner playback remain open.

## Round 6

Final polish only. No scenes added or renamed. Checked all eleven rows at 9, 20 and 31 seconds and inspected individual frames at full size. Every new scene cleared the cost and reactivity targets. The ten IDs, titles and catalogue descriptions use original names.

| Scene | Status | Change | 1080p ms/frame | Kick r before → after |
| --- | --- | --- | ---: | ---: |
| `cathode_orchard` | Fixed and rendered | Projected both halves of each winding with depth and rounded the turns. Joined the leads to the curved cap and softened fine socket marks. | 0.21 | 0.58 → 0.59 |
| `pelagic_lace_3d` | Fixed and rendered | Dimmed the far shell through the pores, filtered fine grain and crossed two patterns to keep the core from stretching into lines. | 0.19 | 0.63 → 0.62 |
| `vesper_quill_3d` | Fixed and rendered | Shared the displacement at adjacent barb edges to close dotted cracks. Kept shadow detail along the shaft. | 0.16 | 0.63 → 0.64 |

Black Current’s reflections and Ember Meridian’s narrow filaments stayed distinct. Escapement’s outer gears and Cinder Vault’s projection edges remained legible. Inner Weather kept a clean pupil boundary, Lyra Cascade kept the lower fringe in frame and Roche Choir retained the narrow ring gaps. Laser Tunnel’s dark centre still separates the source from the smoke. Left these rows unchanged.

Rechecked the three edits in Sunset on the same track and offset at 960×540, plus portrait and first-frame renders. Local timings used 360 frames per scene on the RTX 5070 Ti. Reactivity used 12 seconds at 320×180 with the default palette, matching the runner. The small changes in kick r are incidental to the visual fixes.

The incoming automatic run passed 379 tests with three ignored. After these edits the release build and shader validation passed locally. 372 tests passed, three were ignored and seven loopback tests could not connect or timed out inside the sandbox. An unrestricted local rerun was denied.
