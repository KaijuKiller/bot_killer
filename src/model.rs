// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 kaiju_killer
use ratatui::style::Color;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Gguf,
    Ggml,
    Ollama,
    SafeTensors,
}

impl Format {
    pub fn label(self) -> &'static str {
        match self {
            Format::Gguf => "GGUF",
            Format::Ggml => "GGML",
            Format::Ollama => "OLLAMA",
            Format::SafeTensors => "SAFETENSORS",
        }
    }
    pub fn color(self) -> Color {
        match self {
            Format::Gguf => Color::Rgb(255, 140, 50),
            Format::Ggml => Color::Rgb(230, 200, 60),
            Format::Ollama => Color::Rgb(90, 200, 230),
            Format::SafeTensors => Color::Rgb(180, 120, 255),
        }
    }
}

/// The software / ecosystem a model belongs to. Drives the logo on each card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Software {
    Ollama,
    LmStudio,
    HuggingFace,
    LlamaCpp,
    Gpt4All,
    Jan,
    BotKiller,
    Generic,
}

impl Software {
    pub fn name(self) -> &'static str {
        match self {
            Software::Ollama => "Ollama",
            Software::LmStudio => "LM Studio",
            Software::HuggingFace => "Hugging Face",
            Software::LlamaCpp => "llama.cpp",
            Software::Gpt4All => "GPT4All",
            Software::Jan => "Jan",
            Software::BotKiller => "bot_killer",
            Software::Generic => "Local file",
        }
    }

    pub fn color(self) -> Color {
        match self {
            Software::Ollama => Color::Rgb(235, 235, 235),
            Software::LmStudio => Color::Rgb(150, 110, 255),
            Software::HuggingFace => Color::Rgb(255, 205, 40),
            Software::LlamaCpp => Color::Rgb(255, 130, 60),
            Software::Gpt4All => Color::Rgb(80, 210, 120),
            Software::Jan => Color::Rgb(80, 160, 255),
            Software::BotKiller => Color::Rgb(220, 20, 60),
            Software::Generic => Color::Rgb(150, 150, 150),
        }
    }

    /// 3-row, 6-column logo drawn with block characters.
    pub fn logo(self) -> [&'static str; 3] {
        match self {
            Software::Ollama => [" ▞▖▗▚ ", "▐•ᴥ•▌ ", " ▀▀▀▀ "],
            Software::LmStudio => ["▛▀▀▀▀▜", "▌ LM ▐", "▙▄▄▄▄▟"],
            Software::HuggingFace => [" ▄▀▀▄ ", "▐•◡•▌ ", " ▀▄▄▀ "],
            Software::LlamaCpp => [" ▗▄▄▖ ", "▐ C++▌", " ▝▀▀▘ "],
            Software::Gpt4All => ["▗▄▄▄▄▖", "▐GPT4▌", "▝▀▀▀▀▘"],
            Software::Jan => ["   ▐█ ", "   ▐█ ", " ▀▀▀▘ "],
            Software::BotKiller => [" ▄██▄ ", "█▀██▀█", " ▀▀▀▀ "],
            Software::Generic => [" ▛▀▀▚ ", " ▌  ▐ ", " ▙▄▄▟ "],
        }
    }
}

#[derive(Debug, Clone)]
pub struct LocalModel {
    pub name: String,
    pub format: Format,
    pub software: Software,
    pub path: PathBuf,
    /// Path to a GGUF/GGML file we can parse for specs (for Ollama: the model blob).
    pub weights: Option<PathBuf>,
    pub size: u64,
    pub modified: Option<std::time::SystemTime>,
    /// Extra key/values discovered during scanning (e.g. Ollama manifest config).
    pub extra: Vec<(String, String)>,
}

pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{bytes} B")
    } else {
        format!("{v:.1} {}", UNITS[i])
    }
}

pub fn human_count(n: u64) -> String {
    match n {
        0..=999 => n.to_string(),
        1_000..=999_999 => format!("{:.1}K", n as f64 / 1e3),
        1_000_000..=999_999_999 => format!("{:.1}M", n as f64 / 1e6),
        _ => format!("{:.1}B", n as f64 / 1e9),
    }
}

pub fn human_age_secs(secs: i64) -> String {
    let d = secs / 86_400;
    if secs < 3600 {
        format!("{}m ago", (secs / 60).max(1))
    } else if d < 1 {
        format!("{}h ago", secs / 3600)
    } else if d < 30 {
        format!("{d}d ago")
    } else if d < 365 {
        format!("{}mo ago", d / 30)
    } else {
        format!("{:.1}y ago", d as f64 / 365.0)
    }
}

pub fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else if max <= 1 {
        "…".into()
    } else {
        let mut t: String = s.chars().take(max - 1).collect();
        t.push('…');
        t
    }
}

/// Short blurb for well-known architectures when the file has no description.
pub fn family_blurb(arch: &str) -> Option<&'static str> {
    let a = arch.to_lowercase();
    let pairs: &[(&str, &str)] = &[
        (
            "llama",
            "Meta's Llama family: decoder-only transformer, the reference architecture most open models build on. Good general chat and instruction following.",
        ),
        (
            "mistral",
            "Mistral AI's efficient transformer using grouped-query and sliding-window attention. Strong quality for its size.",
        ),
        (
            "mixtral",
            "Mistral AI's sparse Mixture-of-Experts model. Only a few experts run per token, so it is fast for its total parameter count.",
        ),
        (
            "qwen",
            "Alibaba's Qwen family: multilingual models strong at coding, math and long context.",
        ),
        (
            "gemma",
            "Google's Gemma open models, built from the research behind Gemini.",
        ),
        (
            "phi",
            "Microsoft's Phi small language models, trained on high-quality synthetic data for strong reasoning at a small size.",
        ),
        (
            "deepseek",
            "DeepSeek's open models, known for strong reasoning and coding results.",
        ),
        (
            "command-r",
            "Cohere's Command R models, tuned for retrieval-augmented generation and tool use.",
        ),
        (
            "starcoder",
            "BigCode's StarCoder code models, trained on permissively licensed source code.",
        ),
        (
            "falcon",
            "TII's Falcon models, trained largely on the RefinedWeb dataset.",
        ),
        (
            "bert",
            "BERT-style encoder, usually used for embeddings rather than chat.",
        ),
        (
            "nomic",
            "Nomic embedding model for retrieval and semantic search.",
        ),
        (
            "granite",
            "IBM's Granite enterprise models for code and language.",
        ),
        (
            "olmo",
            "AI2's OLMo: fully open model with open data and training code.",
        ),
        ("gpt-oss", "OpenAI's open-weight gpt-oss reasoning models."),
        ("gptoss", "OpenAI's open-weight gpt-oss reasoning models."),
        (
            "mamba",
            "State-space model (Mamba): linear-time sequence modelling instead of attention.",
        ),
    ];
    pairs.iter().find(|(k, _)| a.contains(k)).map(|(_, v)| *v)
}
