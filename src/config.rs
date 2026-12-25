// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 kaiju_killer
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// `System` (follow the desktop palette), or a theme name with an optional
    /// ` bright` suffix, e.g. `Cobalt bright`. Old names (Crimson…) still work.
    pub theme: String,
    /// How logos are drawn: `auto`, `halfblocks` or `off`.
    pub images: String,
    /// Fetch organisation logos from Hugging Face (only while remote pulling is on).
    pub fetch_logos: bool,
    pub remote_enabled: bool,
    pub gguf_install_path: PathBuf,
    pub ollama_host: String,
    pub extra_scan_dirs: Vec<PathBuf>,
    /// Hugging Face access token (needed for gated models). Empty = not set.
    pub hf_token: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            theme: "System".into(),
            images: "auto".into(),
            fetch_logos: true,
            remote_enabled: false,
            gguf_install_path: default_install_path(),
            ollama_host: std::env::var("OLLAMA_HOST")
                .map(|h| {
                    if h.starts_with("http") {
                        h
                    } else {
                        format!("http://{h}")
                    }
                })
                .unwrap_or_else(|_| "http://127.0.0.1:11434".into()),
            extra_scan_dirs: vec![],
            hf_token: String::new(),
        }
    }
}

pub fn default_install_path() -> PathBuf {
    dirs::download_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join("Downloads")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("models")
}

fn config_file() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("bot_killer").join("config.json"))
}

impl Config {
    pub fn load() -> Self {
        let cfg: Config = config_file()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        // Always make sure the install directory exists (defaults to ~/Downloads/models).
        let _ = std::fs::create_dir_all(&cfg.gguf_install_path);
        cfg
    }

    pub fn save(&self) -> anyhow::Result<()> {
        if let Some(p) = config_file() {
            if let Some(dir) = p.parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::write(&p, serde_json::to_string_pretty(self)?)?;
            // The file may hold an access token: keep it private to this user.
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600));
            }
        }
        Ok(())
    }

    /// The Hugging Face token to use and where it came from: the Options
    /// setting first, then HF_TOKEN / HUGGING_FACE_HUB_TOKEN, then the token
    /// file written by `huggingface-cli login` / `hf auth login`.
    pub fn hf_token(&self) -> Option<(String, &'static str)> {
        let clean = |s: String| Some(s.trim().to_string()).filter(|s| !s.is_empty());
        if let Some(t) = clean(self.hf_token.clone()) {
            return Some((t, "Options"));
        }
        for var in ["HF_TOKEN", "HUGGING_FACE_HUB_TOKEN"] {
            if let Some(t) = std::env::var(var).ok().and_then(clean) {
                return Some((
                    t,
                    if var == "HF_TOKEN" {
                        "HF_TOKEN"
                    } else {
                        "HUGGING_FACE_HUB_TOKEN"
                    },
                ));
            }
        }
        let file = std::env::var("HF_TOKEN_PATH")
            .map(PathBuf::from)
            .ok()
            .or_else(|| {
                std::env::var("HF_HOME")
                    .ok()
                    .map(|h| PathBuf::from(h).join("token"))
            })
            .or_else(|| dirs::home_dir().map(|h| h.join(".cache/huggingface/token")))?;
        std::fs::read_to_string(file)
            .ok()
            .and_then(clean)
            .map(|t| (t, "huggingface-cli login"))
    }
}
