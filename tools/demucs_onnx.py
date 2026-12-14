"""Export Demucs htdemucs as an ONNX graph Trippin runs on rten (src/separate.rs).

    python tools/demucs_onnx.py out/htdemucs_vocals.onnx [--check song.flac]

The STFT and its inverse stay outside the graph (ONNX has no complex
numbers): the graph takes one 7.8 s segment as
    spec [1, 4, 2048, 336]  the mixture's STFT, real/imag as channels (cac)
    mix  [1, 2, 343980]     the mixture itself (the time branch)
and returns the *vocals* only, as
    zv   [1, 4, 2048, 336]  the vocal STFT (real/imag channels; Rust inverts it)
    xv   [1, 2, 343980]     the time branch's vocal waveform (added to that)
Everything else (normalisation, both branches, the cross transformer) is the
model's own code. Weights: Demucs v4 (MIT, Meta), from demucs.pretrained.
--check runs the graph on onnxruntime against demucs itself on a song.
"""

import argparse
import math
import sys

import torch
from torch import nn


class Core(nn.Module):
    def __init__(self, m):
        super().__init__()
        self.m = m
        self.vi = m.sources.index("vocals")

    def forward(self, mag, mix):
        m = self.m
        x = mag
        B, C, Fq, T = x.shape
        mean = x.mean(dim=(1, 2, 3), keepdim=True)
        std = x.std(dim=(1, 2, 3), keepdim=True)
        x = (x - mean) / (1e-5 + std)
        xt = mix
        meant = xt.mean(dim=(1, 2), keepdim=True)
        stdt = xt.std(dim=(1, 2), keepdim=True)
        xt = (xt - meant) / (1e-5 + stdt)
        saved, saved_t, lengths, lengths_t = [], [], [], []
        for idx, encode in enumerate(m.encoder):
            lengths.append(x.shape[-1])
            inject = None
            if idx < len(m.tencoder):
                lengths_t.append(xt.shape[-1])
                tenc = m.tencoder[idx]
                xt = tenc(xt)
                if not tenc.empty:
                    saved_t.append(xt)
                else:
                    inject = xt
            x = encode(x, inject)
            if idx == 0 and m.freq_emb is not None:
                frs = torch.arange(x.shape[-2], device=x.device)
                emb = m.freq_emb(frs).t()[None, :, :, None].expand_as(x)
                x = x + m.freq_emb_scale * emb
            saved.append(x)
        if m.crosstransformer:
            if m.bottom_channels:
                b, c, f, t = x.shape
                x = x.reshape(b, c, f * t)
                x = m.channel_upsampler(x)
                x = x.reshape(b, -1, f, t)
                xt = m.channel_upsampler_t(xt)
            x, xt = m.crosstransformer(x, xt)
            if m.bottom_channels:
                b, c, f, t = x.shape
                x = x.reshape(b, c, f * t)
                x = m.channel_downsampler(x)
                x = x.reshape(b, -1, f, t)
                xt = m.channel_downsampler_t(xt)
        for idx, decode in enumerate(m.decoder):
            skip = saved.pop(-1)
            x, pre = decode(x, skip, lengths.pop(-1))
            offset = m.depth - len(m.tdecoder)
            if idx >= offset:
                tdec = m.tdecoder[idx - offset]
                length_t = lengths_t.pop(-1)
                if tdec.empty:
                    pre = pre[:, :, 0]
                    xt, _ = tdec(pre, None, length_t)
                else:
                    skip = saved_t.pop(-1)
                    xt, _ = tdec(xt, skip, length_t)
        S = len(m.sources)
        x = x.view(B, S, -1, Fq, T)
        x = x * std[:, None] + mean[:, None]
        L = mix.shape[-1]
        xt = xt.view(B, S, -1, L)
        xt = xt * stdt[:, None] + meant[:, None]
        return x[:, self.vi], xt[:, self.vi]


def load():
    from demucs.pretrained import get_model

    bag = get_model("htdemucs")
    m = bag.models[0] if hasattr(bag, "models") else bag
    return m.eval()


def spec_of(m, mix):
    """The model's own _spec + _magnitude (cac channels)."""
    z = m._spec(mix)
    return m._magnitude(z), z


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("out")
    ap.add_argument("--check")
    a = ap.parse_args()
    torch.backends.mha.set_fastpath_enabled(False)
    m = load()
    L = int(m.segment * m.samplerate)
    print("segment", L, "nfft", m.nfft, "hop", m.hop_length, "sources", m.sources, file=sys.stderr)
    core = Core(m).eval()
    mix = torch.randn(1, 2, L) * 0.1
    mag, _ = spec_of(m, mix)
    print("spec", tuple(mag.shape), file=sys.stderr)
    with torch.no_grad():
        torch.onnx.export(
            core,
            (mag, mix),
            a.out,
            input_names=["spec", "mix"],
            output_names=["zv", "xv"],
            opset_version=17,
            dynamo=False,
        )
    print("wrote", a.out, file=sys.stderr)
    if a.check:
        check(m, core, a.out, a.check, L)


def check(m, core, path, song, L):
    import librosa
    import numpy as np
    import onnxruntime as ort

    wav, _ = librosa.load(song, sr=m.samplerate, mono=False, offset=60, duration=L / m.samplerate)
    if wav.ndim == 1:
        wav = np.stack([wav, wav])
    mix = torch.tensor(wav[:, :L], dtype=torch.float32)[None]
    with torch.no_grad():
        ref = m(mix)[0, m.sources.index("vocals")]
        mag, z = spec_of(m, mix)
        sess = ort.InferenceSession(path)
        zv, xv = sess.run(None, {"spec": mag.numpy(), "mix": mix.numpy()})
        zv = torch.tensor(zv)
        out = zv.view(1, 1, -1, 2, zv.shape[-2], zv.shape[-1]).permute(0, 1, 2, 4, 5, 3)
        out = torch.view_as_complex(out.contiguous())
        x = m._ispec(out, L)[0, 0] + torch.tensor(xv)[0]
    err = (x - ref).abs().max().item()
    print(f"check: max |onnx - demucs| = {err:.2e} (vocal peak {ref.abs().max().item():.3f})", file=sys.stderr)


if __name__ == "__main__":
    main()
