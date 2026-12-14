"""What Whisper hears sung in a song: the helper Trippin runs when lyrics
are placed by ear (Settings > Stream > Lyrics, "Place by ear"; src/whisper.rs).

    python tools/lyrics_whisper.py <audio> <out.json> [--model turbo]

Separates the vocals with Demucs (htdemucs), transcribes them with Whisper
(word timestamps, English) and writes
    {"model": "...", "words": [{"t0": s, "t1": s, "text": "...", "p": 0..1}, ...],
     "vocal": [rms every 0.1 s of the separated vocal], "hop": 0.1}
Trippin caches the answer per file and does the lyric matching itself.
A development bridge: needs Python with torch (CUDA if available),
openai-whisper and demucs on this machine; models download on first use.
"""

import argparse
import json
import os
import sys
import warnings

warnings.filterwarnings("ignore")

# Progress for Trippin's editor: "PROGRESS <0..1>" lines on stdout. The
# separation is the first 40%, the transcription the rest; both report
# through tqdm, which is swapped for this counter.
STAGE = [0.0, 0.4]


def say(x):
    print(f"PROGRESS {min(max(x, 0.0), 1.0):.3f}", flush=True)


class Counter:
    def __init__(self, iterable=None, total=None, **_):
        self.it = iterable
        self.total = total if total else (len(iterable) if iterable is not None and hasattr(iterable, "__len__") else 1)
        self.n = 0

    def __iter__(self):
        for x in self.it:
            yield x
            self.update(1)

    def __enter__(self):
        return self

    def __exit__(self, *a):
        return False

    def update(self, n=1):
        self.n += n
        a, b = STAGE
        say(a + (b - a) * min(1.0, self.n / max(self.total, 1)))

    def close(self):
        pass


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("audio")
    ap.add_argument("out")
    ap.add_argument("--model", default="turbo")
    a = ap.parse_args()

    import librosa
    import numpy as np
    import torch
    import whisper
    from demucs.apply import apply_model
    from demucs.pretrained import get_model

    import tqdm

    tqdm.tqdm = Counter
    say(0.0)
    dev = "cuda" if torch.cuda.is_available() else "cpu"
    sep = get_model("htdemucs")
    sep.to(dev).eval()
    wav, _ = librosa.load(a.audio, sr=sep.samplerate, mono=False)
    if wav.ndim == 1:
        wav = np.stack([wav, wav])
    x = torch.tensor(wav, dtype=torch.float32)
    ref = x.mean(0)
    mu, sd = ref.mean(), ref.std() + 1e-8
    with torch.no_grad():
        out = apply_model(sep, ((x - mu) / sd)[None], device=dev, split=True, overlap=0.25, progress=True)[0]
    out = out * sd + mu
    v = out[sep.sources.index("vocals")].mean(0).cpu().numpy()
    # How loud the vocal is every 0.1 s: when something is sung, even where
    # Whisper can't make out the words (a vocoded or pitched vocal).
    hop = int(sep.samplerate * 0.1)
    vocal = [round(float(np.sqrt(np.mean(v[i : i + hop] ** 2))), 4) for i in range(0, len(v), hop)]
    del sep, out
    if dev == "cuda":
        torch.cuda.empty_cache()
    v16 = librosa.resample(v, orig_sr=44100, target_sr=16000).astype(np.float32)

    STAGE[0], STAGE[1] = 0.4, 1.0
    say(0.4)
    model = whisper.load_model(a.model, device=dev)
    r = model.transcribe(
        v16,
        language="en",
        word_timestamps=True,
        condition_on_previous_text=False,
        no_speech_threshold=0.5,
        compression_ratio_threshold=2.2,
        temperature=(0.0, 0.2, 0.4),
        verbose=False,
    )
    words = []
    for seg in r["segments"]:
        for w in seg.get("words", []):
            t = w["word"].strip()
            if t:
                words.append({"t0": round(w["start"], 3), "t1": round(w["end"], 3), "text": t, "p": round(w.get("probability", 0.0), 3)})
    tmp = a.out + ".part"
    with open(tmp, "w", encoding="utf-8") as f:
        json.dump({"model": a.model, "words": words, "vocal": vocal, "hop": 0.1}, f)
    os.replace(tmp, a.out)
    print(f"{len(words)} words heard", file=sys.stderr)


if __name__ == "__main__":
    main()
