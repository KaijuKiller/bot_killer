// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 kaiju_killer
//! Background download / install manager. Each job runs on its own thread and
//! reports progress through shared state, so several can run at once.
use crate::app::AppMsg;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// `https://huggingface.co/<repo>/resolve/main/<file>`, with each path segment
/// percent-encoded (file names can contain spaces, `#`, `?`, etc.).
pub fn hf_file_url(repo: &str, file: &str) -> String {
    let enc = |s: &str| -> String {
        s.bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                    (b as char).to_string()
                }
                _ => format!("%{b:02X}"),
            })
            .collect()
    };
    let path = |s: &str| s.split('/').map(enc).collect::<Vec<_>>().join("/");
    format!(
        "https://huggingface.co/{}/resolve/main/{}",
        path(repo),
        path(file)
    )
}

#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Starting,
    Downloading,
    Done,
    Failed(String),
    Cancelled,
}

#[derive(Debug, Clone)]
pub struct Job {
    pub id: u64,
    pub label: String,
    pub source: &'static str,
    pub dest: Option<PathBuf>,
    pub status: Status,
    pub phase: String,
    pub done: u64,
    pub total: u64,
    pub speed: f64,
    pub cancel: Arc<AtomicBool>,
    /// What started the job, so a failed one can be retried.
    pub origin: Option<Origin>,
}

#[derive(Debug, Clone)]
pub enum Origin {
    Hf {
        repo: String,
        file: String,
        install_dir: PathBuf,
        token: Option<String>,
    },
    Ollama {
        host: String,
        model: String,
    },
}

impl Job {
    pub fn active(&self) -> bool {
        matches!(self.status, Status::Starting | Status::Downloading)
    }
    pub fn ratio(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            (self.done as f64 / self.total as f64).clamp(0.0, 1.0)
        }
    }
}

#[derive(Clone, Default)]
pub struct Manager {
    pub jobs: Arc<Mutex<Vec<Job>>>,
    next: Arc<Mutex<u64>>,
}

impl Manager {
    pub fn snapshot(&self) -> Vec<Job> {
        self.jobs.lock().unwrap().clone()
    }
    pub fn active_count(&self) -> usize {
        self.jobs
            .lock()
            .unwrap()
            .iter()
            .filter(|j| j.active())
            .count()
    }
    pub fn cancel(&self, id: u64) {
        if let Some(j) = self.jobs.lock().unwrap().iter().find(|j| j.id == id) {
            j.cancel.store(true, Ordering::Relaxed);
        }
    }
    /// Starts a failed or cancelled job again (a partial download resumes).
    /// Returns false when the job can't be retried.
    pub fn retry(&self, id: u64, tx: Sender<AppMsg>) -> bool {
        let origin = {
            let mut jobs = self.jobs.lock().unwrap();
            let Some(pos) = jobs.iter().position(|j| {
                j.id == id && matches!(j.status, Status::Failed(_) | Status::Cancelled)
            }) else {
                return false;
            };
            let Some(o) = jobs[pos].origin.clone() else {
                return false;
            };
            jobs.remove(pos);
            o
        };
        match origin {
            Origin::Hf {
                repo,
                file,
                install_dir,
                token,
            } => self.start_hf(&repo, &file, install_dir, token, tx),
            Origin::Ollama { host, model } => self.start_ollama(&host, &model, tx),
        }
        true
    }

    pub fn clear_finished(&self) {
        self.jobs.lock().unwrap().retain(|j| j.active());
    }

    pub(crate) fn add(
        &self,
        label: String,
        source: &'static str,
        dest: Option<PathBuf>,
    ) -> (u64, Arc<AtomicBool>) {
        let mut n = self.next.lock().unwrap();
        *n += 1;
        let cancel = Arc::new(AtomicBool::new(false));
        self.jobs.lock().unwrap().push(Job {
            id: *n,
            label,
            source,
            dest,
            status: Status::Starting,
            phase: "queued".into(),
            done: 0,
            total: 0,
            speed: 0.0,
            cancel: cancel.clone(),
            origin: None,
        });
        (*n, cancel)
    }

    fn update(&self, id: u64, f: impl FnOnce(&mut Job)) {
        if let Some(j) = self.jobs.lock().unwrap().iter_mut().find(|j| j.id == id) {
            f(j);
        }
    }

    fn finish(&self, id: u64, res: anyhow::Result<()>, cancel: &AtomicBool, tx: &Sender<AppMsg>) {
        self.update(id, |j| {
            j.status = match res {
                _ if cancel.load(Ordering::Relaxed) => Status::Cancelled,
                Ok(()) => {
                    j.done = j.total.max(j.done);
                    Status::Done
                }
                Err(e) => Status::Failed(e.to_string()),
            };
            j.speed = 0.0;
        });
        let _ = tx.send(AppMsg::JobFinished);
    }

    pub fn start_hf(
        &self,
        repo: &str,
        file: &str,
        install_dir: PathBuf,
        token: Option<String>,
        tx: Sender<AppMsg>,
    ) {
        let folder = repo.replace('/', "__");
        let base = file.rsplit('/').next().unwrap_or(file).to_string();
        let dest = install_dir.join(folder).join(&base);
        let (id, cancel) = self.add(
            format!("{repo} / {base}"),
            "Hugging Face",
            Some(dest.clone()),
        );
        self.update(id, |j| {
            j.origin = Some(Origin::Hf {
                repo: repo.to_string(),
                file: file.to_string(),
                install_dir: install_dir.clone(),
                token: token.clone(),
            })
        });
        let url = hf_file_url(repo, file);
        let me = self.clone();
        std::thread::spawn(move || {
            let r = me.run_http(id, &url, &dest, token.as_deref(), &cancel);
            me.finish(id, r, &cancel, &tx);
        });
    }

    pub(crate) fn run_http(
        &self,
        id: u64,
        url: &str,
        dest: &PathBuf,
        token: Option<&str>,
        cancel: &AtomicBool,
    ) -> anyhow::Result<()> {
        if dest.exists() {
            anyhow::bail!("already installed at {}", dest.display());
        }
        std::fs::create_dir_all(dest.parent().unwrap())?;
        let part = dest.with_extension("gguf.part");
        let have = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        let mut req = crate::remote::hf_get(url, token);
        if have > 0 {
            req = req.header("Range", format!("bytes={have}-"));
        }
        self.update(id, |j| j.phase = "connecting".into());
        let resp = crate::remote::check(req.call())?;
        let resumed = resp.status() == 206;
        let len: u64 = resp
            .headers()
            .get("Content-Length")
            .and_then(|v| v.to_str().ok()?.parse().ok())
            .unwrap_or(0);
        let start = if resumed { have } else { 0 };
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .append(resumed)
            .truncate(!resumed)
            .open(&part)?;
        self.update(id, |j| {
            j.total = start + len;
            j.done = start;
            j.status = Status::Downloading;
            j.phase = "downloading".into();
        });

        let mut reader = resp.into_body().into_reader();
        let mut buf = vec![0u8; 256 * 1024];
        let mut done = start;
        let (mut t0, mut b0) = (Instant::now(), done);
        loop {
            if cancel.load(Ordering::Relaxed) {
                anyhow::bail!("cancelled");
            }
            let n = reader.read(&mut buf)?;
            if n == 0 {
                break;
            }
            file.write_all(&buf[..n])?;
            done += n as u64;
            let dt = t0.elapsed().as_secs_f64();
            if dt >= 0.5 {
                let speed = (done - b0) as f64 / dt;
                (t0, b0) = (Instant::now(), done);
                self.update(id, |j| {
                    j.done = done;
                    j.speed = speed;
                });
            }
        }
        file.flush()?;
        if len > 0 && done < start + len {
            anyhow::bail!("connection closed early; retry to resume");
        }
        std::fs::rename(&part, dest)?;
        self.update(id, |j| j.done = done);
        Ok(())
    }

    pub fn start_ollama(&self, host: &str, model: &str, tx: Sender<AppMsg>) {
        let (id, cancel) = self.add(model.to_string(), "Ollama", None);
        self.update(id, |j| {
            j.origin = Some(Origin::Ollama {
                host: host.to_string(),
                model: model.to_string(),
            })
        });
        let url = format!("{}/api/pull", host.trim_end_matches('/'));
        let model = model.to_string();
        let me = self.clone();
        std::thread::spawn(move || {
            let r = me.run_ollama(id, &url, &model, &cancel);
            me.finish(id, r, &cancel, &tx);
        });
    }

    fn run_ollama(
        &self,
        id: u64,
        url: &str,
        model: &str,
        cancel: &AtomicBool,
    ) -> anyhow::Result<()> {
        use std::io::BufRead;
        self.update(id, |j| j.phase = "contacting ollama".into());
        // The daemon is local: no proxy, no read timeout (a pull streams for a long time).
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .proxy(None)
            .http_status_as_error(false)
            .timeout_connect(Some(std::time::Duration::from_secs(10)))
            .build()
            .into();
        let mut resp = agent
            .post(url)
            .send_json(serde_json::json!({ "model": model, "stream": true }))
            .map_err(|e| match e {
                ureq::Error::Json(e) => anyhow::anyhow!(e),
                _ => anyhow::anyhow!(
                    "Ollama daemon not reachable at {url} (is `ollama serve` running?)"
                ),
            })?;
        if resp.status().as_u16() >= 400 {
            let body = resp
                .body_mut()
                .with_config()
                .limit(4096)
                .read_to_string()
                .unwrap_or_default();
            let msg = serde_json::from_str::<serde_json::Value>(&body)
                .ok()
                .and_then(|v| v["error"].as_str().map(str::to_string))
                .unwrap_or(body);
            anyhow::bail!(
                "Ollama returned HTTP {}: {}",
                resp.status().as_u16(),
                msg.trim()
            );
        }
        let mut layers: std::collections::HashMap<String, (u64, u64)> = Default::default();
        let (mut t0, mut b0) = (Instant::now(), 0u64);
        for line in std::io::BufReader::new(resp.into_body().into_reader()).lines() {
            if cancel.load(Ordering::Relaxed) {
                anyhow::bail!("cancelled"); // dropping the stream aborts the pull
            }
            let line = line?;
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) else {
                continue;
            };
            if let Some(e) = v["error"].as_str() {
                anyhow::bail!("{e}");
            }
            let status = v["status"].as_str().unwrap_or("").to_string();
            if let (Some(d), Some(t)) = (v["digest"].as_str(), v["total"].as_u64()) {
                layers.insert(d.to_string(), (v["completed"].as_u64().unwrap_or(0), t));
            }
            let done: u64 = layers.values().map(|l| l.0).sum();
            let total: u64 = layers.values().map(|l| l.1).sum();
            let dt = t0.elapsed().as_secs_f64();
            let speed = if dt >= 0.5 {
                let s = done.saturating_sub(b0) as f64 / dt;
                (t0, b0) = (Instant::now(), done);
                Some(s)
            } else {
                None
            };
            self.update(id, |j| {
                j.status = Status::Downloading;
                j.phase = if status.starts_with("pulling ") && status.len() > 20 {
                    "pulling layers".into()
                } else {
                    status.clone()
                };
                j.done = done;
                j.total = total;
                if let Some(s) = speed {
                    j.speed = s;
                }
            });
            if status == "success" {
                return Ok(());
            }
        }
        anyhow::bail!("stream ended without success")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn encodes_hf_urls() {
        assert_eq!(
            super::hf_file_url("org/repo", "Q4_K_M/my model#1.gguf"),
            "https://huggingface.co/org/repo/resolve/main/Q4_K_M/my%20model%231.gguf"
        );
    }
}
