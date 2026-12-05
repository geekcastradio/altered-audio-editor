// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The MDX-Net engine: splits a recording into voice and music with a spectrogram network of the
//! kind the UVR project trained (a time-frequency convolution U-Net). The network is read from the
//! model file's list of operations and run on the same backend as the other engine; the surrounding
//! steps (cutting the audio into segments, the Fourier transform and its inverse, putting the
//! pieces back together) are written here. UVR (MIT) trained the models, and the MDX-Net design is
//! by Kuielab and Woosung Choi; see ATTRIBUTION.md.

// The transforms and the packing index two tables by the same frame and bin numbers; plain loops read best.
#![allow(clippy::needless_range_loop)]

use std::collections::HashMap;
use std::sync::Arc;

use anyhow::{bail, Context, Result};
use burn::tensor::activation::relu;
use burn::tensor::backend::Backend;
use burn::tensor::module::{conv2d, conv_transpose2d};
use burn::tensor::ops::{ConvOptions, ConvTransposeOptions};
use burn::tensor::{Tensor, TensorData};
use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};

use crate::onnx::{Graph, Node};

/// What the model was trained with. These are not stored in the model file.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    pub n_fft: usize,
    pub hop: usize,
    /// Frequency bins the network sees (the rest are above its range and stay zero).
    pub dim_f: usize,
    /// Frames in one segment.
    pub dim_t: usize,
    /// The voice is multiplied by this to make up for the network's loss.
    pub compensate: f32,
}

/// UVR-MDX-NET-Voc_FT, as UVR lists it.
pub const VOC_FT: Settings = Settings {
    n_fft: 7680,
    hop: 1024,
    dim_f: 3072,
    dim_t: 256,
    compensate: 1.021,
};

impl Settings {
    /// Samples in one segment.
    pub fn chunk(&self) -> usize {
        self.hop * (self.dim_t - 1)
    }
    /// Samples cut from each end of a segment's result, where the transform is least reliable.
    pub fn trim(&self) -> usize {
        self.n_fft / 2
    }
    /// Samples each segment adds to the finished result.
    pub fn step(&self) -> usize {
        self.chunk() - 2 * self.trim()
    }
}

/// One operation with its weights ready on the device.
enum Prep<B: Backend> {
    Conv {
        w: Tensor<B, 4>,
        b: Tensor<B, 1>,
        stride: [usize; 2],
        pad: [usize; 2],
    },
    ConvT {
        w: Tensor<B, 4>,
        b: Tensor<B, 1>,
        stride: [usize; 2],
    },
    MatMul(Tensor<B, 4>),
    /// Batch normalisation as it runs after training: a scale and a shift for each channel.
    Affine(Tensor<B, 4>, Tensor<B, 4>),
    Plain,
}

pub struct Net<B: Backend> {
    nodes: Vec<Node>,
    prep: Vec<Prep<B>>,
    /// For each value name, the last operation that reads it, so memory is let go as soon as possible.
    last_read: HashMap<String, usize>,
}

fn weight<'a>(g: &'a Graph, name: &str) -> Result<&'a crate::onnx::Tensor> {
    g.weights.get(name).with_context(|| {
        format!("The model file has no weight named {name}. Is it the right model?")
    })
}

fn to_tensor<B: Backend, const D: usize>(
    t: &crate::onnx::Tensor,
    dims: [usize; D],
    device: &B::Device,
) -> Tensor<B, D> {
    Tensor::from_data(TensorData::new(t.data.clone(), dims), device)
}

fn pair(v: Option<&Vec<i64>>, default: usize) -> [usize; 2] {
    match v {
        Some(v) if v.len() >= 2 => [v[0] as usize, v[1] as usize],
        _ => [default, default],
    }
}

impl<B: Backend> Net<B> {
    /// Prepares every operation of the graph on `device`.
    pub fn new(graph: Graph, device: &B::Device) -> Result<Self> {
        let mut prep = Vec::with_capacity(graph.nodes.len());
        for node in &graph.nodes {
            let p = match node.op.as_str() {
                "Conv" | "ConvTranspose" => {
                    let w = weight(&graph, &node.inputs[1])?;
                    let bias = weight(
                        &graph,
                        node.inputs.get(2).context("A convolution has no bias.")?,
                    )?;
                    let [d0, d1, d2, d3] =
                        <[usize; 4]>::try_from(w.dims.as_slice()).map_err(|_| {
                            anyhow::anyhow!("A convolution weight has the wrong shape.")
                        })?;
                    let wt = to_tensor::<B, 4>(w, [d0, d1, d2, d3], device);
                    let bt = to_tensor::<B, 1>(bias, [bias.data.len()], device);
                    let stride = pair(node.ints.get("strides"), 1);
                    if node.op == "Conv" {
                        let pads = node.ints.get("pads");
                        let pad = pads.map_or([0, 0], |p| [p[0] as usize, p[1] as usize]);
                        if node.ints.get("group").is_some_and(|g| g[0] != 1) {
                            bail!("This model uses grouped convolutions, which are not supported.");
                        }
                        Prep::Conv {
                            w: wt,
                            b: bt,
                            stride,
                            pad,
                        }
                    } else {
                        Prep::ConvT {
                            w: wt,
                            b: bt,
                            stride,
                        }
                    }
                }
                "MatMul" => {
                    let w = weight(&graph, &node.inputs[1])?;
                    let [k, n] = <[usize; 2]>::try_from(w.dims.as_slice())
                        .map_err(|_| anyhow::anyhow!("A matrix weight has the wrong shape."))?;
                    Prep::MatMul(to_tensor::<B, 4>(w, [1, 1, k, n], device))
                }
                "BatchNormalization" => {
                    let scale = weight(&graph, &node.inputs[1])?;
                    let shift = weight(&graph, &node.inputs[2])?;
                    let mean = weight(&graph, &node.inputs[3])?;
                    let var = weight(&graph, &node.inputs[4])?;
                    let eps = node.floats.get("epsilon").copied().unwrap_or(1.0e-5);
                    let c = scale.data.len();
                    let a: Vec<f32> = (0..c)
                        .map(|i| scale.data[i] / (var.data[i] + eps).sqrt())
                        .collect();
                    let b: Vec<f32> = (0..c)
                        .map(|i| shift.data[i] - mean.data[i] * a[i])
                        .collect();
                    Prep::Affine(
                        Tensor::from_data(TensorData::new(a, [1, c, 1, 1]), device),
                        Tensor::from_data(TensorData::new(b, [1, c, 1, 1]), device),
                    )
                }
                "Relu" | "Transpose" | "Add" | "Mul" => Prep::Plain,
                other => bail!("This model uses an operation ({other}) that is not supported."),
            };
            prep.push(p);
        }
        let mut last_read = HashMap::new();
        for (i, n) in graph.nodes.iter().enumerate() {
            for name in &n.inputs {
                last_read.insert(name.clone(), i);
            }
        }
        Ok(Net {
            nodes: graph.nodes,
            prep,
            last_read,
        })
    }

    /// Runs the network on one segment: `[1, 4, dim_f, dim_t]` in, the same shape out.
    pub fn forward(&self, input: Tensor<B, 4>) -> Result<Tensor<B, 4>> {
        let mut values: HashMap<String, Tensor<B, 4>> = HashMap::new();
        values.insert("input".to_string(), input);
        let get = |values: &HashMap<String, Tensor<B, 4>>, name: &str| -> Result<Tensor<B, 4>> {
            values
                .get(name)
                .cloned()
                .with_context(|| format!("The model's graph reads {name} before it is made."))
        };
        for (i, (node, prep)) in self.nodes.iter().zip(&self.prep).enumerate() {
            let x = get(&values, &node.inputs[0])?;
            let y = match (node.op.as_str(), prep) {
                ("Conv", Prep::Conv { w, b, stride, pad }) => conv2d(
                    x,
                    w.clone(),
                    Some(b.clone()),
                    ConvOptions::new(*stride, *pad, [1, 1], 1),
                ),
                ("ConvTranspose", Prep::ConvT { w, b, stride }) => conv_transpose2d(
                    x,
                    w.clone(),
                    Some(b.clone()),
                    ConvTransposeOptions::new(*stride, [0, 0], [0, 0], [1, 1], 1),
                ),
                ("MatMul", Prep::MatMul(w)) => x.matmul(w.clone()),
                ("BatchNormalization", Prep::Affine(a, b)) => x * a.clone() + b.clone(),
                ("Relu", _) => relu(x),
                ("Transpose", _) => {
                    let perm = node.ints.get("perm").context("A transpose has no order.")?;
                    if perm.as_slice() != [0, 1, 3, 2] {
                        bail!("This model swaps axes in a way that is not supported.");
                    }
                    x.swap_dims(2, 3)
                }
                ("Add", _) => x + get(&values, &node.inputs[1])?,
                ("Mul", _) => x * get(&values, &node.inputs[1])?,
                (op, _) => bail!("The model's operation {op} could not be run."),
            };
            for name in &node.outputs {
                values.insert(name.clone(), y.clone());
            }
            // Let go of what nothing reads later: the first layers' pictures are large.
            for name in &node.inputs {
                if self.last_read.get(name) == Some(&i) {
                    values.remove(name);
                }
            }
        }
        values.remove("output").context("The model has no output.")
    }
}

/// The Fourier transform pieces for one set of settings.
pub struct Spectra {
    s: Settings,
    window: Vec<f32>,
    fwd: Arc<dyn Fft<f32>>,
    inv: Arc<dyn Fft<f32>>,
}

impl Spectra {
    pub fn new(s: Settings) -> Self {
        let mut planner = FftPlanner::<f32>::new();
        // A periodic Hann window, as the model was trained with.
        let window = (0..s.n_fft)
            .map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / s.n_fft as f32).cos())
            .collect();
        Spectra {
            s,
            window,
            fwd: planner.plan_fft_forward(s.n_fft),
            inv: planner.plan_fft_inverse(s.n_fft),
        }
    }

    /// The transform of one segment (`chunk` samples), centred with reflected edges. Returns
    /// `[bins][frames]` with `bins = n_fft / 2 + 1`.
    pub fn forward(&self, x: &[f32]) -> Vec<Vec<Complex<f32>>> {
        let n = self.s.n_fft;
        let half = n / 2;
        let padded = reflect_pad(x, half);
        let frames = 1 + (padded.len() - n) / self.s.hop;
        let bins = half + 1;
        let mut out = vec![vec![Complex::new(0.0, 0.0); frames]; bins];
        let mut buf = vec![Complex::new(0.0, 0.0); n];
        for t in 0..frames {
            let start = t * self.s.hop;
            for i in 0..n {
                buf[i] = Complex::new(padded[start + i] * self.window[i], 0.0);
            }
            self.fwd.process(&mut buf);
            for (k, row) in out.iter_mut().enumerate() {
                row[t] = buf[k];
            }
        }
        out
    }

    /// The inverse of `forward`, cut to `length` samples.
    pub fn inverse(&self, spec: &[Vec<Complex<f32>>], length: usize) -> Vec<f32> {
        let n = self.s.n_fft;
        let half = n / 2;
        let frames = spec[0].len();
        let total = n + self.s.hop * (frames - 1);
        let mut out = vec![0.0f32; total];
        let mut norm = vec![0.0f32; total];
        let mut buf = vec![Complex::new(0.0, 0.0); n];
        for t in 0..frames {
            for k in 0..=half {
                buf[k] = spec[k][t];
            }
            for k in 1..half {
                buf[n - k] = spec[k][t].conj();
            }
            // The two ends of a real signal's transform have no imaginary part.
            buf[0].im = 0.0;
            buf[half].im = 0.0;
            self.inv.process(&mut buf);
            let start = t * self.s.hop;
            for i in 0..n {
                let w = self.window[i];
                out[start + i] += buf[i].re / n as f32 * w;
                norm[start + i] += w * w;
            }
        }
        out.iter()
            .zip(&norm)
            .skip(half)
            .take(length)
            .map(|(o, w)| if *w > 1.0e-11 { o / w } else { *o })
            .collect()
    }
}

/// `x` with `pad` samples added to each end, mirrored without repeating the edge sample.
fn reflect_pad(x: &[f32], pad: usize) -> Vec<f32> {
    let n = x.len();
    let mut out = Vec::with_capacity(n + 2 * pad);
    for i in (1..=pad).rev() {
        out.push(x[i.min(n - 1)]);
    }
    out.extend_from_slice(x);
    for i in 1..=pad {
        out.push(x[n.saturating_sub(1 + i)]);
    }
    out
}

/// Splits one channel pair into the voice. `progress` is called after each segment with the
/// fraction done. Returns the voice for the same number of samples as the input.
pub fn voice<B: Backend>(
    net: &Net<B>,
    s: Settings,
    left: &[f32],
    right: &[f32],
    device: &B::Device,
    mut progress: impl FnMut(f64),
) -> Result<(Vec<f32>, Vec<f32>)> {
    let n = left.len();
    let (chunk, trim, step) = (s.chunk(), s.trim(), s.step());
    let spectra = Spectra::new(s);
    let pad = step + trim - (n % step);
    let total = trim + n + pad;
    let padded = |ch: &[f32]| -> Vec<f32> {
        let mut v = vec![0.0f32; total];
        v[trim..trim + n].copy_from_slice(ch);
        v
    };
    let (pl, pr) = (padded(left), padded(right));
    let segments = (total - chunk) / step + 1;
    let mut out_l = Vec::with_capacity(segments * step);
    let mut out_r = Vec::with_capacity(segments * step);
    for k in 0..segments {
        let a = k * step;
        let sl = spectra.forward(&pl[a..a + chunk]);
        let sr = spectra.forward(&pr[a..a + chunk]);
        let (f, t) = (s.dim_f, s.dim_t);
        let mut data = vec![0.0f32; 4 * f * t];
        for bin in 0..f {
            for fr in 0..t {
                data[(bin) * t + fr] = sl[bin][fr].re;
                data[f * t + bin * t + fr] = sl[bin][fr].im;
                data[2 * f * t + bin * t + fr] = sr[bin][fr].re;
                data[3 * f * t + bin * t + fr] = sr[bin][fr].im;
            }
        }
        let input = Tensor::<B, 4>::from_data(TensorData::new(data, [1, 4, f, t]), device);
        let result = net
            .forward(input)?
            .into_data()
            .to_vec::<f32>()
            .map_err(|e| anyhow::anyhow!("The result could not be read back: {e:?}"))?;
        let bins = s.n_fft / 2 + 1;
        let mut ol = vec![vec![Complex::new(0.0, 0.0); t]; bins];
        let mut or = ol.clone();
        for bin in 0..f {
            for fr in 0..t {
                ol[bin][fr] = Complex::new(result[bin * t + fr], result[f * t + bin * t + fr]);
                or[bin][fr] = Complex::new(
                    result[2 * f * t + bin * t + fr],
                    result[3 * f * t + bin * t + fr],
                );
            }
        }
        let wl = spectra.inverse(&ol, chunk);
        let wr = spectra.inverse(&or, chunk);
        out_l.extend_from_slice(&wl[trim..chunk - trim]);
        out_r.extend_from_slice(&wr[trim..chunk - trim]);
        progress((k + 1) as f64 / segments as f64);
    }
    out_l.truncate(n);
    out_r.truncate(n);
    for v in out_l.iter_mut().chain(out_r.iter_mut()) {
        *v *= s.compensate;
    }
    Ok((out_l, out_r))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voc_ft_segments_match_the_reference() {
        assert_eq!(VOC_FT.chunk(), 261_120);
        assert_eq!(VOC_FT.trim(), 3_840);
        assert_eq!(VOC_FT.step(), 253_440);
    }

    #[test]
    fn reflect_pad_mirrors_without_the_edge() {
        let x = [1.0, 2.0, 3.0, 4.0];
        assert_eq!(reflect_pad(&x, 2), [3.0, 2.0, 1.0, 2.0, 3.0, 4.0, 3.0, 2.0]);
    }

    #[test]
    fn the_transform_and_its_inverse_give_the_signal_back() {
        let s = Settings {
            n_fft: 64,
            hop: 16,
            dim_f: 33,
            dim_t: 9,
            compensate: 1.0,
        };
        let spectra = Spectra::new(s);
        let x: Vec<f32> = (0..s.chunk())
            .map(|i| ((i as f32) * 0.37).sin() + 0.25 * ((i as f32) * 1.9).cos())
            .collect();
        let spec = spectra.forward(&x);
        assert_eq!(spec.len(), 33);
        assert_eq!(spec[0].len(), s.dim_t);
        let back = spectra.inverse(&spec, x.len());
        let worst = x
            .iter()
            .zip(&back)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        assert!(worst < 1.0e-4, "worst error {worst}");
    }
}
