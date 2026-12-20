# New scenes from the live visual research

The [competitor review](competitor-research.md) suggests an audience test. Can a DJ tell what the kick moved from a phone preview, and is there something else worth watching up close for the next 32 bars? Rank favours instant readability, a distinct place in the current catalogue and usefulness with no extra setup. These are original compositions. The references identify an interaction or rendering technique.

Times are planning estimates in milliseconds per 1080p frame on a 5070 Ti. Built means implemented and awaiting the overnight evidence. Fixed means revised after viewing it.

| Rank | Title and id | Pitch | Path | ms | Status |
|---|---|---|---|---|---|
| 1 | Pressure Lock · `pressure_lock` | A mechanical iris bites open to reveal a spinning spectrum turbine. | 2D WGSL | 0.25–0.55 | built |
| 2 | Faultline · `faultline` | A live waveform splits a slab of obsidian and exposes its luminous cross section. | 2D WGSL | 0.30–0.65 | built |
| 3 | Surface Tension · `surface_tension` | Two pools of interference colour meet, pull apart and swallow smaller lenses. | 2D WGSL | 0.30–0.75 | built |
| 4 | Fold Theatre · `fold_theatre_3d` | A light show travels across the creases of a giant paper stage. | native 3D | 0.45–0.90 | built |
| 5 | Wake Print · `camera_wake` | A live performer leaves trails like a stack of cut enamel portraits. | 2D WGSL | 0.25–0.60 | fixed |
| 6 | Night Press · `night_press` | Two rollers emboss the track title into a foil strip. | 2D WGSL | 0.25–0.50 | fixed |
| 7 | Pearl Diver · `pearl_diver_3d` | A great nacre shell opens over a field of swaying fans. | native 3D | 0.60–1.10 | fixed |
| 8 | Reed Engine · `reed_engine_3d` | Long brass reeds pluck and bend above a pool of light. | native 3D | 0.50–0.90 | fixed |
| 9 | Weather Map · `weather_map` | A satellite view turns a chorus into the eye of a storm. | 2D WGSL | 0.45–0.95 | fixed |
| 10 | Silk Screen · `silk_screen` | Three passes of a printing press register a new poster every phrase. | 2D WGSL | 0.25–0.55 | fixed |
| 11 | Switchyard · `switchyard_3d` | Light races through the points of a miniature night railway. | native 3D | 0.45–0.95 | built |
| 12 | After Hours · `after_hours` | Blinds cast the city and the music across an empty room. | 2D WGSL | 0.30–0.65 | fixed |
| 13 | Harbour Lights · `harbour_lights` | The DJ’s sign stands between two fans of light on a dark waterfront. | 2D WGSL | 0.30–0.65 | built |
| 14 | Atlas Moth · `atlas_moth_3d` | A giant moth opens four stained-glass wings to the kick. | native 3D | 0.30–0.65 | built |
| 15 | Crown Tide · `crown_tide_3d` | A splash hangs in midair with a different note on every tip. | native 3D | 0.40–0.90 | fixed |
| 16 | Sonic Loom · `sonic_loom` | Coloured satin bands weave a moving spectrum into a dark cloth. | 2D WGSL | 0.25–0.55 | built |
| 17 | Water Ballet · `water_ballet` | Concert fountains exchange volleys of light across a city lake. | 2D WGSL | 0.40–0.95 | fixed |
| 18 | Koi Current · `koi_current` | Two long-finned koi chase each other through moonlit water. | 2D WGSL | 0.25–0.65 | built |
| 19 | Glass Keys · `glass_keys` | A spectrum plays three octaves of smoked crystal piano keys. | 2D WGSL | 0.25–0.55 | fixed |
| 20 | Sleeve Notes · `sleeve_notes` | A black vinyl record slides out of a sleeve bearing the DJ’s logo. | 2D WGSL | 0.20–0.45 | fixed |
| 21 | Arc Furnace · `arc_furnace` | The waveform becomes a braid of electricity between copper electrodes. | 2D WGSL | 0.35–0.80 | fixed |
| 22 | Hot Shop · `hot_shop_3d` | A spinning gather of hot glass twists into two fluted bulbs. | native 3D | 0.30–0.75 | built |
| 23 | Pin Atlas · `pin_atlas_3d` | A table of hexagonal pins lifts a relief map of the music. | native 3D | 0.35–0.80 | built |
| 24 | Breakwater · `breakwater` | A lighthouse sweeps across a moonlit sea as the kick lifts the surf. | 2D WGSL | 0.30–0.75 | built |
| 25 | Velvet Bloom · `velvet_bloom` | Seven tiers of velvet petals open around a golden centre. | 2D WGSL | 0.35–0.85 | built |

## Direction and score

All counts stay fixed. Use eased hit envelopes for direct poses, energy clocks for travel and phrase sines for reversals. A cue changes over one continuous beat. Native entries use `// @native` with the id minus its final `_3d`, Rx equivalents of the signals below, and a camera on its own path at cut-in. No scene needs a beat flash, a moving building or a fast camera.

### 1 · Pressure Lock

A centred optical instrument fills the height. Offset dark brushed blades slide over an incandescent radial turbine with a black spindle. There is enough shadow either side for stream graphics. Kick opens the aperture, bass sets resting clearance and the eased spectrum cuts the vanes to length. The mid clock turns the rotor while an opposing slow phrase motion changes the blade overlap. The housing stays rigid. This applies Remixvideo's independent instrument layers and HeavyM's separation of face and edge lighting.

### 2 · Faultline

Across a dark mineral slab a crooked seam reveals receding faces of coloured glass. The waveform steers its centre, kick pries the halves apart and the spectrum shapes the exposed ledges. A smooth mid clock moves a reflection down the length, reversing on a long sine. The slab is an abstract sample under a macro lens. VDMX's use of audio as an image and Resolume operators' emphasis on edge readability meet in one broad silhouette.

### 3 · Surface Tension

A macro shot of liquid on a dark surface. Refracted softboxes, fine film fringes and small beads should make the surface feel wet even in a still. Kick swells the two main pools into a shared neck. Mids shear the interference pattern and bass swells the margins. Band clocks roll the film independently of the slower orbit of the drops. This takes the procedural material approach of VDMX and Synesthesia's separate hit and time signals into a physical close-up.

### 4 · Fold Theatre

Three fixed fans of folded ivory panels surround a deep centre opening. Each panel catches projected light and casts a real shadow on the next. Spectrum bins set the width of illuminated wedges, kick spreads an edge chase and the low clock sweeps the projector through opposing arcs. HeavyM's mapping idea becomes a set that works on one TV.

### 5 · Wake Print

Use Trippin's existing person matte. Keep the live face sharp and stack three offset reliefs behind it with bevelled colour edges. Kick pushes the reliefs apart, snare tilts their registration and the energy clock swings the offset direction. Attenuate the older colour layers in calm sections. Resolume users' interest in performer echoes motivates this. Rank discounts the need for a camera.

### 6 · Night Press

A black worktop, brushed cylinders, a strip of hot foil and a quiet middle for the existing title mask. In gaps expose a pressed waveform. Kick deepens its bevel, spectrum controls serrations in the foil margins and the bass clock drives the rollers and highlights together. Hold the type steady for reading. Serato's track-linked graphics suggest turning a utility into a performance.

### 7 · Pearl Diver

Two ribbed sculptural valves part to reveal a pearl and its reflection in sand. Kick opens the hinge, spectrum bends the surrounding sea fans, and the mid clock sends refracted sunlight slowly across nacre. In calm sections the valves stay partly open. Synesthesia's artist-led material scenes suggest a recognisable subject for a softer set.

### 8 · Reed Engine

An oblique view down a comb of flat brass tines in a dark sound box. The spectrum bends individual tips, kick releases a shared spring pose and the high clock sweeps a virtual plectrum across them. Fixed mounts and strong edge reflections make the movement visible. Remixvideo's per-part sequencing meets HeavyM's chases.

### 9 · Weather Map

An overhead cyclone over a black ocean. Raking dawn light separates tiers of white vapour. Kick expands the clear eye, the waveform scallops the inner cloud shelf and the bass and mid clocks advect two cloud layers at different rates. Use tiled volume noise and analytic relief. VDMX's procedural fields supply the category.

### 10 · Silk Screen

A frame of fibrous paper, dense ink and three broad overlapping shapes. The eased spectrum cuts the stencil, kick shifts the plates out of register and the mid clock pulls a moving squeegee edge across them. Morph layouts over one beat every four bars. This uses Remixvideo's layered pad idea for shareable graphic clips.

### 11 · Switchyard

A locked overhead miniature of black rails, copper points and pooled work lights. Nothing in the track layout moves. The spectrum changes the length of light packets. Kick forks their tails. Travel on the energy clock below one junction per beat, with route handovers on four-bar cues. HeavyM's paths and Resolume's spatial routing suggest a miniature mobile-DJ stage.

### 12 · After Hours

A fixed late-night interior seen through blind shadows. Only reflections, airborne dust and the projected pattern move. Eased mids change the width of light stripes, kick spreads reflected ripples on the ceiling and the slow bass clock carries passing colour across the wall. A calm scene inspired by the layered video approach of Serato and the light masks of HeavyM.

### 13 · Harbour Lights

Keep a square of the stage for the DJ’s artwork, with its own colours and aspect intact. Use the Logo Trip image setting and its fallbacks. The spectrum fills paired banks of curved lights, kick stretches the lit lengths and opens ripples in the reflection. Mid and high clocks carry a chase along the glass and move wind across the water. Serato’s branding and HeavyM’s mapped stage lights inspired the combination. It ranks last because it earns its place most readily with a personal logo.

### 14 · Atlas Moth

One full-span moth is the most recognisable subject of this group at phone size. The kick spreads the forewings, bass sets the resting angle and the spectrum fills the cells between veins. The mid clock moves an iridescent highlight across all four wings. HeavyM’s separate edge and face lighting suggested treating the animal as a moving projection surface.

### 15 · Crown Tide

An oblique macro lens catches a circular sheet of liquid rising from a pool. The kick lifts the rim and separates the beads, the spectrum shapes individual tips and an energy clock carries reflections around the surface. A slower phrase sine steers the view. Synesthesia’s independent hit and travel signals suit a liquid sculpture that should stay alive throughout a breakdown.

### 16 · Sonic Loom

A close view of woven satin with highlights that turn through right angles at each crossing. Bass gathers the weave, kick spreads a ridge across it and the spectrum sets the coloured selvage of each vertical ribbon. Mid and high clocks pull two thread patterns independently. VDMX’s audio textures and Remixvideo’s layered instruments suggested the two directions. This one rewards a larger screen where the thread detail reads.

### 17 · Water Ballet

For a mobile DJ’s big chorus, two banks of six jets cross above a curtain of shorter fountains. The whole show reflects in the lake below a fixed skyline. Kick throws the arches higher and wider, bass raises their resting height and the spectrum sets the short jets. The banks lift half a beat apart and morph over one beat every four bars. The energy clock carries spray along the arcs. This takes HeavyM’s idea of lighting a fixed site and Remixvideo’s separate instrument layers outdoors.

### 18 · Koi Current

A quieter pairing for a breakdown or a first dance. Ivory and vermilion markings and staggered scales follow each curved spine. Kick expands the orbit and fans out the fins. Bass deepens the tail stroke. The two fish swim half a beat apart on a two-beat cycle while a smooth clock carries them round the pool under drifting caustics. Synesthesia’s independent hit and travel controls suggested separating the tail strokes from the current.

### 19 · Glass Keys

For piano house and melodic sets, a close view with black lacquer, gold trim and light refracting down each crystal face. Following VDMX’s audio-as-image approach, the keybed is a spectrum display. Each frequency band depresses a key and sets the length of its light column. Kick adds a low-register stroke, snare moves the black keys and a long phrase swing rolls a window reflection across the bevels. The display makes no pitch or chord estimate.

### 20 · Sleeve Notes

A product shot for a stream. The DJ logo stays legible in the centre of a foil sunburst, even as the eased spectrum cuts its rays to length. Kick and bass slide the vinyl out, keeping its edge inside the cover. The energy clock turns the printed label and a slower swing carries a studio reflection across the grooves. Serato Video’s branding layers and Remixvideo’s independent layer motion suggested giving the logo a fixed home on one of two moving pieces.

### 21 · Arc Furnace

An industrial peak for a club set. Five electric filaments bridge two polished terminals. The eased waveform bends their common axis, kick and bass widen their separation and a two-bar twist winds them back through each other. Moving turbulence follows the energy clock. VDMX’s audio images suggested the contour and HeavyM’s surface lighting inspired the reflections on the fixed hardware.

### 22 · Hot Shop

For the change of pace after a drop, one piece of coloured glass spins against a dark studio wall. Kick pinches the waist and inflates both ends, bass sets the resting diameter and the spectrum raises twelve flutes. Separate clocks turn the glass, reverse the twist and pull coloured threads through it. This uses Synesthesia’s idea of independent hit and travel channels for a material close-up.

### 23 · Pin Atlas

For a peak, 943 metal pins form a moving mountain chain on a rigid table. The eased spectrum sets its height. Kick pushes a circular ridge across it and bass sets the swell. Separate energy clocks steer the chain, carry the waves and move the camera. HeavyM’s separate face and edge lighting suggested the ceramic caps and luminous collars. VDMX’s audio textures suggested treating the sound as elevation.

### 24 · Breakwater

A lighthouse and a rocky point stay fixed against the moon. Kick widens the beam and lifts the breaking waves, bass sets the swell and spectrum bands vary the crests. A phrase swing steers the lamp as the energy clock carries foam across six layers of water. Remixvideo’s independent instrument layers suggested separating the light, water and drifting mist for a melodic breakdown.

### 25 · Velvet Bloom

A close view for a first dance. Individual petals have curled edges, fine veins and beads of dew. Kick opens the outer tiers, mids take over toward the centre and the spectrum varies the reach and curl of each petal. Slow clock swings turn the flower and stagger the tiers. Synesthesia’s separation of hit and travel channels and Resolume’s edge treatments inspired the moving silhouette and fine backlighting.

## Overnight round 1

Built Pressure Lock, Faultline and Surface Tension with hand-set energy 0.76, 0.67 and 0.39. Added shader assertions for shutter clearance, maximum fracture height and the oil contact threshold. Laser Tunnel stays head-on throughout, including the former side and low cues.

Check the sunset sheet at 9, 20 and 31 seconds. Can you see the turbine behind the shutter, the waveform between the fracture edges and a wet highlight at the neck of the joining pools? Check for shimmer in the fine machining and film fringes in motion. Compare kick and loudness correlations with the visible changes in shape. Flag anything above 1.3 ms at 1080p. Render results and timings are pending.

## Overnight round 2

The failed catalogue test listed 38 video scenes. All six older installed packs lacked catalogues. Added a fallback in `packs.rs` using the matching repo descriptions for installed shaders and kept the original test intact. Verified coverage against the installed filenames. The failed run skipped rendering, timing and reactivity, so the first three scenes and Laser Tunnel still need their first visual review.

Built Fold Theatre, Wake Print, Night Press and Pearl Diver. Added checks for fold winding and projector alignment, matte activation, title clearance and shell motion. Check the folds for self-shadowing, the mirrored camera portrait for matte edges, the foil for readable long titles and the pearl for clearance during a full stroke. Wake Print uses three pairs of offset live silhouettes, without storing earlier frames. Night Press uses the existing track or DJ line, falling back to a waveform if the title texture is empty.

## Overnight round 3

Reviewed all eight rows at 9, 20 and 31 seconds. All cleared 0.25 kick correlation. Fixed Wake Print’s missing dark shirts, Night Press’s type fringe and Pearl Diver’s hinge and seabed seam. Lifted Laser Tunnel’s dimmer smoky rims. Left Faultline, Fold Theatre, Pressure Lock and Surface Tension alone.

Wake Print’s 34.60 ms included synchronous camera work. Reduced matte fetches, cached raw predictions on clip loops and limited segmentation to scenes that need it. Check the torso at 20 and 31 seconds. Compare the new camera prep and remaining wall times on stdout. The latter includes upload. The inclusive benchmark can still run high on first-pass MODNet inference, which runs on a worker live.

Built Reed Engine, Weather Map and Silk Screen with hand-set energy 0.76, 0.57 and 0.66. Check that the brass tips stay distinct through the stroke, the storm has a deep clear eye with shadows on the cloud tiers, and the poster reads at phone size without the halftone shimmering. Check 1080p timings and kick response on the real track.

## Overnight round 4

Reviewed all eleven rows. All passed 0.25 kick correlation. Widened Wake Print’s shoulder repair, narrowed Reed Engine’s blown highlights and gave Weather Map rounder cloud tops with smoother shadows. Disabled the default colour split on the reeds, clouds and Silk Screen’s print edges. The other seven rows held up across all three frames.

Wake Print spent 31.24 of 32.57 ms preparing the camera clip. It now skips three unused mip levels in capture and upload. Check shoulder continuity and compare the remaining 1.33 ms including upload. The inclusive snap still runs MODNet synchronously.

Built the last two planned scenes and added Harbour Lights at rank 13. Check Switchyard’s bridge clearance and forked tails, After Hours’ reflected light against the fixed blinds, and Harbour Lights with both a wide transparent logo and the default logo. Hand-set energy is 0.78, 0.28 and 0.63 respectively. Confirm timings and reactivity on the next real-track run.

## Overnight round 5

Reviewed all 14 rows. Kick correlations ranged from 0.35 to 0.78. In After Hours, softened the ceiling joint and reduced dust. Removed default colour fringing on the blinds and Wake Print’s silhouette. Left the other twelve rows unchanged.

Wake Print’s last 30.88 ms included 29.77 ms of camera preparation. The remaining wall time including upload was 1.12 ms. Reused interpolated mask rows and removed a full-frame copy without changing model resolution. Offline MODNet still runs synchronously. Check the new dark-gap repair at the neck and shoulders at 20 and 31 seconds.

The original list was complete. Added and built three more designs from the same research. Check Atlas Moth’s wing overlap at full fold, Crown Tide’s droplets at lift-off and Sonic Loom’s gold threads for shimmer. Hand-set energy is 0.56, 0.72 and 0.51 respectively. New tests cover wing travel, bead clearance, matte scaling and the short gaps.

## Overnight round 6

Reviewed all 17 rows. Kick correlations were 0.35–0.78. Reframed Crown Tide, narrowed its blown highlights, gave each bead one catchlight and broke the pool rings into reflected arcs. In Wake Print, restricted the enamel edge to the silhouette transition to keep matte repairs from producing bright scratches. Check the clothing at 31 seconds and the splash at maximum throw. Left the other 15 scenes unchanged.

Wake Print spent 28.01 of 29.04 ms on synchronous camera preparation. The remaining 1.03 ms included upload. Resizing now streams one row at a time at common camera sizes and the model output loses a redundant copy. Added a comparison with the reference triangle filter for both model ratios. Check preparation time separately again. Live inference remains on its worker.

Extended the ranking and built Water Ballet (0.71 energy), Koi Current (0.32) and Glass Keys (0.64). Check the fountain crossings for white patches, the koi tails for clearance and the black keys for readable travel. Confirm timings and kick response on the next real-track run.

## Overnight round 7

Reviewed all 20 rows. Kick correlations ranged from 0.35 to 0.78. Reduced the white overlap in Water Ballet and pulled Glass Keys back to clear its front corners. Wake Print now removes tiny detached matte islands before copying the silhouette and skips shading empty paper. Check the arms at 31 seconds. The other 17 rows held up.

Wake Print’s 29.15 ms included 28.11 ms of synchronous camera preparation. Rendering and upload took 1.04 ms. The live worker still uses the full model. The inclusive offline cost remains above budget.

Added and built Sleeve Notes (0.59 energy), Arc Furnace (0.84) and Hot Shop (0.53). Check wide logos and groove shimmer, arc continuity at the terminals and glass highlights at full inflation. Added tests for matte islands, glass closure and camera clearance. Timings, renders and kick response for the new scenes are pending.

## Overnight round 8

Reviewed all 23 rows. Kick correlations ranged from 0.35 to 0.78. Rounded the shadow at the corners of Sleeve Notes and softened its spinning label print. Refined the copper reflections on Arc Furnace. Hot Shop and the other compositions held up across all three frames.

Wake Print spent 27.71 of 28.74 ms on synchronous preparation. Upload and rendering took 1.03 ms. Removed redundant mask copies and gave the live worker one reusable capture buffer. It skips the copy while the slot is busy. Full-resolution model inference remains the main offline cost. Recheck the inclusive timing separately from the render cost.

Extended the ranking and built Pin Atlas (0.73 energy), Breakwater (0.36) and Velvet Bloom (0.43). Added tests for camera buffer reuse, pin clearance and 16:9 framing. Check the relief at the nearest corners, the beam against the horizon and the petal edges through a full opening. Render, cost and kick measurements are pending.
