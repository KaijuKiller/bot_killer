// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 kaiju_killer
//! Discovers locally installed models: Ollama manifests plus GGUF / GGML /
//! safetensors files in the folders used by common local-LLM apps.
use crate::config::Config;
use crate::gguf;
use crate::model::{Format, LocalModel, Software};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub fn scan(cfg: &Config) -> Vec<LocalModel> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for root in ollama_roots() {
        scan_ollama(&root, &mut out, &mut seen);
    }
    for (dir, depth) in file_roots(cfg) {
        scan_files(&dir, depth, cfg, &mut out, &mut seen);
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    out
}

fn home() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("."))
}

fn ollama_roots() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(p) = std::env::var("OLLAMA_MODELS") {
        v.push(PathBuf::from(p));
    }
    v.push(home().join(".ollama/models"));
    v.push(PathBuf::from("/usr/share/ollama/.ollama/models"));
    v.push(PathBuf::from("/var/lib/ollama/.ollama/models"));
    v.into_iter()
        .filter(|p| p.join("manifests").is_dir())
        .collect()
}

fn file_roots(cfg: &Config) -> Vec<(PathBuf, usize)> {
    let h = home();
    let hf = std::env::var("HF_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| h.join(".cache/huggingface"));
    let mut v = vec![
        (cfg.gguf_install_path.clone(), 6),
        (h.join(".lmstudio/models"), 6),
        (h.join(".cache/lm-studio/models"), 6),
        (hf.join("hub"), 6),
        (h.join(".local/share/nomic.ai/GPT4All"), 3),
        (h.join("Library/Application Support/nomic.ai/GPT4All"), 3),
        (h.join("jan/models"), 5),
        (h.join(".local/share/Jan/data/models"), 5),
        (h.join("llama.cpp/models"), 4),
        (h.join(".cache/llama.cpp"), 4),
        (h.join("models"), 5),
        (h.join("Downloads"), 3),
    ];
    if let Some(d) = dirs::download_dir() {
        v.push((d, 3));
    }
    // Windows / per-OS app data locations (GPT4All, Jan, LM Studio).
    if let Some(d) = dirs::data_local_dir() {
        v.push((d.join("nomic.ai").join("GPT4All"), 3));
    }
    if let Some(d) = dirs::data_dir() {
        v.push((d.join("Jan").join("data").join("models"), 5));
        v.push((d.join("nomic.ai").join("GPT4All"), 3));
    }
    for d in &cfg.extra_scan_dirs {
        v.push((d.clone(), 6));
    }
    let mut seen = HashSet::new();
    v.into_iter()
        .filter(|(p, _)| p.is_dir() && seen.insert(p.clone()))
        .collect()
}

fn classify(path: &Path, cfg: &Config) -> Software {
    if path.starts_with(&cfg.gguf_install_path) {
        return Software::BotKiller;
    }
    let s = path.to_string_lossy().to_lowercase();
    if s.contains("lmstudio") || s.contains("lm-studio") {
        Software::LmStudio
    } else if s.contains("huggingface") {
        Software::HuggingFace
    } else if s.contains("gpt4all") {
        Software::Gpt4All
    } else if s.contains("/jan/") || s.contains("\\jan\\") {
        Software::Jan
    } else if s.contains("llama.cpp") {
        Software::LlamaCpp
    } else if s.contains(".ollama") {
        Software::Ollama
    } else {
        Software::Generic
    }
}

// ---------------------------------------------------------------- Ollama ---

fn scan_ollama(root: &Path, out: &mut Vec<LocalModel>, seen: &mut HashSet<PathBuf>) {
    let manifests = root.join("manifests");
    for e in WalkDir::new(&manifests)
        .min_depth(4)
        .max_depth(4)
        .into_iter()
        .flatten()
    {
        if !e.file_type().is_file() {
            continue;
        }
        let Ok(rel) = e.path().strip_prefix(&manifests) else {
            continue;
        };
        let parts: Vec<String> = rel
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        let [registry, ns, model, tag] = parts.as_slice() else {
            continue;
        };
        let name = if registry == "registry.ollama.ai" && ns == "library" {
            format!("{model}:{tag}")
        } else if registry == "registry.ollama.ai" {
            format!("{ns}/{model}:{tag}")
        } else {
            format!("{registry}/{ns}/{model}:{tag}")
        };
        let Ok(text) = std::fs::read_to_string(e.path()) else {
            continue;
        };
        let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        let blob = |digest: &str| root.join("blobs").join(digest.replace(':', "-"));

        let mut size = 0u64;
        let mut weights = None;
        if let Some(layers) = json["layers"].as_array() {
            for l in layers {
                size += l["size"].as_u64().unwrap_or(0);
                if l["mediaType"].as_str() == Some("application/vnd.ollama.image.model")
                    && let Some(d) = l["digest"].as_str()
                {
                    weights = Some(blob(d));
                }
            }
        }
        let mut extra = vec![("Registry".into(), registry.clone())];
        if let Some(d) = json["config"]["digest"].as_str()
            && let Ok(c) = std::fs::read_to_string(blob(d))
            && let Ok(c) = serde_json::from_str::<serde_json::Value>(&c)
        {
            for (k, label) in [
                ("model_family", "Family"),
                ("model_type", "Parameters"),
                ("file_type", "Quantization"),
                ("model_format", "Weights format"),
            ] {
                if let Some(v) = c[k].as_str().filter(|v| !v.is_empty()) {
                    extra.push((label.into(), v.into()));
                }
            }
        }
        if let Some(w) = &weights {
            seen.insert(w.clone());
        }
        out.push(LocalModel {
            name,
            format: Format::Ollama,
            software: Software::Ollama,
            path: e.path().to_path_buf(),
            weights,
            size,
            modified: e.metadata().ok().and_then(|m| m.modified().ok()),
            extra,
        });
    }
}

// ----------------------------------------------------------------- Files ---

/// Splits "name-00001-of-00004" into ("name", 1).
fn shard(stem: &str) -> Option<(&str, u32)> {
    let (head, tail) = stem.rsplit_once("-of-")?;
    if tail.len() != 5 || !tail.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let (base, idx) = head.rsplit_once('-')?;
    if idx.len() != 5 {
        return None;
    }
    Some((base, idx.parse().ok()?))
}

fn hf_repo_name(path: &Path) -> Option<String> {
    path.ancestors().find_map(|a| {
        let n = a.file_name()?.to_str()?;
        let rest = n.strip_prefix("models--")?;
        Some(rest.replacen("--", "/", 1))
    })
}

fn scan_files(
    dir: &Path,
    depth: usize,
    cfg: &Config,
    out: &mut Vec<LocalModel>,
    seen: &mut HashSet<PathBuf>,
) {
    // safetensors are grouped per folder (sharded checkpoints).
    let mut st_groups: BTreeMap<PathBuf, (u64, Option<std::time::SystemTime>, PathBuf)> =
        BTreeMap::new();
    let walker = WalkDir::new(dir)
        .max_depth(depth)
        .follow_links(true)
        .into_iter()
        .filter_entry(|e| {
            let n = e.file_name().to_string_lossy();
            !(e.depth() > 0
                && e.file_type().is_dir()
                && (n.starts_with('.') || n == "node_modules" || n == "blobs"))
        });
    for e in walker.flatten() {
        if !e.file_type().is_file() {
            continue;
        }
        let path = e.path();
        let ext = path
            .extension()
            .and_then(|x| x.to_str())
            .unwrap_or("")
            .to_lowercase();
        if !matches!(ext.as_str(), "gguf" | "bin" | "ggml" | "safetensors") {
            continue;
        }
        let canon = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        if !seen.insert(canon) {
            continue;
        }
        let meta = e.metadata().ok();
        let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let modified = meta.and_then(|m| m.modified().ok());
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("model")
            .to_string();
        let software = classify(path, cfg);

        if ext == "safetensors" {
            let key = path
                .ancestors()
                .find(|a| {
                    a.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.starts_with("models--"))
                })
                .unwrap_or_else(|| path.parent().unwrap_or(path))
                .to_path_buf();
            let g = st_groups
                .entry(key)
                .or_insert((0, modified, path.to_path_buf()));
            g.0 += size;
            continue;
        }

        let format = match gguf::read_magic(path) {
            Some(gguf::MAGIC_GGUF) => Format::Gguf,
            Some(gguf::MAGIC_GGML | gguf::MAGIC_GGMF | gguf::MAGIC_GGJT) => Format::Ggml,
            _ => continue, // .bin that isn't a ggml model (e.g. pytorch weights)
        };
        if stem.to_lowercase().starts_with("mmproj") {
            continue; // vision projector, not a standalone model
        }
        let (name, size) = match shard(&stem) {
            Some((_, n)) if n != 1 => continue,
            Some((base, _)) => {
                let total = path
                    .parent()
                    .map(|p| {
                        std::fs::read_dir(p)
                            .into_iter()
                            .flatten()
                            .flatten()
                            .filter(|f| f.file_name().to_string_lossy().starts_with(base))
                            .filter_map(|f| f.metadata().ok())
                            .map(|m| m.len())
                            .sum()
                    })
                    .unwrap_or(size);
                (base.to_string(), total)
            }
            None => (stem, size),
        };
        let mut extra = Vec::new();
        if let Some(repo) = hf_repo_name(path) {
            extra.push(("Repository".into(), repo));
        }
        out.push(LocalModel {
            name,
            format,
            software,
            path: path.to_path_buf(),
            weights: (format == Format::Gguf).then(|| path.to_path_buf()),
            size,
            modified,
            extra,
        });
    }
    for (key, (size, modified, first)) in st_groups {
        let name = hf_repo_name(&key).unwrap_or_else(|| {
            key.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        });
        let mut extra = Vec::new();
        let cfg_json = first.parent().map(|p| p.join("config.json"));
        if let Some(c) = cfg_json
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        {
            for (k, label) in [
                ("model_type", "Architecture"),
                ("max_position_embeddings", "Context length"),
                ("hidden_size", "Embedding length"),
                ("num_hidden_layers", "Layers"),
                ("num_attention_heads", "Attention heads"),
                ("torch_dtype", "Dtype"),
                ("vocab_size", "Vocab size"),
            ] {
                if !c[k].is_null() {
                    extra.push((label.into(), c[k].to_string().trim_matches('"').to_string()));
                }
            }
        }
        out.push(LocalModel {
            name,
            format: Format::SafeTensors,
            software: classify(&first, cfg),
            path: first.parent().unwrap_or(&first).to_path_buf(),
            weights: None,
            size,
            modified,
            extra,
        });
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn shard_names() {
        assert_eq!(
            super::shard("llama-70b-q4-00001-of-00003"),
            Some(("llama-70b-q4", 1))
        );
        assert_eq!(super::shard("llama"), None);
    }
}
