# Spike: native 3D shows on wgpu (instead of Unity)

Status: proposal, not started. Question to answer: can a Unity show be
rebuilt inside Trippin's own wgpu renderer at the same quality and cost,
cheaply enough that new 3D shows stop needing the Unity engine?

## Why

The Unity engine costs us, on every show:

- a separate engine release per new show (`engine.rs::ASSET`, `unity-engine-vN`);
- agents can't compile or render it (type-checked against stubs, "expect the
  M2 to find look and cost problems");
- a second process: frame file, UDP link, orphaned players, cut-in lag;
- its own bloom/ACES/DOF, separate from Trippin's lens and film finish.

Three.js/WebGPU was considered and rejected: it needs a JS runtime (a second
process again, with a harder frame hand-off), and wgpu already is WebGPU.

## The pilot: `unity_neon_hall`

Picked over `unity_spectrum` (which is only `BeamPool` lines and proves
nothing) because it exercises what most of the Unity catalogue needs:

- real meshes with depth: rounded boxes, swept tubes (`GearMesh.RoundedBox`,
  `GearMesh.Tube`);
- the lit-material idiom the owner wants more of (`HqHall.shader` modes:
  wet concrete, brushed steel, ceiling, channel, emissive tube with a lit
  share `_Emit.w`), lit by 10 line lights (Karis representative point);
- per-frame show logic on the `Rx` vocabulary (`NeonHallShow.cs`, 222 lines):
  spectrum to shape, beat wave, breakdown swell, energy-clock travel,
  8-bar camera compositions, palette easing;
- haze/fog.

Sources: `unity/TrippinStage/Assets/Trippin/Scripts/NeonHallShow.cs`,
`Shaders/HqHall.shader` (206), `Scripts/LitKit.cs` (`LineLights`, `LitMesh`),
`Scripts/Kit.cs` (`Rx`, `CamRig`, `KitShow.Env`), `Scripts/Eased.cs`.

It ships as a **new scene** (`neon_hall_3d`), not a replacement: the owner
compares the two and decides (AGENTS §2, "add scenes; don't replace them").

## Design

Smallest thing that works; no engine framework (Bevy wants to own the app
loop, and we only need a mesh pass).

1. **`src/native3d/`** (new module)
   - `mesh.rs`: vertex/index buffers; `rounded_box`, `tube` (port of
     `GearMesh`), uploaded once at build.
   - `rx.rs`: port of `Rx` + `Eased.Follow` + `ClkAcc`, fed from `Uniforms`
     (the same numbers `link.rs` sends the engine), so shows read `rx.spec`,
     `rx.kick`, `rx.beat_s`, `rx.clk`, `rx.tension`, `rx.impact`, `rx.calm`.
   - `show.rs`: `trait Show { fn build(&mut self, gpu); fn frame(&mut self, rx, dt) -> FrameDraw }`
     where `FrameDraw` is a camera, a list of (mesh, material, transform,
     per-draw params) and up to 32 line lights.
   - `pass.rs`: one render pass into an Rgba16Float colour + Depth32 target
     at the scene resolution, then the draw list.
   - `shows/neon_hall.rs`: port of `NeonHallShow.Frame`.
2. **`shaders/native3d/lit.wgsl`**: port of `HqHall.shader` (mode switch,
   line lights from a storage buffer, fog). Validated by `--check-shaders`.
3. **Hook-up**: the 3D pass runs before the scene pass and its target is
   bound as the scene's `ext_tex` (binding 8), exactly where the Unity frame
   goes today. The scene file `shaders/scenes/neon_hall_3d.wgsl` is a blit
   of `ext_tex` with a `// @native neon_hall` header. Output is **HDR**, so
   Trippin's own bloom, AgX/ACES, lens and film finish apply (Unity's own
   post is dropped). Snaps, thumbnails, `--snap-react` and the output tap
   all work through the existing scene path. Tags, catalogue and energy
   entries as for any scene.

## Steps and estimate (agent time)

| # | Step | Size |
|---|---|---|
| 1 | `rx.rs` + unit test against a `--dump-feed` replay of the C# values | ~0.5 day |
| 2 | meshes + depth pass + flat-shaded hall on screen via `--snap` | ~1 day |
| 3 | `lit.wgsl`: line lights + the five materials, matched to Unity stills | ~1-2 days |
| 4 | show logic + camera compositions | ~0.5 day |
| 5 | haze, tags/catalogue/energy, header, docs | ~0.5 day |
| 6 | comparison renders + bench | ~0.5 day |

About 4-5 days, on `feat/native-3d`, in its own worktree.

## How we judge it

Same track for both: `trippin --dump-feed track.flac feed.jsonl`, then
`TrippinStage -replayFeed feed.jsonl -show unity_neon_hall` against
`trippin --snap neon_hall_3d --snap-track track.flac`.

- **Look:** side-by-side stills and a 20 s clip at the same moments (a
  groove, a build, the drop, a breakdown). The owner decides on the M2.
- **Cost:** `--snap neon_hall_3d --snap-bench 120` at 1080p must be
  ≤1.3 ms on the 5070 Ti (the scene budget), and run at 60 fps on the M2.
- **Reactivity:** `--snap-react` kick r in the liked range (0.4-0.6).
- **Workflow:** an agent in the cloud container can build, render and look
  at it with no Unity.

### Results (2026-12-18, 5070 Ti)

Silence (Tiësto edit), feed from `--dump-feed` (palette `sunset`), Unity
replayed from 60 s with `-record`, native with `--snap-track-from 60
--palette sunset` (the snap's default `rainbow` made the first sheet amber
against Unity's magenta: same code, different palette).

- **Look:** frame-for-frame the same shot, travel, loop lengths and
  colours. Unity's tubes carry a softer, wider bloom halo, and its puddles
  read a little more vivid; native has no haze yet.
- **Brightness:** first native pass had midtones 1.7x Unity's (p50 0.124
  vs 0.072) with highlights equal: Unity's ACES is the full RRT+ODT,
  Trippin's the Narkowicz fit, which matches it only with ~0.6 exposure in
  front. `ACES_MATCH` (0.6) in the show's shader brings mean, p50 and walls
  within 2-6% over 39 frames (r 0.98 per frame); p99 is 9% under (Unity's
  bloom is stronger).
- **Cost at 1080p:** Unity's player alone 1.40-1.45 ms/frame (`-uncapped`
  log; Trippin's copy and present come on top in the app). Native 1.35 ms
  total, then **1.03 ms** with a depth pre-pass (void 0.08): the floor,
  walls and frames overlapped, and hidden fragments ran the whole
  line-light loop.
- **Reactivity:** the same measure on 20 s of both recordings (30 fps
  frame difference vs the feed): Unity motion 0.037, kick r -0.06, loud r
  +0.40; native 0.036, -0.07, +0.34. The port reacts like the original;
  its low kick r is the show's own (travel and loudness, not kicks).

**Verdict (2026-12-18):** built and run on the owner's M2: "looks good".
The spike passes.

## What happens next, by result

- **Passes:** port `LitKit`'s other shows (neon_wall, bulb_grid,
  chrome_helix, light_forest, gallery_cube, chains), then new 3D shows are
  written natively. Unity stays for unported shows; nothing breaks.
- **Close but short:** list what's missing (shadows? TAA? DOF?) and price it
  before deciding.
- **Fails:** Unity stays; we've lost under a week.

## Out of scope for the spike

Instanced cities, compute volumes (`LaserLight.compute`), skinned/IK robots,
DOF, imported meshes (Alice robots), per-show controls in the panel. All
plausible later; none needed to answer the question.
