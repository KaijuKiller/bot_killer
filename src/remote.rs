// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 kaiju_killer
//! Remote model catalogs: Hugging Face (public JSON API) and the Ollama library.
use anyhow::{Result, anyhow};
use serde_json::Value;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Repo {
    HuggingFace,
    Ollama,
}

impl Repo {
    pub fn name(self) -> &'static str {
        match self {
            Repo::HuggingFace => "Hugging Face",
            Repo::Ollama => "Ollama Library",
        }
    }
    pub fn sorts(self) -> &'static [(&'static str, &'static str)] {
        // (label, api value)
        match self {
            Repo::HuggingFace => &[
                ("Downloads", "downloads"),
                ("Likes", "likes"),
                ("Trending", "trendingScore"),
                ("Newest", "createdAt"),
                ("Recently updated", "lastModified"),
            ],
            Repo::Ollama => &[("Popular", "popular"), ("Newest", "newest")],
        }
    }
}

#[derive(Debug, Clone)]
pub struct RemoteModel {
    pub id: String,
    pub repo: Repo,
    pub downloads: Option<u64>,
    pub likes: Option<u64>,
    /// Seconds since last update / creation, used for the age filter.
    pub age_secs: Option<i64>,
    pub tags: Vec<String>,
    pub summary: String,
    /// Synthetic "pull exactly what I typed" entry.
    pub custom: bool,
}

#[derive(Debug, Clone, Default)]
pub struct RemoteDetail {
    pub description: String,
    pub specs: Vec<(String, String)>,
    /// Downloadable choices: (label, size). HF: GGUF file names. Ollama: model:tag.
    pub choices: Vec<(String, Option<u64>)>,
    /// Hugging Face: the repo requires accepting a license + a token.
    pub gated: bool,
}

/// A response from [`agent`]. 4xx/5xx responses are not errors at the ureq level, so
/// [`check`] can read the server's explanation (headers and body) before failing.
pub type Response = ureq::http::Response<ureq::Body>;

/// The shared HTTP client: proxy from `HTTPS_PROXY`/`NO_PROXY`, the operating system's
/// certificate store, and timeouts for connecting and for each read.
pub fn agent() -> &'static ureq::Agent {
    static AGENT: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    AGENT.get_or_init(|| {
        let tls = ureq::tls::TlsConfig::builder()
            .root_certs(ureq::tls::RootCerts::PlatformVerifier)
            .build();
        ureq::Agent::config_builder()
            .proxy(ureq::Proxy::try_from_env())
            .tls_config(tls)
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_per_read(Some(Duration::from_secs(60)))
            .user_agent(concat!("bot_killer/", env!("CARGO_PKG_VERSION")))
            .http_status_as_error(false)
            // Keep the HF token across huggingface.co -> huggingface.co redirects (renamed
            // repos), but never send it on to the CDN hosts that serve the files.
            .redirect_auth_headers(ureq::config::RedirectAuthHeaders::SameHost)
            .build()
            .into()
    })
}

/// GET with the Hugging Face token attached when one is configured.
pub fn hf_get(
    url: &str,
    token: Option<&str>,
) -> ureq::RequestBuilder<ureq::typestate::WithoutBody> {
    let req = agent().get(url);
    match token {
        Some(t) => req.header("Authorization", format!("Bearer {t}")),
        None => req,
    }
}

/// Turns a sent request into a successful response, or a descriptive error for network
/// failures and 4xx/5xx statuses.
pub fn check(r: Result<Response, ureq::Error>) -> Result<Response> {
    let resp = r.map_err(net_err)?;
    if resp.status().as_u16() >= 400 {
        return Err(status_err(resp));
    }
    Ok(resp)
}

fn status_err(mut resp: Response) -> anyhow::Error {
    use ureq::ResponseExt;
    let code = resp.status().as_u16();
    let host = resp.get_uri().host().unwrap_or("server").to_string();
    let hf = host.ends_with("huggingface.co") || host.ends_with("hf.co");
    let header = |name: &str| {
        resp.headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string)
    };
    let err_code = header("x-error-code");
    let mut msg = header("x-error-message");
    if msg.is_none() {
        // Fall back to the body: HF sends {"error": "..."}; CDNs send short text/XML.
        let body = resp
            .body_mut()
            .with_config()
            .limit(4096)
            .read_to_string()
            .unwrap_or_default();
        msg = serde_json::from_str::<Value>(&body)
            .ok()
            .and_then(|v| v["error"].as_str().map(str::to_string))
            .or_else(|| {
                let text: String = body
                    .split(['<', '>'])
                    .enumerate()
                    .filter(|(i, _)| i % 2 == 0)
                    .map(|(_, s)| s.trim())
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ");
                Some(text).filter(|t| !t.is_empty())
            });
    }
    let hint = match (code, err_code.as_deref()) {
        (401 | 403, Some("GatedRepo")) => {
            "This model is gated: open it on huggingface.co, accept its license, then add your Hugging Face token in Options."
        }
        (401, _) if hf => {
            "Hugging Face wants a login here: add your token in Options (huggingface.co → Settings → Access Tokens)."
        }
        (403, _) if hf => {
            "Access denied. If the model is gated, accept its license on huggingface.co with the same account as your token, and check the token has read access."
        }
        (403, _) => {
            "The download server refused the request. A VPN, proxy or firewall can cause this; try again without it."
        }
        (404, _) if hf => {
            "Not found: the file or repository may have been renamed, removed or made private."
        }
        (429, _) => {
            "Rate limited: wait a minute and retry, or add a Hugging Face token in Options for higher limits."
        }
        _ => "",
    };
    let mut out = format!("HTTP {code} from {host}");
    if let Some(m) = msg {
        out.push_str(&format!(
            ": {}",
            crate::model::truncate(m.trim().trim_end_matches('.'), 240)
        ));
    }
    if !hint.is_empty() {
        out.push_str(&format!(". {hint}"));
    }
    anyhow!(out)
}

/// A network-level failure (no HTTP status): DNS, connection, TLS, timeout.
pub fn net_err(e: ureq::Error) -> anyhow::Error {
    match e {
        ureq::Error::HostNotFound => {
            anyhow!("network error: host not found (check your connection)")
        }
        ureq::Error::ConnectionFailed => anyhow!("network error: connection failed"),
        ureq::Error::Timeout(t) => anyhow!("network error: timed out ({t})"),
        e => anyhow!("network error: {e}"),
    }
}

/// Seconds elapsed since an RFC 3339 / ISO 8601 UTC timestamp such as
/// `2026-11-19T04:41:00.000Z` (the format the Hugging Face API uses).
fn age_from(s: Option<&str>) -> Option<i64> {
    let then = parse_utc_timestamp(s?)?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs() as i64;
    Some((now - then).max(0))
}

/// Unix seconds for `YYYY-MM-DDTHH:MM:SS[.fff](Z|+HH:MM|-HH:MM)`.
fn parse_utc_timestamp(s: &str) -> Option<i64> {
    let num = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let b = s.as_bytes();
    if b.len() < 19
        || b[4] != b'-'
        || b[7] != b'-'
        || !matches!(b[10], b'T' | b't' | b' ')
        || b[13] != b':'
        || b[16] != b':'
    {
        return None;
    }
    let (y, mo, d, h, mi, sec) = (
        num(0, 4)?,
        num(5, 7)?,
        num(8, 10)?,
        num(11, 13)?,
        num(14, 16)?,
        num(17, 19)?,
    );
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || sec > 60 {
        return None;
    }
    // Skip fractional seconds, then apply the UTC offset.
    let mut rest = &s[19..];
    if let Some(r) = rest.strip_prefix('.') {
        rest = r.trim_start_matches(|c: char| c.is_ascii_digit());
    }
    let offset = match rest {
        "" | "Z" | "z" => 0,
        o if o.len() == 6 && (o.starts_with('+') || o.starts_with('-')) && &o[3..4] == ":" => {
            let secs = o[1..3].parse::<i64>().ok()? * 3600 + o[4..6].parse::<i64>().ok()? * 60;
            if o.starts_with('-') { -secs } else { secs }
        }
        _ => return None,
    };
    // Days from civil date (Howard Hinnant's algorithm), proleptic Gregorian.
    let y = if mo <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (mo + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + h * 3600 + mi * 60 + sec - offset)
}

// ------------------------------------------------------------ Hugging Face ---

pub fn hf_search(sort: &str, query: &str, token: Option<&str>) -> Result<Vec<RemoteModel>> {
    let mut req = hf_get("https://huggingface.co/api/models", token)
        .query("filter", "gguf")
        .query("sort", sort)
        .query("direction", "-1")
        .query("limit", "100");
    for e in [
        "downloads",
        "likes",
        "lastModified",
        "createdAt",
        "pipeline_tag",
        "tags",
    ] {
        req = req.query("expand[]", e);
    }
    if !query.trim().is_empty() {
        req = req.query("search", query.trim());
    }
    let v: Value = check(req.call())?.body_mut().read_json()?;
    let arr = v
        .as_array()
        .ok_or_else(|| anyhow!("unexpected response from Hugging Face"))?;
    Ok(arr
        .iter()
        .filter_map(|m| {
            let id = m["id"].as_str().or(m["modelId"].as_str())?.to_string();
            let age =
                age_from(m["lastModified"].as_str()).or_else(|| age_from(m["createdAt"].as_str()));
            let tags: Vec<String> = m["tags"]
                .as_array()
                .map(|t| {
                    t.iter()
                        .filter_map(|x| x.as_str())
                        .filter(|x| !x.contains(':') && *x != "gguf" && x.len() < 24)
                        .take(4)
                        .map(String::from)
                        .collect()
                })
                .unwrap_or_default();
            Some(RemoteModel {
                summary: m["pipeline_tag"].as_str().unwrap_or("gguf").to_string(),
                id,
                repo: Repo::HuggingFace,
                downloads: m["downloads"].as_u64(),
                likes: m["likes"].as_u64(),
                age_secs: age,
                tags,
                custom: false,
            })
        })
        .collect())
}

pub fn hf_detail(id: &str, token: Option<&str>) -> Result<RemoteDetail> {
    let v: Value = check(
        hf_get(&format!("https://huggingface.co/api/models/{id}"), token)
            .query("blobs", "true")
            .call(),
    )?
    .body_mut()
    .read_json()?;
    let mut d = RemoteDetail::default();
    if let Some(sib) = v["siblings"].as_array() {
        let mut files: Vec<(String, Option<u64>)> = sib
            .iter()
            .filter_map(|s| {
                let n = s["rfilename"].as_str()?;
                (n.to_lowercase().ends_with(".gguf") && !n.to_lowercase().contains("mmproj"))
                    .then(|| (n.to_string(), s["size"].as_u64()))
            })
            .collect();
        // Put the usual sweet-spot quantizations first.
        let rank = |n: &str| {
            let u = n.to_uppercase();
            ["Q4_K_M", "Q5_K_M", "Q4_K_S", "Q8_0", "Q6_K"]
                .iter()
                .position(|q| u.contains(q))
                .unwrap_or(99)
        };
        files.sort_by(|a, b| rank(&a.0).cmp(&rank(&b.0)).then(a.0.cmp(&b.0)));
        d.choices = files;
    }
    let g = &v["gguf"];
    let push = |d: &mut RemoteDetail, k: &str, val: &Value| {
        if !val.is_null() {
            d.specs
                .push((k.into(), val.to_string().trim_matches('"').to_string()));
        }
    };
    d.gated = match &v["gated"] {
        Value::Bool(b) => *b,
        Value::String(_) => true,
        _ => false,
    };
    d.specs.push((
        "Access".into(),
        if d.gated {
            "gated: accept the license on huggingface.co + token".into()
        } else {
            "public".into()
        },
    ));
    push(&mut d, "Architecture", &g["architecture"]);
    if let Some(t) = g["total"].as_u64() {
        d.specs
            .push(("Parameters".into(), format!("{:.2}B", t as f64 / 1e9)));
    }
    push(&mut d, "Context length", &g["context_length"]);
    push(&mut d, "Pipeline", &v["pipeline_tag"]);
    push(&mut d, "License", &v["cardData"]["license"]);
    let base = &v["cardData"]["base_model"];
    if let Some(b) = base.as_array().and_then(|a| a.first()) {
        push(&mut d, "Base model", b)
    } else {
        push(&mut d, "Base model", base)
    }
    push(&mut d, "Downloads (30d)", &v["downloads"]);
    push(&mut d, "Likes", &v["likes"]);
    push(&mut d, "Last modified", &v["lastModified"]);
    if let Some(l) = v["cardData"]["language"].as_array() {
        let langs: Vec<_> = l.iter().filter_map(|x| x.as_str()).take(8).collect();
        d.specs.push(("Languages".into(), langs.join(", ")));
    }
    d.specs
        .push(("GGUF files".into(), d.choices.len().to_string()));

    // Description: first prose paragraph of the README.
    d.description = check(
        hf_get(
            &format!("https://huggingface.co/{id}/raw/main/README.md"),
            token,
        )
        .call(),
    )
    .ok()
    .and_then(|mut r| r.body_mut().read_to_string().ok())
    .map(|md| readme_summary(&md))
    .filter(|s| !s.is_empty())
    .unwrap_or_else(|| format!("GGUF build of {id} hosted on Hugging Face."));
    Ok(d)
}

fn readme_summary(md: &str) -> String {
    let body = if let Some(rest) = md.strip_prefix("---") {
        rest.split_once("\n---").map(|(_, b)| b).unwrap_or(rest)
    } else {
        md
    };
    let mut out = String::new();
    for para in body.split("\n\n") {
        let p = para.trim();
        if p.is_empty()
            || p.starts_with('#')
            || p.starts_with('<')
            || p.starts_with('|')
            || p.starts_with("```")
            || p.starts_with('!')
            || p.starts_with('[')
            || p.starts_with("- ")
            || p.starts_with('*') && !p.starts_with("**")
        {
            continue;
        }
        let clean: String = strip_md(p);
        if clean.len() < 40 {
            continue;
        }
        out.push_str(&clean);
        if out.len() > 200 {
            break;
        }
        out.push(' ');
    }
    crate::model::truncate(out.trim(), 700)
}

fn strip_md(s: &str) -> String {
    // drop links' targets "[text](url)" -> "text", remove emphasis markers
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '*' | '_' | '`' => {}
            ']' if chars.peek() == Some(&'(') => {
                for c2 in chars.by_ref() {
                    if c2 == ')' {
                        break;
                    }
                }
            }
            '[' => {}
            '\n' => out.push(' '),
            _ => out.push(c),
        }
    }
    out
}

// ---------------------------------------------------------------- Ollama ---

/// Fetches the public library listing from ollama.com (HTML). Falls back to a
/// built-in catalog if the site can't be reached or its markup changed.
pub fn ollama_search(sort: &str, query: &str) -> (Vec<RemoteModel>, Option<String>) {
    let url = if query.trim().is_empty() {
        "https://ollama.com/library"
    } else {
        "https://ollama.com/search"
    };
    let live = check(
        agent()
            .get(url)
            .query("sort", sort)
            .query("o", sort)
            .query("q", query.trim())
            .call(),
    )
    .ok()
    .and_then(|mut r| r.body_mut().read_to_string().ok())
    .map(|h| parse_ollama_html(&h))
    .filter(|v| !v.is_empty());
    let (mut list, note) = match live {
        Some(v) => (v, None),
        None => {
            let q = query.trim().to_lowercase();
            let v = builtin_catalog()
                .into_iter()
                .filter(|m| {
                    q.is_empty() || m.id.contains(&q) || m.summary.to_lowercase().contains(&q)
                })
                .collect::<Vec<_>>();
            (
                v,
                Some("ollama.com unreachable: showing built-in catalog".to_string()),
            )
        }
    };
    let q = query.trim();
    if !q.is_empty() && !list.iter().any(|m| m.id == q) {
        list.insert(
            0,
            RemoteModel {
                id: q.to_string(),
                repo: Repo::Ollama,
                downloads: None,
                likes: None,
                age_secs: None,
                tags: vec![],
                summary: format!("Pull \"{q}\" directly by name"),
                custom: true,
            },
        );
    }
    (list, note)
}

fn between<'a>(s: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let i = s.find(start)? + start.len();
    let j = s[i..].find(end)? + i;
    Some(&s[i..j])
}

fn inner_text(s: &str, marker: &str) -> Option<String> {
    let i = s.find(marker)?;
    let rest = &s[i..];
    let gt = rest.find('>')? + 1;
    let lt = rest[gt..].find('<')? + gt;
    Some(html_unescape(rest[gt..lt].trim()))
}

fn html_unescape(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&#39;", "'")
        .replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

fn parse_count(s: &str) -> Option<u64> {
    let s = s.trim().replace(',', "");
    let (num, mult) = match s.chars().last()? {
        'K' => (&s[..s.len() - 1], 1e3),
        'M' => (&s[..s.len() - 1], 1e6),
        'B' => (&s[..s.len() - 1], 1e9),
        _ => (s.as_str(), 1.0),
    };
    Some((num.parse::<f64>().ok()? * mult) as u64)
}

fn parse_relative(s: &str) -> Option<i64> {
    let s = s.trim().to_lowercase();
    if s.contains("yesterday") {
        return Some(86_400);
    }
    let mut it = s.split_whitespace();
    let n_s = it.next()?;
    let n: i64 = if n_s == "a" || n_s == "an" {
        1
    } else {
        n_s.parse().ok()?
    };
    let unit = it.next()?;
    let mult = if unit.starts_with("min") {
        60
    } else if unit.starts_with("hour") {
        3600
    } else if unit.starts_with("day") {
        86_400
    } else if unit.starts_with("week") {
        604_800
    } else if unit.starts_with("month") {
        2_592_000
    } else if unit.starts_with("year") {
        31_536_000
    } else {
        return None;
    };
    Some(n * mult)
}

fn parse_ollama_html(html: &str) -> Vec<RemoteModel> {
    html.split("x-test-model")
        .skip(1)
        .filter_map(|chunk| {
            let name = between(chunk, "href=\"/library/", "\"")
                .or_else(|| between(chunk, "href=\"/", "\""))?
                .to_string();
            let summary = inner_text(chunk, "<p ").unwrap_or_default();
            let downloads = inner_text(chunk, "x-test-pull-count").and_then(|c| parse_count(&c));
            let age = inner_text(chunk, "x-test-updated").and_then(|u| parse_relative(&u));
            let mut tags = Vec::new();
            let mut rest = chunk;
            while let Some(i) = rest.find("x-test-size") {
                rest = &rest[i + 1..];
                if let Some(t) = inner_text(rest, "") {
                    tags.push(t);
                }
            }
            let mut caps = Vec::new();
            let mut rest = chunk;
            while let Some(i) = rest.find("x-test-capability") {
                rest = &rest[i + 1..];
                if let Some(t) = inner_text(rest, "") {
                    caps.push(t);
                }
            }
            tags.extend(caps);
            Some(RemoteModel {
                id: name,
                repo: Repo::Ollama,
                downloads,
                likes: None,
                age_secs: age,
                tags,
                summary,
                custom: false,
            })
        })
        .collect()
}

pub fn builtin_catalog() -> Vec<RemoteModel> {
    let entries: &[(&str, &str, &[&str])] = &[
        (
            "llama3.2",
            "Meta's Llama 3.2 small models for on-device chat and tool use.",
            &["1b", "3b"],
        ),
        (
            "llama3.1",
            "Meta's Llama 3.1 with 128K context.",
            &["8b", "70b", "405b"],
        ),
        (
            "gemma3",
            "Google's Gemma 3, multimodal and multilingual.",
            &["1b", "4b", "12b", "27b"],
        ),
        (
            "qwen3",
            "Alibaba's Qwen3 dense and MoE models with thinking mode.",
            &["0.6b", "1.7b", "4b", "8b", "14b", "30b", "32b"],
        ),
        (
            "qwen2.5-coder",
            "Qwen 2.5 tuned for code generation and repair.",
            &["0.5b", "1.5b", "3b", "7b", "14b", "32b"],
        ),
        (
            "deepseek-r1",
            "DeepSeek's open reasoning model and its distillations.",
            &["1.5b", "7b", "8b", "14b", "32b", "70b"],
        ),
        (
            "gpt-oss",
            "OpenAI's open-weight reasoning models.",
            &["20b", "120b"],
        ),
        (
            "mistral",
            "Mistral 7B, a fast, capable general model.",
            &["7b"],
        ),
        (
            "mistral-small",
            "Mistral Small, strong mid-size model with long context.",
            &["22b", "24b"],
        ),
        (
            "phi4",
            "Microsoft Phi-4, a 14B model strong at reasoning.",
            &["14b"],
        ),
        (
            "phi4-mini",
            "Compact Phi-4 with function calling.",
            &["3.8b"],
        ),
        (
            "llava",
            "Vision-language model combining a vision encoder with an LLM.",
            &["7b", "13b", "34b"],
        ),
        (
            "codellama",
            "Meta's Code Llama for code generation and discussion.",
            &["7b", "13b", "34b", "70b"],
        ),
        (
            "nomic-embed-text",
            "High-performing open embedding model.",
            &["latest"],
        ),
        (
            "mxbai-embed-large",
            "Large embedding model from mixedbread.ai.",
            &["latest"],
        ),
        (
            "tinyllama",
            "1.1B Llama trained on 3T tokens; tiny and quick.",
            &["1.1b"],
        ),
        (
            "smollm2",
            "Hugging Face's compact SmolLM2 family.",
            &["135m", "360m", "1.7b"],
        ),
        (
            "granite3.3",
            "IBM Granite 3.3 with improved reasoning.",
            &["2b", "8b"],
        ),
        (
            "command-r",
            "Cohere's model built for RAG and tool use.",
            &["35b"],
        ),
        (
            "starcoder2",
            "Open code models trained on The Stack v2.",
            &["3b", "7b", "15b"],
        ),
    ];
    entries
        .iter()
        .map(|(id, s, t)| RemoteModel {
            id: id.to_string(),
            repo: Repo::Ollama,
            downloads: None,
            likes: None,
            age_secs: None,
            tags: t.iter().map(|x| x.to_string()).collect(),
            summary: s.to_string(),
            custom: false,
        })
        .collect()
}

pub fn ollama_detail(m: &RemoteModel) -> RemoteDetail {
    let mut d = RemoteDetail {
        description: if m.summary.is_empty() {
            format!("{} from the Ollama library.", m.id)
        } else {
            m.summary.clone()
        },
        ..Default::default()
    };
    let size_tags: Vec<&String> = m
        .tags
        .iter()
        .filter(|t| t.chars().next().is_some_and(|c| c.is_ascii_digit()) || *t == "latest")
        .collect();
    if m.custom || m.id.contains(':') {
        d.choices.push((m.id.clone(), None));
    } else {
        d.choices.push((format!("{}:latest", m.id), None));
        for t in &size_tags {
            if *t != "latest" {
                d.choices.push((format!("{}:{t}", m.id), None));
            }
        }
    }
    if let Some(n) = m.downloads {
        d.specs.push(("Pulls".into(), crate::model::human_count(n)));
    }
    if let Some(a) = m.age_secs {
        d.specs
            .push(("Updated".into(), crate::model::human_age_secs(a)));
    }
    if !size_tags.is_empty() {
        d.specs.push((
            "Sizes".into(),
            size_tags
                .iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join(", "),
        ));
    }
    let caps: Vec<&str> = m
        .tags
        .iter()
        .map(|s| s.as_str())
        .filter(|t| !t.chars().next().is_some_and(|c| c.is_ascii_digit()) && *t != "latest")
        .collect();
    if !caps.is_empty() {
        d.specs.push(("Capabilities".into(), caps.join(", ")));
    }
    d.specs
        .push(("Format".into(), "Ollama (GGUF layers)".into()));
    d.specs
        .push(("Install via".into(), "local Ollama daemon /api/pull".into()));
    d
}

/// Removes an installed model through the local Ollama daemon (`DELETE /api/delete`).
pub fn ollama_delete(host: &str, model: &str) -> Result<()> {
    let url = format!("{}/api/delete", host.trim_end_matches('/'));
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .proxy(None)
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_global(Some(Duration::from_secs(60)))
        .build()
        .into();
    let resp = agent
        .delete(&url)
        .force_send_body()
        .send_json(serde_json::json!({ "model": model }))
        .map_err(|_| {
            anyhow::anyhow!("Ollama daemon not reachable at {host} (is `ollama serve` running?)")
        })?;
    check(Ok(resp)).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_timestamps() {
        assert_eq!(parse_utc_timestamp("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(
            parse_utc_timestamp("2000-03-01T00:00:00.000Z"),
            Some(951_868_800)
        );
        assert_eq!(
            parse_utc_timestamp("2026-11-19T04:41:00.123Z"),
            Some(1_795_063_260)
        );
        assert_eq!(
            parse_utc_timestamp("2026-11-19T05:41:00+01:00"),
            Some(1_795_063_260)
        );
        assert_eq!(
            parse_utc_timestamp("2024-02-29T12:00:00Z"),
            Some(1_709_208_000)
        );
        assert_eq!(parse_utc_timestamp("not a date"), None);
        assert_eq!(parse_utc_timestamp("2026-13-01T00:00:00Z"), None);
    }

    #[test]
    fn parses_counts_and_ages() {
        assert_eq!(parse_count("108.1M"), Some(108_100_000));
        assert_eq!(parse_count("950"), Some(950));
        assert_eq!(parse_relative("2 weeks ago"), Some(1_209_600));
        assert_eq!(parse_relative("a month ago"), Some(2_592_000));
    }
    #[test]
    fn parses_library_html() {
        let html = r#"<li x-test-model><a href="/library/llama3.2"><span x-test-search-response-title>llama3.2</span>
        <p class="x">Meta&#39;s small models.</p><span x-test-capability>tools</span><span x-test-size>1b</span>
        <span x-test-size>3b</span><span x-test-pull-count>20.5M</span><span x-test-updated>3 months ago</span></a></li>"#;
        let v = parse_ollama_html(html);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].id, "llama3.2");
        assert_eq!(v[0].summary, "Meta's small models.");
        assert_eq!(v[0].downloads, Some(20_500_000));
        assert!(v[0].tags.contains(&"3b".to_string()));
    }
    #[test]
    fn readme() {
        let md = "---\nlicense: mit\n---\n# Title\n\nThis is a **great** model trained on [lots](http://x) of data for testing purposes.\n";
        assert!(readme_summary(md).starts_with("This is a great model trained on lots of data"));
    }
}
