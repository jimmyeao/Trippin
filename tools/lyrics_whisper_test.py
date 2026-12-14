"""Measure Whisper against Trippin's lyric placement, line by line.

For each track:
  1. `trippin --lyrics <file>` prints where Trippin puts each lyric line
     today (LRCLIB/tag timings, slid onto the file by one offset).
  2. Demucs (htdemucs) separates the vocals; Whisper transcribes them with
     word timestamps (and, with --mix, the full mix too, for comparison).
  3. The lyric words are aligned to Whisper's words in order (difflib), so
     each line gets the time Whisper heard it sung.
  4. A judge independent of both: the separated vocal's loudness rising at
     the line's start (vocal level in the second after vs the half second
     before). Where the two disagree, the start that sits on a rise wins.

Prints a per-line table and a summary per track; writes the transcripts and
a TSV next to --out. Offline tool: needs torch (CUDA if available),
openai-whisper and demucs; downloads their models on first use.

  python tools/lyrics_whisper_test.py --trippin target/release/trippin.exe \
      --out scratch/whisper track1.mp3 track2.flac ...
"""

import argparse
import difflib
import hashlib
import os
import re
import subprocess
import sys
import time

import numpy as np


def norm(w):
    return re.sub(r"[^a-z0-9']", "", w.lower().replace("’", "'")).strip("'")


LINE = re.compile(r"^\s*(\d+\.\d+)-\s*(\d+\.\d+)\s+bar\s+[\d.]+\s+(.*?)\s{2,}")


def trippin_lines(exe, path):
    out = subprocess.run([exe, "--lyrics", path], capture_output=True, text=True, encoding="utf-8", errors="replace")
    head, lines = [], []
    for l in out.stdout.splitlines():
        m = LINE.match(l)
        if m:
            lines.append((float(m.group(1)), float(m.group(2)), m.group(3).strip()))
        elif len(lines) == 0:
            head.append(l.strip())
    return head, lines


def vocals(path, cache, dev):
    key = hashlib.sha1(os.path.abspath(path).encode("utf-8")).hexdigest()[:16]
    f = os.path.join(cache, key + ".vocals.npy")
    if os.path.exists(f):
        return np.load(f)
    import librosa
    import torch
    from demucs.apply import apply_model
    from demucs.pretrained import get_model

    model = get_model("htdemucs")
    model.to(dev).eval()
    wav, sr = librosa.load(path, sr=model.samplerate, mono=False)
    if wav.ndim == 1:
        wav = np.stack([wav, wav])
    x = torch.tensor(wav, dtype=torch.float32)
    ref = x.mean(0)
    x = (x - ref.mean()) / (ref.std() + 1e-8)
    with torch.no_grad():
        out = apply_model(model, x[None], device=dev, split=True, overlap=0.25, progress=False)[0]
    out = out * (ref.std() + 1e-8) + ref.mean()
    v = out[model.sources.index("vocals")].mean(0).cpu().numpy()
    v16 = librosa.resample(v, orig_sr=model.samplerate, target_sr=16000).astype(np.float32)
    np.save(f, v16)
    return v16


def transcribe(model, audio):
    r = model.transcribe(
        audio,
        language="en",
        word_timestamps=True,
        condition_on_previous_text=False,
        no_speech_threshold=0.5,
        compression_ratio_threshold=2.2,
        temperature=(0.0, 0.2, 0.4),
        verbose=None,
    )
    words = []
    for seg in r["segments"]:
        for w in seg.get("words", []):
            n = norm(w["word"])
            if n:
                words.append((w["start"], w["end"], n, w.get("probability", 0.0), w["word"].strip()))
    return words


def align(lines, words):
    """Each lyric line's start as Whisper heard it, in order (None = not heard)."""
    lw, owner, pos = [], [], []
    for i, (_, _, text) in enumerate(lines):
        ws = [norm(w) for w in text.split()]
        ws = [w for w in ws if w]
        for k, w in enumerate(ws):
            lw.append(w)
            owner.append(i)
            pos.append(k)
    ww = [w[2] for w in words]
    sm = difflib.SequenceMatcher(a=lw, b=ww, autojunk=False)
    hit = [None] * len(lw)
    for a, b, n in sm.get_matching_blocks():
        for k in range(n):
            hit[a + k] = b + k
    res = []
    for i, (_, _, text) in enumerate(lines):
        idx = [j for j in range(len(lw)) if owner[j] == i]
        got = [(pos[j], words[hit[j]]) for j in idx if hit[j] is not None]
        if not idx:
            res.append((None, 0.0))
            continue
        share = len(got) / len(idx)
        if not got or share < 0.5:
            res.append((None, share))
            continue
        # The start: the first heard word, less ~0.3 s for each word before it.
        k, w = got[0]
        res.append((w[0] - 0.3 * k, share))
    matched = sum(h is not None for h in hit)
    return res, matched, len(lw)


def rise(v, t):
    """How much the vocal comes in at t: level in [t, t+1] over [t-0.5, t]."""
    sr = 16000
    a, b, c = int(max(0, t - 0.5) * sr), int(max(0, t) * sr), int(max(0, t + 1.0) * sr)
    if c <= b or b <= a:
        return 0.0
    pre = np.sqrt(np.mean(v[a:b] ** 2) + 1e-10)
    post = np.sqrt(np.mean(v[b:c] ** 2) + 1e-10)
    return float(20 * np.log10(post / pre))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("files", nargs="+")
    ap.add_argument("--trippin", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--model", default="turbo")
    ap.add_argument("--mix", action="store_true", help="also transcribe the full mix")
    args = ap.parse_args()
    os.makedirs(args.out, exist_ok=True)
    import torch
    import whisper

    dev = "cuda" if torch.cuda.is_available() else "cpu"
    model = whisper.load_model(args.model, device=dev)
    tsv = open(os.path.join(args.out, "lines.tsv"), "a", encoding="utf-8")
    for path in args.files:
        name = os.path.splitext(os.path.basename(path))[0]
        head, lines = trippin_lines(args.trippin, path)
        print(f"\n=== {name}")
        for h in head[:2]:
            print("   ", h)
        if not lines:
            print("    no timed lyrics from Trippin; transcription only")
        t = time.time()
        v = vocals(path, args.out, dev)
        t_sep = time.time() - t
        t = time.time()
        words = transcribe(model, v)
        t_asr = time.time() - t
        with open(os.path.join(args.out, name + ".vocals.txt"), "w", encoding="utf-8") as f:
            f.write("\n".join(f"{w[0]:7.2f} {w[3]:.2f} {w[4]}" for w in words))
        print(f"    separation {t_sep:.1f} s, transcription {t_asr:.1f} s, {len(words)} words heard")
        if args.mix:
            import librosa

            mw = transcribe(model, librosa.load(path, sr=16000, mono=True)[0].astype(np.float32))
            _, mm, mn = align(lines, mw) if lines else (None, 0, 1)
            print(f"    full mix (no separation): {mm}/{mn} lyric words heard")
        if not lines:
            continue
        res, matched, total = align(lines, words)
        print(f"    lyric words heard: {matched}/{total} ({100 * matched / max(1, total):.0f}%)")
        extra = len(words) - matched
        print(f"    heard words not in the lyrics: {extra}")
        deltas, wins, lost = [], {"trippin": 0, "whisper": 0, "tie": 0}, 0
        print(f"    {'trippin':>8} {'whisper':>8} {'delta':>6} {'heard':>5} {'rise T':>6} {'rise W':>6}  line")
        for (t0, _, text), (wt, share) in zip(lines, res):
            rt = rise(v, t0)
            if wt is None:
                lost += 1
                print(f"    {t0:8.2f} {'-':>8} {'':>6} {share:5.0%} {rt:6.1f} {'':>6}  {text[:48]}")
                tsv.write(f"{name}\t{t0:.2f}\t\t\t{share:.2f}\t{rt:.1f}\t\t{text}\n")
                continue
            d = wt - t0
            deltas.append(d)
            rw = rise(v, wt)
            if abs(d) > 0.5:
                wins["whisper" if rw > rt + 1.0 else "trippin" if rt > rw + 1.0 else "tie"] += 1
            flag = " <" if abs(d) > 1.0 else ""
            print(f"    {t0:8.2f} {wt:8.2f} {d:+6.2f} {share:5.0%} {rt:6.1f} {rw:6.1f}  {text[:48]}{flag}")
            tsv.write(f"{name}\t{t0:.2f}\t{wt:.2f}\t{d:.2f}\t{share:.2f}\t{rt:.1f}\t{rw:.1f}\t{text}\n")
        if deltas:
            a = np.abs(deltas)
            print(
                f"    lines heard {len(deltas)}/{len(lines)}; |delta| median {np.median(a):.2f} s, "
                f"<=0.5 s {np.mean(a <= 0.5):.0%}, >1 s {np.sum(a > 1.0)}; "
                f"disagreements (>0.5 s) the vocal favours: {wins}"
            )
    tsv.close()


if __name__ == "__main__":
    main()
