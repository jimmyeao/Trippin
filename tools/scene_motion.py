"""Rate visible movement separately from scene colour and brightness.

Run in the repository with the packs available and the standard snap groove:
  trippin --snap all --snap-at 1.2,1.35,1.6,2.7,2.85,3.1,4.2,4.35,4.6 --snap-size 288x162 --snap-bench 0 --snap-out snaps/motion
  python tools/scene_motion.py snaps/motion shaders/scene_motion.json

The result is a relative measure of picture change, not an optical flow
estimate. Exclude external camera feeds and blank fade frames. New scenes
and packs without a measurement get no motion advice until the next run.
"""
import argparse
import json
from pathlib import Path

import numpy as np
from PIL import Image


def structure(path):
    with Image.open(path) as image:
        # Pool pixels to suppress grain, fine texture and isolated hot pixels.
        y = np.asarray(image.convert("L").resize((72, 40), Image.Resampling.BOX),
                       dtype=np.float32) / 255.0
    y -= y.mean()
    # A uniform gain or lift should not look like travel across the frame.
    return y / max(float(y.std()), 0.045)


def change(frames):
    samples = []
    for i in (0, 3, 6):
        # Two time scales give both rapid and broad, slower moves a vote.
        a, b, c = frames[i:i + 3]
        samples.append(0.5 * (np.abs(a - b).mean() + np.abs(a - c).mean()))
    return float(np.median(samples))


def ratings(folder):
    values = {}
    for first in sorted(folder.glob("*_0.png")):
        scene = first.stem[:-2]
        if scene == "void" or scene.startswith("camera_"):
            continue
        frames = [structure(folder / f"{scene}_{i}.png") for i in range(9)]
        if any(frame.any() for frame in frames):
            values[scene] = change(frames)
    if not values:
        raise ValueError("No reference scenes found")
    levels = np.quantile(list(values.values()), [0.2, 0.4, 0.6, 0.8])
    return {name: 1 + int(np.searchsorted(levels, score))
            for name, score in values.items()}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("frames", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    args.output.write_text(json.dumps(ratings(args.frames), indent=2) + "\n",
                           encoding="utf-8")
