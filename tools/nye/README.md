# New Year's Eve in Trippin

1. Copy `NYE-Alice-Landscape.tvid` and `NYE-Alice-Portrait.tvid` into
   `%APPDATA%\Trippin\nye` on Windows or
   `~/Library/Application Support/Trippin/nye` on macOS. A portable setup
   uses `nye` beside its local `trippin.json`. Alternatively paste the
   folder path under **Perform → New Year countdown · Set up**. The gold
   button is above the Looks row in both Library and Pads. Leave the path
   blank for automatic discovery. Both orientations are required.
2. Check the computer clock. The default is the next 1 January at local
   midnight, with the UTC offset for that date. For another venue enter its
   local date, time and offset, for example `2032-01-01 00:00:00 +05:30`.
   The year comes from this field, including during rehearsal and MC starts.
   Positive output delay advances playback to compensate for a projector.
   Streaming distribution delay is separate.
3. **Rehearse off air** previews in the panel only. Select portrait to check
   the vertical framing. Finish or cancel the rehearsal before arming.
4. **Arm once** saves the resolved event to `nye.json` in the data directory.
   Keep Trippin running. Thirty seconds before the reveal, both films prepare
   in the background. Look for **Ready**. A late start skips elapsed numbers.
   **Start live now** instead runs the full countdown as soon as both films
   are ready. Cancel a scheduled event before starting manually.
5. The cue takes over the window and output tap even during shows or Manual.
   Blackout, master level and the safety limiter remain in effect. Fireworks
   run for ten seconds, then the year holds until the next downbeat for at
   most two more seconds. In silence it clears at ten seconds. **Cancel
   countdown** returns immediately. Arm again for a new event.

To build the two seekable 720p60 clips from the separately supplied
1080p60 MP4s, run `python tools/nye/pack.py <folder-with-masters>` with
Pillow and FFmpeg (or imageio-ffmpeg). The packer preserves all 1,200 frames
per film, including the boundary at frame 600. Runtime playback needs no
external codec. The movies and schedule stay out of Git.

## Standalone OBS alternative

Use only one automatic source for a show. A browser source above Trippin
has its own clock and blackout controls.

Open **preview.html** for a 20-second rehearsal. Click or press Space to replay. The preview uses the year of the upcoming local New Year. The automatic page stays transparent until the show.

## Use over Trippin in OBS

1. Keep both HTML files and both videos in one local folder. The recordings are supplied separately from Git.
2. Add a Browser Source above the Trippin output, enable Local file and select **overlay.html**. Use 1920 × 1080 or 1080 × 1920. The page chooses the film from the source dimensions at load.
3. Check the computer's time and time zone against the venue clock. Leave the source active and visible. To cancel, hide the source. The page follows the computer's clock, including when a stream has distribution delay.

The page cuts in at 23:59:50 on 31 December and clears at 00:00:10. Trippin keeps playing underneath. The overlay has no audio. It is independent of Trippin's transport, blackout and output controls. For a blackout, hide this source too.

## Asset contract

| File | Frame |
|---|---|
| `NYE-Alice-Landscape.mp4` | 1920 × 1080 |
| `NYE-Alice-Portrait.mp4` | 1080 × 1920 |

Each video has ten one-second digits from 10 to 1, then ten seconds of fireworks with a greeting and a clear space for the year. The **year is drawn at playback** from the scheduled 1 January. A plain video player shows the reusable master without a year.

A late source joins at the elapsed time. If the movie is unavailable or stalls, the page can show the clock and year on a dark background. To check a future year, test a simulated local time in a browser test context. Leave the venue machine's clock alone.
