# Trippin · 50 scenes

The first four groups use native meshes and instancing. The other six
use fullscreen WGSL. The five optical forms use bounded raymarching
and carry the heavy flag. Auto energy values are hand-set.

The camera or foreground travels on smoothed energy clocks. Each subject
also has a local response to the music. For example, Solar Scarab banks
from side to side as its feathers open. In Panorama the camera tracks
across the rig and the spectrum fills the screen strips. The hardware
stays put. On narrow displays the hero shots travel mainly vertically.

## Preview and checks

Use the ID in the guide to start in Manual mode without saving settings.
For example, from the repo root on Windows after a release build

```powershell
$exe = '.\target\release\trippin.exe'
& $exe --scene grand_fan_3d --no-dancer
$scenes = 'grand_fan_3d,panorama_3d,firebird'
& $exe --snap $scenes --snap-size 1920x1080 --snap-bench 360 --palette sunset --snap-at 5
& $exe --snap $scenes --snap-size 360x640 --snap-calm 1 --snap-at 0.01,3,9 --snap-bench 0
& $exe --snap $scenes --snap-size 320x180 --snap-flash 12
& $exe --snap $scenes --snap-size 320x180 --snap-track $track --snap-track-from 15 --snap-react 12
```

Set `$track` to a local file for the last check. Timings are per frame
at 1080p on an RTX 5070 Ti with Vulkan under Windows. The 12-second
synthetic flash check counted zero general flashes for each scene.
These measurements cover the tested settings and music only.

Kick r is the correlation of frame changes with detected kicks in a
12-second passage of the Niels van Gogh and Thomas Gold remix of *Silence*.
The test used a 30-second excerpt starting 75 seconds into the track.
Continuous travel, slow reactions and midrange-driven motion can produce
low scores. Flight scenes deliberately avoid kick flashes. Reel times
refer to the local 60 fps review cut, four seconds per scene, using the
Tiësto remix. No audio, footage or preview frames ship with the scenes.

## Relics

| Reel | Scene and ID | Movement | ms | Kick r |
| --- | --- | --- | ---: | ---: |
| 0:00 | Solar Scarab `solar_scarab_3d` | A mechanical scarab opens its flight feathers on the kick. | 0.31 | 0.29 |
| 0:04 | Night Watch `night_watch_3d` | An armoured owl scans the room and flares its facial feathers. | 0.28 | 0.06 |
| 0:08 | Aeolian Harp `aeolian_harp_3d` | Each note bows a luminous string between the soundboard and neck. | 0.31 | 0.26 |
| 0:12 | Regal Steel `regal_steel_3d` | A crown unfolds its spires to reveal spinning cut stones. | 0.31 | 0.38 |
| 0:16 | Pearl Chamber `pearl_chamber_3d` | Pearlescent chambers ripple outward under a rising tide. | 0.39 | 0.03 |

## Machines

| Reel | Scene and ID | Movement | ms | Kick r |
| --- | --- | --- | ---: | ---: |
| 0:20 | Jet Intake `jet_intake_3d` | Twinned turbine fans counter-rotate while the kick changes blade pitch. | 0.22 | 0.13 |
| 0:24 | Needle Drop `needle_drop_3d` | A record spins beneath a tracking stylus and the label dances to the spectrum. | 0.20 | -0.02 |
| 0:28 | Six Stroke `six_stroke_3d` | A crank drives six pistons while bass shapes the exhaust plumes. | 0.24 | 0.16 |
| 0:32 | Arc Rails `arc_rails_3d` | Electrical arcs crawl up ceramic towers and fork wider on the kick. | 0.28 | 0.33 |
| 0:36 | Wide Open `wide_open_3d` | The aperture opens with the bass as a meter turns around the lens. | 0.26 | 0.04 |

## Festival stages

| Reel | Scene and ID | Movement | ms | Kick r |
| --- | --- | --- | ---: | ---: |
| 0:40 | Grand Fan `grand_fan_3d` | A tiered fan of moving heads unfolds above a black mirror. | 0.52 | 0.53 |
| 0:44 | Panorama `panorama_3d` | A panoramic festival screen maps the spectrum into travelling bands of light. | 0.28 | 0.42 |
| 0:48 | Crystal Ballroom `crystal_ballroom_3d` | Three kinetic chandeliers lift their pendants over a reflective floor. | 0.67 | 0.26 |
| 0:52 | Scissor Lasers `scissor_lasers_3d` | Laser banks morph between synchronized sweeps, fans, crossings and waves. | 0.41 | 0.24 |
| 0:56 | Summit Array `summit_array_3d` | A mountain of triangular trusses throws light across smoke and a polished floor. | 0.67 | 0.57 |

## Sculptures

| Reel | Scene and ID | Movement | ms | Kick r |
| --- | --- | --- | ---: | ---: |
| 1:00 | Endless Fold `endless_fold_3d` | A travelling ridge ripples around a single-sided metal ribbon. | 0.24 | 0.15 |
| 1:04 | Heart of Fire `heart_of_fire_3d` | Hundreds of rubies beat around a glowing heart. | 0.26 | 0.37 |
| 1:08 | Trefoil Cable `trefoil_cable_3d` | Spectrum-driven collars run along the three lobes of a polished knot. | 0.27 | 0.45 |
| 1:12 | Borrowed Time `borrowed_time_3d` | A brass hourglass turns over and the kick scatters falling grains. | 0.26 | 0.09 |
| 1:16 | Spine Garden `spine_garden_3d` | Spines ripple in bands from pole to pole as the bass lifts their tips. | 0.55 | 0.35 |

## Deep space

| Reel | Scene and ID | Movement | ms | Kick r |
| --- | --- | --- | ---: | ---: |
| 1:20 | Ice Shepherd `ice_shepherd` | A ringed planet rolls across the stars and its ice bands lift on bass hits. | 0.17 | 0.42 |
| 1:24 | Twin Suns `twin_suns` | Two spinning stars tug at a shifting plasma bridge. | 0.18 | 0.46 |
| 1:28 | First Orbit `first_orbit` | A satellite crosses the sun above an atmosphere that swells with bass. | 0.16 | 0.30 |
| 1:32 | Dust Nursery `dust_nursery` | An infant star cuts through a bank of dust and pushes out its inner rim. | 0.28 | 0.60 |
| 1:36 | Pulse Jet `pulse_jet` | A pulsar sweeps twin plasma jets across space while the bass opens their cones. | 0.18 | 0.47 |

## Landscapes

| Reel | Scene and ID | Movement | ms | Kick r |
| --- | --- | --- | ---: | ---: |
| 1:40 | Vermilion Moon `vermilion_moon` | A full moon crosses layered hills as leaves bend to the drum. | 0.59 | 0.40 |
| 1:44 | Ridge Runner `ridge_runner` | The camera sweeps along distant ridges while the kick lifts valley fog. | 0.73 | 0.19 |
| 1:48 | Polar Sound `polar_sound` | Moving curtains rise over a dark inlet and stretch with the bass. | 0.33 | 0.38 |
| 1:52 | Kelp Forest `kelp_forest` | Drifting blades bend with the kick as sunbeams sweep the seabed. | 0.23 | 0.33 |
| 1:56 | Sirocco `sirocco` | The view sweeps across dunes while bass lifts sand from each crest. | 0.26 | 0.32 |

## Materials

| Reel | Scene and ID | Movement | ms | Kick r |
| --- | --- | --- | ---: | ---: |
| 2:00 | Molten Seam `molten_seam` | A river of gold cuts diagonally through dark crust and widens with the bass. | 0.17 | -0.05 |
| 2:04 | Thin Film `thin_film` | Oil currents carry thin rainbow fringes across the frame and the kick changes their depth. | 0.18 | 0.20 |
| 2:08 | Opal Eye `opal_eye` | A glass eye scans the frame with a dilating pupil. | 0.21 | 0.07 |
| 2:12 | Quicksilver `quicksilver` | A school of chrome drops rolls across rippling metal, gathering and splitting on kicks. | 0.21 | 0.50 |
| 2:16 | Vein Stone `vein_stone` | The camera glides over an agate cross section and the bass flexes its bands. | 0.17 | 0.43 |

## Optical forms

| Reel | Scene and ID | Movement | ms | Kick r |
| --- | --- | --- | ---: | ---: |
| 2:20 | Phase Stack `phase_stack` | Interleaved plates turn and separate against a travelling stripe of LEDs. | 0.20 | 0.58 |
| 2:24 | Velour `velour` | A velvet sculpture rolls through the frame while its folds breathe with the drums. | 0.23 | 0.55 |
| 2:28 | Prism Lance `prism_lance` | A floating cut crystal twists in the bass and rocks through the light. | 0.17 | 0.09 |
| 2:32 | Golden Recursion `golden_recursion` | Triangular clusters separate and regroup as a wave of light climbs their faces. | 0.23 | 0.25 |
| 2:36 | Through Bore `through_bore` | A drilled chrome ball rolls on two axes as its openings flex to the kick. | 0.20 | 0.24 |

## Flights

| Reel | Scene and ID | Movement | ms | Kick r |
| --- | --- | --- | ---: | ---: |
| 2:40 | Final Approach `final_approach` | A low flight banks over a runway as the bass draws longer reflections. | 0.15 | -0.03 |
| 2:44 | Freight Lift `freight_lift` | A rolling flight down a freight shaft passes rows of bass-driven meters. | 0.15 | -0.05 |
| 2:48 | Skyway Traffic `skyway_traffic` | A sideways flight passes towers whose neon signs fill to the music. | 0.23 | 0.06 |
| 2:52 | Spiral Road `spiral_road` | A twisting flight follows a suspended road while light travels down its rails. | 0.53 | 0.02 |
| 2:56 | Flood Gates `flood_gates` | A flight skims the water through fixed gates whose inner lights reach higher on the bass. | 0.33 | 0.03 |

## Encore

| Reel | Scene and ID | Movement | ms | Kick r |
| --- | --- | --- | ---: | ---: |
| 3:00 | Firebird `firebird` | A phoenix banks across a field of embers as the kick raises its wings. | 0.40 | 0.47 |
| 3:04 | Rose Glass `rose_glass` | Sunlight travels over stained glass while a bright ring swells to the beat. | 0.16 | 0.15 |
| 3:08 | Cone Excursion `cone_excursion` | A moving close-up follows the kick-driven excursion of a single woofer. | 0.16 | 0.08 |
| 3:12 | Split Flap `split_flap` | A diagonal ripple flips a wall of illuminated tiles in the wake of a travelling spot. | 0.17 | 0.30 |
| 3:16 | Star Engine `star_engine` | A moving star sheds curved plasma streamers and sends a pulse down every ray. | 0.23 | 0.22 |
