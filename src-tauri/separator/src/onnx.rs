// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! A small reader for the part of the ONNX file format the MDX-Net model uses: the list of
//! operations, their attributes and the weights. Nothing else in the format is read. It is written
//! from the public format description (protocol buffers, field numbers of `onnx.proto`).

use std::collections::HashMap;

use anyhow::{bail, Context, Result};

/// One operation in the graph.
#[derive(Debug, Clone, Default)]
pub struct Node {
    pub op: String,
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    pub ints: HashMap<String, Vec<i64>>,
    pub floats: HashMap<String, f32>,
}

/// A weight array, as 32-bit floats.
#[derive(Debug, Clone)]
pub struct Tensor {
    pub dims: Vec<usize>,
    pub data: Vec<f32>,
}

#[derive(Debug, Default)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub weights: HashMap<String, Tensor>,
}

struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Reader { buf, pos: 0 }
    }

    fn done(&self) -> bool {
        self.pos >= self.buf.len()
    }

    fn varint(&mut self) -> Result<u64> {
        let mut v = 0u64;
        let mut shift = 0;
        loop {
            let b = *self
                .buf
                .get(self.pos)
                .context("The model file ends too soon.")?;
            self.pos += 1;
            v |= u64::from(b & 0x7f) << shift;
            if b & 0x80 == 0 {
                return Ok(v);
            }
            shift += 7;
            if shift > 63 {
                bail!("The model file is damaged.");
            }
        }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self.pos.checked_add(n).filter(|e| *e <= self.buf.len());
        let end = end.context("The model file ends too soon.")?;
        let s = &self.buf[self.pos..end];
        self.pos = end;
        Ok(s)
    }

    /// The next field: its number and what it holds.
    fn field(&mut self) -> Result<(u32, Value<'a>)> {
        let key = self.varint()?;
        let number = (key >> 3) as u32;
        let value = match key & 7 {
            0 => Value::Varint(self.varint()?),
            1 => Value::Bytes(self.take(8)?),
            2 => {
                let n = self.varint()? as usize;
                Value::Bytes(self.take(n)?)
            }
            5 => Value::Bytes(self.take(4)?),
            other => bail!("The model file uses a field type ({other}) that is not supported."),
        };
        Ok((number, value))
    }
}

enum Value<'a> {
    Varint(u64),
    Bytes(&'a [u8]),
}

impl<'a> Value<'a> {
    fn bytes(&self) -> &'a [u8] {
        match self {
            Value::Bytes(b) => b,
            Value::Varint(_) => &[],
        }
    }
    fn string(&self) -> String {
        String::from_utf8_lossy(self.bytes()).into_owned()
    }
}

/// Reads an ONNX file's graph.
pub fn parse(model: &[u8]) -> Result<Graph> {
    let mut graph = Graph::default();
    let mut r = Reader::new(model);
    while !r.done() {
        let (n, v) = r.field()?;
        if n == 7 {
            read_graph(v.bytes(), &mut graph)?;
        }
    }
    if graph.nodes.is_empty() {
        bail!("That is not an ONNX model file.");
    }
    Ok(graph)
}

fn read_graph(buf: &[u8], graph: &mut Graph) -> Result<()> {
    let mut r = Reader::new(buf);
    while !r.done() {
        let (n, v) = r.field()?;
        match n {
            1 => graph.nodes.push(read_node(v.bytes())?),
            5 => {
                let (name, t) = read_tensor(v.bytes())?;
                graph.weights.insert(name, t);
            }
            _ => {}
        }
    }
    Ok(())
}

fn read_node(buf: &[u8]) -> Result<Node> {
    let mut node = Node::default();
    let mut r = Reader::new(buf);
    while !r.done() {
        let (n, v) = r.field()?;
        match n {
            1 => node.inputs.push(v.string()),
            2 => node.outputs.push(v.string()),
            4 => node.op = v.string(),
            5 => read_attribute(v.bytes(), &mut node)?,
            _ => {}
        }
    }
    Ok(node)
}

fn read_attribute(buf: &[u8], node: &mut Node) -> Result<()> {
    let mut name = String::new();
    let mut float = None;
    let mut ints: Vec<i64> = Vec::new();
    let mut r = Reader::new(buf);
    while !r.done() {
        let (n, v) = r.field()?;
        match (n, &v) {
            (1, _) => name = v.string(),
            (2, Value::Bytes(b)) if b.len() == 4 => {
                float = Some(f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            }
            (3, Value::Varint(i)) => ints.push(*i as i64),
            (8, Value::Varint(i)) => ints.push(*i as i64),
            (8, Value::Bytes(b)) => {
                let mut p = Reader::new(b);
                while !p.done() {
                    ints.push(p.varint()? as i64);
                }
            }
            _ => {}
        }
    }
    if let Some(f) = float {
        node.floats.insert(name.clone(), f);
    }
    if !ints.is_empty() {
        node.ints.insert(name, ints);
    }
    Ok(())
}

fn read_tensor(buf: &[u8]) -> Result<(String, Tensor)> {
    let mut name = String::new();
    let mut dims: Vec<usize> = Vec::new();
    let mut data_type = 0u64;
    let mut raw: &[u8] = &[];
    let mut floats: Vec<f32> = Vec::new();
    let mut r = Reader::new(buf);
    while !r.done() {
        let (n, v) = r.field()?;
        match (n, &v) {
            (1, Value::Varint(d)) => dims.push(*d as usize),
            (1, Value::Bytes(b)) => {
                let mut p = Reader::new(b);
                while !p.done() {
                    dims.push(p.varint()? as usize);
                }
            }
            (2, Value::Varint(t)) => data_type = *t,
            (4, Value::Bytes(b)) => floats.extend(
                b.chunks_exact(4)
                    .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])),
            ),
            (8, _) => name = v.string(),
            (9, Value::Bytes(b)) => raw = b,
            _ => {}
        }
    }
    // Only 32-bit floats are used by this model. Other kinds (the shape lists, for example) are skipped
    // by returning an empty tensor that nothing reads.
    if data_type != 1 {
        return Ok((
            name,
            Tensor {
                dims,
                data: Vec::new(),
            },
        ));
    }
    let data = if raw.is_empty() {
        floats
    } else {
        raw.chunks_exact(4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect()
    };
    let want: usize = dims.iter().product();
    if data.len() != want {
        bail!("A weight in the model file has the wrong size.");
    }
    Ok((name, Tensor { dims, data }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn varint(mut v: u64, out: &mut Vec<u8>) {
        loop {
            let b = (v & 0x7f) as u8;
            v >>= 7;
            if v == 0 {
                out.push(b);
                return;
            }
            out.push(b | 0x80);
        }
    }

    fn field(number: u32, wire: u8, payload: &[u8], out: &mut Vec<u8>) {
        varint(u64::from(number) << 3 | u64::from(wire), out);
        if wire == 2 {
            varint(payload.len() as u64, out);
        }
        out.extend_from_slice(payload);
    }

    #[test]
    fn reads_a_node_with_attributes_and_a_weight() {
        let mut attr = Vec::new();
        field(1, 2, b"strides", &mut attr);
        let mut packed = Vec::new();
        varint(2, &mut packed);
        varint(2, &mut packed);
        field(8, 2, &packed, &mut attr);
        let mut eps = Vec::new();
        field(1, 2, b"epsilon", &mut eps);
        field(2, 5, &1.0e-5f32.to_le_bytes(), &mut eps);

        let mut node = Vec::new();
        field(1, 2, b"x", &mut node);
        field(1, 2, b"w", &mut node);
        field(2, 2, b"y", &mut node);
        field(4, 2, b"Conv", &mut node);
        field(5, 2, &attr, &mut node);
        field(5, 2, &eps, &mut node);

        let mut tensor = Vec::new();
        let mut dims = Vec::new();
        varint(2, &mut dims);
        varint(2, &mut dims);
        field(1, 2, &dims, &mut tensor);
        field(2, 0, &[1], &mut tensor);
        let mut raw = Vec::new();
        for f in [1.0f32, 2.0, 3.0, 4.0] {
            raw.extend_from_slice(&f.to_le_bytes());
        }
        field(8, 2, b"w", &mut tensor);
        field(9, 2, &raw, &mut tensor);

        let mut graph = Vec::new();
        field(1, 2, &node, &mut graph);
        field(5, 2, &tensor, &mut graph);
        let mut model = Vec::new();
        field(7, 2, &graph, &mut model);

        let g = parse(&model).unwrap();
        assert_eq!(g.nodes.len(), 1);
        let n = &g.nodes[0];
        assert_eq!(n.op, "Conv");
        assert_eq!(n.inputs, ["x", "w"]);
        assert_eq!(n.ints["strides"], [2, 2]);
        assert!((n.floats["epsilon"] - 1.0e-5).abs() < 1e-12);
        let w = &g.weights["w"];
        assert_eq!(w.dims, [2, 2]);
        assert_eq!(w.data, [1.0, 2.0, 3.0, 4.0]);
    }

    #[test]
    fn refuses_a_file_that_is_not_onnx() {
        assert!(parse(&[0xff, 0xff, 0xff]).is_err());
        assert!(parse(&[]).is_err());
    }
}
