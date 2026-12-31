"""Model ten minutes of steady Auto playback. See docs/design/playback-variety.md.

This is a catalogue experiment, independent of the renderer and user settings.
Run with Python 3.10+ from any directory. No external dependencies.
"""

import json
import random
from pathlib import Path
from statistics import mean

SHADERS = Path(__file__).resolve().parents[1] / "shaders"
# config::SEASONS on Dec 31 with Seasonal set to Auto. Winter 3D has a
# seasonal tag but is not date-gated. Camera off, all GPU tiers, no packs.
SKIP = {"void", "halloween", "christmas", "drone_xmas", "xmas_icons", "xmas_snowflakes"}
FAMILIES = {"flight", "stage", "analyser", "character"}


def load(name):
    return json.loads((SHADERS / f"{name}.json").read_text(encoding="utf-8-sig"))


def matches(name, tags, pool):
    return name in pool.get("ids", []) or (
        not tags.intersection(pool.get("exclude", []))
        and tags.issuperset(pool.get("require", []))
        and (not pool.get("include") or bool(tags.intersection(pool["include"])))
    )


def expected_unique(n, starts):
    # Director::pick_next excludes the current ID and up to 8 prior IDs.
    # Until the window fills, all starts are distinct. Each still-unseen
    # ID is then available at every draw with probability 1/(n-window).
    window = 1 + min(n // 2, 8)
    if starts <= window or n <= window:
        return min(starts, n)
    left = n - window
    return n - left * (1 - 1 / left) ** (starts - window)


def trial(families, starts, policy, seed):
    rng = random.Random(seed)
    pool = list(families)
    window = 1 + min(len(pool) // 2, 8)
    played = []
    bag = set()
    adjacent = 0
    for _ in range(starts):
        recent = set(played[-window:])
        available = [s for s in pool if s not in recent]
        if policy != "current":
            if not bag:
                bag.update(pool)
            available = [s for s in available if s in bag]
            # At refill the last window stays blocked. By the time the
            # blocked IDs are needed they have aged out in these pools.
            assert available, "Bag exhausted inside the recent window"
        previous = families[played[-1]] if played else set()
        if policy == "contrast":
            # Prefer a different subject when one of three draws offers it.
            choices = rng.sample(available, min(3, len(available)))
            pick = min(choices, key=lambda s: bool(families[s] & previous))
        else:
            pick = rng.choice(available)
        adjacent += bool(previous & families[pick])
        bag.discard(pick)
        played.append(pick)
    return len(set(played)), 100 * adjacent / (starts - 1)


def main():
    tags = {name: set(ts) for name, ts in load("scene_tags").items()}
    files = sorted(p.stem for p in (SHADERS / "scenes").glob("*.wgsl"))
    names = [s for s in files if s not in SKIP and not s.startswith("camera_")]
    styles = load("styles")
    outside = [s for s in names if not any(
        matches(s, tags[s], style[key])
        for style in styles for key in ("scenes", "calm_scenes")
    )]
    print(f"{len(files)} files, {len(names)} eligible, "
          f"{len(set(names) & load('scene_motion').keys())} motion ratings, "
          f"{len(set(names) - load('scene_energy').keys())} missing energy ratings")
    print("Style | main | calm | starts | expected IDs | bag IDs | adjacent % current/bag/contrast")
    for style in [{"id": "off"}] + styles:
        def select(key):
            return [s for s in names if matches(s, tags[s], style.get(key, {}))]

        pool = select("scenes")
        calm = select("calm_scenes")
        assert min(len(pool), len(calm)) >= 4, "Model needs Style widening"
        assert len(pool) >= 2 * (1 + min(len(pool) // 2, 8)), "Model needs small-pool fallback"
        families = {s: tags[s] & FAMILIES for s in pool}
        bars = style.get("director", {}).get("phrase_bars", 16)
        starts = 1 + (126 * 10) // (4 * bars)
        expected = expected_unique(len(pool), starts)
        overlaps = []
        for policy in ("current", "bag", "contrast"):
            ids, pairs = zip(*(trial(families, starts, policy, seed) for seed in range(500)))
            if policy == "current":
                assert abs(mean(ids) - expected) < 0.75
            else:
                assert min(ids) == max(ids) == min(starts, len(pool))
            overlaps.append(f"{mean(pairs):.1f}")
        print(style["id"], len(pool), len(calm), starts, f"{expected:.1f}",
              min(starts, len(pool)), "/".join(overlaps), sep=" | ")
    print(f"Outside all named Styles ({len(outside)}):", ", ".join(outside))


if __name__ == "__main__":
    main()
