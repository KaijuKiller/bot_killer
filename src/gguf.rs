// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 kaiju_killer
//! Minimal GGUF / legacy GGML header reader used for the model spec page.
use anyhow::{Result, bail};
use std::fs::File;
use std::io::{BufReader, Read, Seek};
use std::path::Path;

pub const MAGIC_GGUF: u32 = 0x4655_4747; // "GGUF"
pub const MAGIC_GGML: u32 = 0x6767_6d6c; // "lmgg"
pub const MAGIC_GGMF: u32 = 0x6767_6d66;
pub const MAGIC_GGJT: u32 = 0x6767_6a74;

pub fn read_magic(path: &Path) -> Option<u32> {
    let mut f = File::open(path).ok()?;
    let mut b = [0u8; 4];
    f.read_exact(&mut b).ok()?;
    Some(u32::from_le_bytes(b))
}

#[derive(Debug, Default, Clone)]
pub struct GgufInfo {
    pub version: u32,
    pub tensor_count: u64,
    pub param_count: u64,
    pub kv: Vec<(String, String)>,
}

impl GgufInfo {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.kv
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
    pub fn arch(&self) -> Option<&str> {
        self.get("general.architecture")
    }
    /// Look up `<arch>.<suffix>`.
    pub fn arch_get(&self, suffix: &str) -> Option<&str> {
        let a = self.arch()?;
        self.get(&format!("{a}.{suffix}"))
    }
}

struct R<T: Read + Seek> {
    r: T,
    v1: bool,
}

impl<T: Read + Seek> R<T> {
    fn u8(&mut self) -> Result<u8> {
        let mut b = [0; 1];
        self.r.read_exact(&mut b)?;
        Ok(b[0])
    }
    fn u32(&mut self) -> Result<u32> {
        let mut b = [0; 4];
        self.r.read_exact(&mut b)?;
        Ok(u32::from_le_bytes(b))
    }
    fn u64(&mut self) -> Result<u64> {
        let mut b = [0; 8];
        self.r.read_exact(&mut b)?;
        Ok(u64::from_le_bytes(b))
    }
    fn len(&mut self) -> Result<u64> {
        if self.v1 {
            Ok(self.u32()? as u64)
        } else {
            self.u64()
        }
    }
    fn skip(&mut self, n: u64) -> Result<()> {
        self.r.seek_relative(n as i64)?;
        Ok(())
    }
    fn string(&mut self) -> Result<String> {
        let n = self.len()?;
        if n > 64 * 1024 * 1024 {
            bail!("string too long");
        }
        let mut buf = vec![0u8; n as usize];
        self.r.read_exact(&mut buf)?;
        Ok(String::from_utf8_lossy(&buf).into_owned())
    }

    fn scalar_size(t: u32) -> Option<u64> {
        Some(match t {
            0 | 1 | 7 => 1,
            2 | 3 => 2,
            4..=6 => 4,
            10..=12 => 8,
            _ => return None,
        })
    }

    fn value(&mut self, t: u32) -> Result<String> {
        let mut b8 = [0u8; 8];
        Ok(match t {
            0 => self.u8()?.to_string(),
            1 => (self.u8()? as i8).to_string(),
            2 => {
                self.r.read_exact(&mut b8[..2])?;
                u16::from_le_bytes([b8[0], b8[1]]).to_string()
            }
            3 => {
                self.r.read_exact(&mut b8[..2])?;
                i16::from_le_bytes([b8[0], b8[1]]).to_string()
            }
            4 => self.u32()?.to_string(),
            5 => (self.u32()? as i32).to_string(),
            6 => format!("{}", f32::from_bits(self.u32()?)),
            7 => (self.u8()? != 0).to_string(),
            8 => self.string()?,
            10 => self.u64()?.to_string(),
            11 => (self.u64()? as i64).to_string(),
            12 => format!("{}", f64::from_bits(self.u64()?)),
            9 => {
                let et = self.u32()?;
                let n = self.len()?;
                if let Some(sz) = Self::scalar_size(et) {
                    self.skip(sz * n)?;
                } else if et == 8 {
                    for _ in 0..n {
                        let l = self.len()?;
                        self.skip(l)?;
                    }
                } else {
                    bail!("nested arrays unsupported");
                }
                format!("[{n} items]")
            }
            _ => bail!("unknown gguf type {t}"),
        })
    }
}

pub fn parse(path: &Path) -> Result<GgufInfo> {
    let f = File::open(path)?;
    let mut r = R {
        r: BufReader::with_capacity(1 << 16, f),
        v1: false,
    };
    if r.u32()? != MAGIC_GGUF {
        bail!("not a GGUF file");
    }
    let version = r.u32()?;
    r.v1 = version == 1;
    let tensor_count = r.len()?;
    let kv_count = r.len()?;
    if kv_count > 100_000 || tensor_count > 10_000_000 {
        bail!("implausible header");
    }
    let mut info = GgufInfo {
        version,
        tensor_count,
        ..Default::default()
    };
    for _ in 0..kv_count {
        let key = r.string()?;
        let t = r.u32()?;
        let v = r.value(t)?;
        info.kv.push((key, v));
    }
    // Tensor infos: sum element counts to get the parameter count.
    let mut params: u64 = 0;
    for _ in 0..tensor_count {
        let n = r.len()?;
        r.skip(n)?; // name
        let dims = r.u32()?;
        if dims > 8 {
            bail!("bad tensor dims");
        }
        let mut elems: u64 = 1;
        for _ in 0..dims {
            elems = elems.saturating_mul(r.len()?);
        }
        r.u32()?; // type
        r.u64()?; // offset
        params = params.saturating_add(elems);
    }
    info.param_count = params;
    Ok(info)
}

pub fn file_type_name(ft: u32) -> &'static str {
    match ft {
        0 => "F32",
        1 => "F16",
        2 => "Q4_0",
        3 => "Q4_1",
        7 => "Q8_0",
        8 => "Q5_0",
        9 => "Q5_1",
        10 => "Q2_K",
        11 => "Q3_K_S",
        12 => "Q3_K_M",
        13 => "Q3_K_L",
        14 => "Q4_K_S",
        15 => "Q4_K_M",
        16 => "Q5_K_S",
        17 => "Q5_K_M",
        18 => "Q6_K",
        19 => "IQ2_XXS",
        20 => "IQ2_XS",
        21 => "Q2_K_S",
        22 => "IQ3_XS",
        23 => "IQ3_XXS",
        24 => "IQ1_S",
        25 => "IQ4_NL",
        26 => "IQ3_S",
        27 => "IQ3_M",
        28 => "IQ2_S",
        29 => "IQ2_M",
        30 => "IQ4_XS",
        31 => "IQ1_M",
        32 => "BF16",
        36 => "TQ1_0",
        37 => "TQ2_0",
        38 => "MXFP4",
        _ => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn s(buf: &mut Vec<u8>, v: &str) {
        buf.extend((v.len() as u64).to_le_bytes());
        buf.extend(v.as_bytes());
    }

    #[test]
    fn parses_synthetic_gguf() {
        let mut b = Vec::new();
        b.extend(MAGIC_GGUF.to_le_bytes());
        b.extend(3u32.to_le_bytes());
        b.extend(1u64.to_le_bytes()); // tensors
        b.extend(3u64.to_le_bytes()); // kvs
        s(&mut b, "general.architecture");
        b.extend(8u32.to_le_bytes());
        s(&mut b, "llama");
        s(&mut b, "llama.context_length");
        b.extend(4u32.to_le_bytes());
        b.extend(4096u32.to_le_bytes());
        s(&mut b, "tokenizer.ggml.tokens");
        b.extend(9u32.to_le_bytes());
        b.extend(8u32.to_le_bytes());
        b.extend(2u64.to_le_bytes());
        s(&mut b, "a");
        s(&mut b, "bc");
        s(&mut b, "tok_embd");
        b.extend(2u32.to_le_bytes());
        b.extend(10u64.to_le_bytes());
        b.extend(20u64.to_le_bytes());
        b.extend(0u32.to_le_bytes());
        b.extend(0u64.to_le_bytes());
        let p = std::env::temp_dir().join("bk_test.gguf");
        std::fs::File::create(&p).unwrap().write_all(&b).unwrap();
        let i = parse(&p).unwrap();
        assert_eq!(i.arch(), Some("llama"));
        assert_eq!(i.arch_get("context_length"), Some("4096"));
        assert_eq!(i.get("tokenizer.ggml.tokens"), Some("[2 items]"));
        assert_eq!(i.param_count, 200);
    }
}
