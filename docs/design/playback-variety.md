# Why Auto can feel repetitive

31 December 2026 · Trippin 0.39.0 · reviewed at `40edf318`

**Change the choice at a phrase boundary first.** In Dance, four bars at 126 BPM last 7.62 seconds. That is long enough to recognise Laser Fan and short enough to miss its second formation. At the next boundary, let the rig answer itself, change a property of the current look, or change the subject. Save the biggest change for a musical arrival.

The original review below describes the baseline at `40edf318`. The feature branch now implements the first playback changes and native countdown. Shipped energy ratings remain unchanged.

## Implementation and replay · 31 December 2026

Live Auto now fits the queue before the director evaluates the cut. It keeps separate main and calm play counts by Style, favours less-used musical fits with a change of subject, then samples up to three for movement and drop treatments. That lets a strong drop scene return before every quiet one has played. A preview costs nothing. Random off follows fitting playlist order. Play Next takes priority, including a queued scene outside the new Style pool. A singleton holds and an empty playlist clears the base scene.

Four-bar Random sets can give a rig, booth or fluid shot eight bars. A calm cut can use a two-beat dissolve. Auto FX excludes incompatible transformations and rests related ones when possible. An active distortion, burst or forced echo suppresses extra automatic accents. The FX readout reflects the clean-scene filter. Save multiple Looks on a native scene and right-click one to recall its controls alone. Dance adds Chladni and Spectrum 3D. House & Techno adds Through Bore.

### How long an effect plays

On **FX**, enable Auto and choose **Live timing**. Hold keeps the original full-shot behaviour and remains the default. Try Music with a four-bar Style. The graph shows four bars from the cut. Its dot tracks the current mix. Strength sets the peak. The controls affect live Auto only.

| Timing | Opening | Later in the same shot |
|---|---|---|
| Hit | Starts at peak strength for two beats | Fades over the next two beats, then leaves the scene clear |
| Swell | First bar clear | Fades in over two beats, holds for four and fades out over two |
| Music | Hit for a confirmed drop cut | Swell on other cuts |

[The envelope](../../src/fx_timing.rs) plays once per cut. Changing the downbeat cannot retrigger it. A direct scene selection cancels it. A new cut can interrupt it. The picker remembers which effect it selected through the clear parts of the shot, and reserves space for a coming distortion so Auto cannot put echo or another layer under it.

The [present shader](../../shaders/present.wgsl) blends the original and transformed images with their own bloom and coverage. This preserves a mirror at half mix. Anamorphic uses its existing light level. The countdown takes priority before either view.

Reproduce with `trippin --snap particle_cube,particle_knot --snap-fx 4 --snap-fx-timing swell --snap-at 1.2,2.4,3.1,5.25,6.1 --snap-size 640x360`. Try `hit` and `360x640` too. At 1080p on the Windows RTX 5070 Ti, 48-frame samples during the rising fade took 0.24–0.28 ms/frame on Particle Cube and 0.27–0.29 on Particle Knot. These are whole-render times. Both timings on both scenes registered zero flashes in the eight-second synthetic scan in both orientations. Six countdown samples including the midnight frame and a later year matched the earlier images exactly with a Swell in progress.

### Live overlays and colour changes · 02b2d935 and cfd97137

Turn on **Auto accents** under **FX → Layers**. In **Accent choices**, tick the overlays Auto may use. To try [Diffraction](../../shaders/accents/diffraction.wgsl) alone, click **None** and tick **Diffraction**. On a compatible driving cut it adds two arcs of light around the subject. Midrange energy moves the glints and bass opens the split colours. The long sweep follows the screen orientation. Perform shows the active overlay beside the effect, and FX shows the strength during the fade. The default stays off.

[Live Auto](../../src/accent.rs) rolls 40% on eligible driving cuts. It filters overlays by subject, so a stage can get fog while an analyser never gets a second waveform. It avoids repeating the last overlay if another fits, favours less-used overlays, then breaks ties in favour of a different family. A single choice can repeat. With no match the scene plays alone. Accents can ease out within a shot but clear on an unaccented cut. Authored cues and timeline Auto ignore the live checklist.

[Auto Echo](../../src/echo.rs) rests after a driving pick and clears its trails on incompatible scenes. Breakdown echoes remain available. [Auto palettes](../../src/palettes.rs) now remember the last two distinct colours across moods. They stay inside the Style list and keep the existing hold and dwell times.

The mixed-subject test compares the old uniform draw and the new picker using the same 17 overlays, ten repeating subjects, 16 seeds and 256 driving cuts per seed. Across 1,637 picks, exact repeats fell from 97 to 0 and consecutive picks from the same family fell from 283 to 155. This is a picker test, independent of the full scene replay below.

With Diffraction at 60%, two 220-frame 1080p runs on the RTX 5070 Ti measured 0.24–0.28 ms/frame for Cassini Drift, 0.25–0.29 for Midnight Manta and 0.12 for EQ Bars. These are whole render times. Screenshots and eight-bar clips used the synthetic 126 BPM input.

### Returning to a subject

Live Random Auto remembers two subjects that actually went on air. CDJ followed by Decks stays in the booth, while Laser Fan → CDJ → Laser Show returns to beams after one shot. [The picker](../../src/rotation.rs) groups these and other recognisable subjects. Unclassified shots do not count as one subject.

After musical fit and recent-scene checks, avoid an immediate repeat when another suitable subject has at most one more play. The deferred scene keeps its lower count. Within the shortlist, prefer different framing, then a different subject from two shots ago. A dedicated drop treatment may reprise the earlier subject. A DJ-assigned drop Look in the current round keeps priority. A single-subject pool can keep playing. Play Next and ordered playback bypass these preferences.

The [same 16 half-hour replays](../../src/rotation_trace.rs) used the fixed 256-scene sample for both policies, with the same subject labels for measurement. The final minute deliberately leaves only two scenes, making some short returns unavoidable.

| Across all 16 sets | Earlier Auto | Subject history |
|---|---:|---:|
| Changes of scene ID | 3,746 | 3,740 |
| Same classified subject on consecutive shots | 63 | 1 |
| Return after one different shot | 422 | 238 |
| Neighbours sharing stage, flight, analyser or character | 311 | 186 |
| Mean distinct scenes per set | 137.7 | 138.0 |
| Confirmed drops that cut | 320 | 320 |
| Drops landing on a scene with a dedicated preset | 27 | 23 |
| Play Next requests honoured | 16 | 16 |

An earlier trial reduced returns to 161 but increased similar neighbours to 336. This version prioritises a clear change on consecutive shots. The replay checks an operator request on the actual cut, including retriggering an on-air scene.

### Two new scenes · fba6a2c1

- **Cassini Drift** follows a gas giant, a moon and a ring of ice. Bass changes the shape of a travelling wave across the rings. Mids roll the clouds, with the view broadening and tilting across the musical phrase. At sharp angles the renderer filters out ring detail finer than a display pixel.
- **Midnight Manta** banks between the shafts of underwater light. Bass controls its wing stroke and the spectrum moves through markings attached to its skin. Perform → Show controls offers Fin stroke, Bank and Camera distance. Random Auto can use Wide glide on alternate visits. The portrait camera follows the bank of the wings.

Both use [frequency ranges as separate controls](https://docs.vidvox.net/vdmx/vdmx_plugins.html) and [phrase-length easing](https://resolume.com/support/envelopes) inside the composition. They use the existing palette and smooth clocks. Both are original procedural scenes.

On the Windows RTX 5070 Ti, the two 120-frame runs each measured 0.18 ms per frame at 1080p. A scratch render of the original 256-scene sample plus these two returned energy scores of 0.31 and 0.61 respectively, with motion 2/5 for each. Only the new ratings were added. The original sample remains fixed for comparisons.

### One scene across sixteen bars

In Perform, **Show controls → Formation** blends from the original movement at zero to the full choreography at one. In Random Auto, eligible visits alternate the ordinary preset with the original. Confirmed drops have their own treatment. Custom scene controls or assigned Looks take precedence. Choose **Timing → 16 bars** to see a complete cycle if no event intervenes.

| Scene | Ordinary preset | Drop preset | What develops during the shot |
|---|---|---|---|
| Spectrum | Twisting rings | High crown | Each frequency keeps its own bar height. The tips twist in opposite directions, fold into an iris and fan out. The camera rises to reveal the iris. |
| Bass Core | Wave petals | Rolling impact | A ridge rolls into a saddle and three lobes. Each kick still travels outwards from the centre of the plate. |
| Fluid | Ink ribbons | Broad plumes | Bass, mids and highs trace a ribbon, cross in a figure eight and drift into separate pools. The jets travel along the long axis of the frame. |

The four poses ease into one another over four bars each. They follow the smoothed musical clock and enter at its current phase. A return to the scene can therefore open mid-movement. No queue entry, FX roll or cut is needed to advance a pose.

For a repeatable check, run `trippin --snap spectrum_3d,basscore_3d,fluid_3d --snap-variation rotation --snap-at 1.2,7.6,15.2,22.8,30.4 --snap-size 640x360`. Repeat with `drop` and `360x640`. On the Windows development GPU, 120-frame 1080p rotation samples measured 0.39 ms for Spectrum, 0.33 ms for Bass Core and 0.21 ms for Fluid. These are isolated render timings. At defaults all 15 landscape PNGs matched the earlier preview byte for byte.

### Live timing, partial Looks and Auto effects

- **Resolume and Synesthesia** inspired individual scene durations. Use Timing under the live shot to subdivide or skip grid boundaries in Random Auto. Picking 16 bars on a four-bar Style keeps the music grid in place. An explicit duration replaces the usual camera or breakdown hold. Play Next can shorten the wait.
- **VDMX and Phosphor** inspired a smaller change within a shot. On an eligible four-bar line, Auto can blend to another colour within the Style's current mood over one bar. It needs at least four bars on either side of the change, except that a single-scene pool can hold indefinitely. Colour moves are at least eight bars apart. A move leaves the dancer, scene history, FX, queue and drop detection alone. Lasers, stage rigs, footage, cameras and the paired decks keep their own treatments.
- **Synesthesia** inspired selective recall. A Look can supply just its palette, effect or dancer through its context menu. Scene controls remain available for the matching native shot. These choices reuse the Look glide and existing cue recording.
- A driving preview holds through energy dips shorter than one beat. A real change to breakdown or a landing takes priority. Auto effects remember the previous two visible treatments. After two distortions, Off or Anamorphic gets the next shot if available. This also protects the shape of a dedicated drop variation.

The same seeded replay now sends both FX samplers the same draw on each cut. A run of four distorted shots counts as two overlapping triples. The restriction depends on the default pool including an undistorted choice. A DJ can still choose a distortion-only pool. The test does not measure artistic quality.

Across 16 runs with the one-beat preview hold, 3,746 scene changes included 1,964 distortions under the earlier FX policy and 1,733 under the new policy. Overlapping triples fell from 350 to zero. All 320 confirmed drops and 16 queued picks landed. Mean results per run were 137.7 distinct scenes, 19.4 neighbouring pairs with one of the four framing tags in common and a median repeat interval of 76.8 starts. Compared with the previous screen-time pass below, this favoured less similar neighbours at the cost of about one distinct scene per half hour.

In a separate live Windows check at about 128 BPM, changing Bass Core to eight bars gave a 15.06-second hold. Spectrum kept its own 16 bars and blended to coral during the shot. A dancer-only Look left the active scene, Auto palette and Auto FX in place. This was an isolated music test with external outputs off.

### Screen time and alternative shots (c851fb78)

Random Auto now remembers time on screen across Style changes. On repeat rounds it favours the less exposed half of equally used candidates. A shared stage, flight, analyser or character tag costs points even if the subject changes. The ordinary and drop versions of a scene share the same history.

CDJ and Decks get detail shots. Spectrum, Basscore, Chladni, Fluid and Tunnel each get a second treatment for regular cuts and another for confirmed drops. Custom controls take precedence over built-ins. Right-click a saved Look in Perform to offer its native controls for regular cuts or confirmed drops. Play Next, shows and direct scene selections keep their own controls.

Run `cargo test --release half_hour_sweep -- --ignored --nocapture` for the [16-seed replay](../../src/rotation_trace.rs). Mean results over the same half-hour test per seed, including the two-scene final minute, follow.

| Measure | First pass (876afdfb) | With screen time and framing |
|---|---:|---:|
| Starts | 233.6 | 235.8 |
| Distinct scenes | 137.3 | 139.1 |
| Neighbouring pairs sharing one of the four tags | 31.8 | 21.1 |
| Median distance between repeats, in starts | 72.3 | 77.3 |
| Most seconds on one scene | 70.4 | 59.5 |
| Most seconds on one scene before the forced final minute | 47.9 | 40.0 |

Both versions cut on all 320 confirmed drops and honoured all 16 queued picks. The tag count measures similar framing, not perceived sameness. Set `TRIPPIN_ROTATION_LOG=1` to trace actual changes during a set without recording audio.

### First pass (6f1e4e49)

The original single-seed comparison used the same [replay](../../src/rotation_trace.rs). The comparison ran the earlier mood fitter and FX sampler from `80e9016d` on the same updated pools and director. Both runs used 108,000 synthetic feature frames at 126 BPM, a repeating 16-bar breakdown and three-bar break between drops, a Play Next across a pool change, Dance then Party at 15 minutes, and a two-scene final minute. The replay exercises selection and timing, without GPU rendering or the dancer's random draws.

| Half-hour replay | Earlier picker | New picker |
|---|---:|---:|
| Scene starts | 244 | 235 |
| Distinct scenes | 105 | 134 |
| Median distance between repeats, in starts | 41 | 71 |
| Neighbouring pairs sharing stage, flight, analyser or character | 40 / 243 | 32 / 234 |
| Most time on one ID, total seconds | 45 | 57 |
| Confirmed drops with cuts | 20 / 20 | 20 / 20 |
| Drops landing on a rated scene below 0.53 | 1 | 0 |
| Play Next honoured | 1 / 1 | 1 / 1 |
| Changes with a named FX after compatibility filtering | 145 | 185 |

Longer camera holds trade some cuts for more time on a subject. The busiest ID accumulated more screen time. A blind listening comparison and M2 frame pacing remain field checks. The native [New Year controls and media guide](../../tools/nye/README.md) describe the ten-second fireworks finale, independent venue clock and off-air rehearsal. Use the separately supplied Alice clips. The countdown never enters the Style pools.

## What plays well together

I sampled six points from 1.2 to 16.2 seconds in 14 scenes at both 16:9 and 9:16. The examples below compare individual renders. Some pairs belong to different Styles.

| What I saw | What I would do in Auto |
|---|---|
| **Laser Fan** swings from two crossing fans into a concentrated sweep between 7.5 and 8.4 seconds. **Laser Show** sends the light up from the crowd. They share a subject, but the second formation of Fan changes the composition more than some scene cuts. | Let a rig play for eight bars on a steady groove. Try the new formation at bar five, with no cut lift. Honour drops and Play Next. The formation clock runs with the music, so inspect the upcoming cue rather than assuming the scene started at formation one. |
| **CDJ** and **Decks** both start wide on a dark booth. At 16.2 seconds one is tight on a jog wheel, the other low over the vinyl. The openings are especially hard to distinguish on a phone. | Space out booth shots. Give the camera time to get to the detail or offer a close starting angle for short holds. |
| **Ring Runner** and **Tunnel 3D** differ in material and colour. Both pull the eye down the same central axis. | After one flight, favour a lateral sweep or a changing silhouette. For a deliberate run of flights, carry the axis and avoid a flash or zoom on the join. |
| **Fluid 3D** goes from separate dye feeds to a marbled mass. The drumless sample keeps much more open space. **Chladni** bends a fine surface against black. **Aurora** keeps a readable horizon in both formats. | Use the empty space as part of the build. Hold Fluid as the feeds join. Let a change from a thin surface to a full room supply the impact. |
| **Stage Rig** changes its screen from rings to a spectrum to a wave. **Warehouse Haze** puts shafts across another wide, dark room. In portrait the centre panel dominates both. | Distinguish screen-led, light-led and booth shots within the broad `stage` tag. A screen change can carry a phrase without also changing the dancer, colour and FX. |
| **Particle Cube** and **Particle Knot** start as a cage and a loop. At full Kaleido 6 or 8 they both become centred radial flowers. | Track the visible treatment. Avoid a second radial treatment even when both the shader and the FX names changed. Leave space for the original silhouette. |

## What the GPU measured

[All 256 scene measurements and Style memberships](playback-sample.tsv) are included as tab-separated data. A blank shipped energy cell means unrated. On the synthetic groove, **CDJ and Decks both scored 0.03, Fluid 3D 0.52 and Tunnel 3D 0.76**. All four lack measured energy in the current file. Of 43 such scenes, 28 scored at or below 0.47 and 13 at or above 0.53, the edges of the two live mood windows. These are raw sample values before the live boost for thin lights and club rigs.

The score is relative to this pool. [The sampler](../../src/snap.rs) ranks average luminance change between pairs of frames (50%), brightness (25%) and colour spread (25%). It sampled 320×180 at 3, 5 and 7 seconds and again 34 ms later. A dark moving surface can score low. Chladni scored 0.21 with a separate structural motion rating of 5/5. Review those disagreements first. Do not replace shipped values wholesale or compare rankings from different pools as absolute measurements.

## How much the picker contributes

[Run the experiment](../../tools/playback_variety.py) with `python tools/playback_variety.py`. It reads the shipped catalogue and Style rules. In this snapshot there are 269 built-in scene files. On 31 December, removing seven camera scenes, five out-of-season entries and the blank timeline scene leaves **256**. This assumes all GPU tiers, no disabled scenes, no packs and compiled shaders. Winter 3D carries the seasonal tag but has no date entry in `SEASONS`.

Ten minutes at 126 BPM, 4/4, steady groove, starting on the grid with one eligible scene. No mood re-picks, drops, fills, operator actions or show cues. Main and calm counts describe separate pools. The simulation only plays the main one. Starts include the first scene. Current distinct IDs are the mathematical expectation for uniform random draws excluding the current scene and up to eight prior IDs. The three percentages are averages across 500 seeded runs each.

| Style | Main / calm | Starts | Distinct now | With bag | Adjacent overlap now / bag / bag + contrast |
|---|---:|---:|---:|---:|---:|
| Off | 256 / 256 | 20 | 19.8 | 20 | 8.0 / 8.2 / 0.3% |
| Dance / EDM | 103 / 36 | 79 | 58.5 | 79 | 17.5 / 17.8 / 2.9% |
| House & Techno | 68 / 37 | 40 | 33.3 | 40 | 14.7 / 14.8 / 1.3% |
| Pop | 45 / 20 | 79 | 40.0 | 45 | 0.5 / 0.6 / 0.0% |
| Rock | 87 / 44 | 79 | 55.4 | 79 | 10.0 / 9.8 / 1.4% |
| Hip-hop & R&B | 51 / 39 | 40 | 31.1 | 40 | 6.7 / 6.4 / 0.2% |
| Chill / Lounge | 52 / 53 | 20 | 18.8 | 20 | 0.2 / 0.3 / 0.0% |
| Party / Wedding | 63 / 23 | 79 | 48.4 | 63 | 26.5 / 27.1 / 16.7% |

A **bag** uses every eligible ID once before refilling. **Contrast** draws up to three unused candidates and prefers one that shares none of `stage`, `flight`, `analyser` or `character` with the current shot. Only the winner is consumed. Overlap means a neighbouring pair shares at least one of those four tags. The rule directly optimises that measure. It misses radial abstract shapes and can penalise genuinely different subjects. Pop's low score says little about its organic scenes. Party has 32 stage scenes out of 63, so reserving alternatives for later matters. Compare actual output before shipping.

**31 scenes miss every named Style**, including both main and calm pools here. Chladni, Spectrum 3D, Trefoil Cable, Through Bore and several particle scenes are among them. They remain available with Style off and by direct selection. Before adding a pack, audition Chladni and Spectrum 3D as Dance answers and Through Bore as a House alternative. Use the existing `Pool.ids` exceptions in [styles.json](../../shaders/styles.json) for individual matches. Check the remaining list with the owner instead of widening a tag across all Styles.

## What to borrow

These are vendor-documented features. I did not run competing products side by side.

| Reference | Useful behaviour | Trippin adaptation |
|---|---|---|
| [Resolume Autopilot](https://resolume.com/support/autopilot) | Bag randomisation, clip actions and different durations at layer, group and composition level. | Keep a history of what aired. Give scenes a preferred hold and let the director choose between a new subject and an internal change. |
| [VDMX Cue List](https://docs.vidvox.net/vdmx/vdmx_plugins) and [NYE workflow](https://vdmx.vidvox.net/tutorials/how-to-do-a-new-years-eve-countdown) | Separate timing sources, cue actions and a choice of automated or performer-led countdown. | Use bars for performance changes and venue time for midnight. Provide one rehearsal control and a manual start for an MC. |
| [Phosphor VJ](https://phosphorvj.com/docs/) | Generates variations, advances columns on bars and adds a surprise on drops. | Store two or three hand-tuned variations of a strong scene. Reserve one unseen wide or high-motion variation for a confirmed drop. |
| [Phosphor Visualizer](https://getphosphor.com/windows/) | Music-matched Autopilot with phrase changes and simple controls. | Keep the experience one-click. Put the expected change and its reason beside Next. Both Phosphor products are included because the name is ambiguous. |
| [Synesthesia playlists and presets](https://www.synesthesia.live/docs/manual/presets.html) | Scene and preset pairings, selective recall, timed items and breakdown/drop transitions. | Extend saved Looks with optional native scene controls. Recall just the camera or material while preserving the current palette, dancer and source. |

## What to build first

1. **Make one decision when the cut lands.** [Director](../../src/director.rs) holds a preview pick. In [the render loop](../../src/main.rs), the Style pool switches before `dir.update`, but `repick_for_mood` runs afterwards. A sudden drop can consume a stale pick or a generic fallback before the hot filter runs. Test the actual cut frame. Keep Play Next, Manual, Static, ordered playback and explicit timeline cues authoritative. Preserve disabled, missing-media, seasonal, GPU and camera filters. Fix the all-filtered fallback in `allowed_scenes` separately so an empty list cannot silently restore everything.
2. **Use a bag within the mood that fits.** Keep separate main and breakdown histories by Style. Reconcile by stable scene name when the list changes. Sharing a short global history prevents a scene from reappearing immediately across pools. Consume only on air. If the remaining bag has no musical fit, reopen the least recently aired suitable choices. Keep the existing weighting for unrated scenes. Relax contrast first in tiny pools, then history, then hold if only one scene is usable. Never force a calm scene onto a drop to finish a bag.
3. **Use motion and framing.** [AI shows](../../src/ai.rs) already consider visible motion and rest recent headliners across songs. Live fitting mainly uses energy. All 256 have motion scores and 43 lack a measured energy entry. In particular, Decks (motion 1), CDJ (2), Fluid 3D (4) and Tunnel 3D (5) can all pass the unrated check. Use motion as a tie-breaker. Pilot a short list of subject, framing and travel annotations on the common pairs above. Let an intentional chorus reprise return with a different shot. Avoid penalising authored callbacks in the editor.
4. **Change one thing on an ordinary boundary.** The default 16-bar grid gives way to 4, 8 or 16 bars by Style. Breakdowns get longer holds. Drops, confirmed breakdowns, surges, vocal passages and fills can intervene. Keep those signals. Let an internal formation, camera or palette answer count as a change, without calling `cut_to` or consuming the queue. A hard cut on a drop and an occasional short dissolve into calm are enough for a first pass. The eight [timeline transitions](../../src/timeline.rs) currently belong to shows or previews.
5. **Select compatible FX before rolling.** Of 13 named [FX](../../src/config.rs), only Anamorphic survives the clean-scene rule alongside Off. With the default skip list and Auto FX enabled, nine of eleven possible entries are distortions. The renderer drops them on clean scenes, while status can still name the requested effect. Filter first and report the effective result. Remove the current effect before sampling. Today rolling Kaleido 6 while it is active advances to Kaleido 8, giving the latter two slots out of eleven. Group related transforms and give them a rest. Auto FX and accents start disabled, Party enables Auto FX. When enabled, [accents](../../src/accent.rs) roll 40% on eligible driving cuts from 16 overlays. [Auto Echo](../../src/echo.rs) rolls 30% and holds through calm where allowed. Coordinate them with the dancer and cut lift. Preserve the flight, clean-scene and photosensitivity protections.

**First listening test.** Replay the same 30-minute feature trace through both policies including a long breakdown, repeated choruses, a double drop, a Style switch and a two-scene pool. Record actual time on air, repeat distance, consecutive subjects, visible FX, missed arrivals and overrides. Watch both outputs without policy labels at phone size. Reject more variety if it weakens a landing, consumes a queued scene early or costs a frame. Use the [Paradise review](paradise-show-review.md) for an authored regression case.

## New Year's Eve takeover

**Arm once for a displayed date, venue zone and time.** Default to the machine's local zone and the next 1 January. Offer a time override, off-air rehearsal, Cancel and an explicit MC start. Keep this out of random rotation. [Fireworks](../../shaders/scenes/fireworks.wgsl) can already rotate from 28 December through 2 January. The [seasonal check](../../src/config.rs) uses UTC dates and some Styles exclude seasonal scenes. Neither is a midnight trigger.

| Venue clock | Audience sees |
|---|---|
| 23:59:30 | Normal show continues. Privately prepare the fireworks, digits and next year. Confirm readiness on the panel. |
| 23:59:50–59 | Take over on the first frame at or after the start. Dark harbour, a thinning gold ring, high-contrast 10 through 1. Keep the centre clear. Music can move the reflections and outer sparks. |
| 00:00:00 | Reveal the incoming year and Happy New Year immediately. Force a fresh burst even in silence. No waiting for a downbeat and no extra zero. |
| After midnight | Let the year read for at least six seconds, then return on the next downbeat with a two-second timeout. A longer celebration can be optional. |

Resolve the target to a single instant when arming. Derive the digit from the ceiling of seconds remaining each frame. Skip elapsed numbers on a late wake. Persist the target and fired or cancelled state so a clock correction or restart cannot replay the same event. A late restart within the active window should resume its current phase. After expiry, show nothing. Provide an output-latency adjustment and show the resolved time to the operator. A stream's distribution delay is separate from projector latency.

Use a temporary output override shared by the window, recording and broadcast paths. Keep analysis, show time and follow-live running underneath. Hide dancer, camera, lyrics, ticker, FX, echo and automatic flashes. Respect blackout, master level, cancel and the safety limiter. Hold Auto's queue, then return to the current show position or the held live scene with a fresh timing window. Require explicit arming over Manual or an authored show. Never write temporary choices into the DJ's settings.

Before release, test with an injected clock at fractional seconds around both boundaries, in a non-UTC zone, through loss of audio, missed frames, restart, backward correction, cancellation, blackout and an active show. Check both orientations, output taps and cold start on Windows and M2.

## Live controls implemented on 31 December 2026

Perform now has a Live desk alongside Library and Pads. See the [operator
guide](../../README.md) for the controls. The playing scene, private selection
and committed take are separate. An explicit take temporarily holds Auto and
uses a fixed beat target on the downbeat or phrase grid. Selecting another
scene cancels the pending take. A beat counter reset, a frame gap over two
seconds or missing the target by more than a beat disarms it. Manual cuts
and authored takeovers have priority. Previewing a scene does not consume a pick from Auto.

The mixer starts at 50% on all four controls. Variety first respects scene
eligibility, music, usage rounds and subject cooldown. At the favourite end
it favours starred candidates that survived those checks. At the other end
it prefers the candidates with less screen time, keeping ties. Pace scales
the Style's phrase length in musical steps. Energy changes motion drive
and intensity. Complexity scales effects, accents and echo. Layer locks,
Clean and rehearsal are temporary. The decision recorder stores elapsed
milliseconds and stable scene, palette, effect, dancer and scene control
values. Playback follows the current audio and skips unavailable scenes.

The 512×288 monitors refresh at up to 15 fps while Perform is visible.
The private renderer uses its own resources and a bounded video worker.
The programme monitor repeats the composite on the GPU. The optional GPU
timer estimates render work against a 16.67 ms frame, excluding CPU and
display waits. It cannot predict decoder, shader compilation or device
stalls. Confirm headroom on M2 and check pickup with physical controllers
before a live show.

### Live controls and longer sets · 31 December 2026

Named layouts store the resolved assignments across all 48 pads plus desk
presentation. Smart collections store filter criteria and follow ratings and
recent play history. Colour comes from catalogue descriptions. Movement uses
the measured motion ratings. Neither needs a readback of the live output.

With **Anticipate builds** enabled a sustained rise can prepare a hotter shot
after two beats. It has no authority to cut or replace an operator selection.
**Contrast colour and framing** breaks ties within the musically suitable
shortlist using flight, subject tags, movement and broad colour families.
The four presets change the Style mixer. The new Auto options remain separate.

The optional GPU control waits for a cut after two seconds above 15.3 ms or
eight seconds below 9 ms. It steps between 100%, 85% and 70% of the starting
scale. On that cut the previous render targets are gone, so skip the
dissolve. A failed device or stalled analyser can retry at five-second
intervals even if intentional silence had backed off for five minutes.
The preloader requests the first frame of an upcoming video while the base
scene is not video. Only one programme video worker is needed.

The deterministic 30-minute comparison used seed 20261231, rise detection
and contrast on the same scene sample. Each run honoured the queued override,
caught all 20 drop events, and logged zero consecutive identical named motifs
and zero runs of three distortions. A motif can return after one other shot.
The last minute deliberately restricts the pool to Laser Show and Ring Runner.
Cinematic had seven repeat visits and some were close together.

| Preset | Scene starts | Distinct scenes | Motif returns after one other shot |
| --- | ---: | ---: | ---: |
| Relaxed | 140 | 114 | 6 |
| Club | 233 | 137 | 12 |
| Festival | 434 | 143 | 32 |
| Cinematic | 101 | 94 | 4 |

Reproduce with `cargo test --release rotation_trace:: -- --ignored --nocapture`.
These are accelerated director simulations. Actual visual timing needs a live
music check, particularly the short returns and the faster Festival pacing.

## Verification notes

- Windows release suite after adding Live controls passed 466 tests with
  eight ignored by default. Also ran the 16-seed rotation sweep, preset
  comparison and local Alice media checks. Verified drag to assign,
  saving all 48 assignments, combining and recalling filters and a private
  New Year rehearsal on Windows. The 2027 reveal left the programme playing.
  Landscape and portrait playback each delivered 1,200 unique frames in
  the timed test. Local loopback was quiet with occasional buffer errors.

- The Live desk passed 455 Windows release tests, with seven ignored by
  default. The separate 16-seed half-hour sweep passed. The isolated
  Windows run used a silent 120 BPM clock, with occasional audio stream
  rebuilds. Checked a next-bar handover, a private Kaleido audition and
  decision replay after restart. The late-take safeguard has synthetic
  reset and missed-target tests. Physical MIDI and a live DJ set remain
  hardware checks.

- Windows RTX 5070 Ti, Vulkan. Used a release build with existing local Whisper libraries after the nested CMake compiler probe failed. The temporary build-script change was reverted. No macOS build or live DJ set was tested.
- `--snap` used the synthetic 126 BPM groove. Checked 640×360 and 360×640 at 1.2, 4.2, 7.5, 8.4, 12.2 and 16.2 seconds. Also sampled drumless Aurora, Fluid 3D and Laser Show, full-strength Kaleido 6 and 8, and native neon digits on Fireworks. The standalone 2027 preview uses a larger, fixed type treatment composited over rendered Fireworks. It illustrates the final ten seconds and six-second reveal. It has no live clock or audio.
