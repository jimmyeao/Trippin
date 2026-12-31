# New Year's Eve overlay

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
