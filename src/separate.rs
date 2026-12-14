//! Vocal separation for lyrics by ear (`ear.rs`): Demucs v4 (htdemucs, MIT,
//! Meta) on rten, so no Python is needed.
//!
//! The model is exported by `tools/demucs_onnx.py` with the STFT left out
//! (ONNX has no complex numbers): the graph takes one 7.8 s segment's
//! spectrogram (real/imag as channels) and waveform and returns the vocals'
//! spectrogram and the time branch's vocal waveform. This file does the
//! rest exactly as demucs does: `_spec`/`_ispec` (an STFT whose frames line
//! up with the hop, normalised, Hann) and `apply_model`'s split (segments
//! overlapping a quarter, weighted by a triangle). Checked against demucs
//! itself to 4e-6 on a song (the export's `--check`), and rten against
//! onnxruntime on the graph.

use anyhow::{anyhow, Context, Result};
use rten::{Model, RunOptions, ThreadPool, Value};
use rten_tensor::prelude::*;
use rten_tensor::NdTensor;
use rustfft::num_complex::Complex32;
use rustfft::FftPlanner;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

/// The model's sample rate; input is resampled to it.
pub const SR: u32 = 44100;
/// One segment: `int(7.8 s * 44100)`, the training length.
const SEG: usize = 343_980;
const NFFT: usize = 4096;
const HOP: usize = 1024;
/// Frequency bins kept (the Nyquist bin is dropped).
const BINS: usize = NFFT / 2;
/// STFT frames in a segment: ceil(SEG / HOP).
const FRAMES: usize = SEG.div_ceil(HOP);
/// Where frame 0 starts, relative to the segment: demucs pads by
/// `hop/2*3` and the centred STFT drops its first two frames, so frame `t`
/// covers `t*HOP - PAD .. + NFFT` (reflected at the segment's ends).
const PAD: usize = HOP / 2 * 3;

pub const MODEL_FILE: &str = "htdemucs_vocals.onnx";

/// A pool of its own: the shared one is capped at 2 threads (`main`), which
/// more than doubled a listen. Leaves two cores for the render loop.
fn pool() -> Arc<ThreadPool> {
    static POOL: OnceLock<Arc<ThreadPool>> = OnceLock::new();
    POOL.get_or_init(|| {
        let n = std::thread::available_parallelism().map_or(4, |n| n.get());
        Arc::new(ThreadPool::with_num_threads(n.saturating_sub(2).clamp(2, 16)))
    })
    .clone()
}

/// The model on disk: `TRIPPIN_DEMUCS`, else `<data dir>/models`, else a
/// `models` folder next to the executable.
pub fn model_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("TRIPPIN_DEMUCS") {
        let p = PathBuf::from(p);
        return p.is_file().then_some(p);
    }
    let mut c = vec![crate::config::data_dir().join("models")];
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.to_path_buf())) {
        c.push(dir.join("models"));
    }
    c.into_iter().map(|d| d.join(MODEL_FILE)).find(|p| p.is_file())
}

pub struct Separator {
    model: Model,
    spec_in: rten::NodeId,
    mix_in: rten::NodeId,
    zv_out: rten::NodeId,
    xv_out: rten::NodeId,
    window: Vec<f32>,
    fft: std::sync::Arc<dyn rustfft::Fft<f32>>,
    ifft: std::sync::Arc<dyn rustfft::Fft<f32>>,
}

impl Separator {
    pub fn load(path: &Path) -> Result<Self> {
        let model = Model::load_file(path).with_context(|| format!("loading {}", path.display()))?;
        let id = |n: &str| model.node_id(n).map_err(|e| anyhow!("vocal model has no {n}: {e}"));
        let (spec_in, mix_in, zv_out, xv_out) = (id("spec")?, id("mix")?, id("zv")?, id("xv")?);
        // torch.hann_window is periodic.
        let window = (0..NFFT)
            .map(|n| 0.5 - 0.5 * (std::f32::consts::TAU * n as f32 / NFFT as f32).cos())
            .collect();
        let mut planner = FftPlanner::new();
        let fft = planner.plan_fft_forward(NFFT);
        let ifft = planner.plan_fft_inverse(NFFT);
        Ok(Self { model, spec_in, mix_in, zv_out, xv_out, window, fft, ifft })
    }

    /// The vocals of a stereo track at `SR` (`[left, right]`), as stereo.
    /// `progress` gets 0..1 after each segment. Like `apply_model` with
    /// `split=True, overlap=0.25` and no random shift.
    pub fn vocals(&self, x: &[Vec<f32>; 2], mut progress: impl FnMut(f32)) -> Result<[Vec<f32>; 2]> {
        let n = x[0].len();
        let stride = (0.75 * SEG as f64) as usize;
        // Triangle weight, peak in the middle (`transition_power` 1).
        let half = SEG / 2;
        let weight: Vec<f32> = (1..=half).chain((1..=SEG - half).rev()).map(|v| v as f32 / half as f32).collect();
        let mut out = [vec![0f32; n], vec![0f32; n]];
        let mut sum_w = vec![0f32; n];
        let offsets: Vec<usize> = (0..n).step_by(stride.max(1)).collect();
        for (k, &off) in offsets.iter().enumerate() {
            let len = SEG.min(n - off);
            // A short last chunk is zero-padded to the training length
            // (HTDemucs.forward) and its output trimmed.
            let mut seg = [vec![0f32; SEG], vec![0f32; SEG]];
            for c in 0..2 {
                seg[c][..len].copy_from_slice(&x[c][off..off + len]);
            }
            let v = self.segment(&seg)?;
            for i in 0..len {
                let w = weight[i];
                out[0][off + i] += w * v[0][i];
                out[1][off + i] += w * v[1][i];
                sum_w[off + i] += w;
            }
            progress((k + 1) as f32 / offsets.len() as f32);
        }
        for i in 0..n {
            let w = sum_w[i].max(1e-12);
            out[0][i] /= w;
            out[1][i] /= w;
        }
        Ok(out)
    }

    /// One `SEG`-long segment through the model: its vocals.
    fn segment(&self, seg: &[Vec<f32>; 2]) -> Result<[Vec<f32>; 2]> {
        // spec [1, 4, BINS, FRAMES]: channel 2c is the real part of audio
        // channel c, 2c+1 the imaginary (`_magnitude` with cac).
        let mut spec = NdTensor::<f32, 4>::zeros([1, 4, BINS, FRAMES]);
        let mut buf = vec![Complex32::default(); NFFT];
        let norm = 1.0 / (NFFT as f32).sqrt(); // normalized=True
        for c in 0..2 {
            for t in 0..FRAMES {
                for (j, b) in buf.iter_mut().enumerate() {
                    let i = reflect(t as isize * HOP as isize - PAD as isize + j as isize, SEG);
                    *b = Complex32::new(seg[c][i] * self.window[j], 0.0);
                }
                self.fft.process(&mut buf);
                for f in 0..BINS {
                    spec[[0, 2 * c, f, t]] = buf[f].re * norm;
                    spec[[0, 2 * c + 1, f, t]] = buf[f].im * norm;
                }
            }
        }
        let mix = NdTensor::<f32, 3>::from_fn([1, 2, SEG], |[_, c, i]| seg[c][i]);
        let mut outs = self
            .model
            .run(
                vec![(self.spec_in, spec.view().into()), (self.mix_in, mix.view().into())],
                &[self.zv_out, self.xv_out],
                Some({
                    let mut o = RunOptions::default();
                    o.thread_pool = Some(pool());
                    o
                }),
            )
            .map_err(|e| anyhow!("vocal model: {e}"))?;
        let (xv, xs) = take(&mut outs, 1)?;
        let (zv, zs) = take(&mut outs, 0)?;
        if zs != [1, 4, BINS, FRAMES] || xs != [1, 2, SEG] {
            return Err(anyhow!("vocal model: unexpected output shapes {zs:?} {xs:?}"));
        }
        // Row-major: zv[c2][f][t], xv[c][i].
        let zat = |c2: usize, f: usize, t: usize| zv[(c2 * BINS + f) * FRAMES + t];
        // `_ispec`: inverse STFT back onto the same frame positions,
        // overlap-added and divided by the window's squared sum.
        let mut acc = [vec![0f32; SEG + NFFT], vec![0f32; SEG + NFFT]];
        let mut env = vec![0f32; SEG + NFFT];
        let inv = (NFFT as f32).sqrt() / NFFT as f32; // un-normalise; rustfft's inverse is unscaled
        for c in 0..2 {
            for t in 0..FRAMES {
                for f in 0..BINS {
                    buf[f] = Complex32::new(zat(2 * c, f, t), zat(2 * c + 1, f, t));
                }
                buf[BINS] = Complex32::default(); // the padded Nyquist bin
                for f in 1..BINS {
                    buf[NFFT - f] = buf[f].conj();
                }
                self.ifft.process(&mut buf);
                // Sample j of frame t lands at segment index t*HOP - PAD + j;
                // `acc` is shifted by PAD so it never goes negative.
                for j in 0..NFFT {
                    let p = t * HOP + j;
                    acc[c][p] += buf[j].re * inv * self.window[j];
                    if c == 0 {
                        env[p] += self.window[j] * self.window[j];
                    }
                }
            }
        }
        let mut v = [vec![0f32; SEG], vec![0f32; SEG]];
        for c in 0..2 {
            for i in 0..SEG {
                let p = i + PAD;
                v[c][i] = acc[c][p] / env[p].max(1e-11) + xv[c * SEG + i];
            }
        }
        Ok(v)
    }
}

/// Output `i` as row-major data and its shape.
fn take(outs: &mut Vec<Value>, i: usize) -> Result<(Vec<f32>, Vec<usize>)> {
    let t = outs.remove(i).into_tensor::<f32>().ok_or_else(|| anyhow!("vocal model: output isn't f32"))?;
    let shape = t.shape().to_vec();
    Ok((t.iter().copied().collect(), shape))
}

/// torch's 'reflect' padding: the edge sample isn't repeated.
fn reflect(i: isize, n: usize) -> usize {
    let n = n as isize;
    let mut i = i;
    loop {
        if i < 0 {
            i = -i;
        } else if i >= n {
            i = 2 * (n - 1) - i;
        } else {
            return i as usize;
        }
    }
}
