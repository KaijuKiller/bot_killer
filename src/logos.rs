// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 kaiju_killer
//! Model logos: the Hugging Face profile picture of the organisation behind a
//! model (Qwen for a Qwen GGUF, whoever uploaded it), drawn as a real image in
//! terminals that speak the kitty graphics protocol (Ghostty, kitty), as
//! half-block pixels elsewhere, or not at all.
//!
//! Pictures are fetched only while remote pulling and logo fetching are on, and
//! kept in `~/.cache/bot_killer/logos`. Nothing is fetched while scanning.
use image::DynamicImage;
use ratatui::Frame;
use ratatui::layout::{Rect, Size};
use ratatui_image::picker::{Picker, ProtocolType};
use ratatui_image::protocol::Protocol;
use ratatui_image::{Image, Resize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, SystemTime};

/// How logos are drawn (Options › Images).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Real images where the terminal can show them, half-blocks in other truecolor terminals.
    Auto,
    /// Half-block pixels even where real images would work.
    HalfBlocks,
    /// Block-art drawings only.
    Off,
}

impl Mode {
    pub fn parse(s: &str) -> Mode {
        match s.to_lowercase().as_str() {
            "halfblocks" | "half-blocks" => Mode::HalfBlocks,
            "off" | "none" => Mode::Off,
            _ => Mode::Auto,
        }
    }
    pub fn to_config(self) -> &'static str {
        match self {
            Mode::Auto => "auto",
            Mode::HalfBlocks => "halfblocks",
            Mode::Off => "off",
        }
    }
    pub fn step(self, dir: isize) -> Mode {
        const ALL: [Mode; 3] = [Mode::Auto, Mode::HalfBlocks, Mode::Off];
        let i = ALL.iter().position(|m| *m == self).unwrap_or(0) as isize;
        ALL[(i + dir).rem_euclid(3) as usize]
    }
}

enum Slot {
    Pending,
    Ready(DynamicImage),
    /// No picture: not cached and fetching is off, no such organisation, or a
    /// format we can't decode (SVG).
    Missing,
}

struct Request {
    org: String,
    network: bool,
}

pub struct Logos {
    /// What the terminal answered when asked at start-up.
    detected: Picker,
    truecolor: bool,
    slots: HashMap<String, Slot>,
    protos: HashMap<(String, u16, u16, bool), Option<Protocol>>,
    req: Sender<Request>,
    res: Receiver<(String, Option<DynamicImage>)>,
}

impl Logos {
    /// `picker` should come from [`Picker::from_query_stdio`], asked once after the
    /// terminal is in raw mode.
    pub fn new(picker: Picker, truecolor: bool) -> Self {
        let (req, rx) = std::sync::mpsc::channel::<Request>();
        let (tx, res) = std::sync::mpsc::channel();
        std::thread::spawn(move || worker(rx, tx));
        Logos {
            detected: picker,
            truecolor,
            slots: HashMap::new(),
            protos: HashMap::new(),
            req,
            res,
        }
    }

    /// For `--list` and tests: no terminal to ask.
    #[cfg(test)]
    pub fn offline() -> Self {
        Self::new(Picker::halfblocks(), true)
    }

    /// "Ghostty: images" style label for the Options menu.
    pub fn describe(&self, mode: Mode) -> String {
        let term = terminal_name();
        match (mode, self.detected.protocol_type()) {
            (Mode::Off, _) => "Off (block art)".into(),
            (Mode::HalfBlocks, _) => "Half-blocks".into(),
            (Mode::Auto, ProtocolType::Halfblocks) if self.truecolor => {
                format!("Auto ({term}: half-blocks)")
            }
            (Mode::Auto, ProtocolType::Halfblocks) => format!("Auto ({term}: block art)"),
            (Mode::Auto, _) => format!("Auto ({term}: images)"),
        }
    }

    fn picker(&self, mode: Mode) -> Option<Picker> {
        match mode {
            Mode::Off => None,
            Mode::Auto if self.detected.protocol_type() != ProtocolType::Halfblocks => {
                Some(self.detected.clone())
            }
            _ if !self.truecolor => None,
            _ => {
                let mut p = self.detected.clone();
                p.set_protocol_type(ProtocolType::Halfblocks);
                Some(p)
            }
        }
    }

    /// Takes in pictures the worker has finished with.
    pub fn tick(&mut self) {
        while let Ok((org, img)) = self.res.try_recv() {
            self.protos.retain(|k, _| k.0 != org);
            self.slots.insert(
                org,
                match img {
                    Some(i) => Slot::Ready(i),
                    None => Slot::Missing,
                },
            );
        }
    }

    /// Forgets pictures that were missing, so turning fetching on finds them.
    pub fn retry_missing(&mut self) {
        self.slots.retain(|_, s| !matches!(s, Slot::Missing));
    }

    /// Changing the image mode or theme needs fresh encodings.
    pub fn reset_encodings(&mut self) {
        self.protos.clear();
    }

    /// Draws `org`'s picture fitted and centred in `area`. Returns false when there
    /// is nothing to draw yet, so the caller can draw its fallback.
    pub fn draw(
        &mut self,
        f: &mut Frame,
        area: Rect,
        org: Option<&str>,
        mode: Mode,
        network: bool,
    ) -> bool {
        let Some(org) = org.filter(|o| !o.is_empty()) else {
            return false;
        };
        if area.width < 2 || area.height < 1 {
            return false;
        }
        let Some(picker) = self.picker(mode) else {
            return false;
        };
        match self.slots.get(org) {
            None => {
                self.slots.insert(org.to_string(), Slot::Pending);
                let _ = self.req.send(Request {
                    org: org.to_string(),
                    network,
                });
                return false;
            }
            Some(Slot::Pending | Slot::Missing) => return false,
            Some(Slot::Ready(_)) => {}
        }
        let halfblocks = picker.protocol_type() == ProtocolType::Halfblocks;
        let key = (org.to_string(), area.width, area.height, halfblocks);
        if !self.protos.contains_key(&key) {
            let Some(Slot::Ready(img)) = self.slots.get(org) else {
                return false;
            };
            let p = picker
                .new_protocol(
                    img.clone(),
                    Size::new(area.width, area.height),
                    Resize::Scale(None),
                )
                .ok();
            self.protos.insert(key.clone(), p);
        }
        let Some(Some(p)) = self.protos.get(&key) else {
            return false;
        };
        let sz = p.size();
        let r = Rect {
            x: area.x + area.width.saturating_sub(sz.width) / 2,
            y: area.y + area.height.saturating_sub(sz.height) / 2,
            width: sz.width.min(area.width),
            height: sz.height.min(area.height),
        };
        f.render_widget(Image::new(p), r);
        true
    }
}

fn terminal_name() -> String {
    if let Ok(t) = std::env::var("TERM_PROGRAM") {
        let t = t.trim_end_matches(".app");
        if !t.is_empty() {
            let mut c = t.chars();
            return c
                .next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default();
        }
    }
    match std::env::var("TERM").unwrap_or_default().as_str() {
        t if t.contains("ghostty") => "Ghostty".into(),
        t if t.contains("kitty") => "kitty".into(),
        _ => "this terminal".into(),
    }
}

// ------------------------------------------------------------- which org ---

/// Model family → the Hugging Face organisation that makes it. Matched against
/// the start of each word of the name, first match wins, so fine-tunes named
/// after both (DeepSeek-R1-Distill-Qwen, Hermes-3-Llama) get the maker first.
const FAMILIES: &[(&str, &str)] = &[
    ("deepseek", "deepseek-ai"),
    ("hermes", "NousResearch"),
    ("nous", "NousResearch"),
    ("dolphin", "cognitivecomputations"),
    ("openhermes", "teknium"),
    ("phind", "Phind"),
    ("tinyllama", "TinyLlama"),
    ("codellama", "meta-llama"),
    ("qwq", "Qwen"),
    ("qwen", "Qwen"),
    ("llama", "meta-llama"),
    ("mixtral", "mistralai"),
    ("mistral", "mistralai"),
    ("ministral", "mistralai"),
    ("codestral", "mistralai"),
    ("devstral", "mistralai"),
    ("magistral", "mistralai"),
    ("pixtral", "mistralai"),
    ("codegemma", "google"),
    ("gemma", "google"),
    ("phi", "microsoft"),
    ("orca", "microsoft"),
    ("smollm", "HuggingFaceTB"),
    ("smolvlm", "HuggingFaceTB"),
    ("zephyr", "HuggingFaceH4"),
    ("granite", "ibm-granite"),
    ("olmo", "allenai"),
    ("tulu", "allenai"),
    ("falcon", "tiiuae"),
    ("starcoder", "bigcode"),
    ("command", "CohereLabs"),
    ("aya", "CohereLabs"),
    ("internlm", "internlm"),
    ("chatglm", "zai-org"),
    ("glm", "zai-org"),
    ("kimi", "moonshotai"),
    ("minicpm", "openbmb"),
    ("exaone", "LGAI-EXAONE"),
    ("nemotron", "nvidia"),
    ("stablelm", "stabilityai"),
    ("vicuna", "lmsys"),
    ("openchat", "openchat"),
    ("nomic", "nomic-ai"),
    ("bge", "BAAI"),
    ("mxbai", "mixedbread-ai"),
    ("snowflake", "Snowflake"),
    ("jamba", "ai21labs"),
    ("hunyuan", "tencent"),
    ("baichuan", "baichuan-inc"),
    ("lfm", "LiquidAI"),
    ("whisper", "openai"),
    ("minilm", "sentence-transformers"),
];

/// The organisation behind a model, from its name (and any extra hints such as
/// the architecture). `None` when the name says nothing we know.
pub fn org_for(name: &str, hints: &[&str]) -> Option<&'static str> {
    let all = std::iter::once(name).chain(hints.iter().copied());
    for text in all {
        let lower = text.to_lowercase();
        if lower.contains("gpt-oss") || lower.contains("gptoss") {
            return Some("openai");
        }
        let words: Vec<&str> = lower
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect();
        if words.contains(&"yi") {
            return Some("01-ai");
        }
        if let Some((_, org)) = FAMILIES
            .iter()
            .find(|(fam, _)| words.iter().any(|w| w.starts_with(fam)))
        {
            return Some(org);
        }
    }
    None
}

/// The owner part of `owner/name`, or of a huggingface.co URL.
pub fn owner_of(repo: &str) -> Option<&str> {
    let r = repo
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_start_matches("huggingface.co/")
        .trim_start_matches("hf.co/");
    let (owner, rest) = r.split_once('/')?;
    (!owner.is_empty() && !rest.is_empty() && valid_org(owner)).then_some(owner)
}

fn valid_org(o: &str) -> bool {
    !o.is_empty()
        && o.len() <= 96
        && o.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        && !o.starts_with('.')
}

/// The organisation whose logo a local model shows.
pub fn local_org(m: &crate::model::LocalModel) -> Option<String> {
    let extra = |k: &str| {
        m.extra
            .iter()
            .find(|(key, _)| key == k)
            .map(|(_, v)| v.as_str())
    };
    let repo = extra("Repository");
    // Files bot_killer downloaded live in <install>/<owner>__<repo>/.
    let folder = m
        .path
        .parent()
        .and_then(|p| p.file_name())
        .map(|f| f.to_string_lossy().replace("__", "/"))
        .filter(|f| f.contains('/'));
    let mut hints: Vec<&str> = vec![];
    hints.extend(repo);
    hints.extend(folder.as_deref());
    hints.extend(extra("Family"));
    hints.extend(extra("Architecture"));
    org_for(&m.name, &hints)
        .map(String::from)
        .or_else(|| repo.and_then(owner_of).map(String::from))
        .or_else(|| folder.as_deref().and_then(owner_of).map(String::from))
}

/// The organisation whose logo a remote model shows: the family's maker, or
/// for a Hugging Face repo, its owner.
pub fn remote_org(m: &crate::remote::RemoteModel) -> Option<String> {
    let name = m.id.rsplit('/').next().unwrap_or(&m.id);
    org_for(name, &[]).map(String::from).or_else(|| {
        (m.repo == crate::remote::Repo::HuggingFace && !m.custom)
            .then(|| owner_of(&m.id).map(String::from))
            .flatten()
    })
}

// ------------------------------------------------------------- fetching ---

fn cache_dir() -> Option<PathBuf> {
    dirs::cache_dir().map(|d| d.join("bot_killer").join("logos"))
}

const MISSING_RETRY: Duration = Duration::from_secs(7 * 86_400);
const MAX_BYTES: u64 = 4 * 1024 * 1024;

fn worker(rx: Receiver<Request>, tx: Sender<(String, Option<DynamicImage>)>) {
    while let Ok(r) = rx.recv() {
        let img = load(&r.org, r.network);
        if tx.send((r.org, img)).is_err() {
            break;
        }
    }
}

fn load(org: &str, network: bool) -> Option<DynamicImage> {
    if !valid_org(org) {
        return None;
    }
    let dir = cache_dir();
    if let Some(d) = &dir {
        if let Ok(bytes) = std::fs::read(d.join(format!("{org}.img"))) {
            return decode(&bytes);
        }
        let marker = d.join(format!("{org}.none"));
        let fresh = std::fs::metadata(&marker)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| SystemTime::now().duration_since(t).ok())
            .is_some_and(|age| age < MISSING_RETRY);
        if fresh {
            return None;
        }
    }
    if !network {
        return None;
    }
    let fetched = fetch(org);
    if let Some(d) = &dir {
        let _ = std::fs::create_dir_all(d);
        match &fetched {
            Ok(Some(bytes)) => {
                let _ = std::fs::write(d.join(format!("{org}.img")), bytes);
            }
            // The organisation has no picture we can show: don't ask again for a week.
            Ok(None) => {
                let _ = std::fs::write(d.join(format!("{org}.none")), b"");
            }
            // Network trouble: try again next run.
            Err(_) => {}
        }
    }
    fetched.ok().flatten().and_then(|b| decode(&b))
}

/// `Ok(None)` = the organisation or user exists but has no usable picture, or
/// doesn't exist. `Err` = the network failed.
fn fetch(org: &str) -> anyhow::Result<Option<Vec<u8>>> {
    let agent = crate::remote::agent();
    let mut url = None;
    for kind in ["organizations", "users"] {
        let resp = agent
            .get(&format!("https://huggingface.co/api/{kind}/{org}/overview"))
            .call()?;
        if resp.status().as_u16() == 404 {
            continue;
        }
        let mut resp = crate::remote::check(Ok(resp))?;
        let v: serde_json::Value = resp.body_mut().read_json()?;
        url = v["avatarUrl"].as_str().map(String::from);
        break;
    }
    let Some(mut url) = url else { return Ok(None) };
    if url.starts_with('/') {
        url = format!("https://huggingface.co{url}");
    }
    // Default avatars are generated SVGs: not the organisation's logo, and not
    // something the image decoder reads.
    if url.split('?').next().unwrap_or("").ends_with(".svg") {
        return Ok(None);
    }
    let mut resp = crate::remote::check(agent.get(&url).call())?;
    let bytes = resp
        .body_mut()
        .with_config()
        .limit(MAX_BYTES)
        .read_to_vec()?;
    Ok(decode(&bytes).is_some().then_some(bytes))
}

fn decode(bytes: &[u8]) -> Option<DynamicImage> {
    let img = image::load_from_memory(bytes).ok()?;
    // Logos are small on screen; keep memory and encoding time down.
    Some(if img.width() > 512 || img.height() > 512 {
        img.thumbnail(512, 512)
    } else {
        img
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn families_map_to_their_makers() {
        assert_eq!(org_for("Qwen2.5-7B-Instruct-GGUF", &[]), Some("Qwen"));
        assert_eq!(org_for("qwen2.5-coder:7b", &[]), Some("Qwen"));
        assert_eq!(org_for("QwQ-32B-GGUF", &[]), Some("Qwen"));
        assert_eq!(
            org_for("DeepSeek-R1-Distill-Qwen-7B", &[]),
            Some("deepseek-ai")
        );
        assert_eq!(
            org_for("Hermes-3-Llama-3.1-8B.Q4_0", &[]),
            Some("NousResearch")
        );
        assert_eq!(org_for("Llama-3.2-3B-Instruct", &[]), Some("meta-llama"));
        assert_eq!(org_for("gemma2:9b", &[]), Some("google"));
        assert_eq!(org_for("Phi-3.5-mini-instruct", &[]), Some("microsoft"));
        assert_eq!(
            org_for("dolphin-mistral", &[]),
            Some("cognitivecomputations")
        );
        assert_eq!(org_for("phind-codellama", &[]), Some("Phind"));
        assert_eq!(org_for("gpt-oss:20b", &[]), Some("openai"));
        assert_eq!(org_for("Yi-1.5-9B", &[]), Some("01-ai"));
        assert_eq!(org_for("SmolLM2-1.7B-Instruct", &[]), Some("HuggingFaceTB"));
        assert_eq!(org_for("my-finetune", &["llama"]), Some("meta-llama"));
        assert_eq!(org_for("my-finetune", &[]), None);
        // a word that merely contains a family name doesn't count
        assert_eq!(org_for("graphite-helper", &[]), None);
    }

    #[test]
    fn owners() {
        assert_eq!(
            owner_of("bartowski/Qwen2.5-7B-Instruct-GGUF"),
            Some("bartowski")
        );
        assert_eq!(
            owner_of("https://huggingface.co/Qwen/Qwen2.5-7B"),
            Some("Qwen")
        );
        assert_eq!(owner_of("no-slash"), None);
        assert_eq!(owner_of("../etc/passwd"), None);
    }

    #[test]
    fn modes_round_trip() {
        for m in [Mode::Auto, Mode::HalfBlocks, Mode::Off] {
            assert_eq!(Mode::parse(m.to_config()), m);
        }
        assert_eq!(Mode::Off.step(1), Mode::Auto);
    }

    #[test]
    fn decodes_and_shrinks() {
        let img = image::RgbaImage::from_pixel(1200, 300, image::Rgba([200, 20, 30, 255]));
        let mut png = std::io::Cursor::new(vec![]);
        DynamicImage::ImageRgba8(img)
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let d = decode(png.get_ref()).unwrap();
        assert!(d.width() <= 512 && d.height() <= 512);
        assert!(decode(b"<svg/>").is_none());
    }

    #[test]
    fn offline_draw_falls_back() {
        let mut l = Logos::offline();
        let backend = ratatui::backend::TestBackend::new(20, 10);
        let mut term = ratatui::Terminal::new(backend).unwrap();
        term.draw(|f| {
            assert!(!l.draw(f, f.area(), Some("Qwen"), Mode::Auto, false));
            assert!(!l.draw(f, f.area(), None, Mode::Auto, false));
        })
        .unwrap();
    }
}
