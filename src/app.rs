// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 kaiju_killer
use crate::config::{Config, default_install_path};
use crate::downloads::Manager;
use crate::gguf::{self, GgufInfo};
use crate::logos::{Logos, Mode};
use crate::model::{Format, LocalModel};
use crate::remote::{self, RemoteDetail, RemoteModel, Repo};
use crate::theme::{self, Choice, Theme};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Instant, SystemTime};

pub enum AppMsg {
    Scanned(Vec<LocalModel>),
    RemoteList(u64, Result<(Vec<RemoteModel>, Option<String>), String>),
    RemoteDetail(String, Result<RemoteDetail, String>),
    JobFinished,
    Deleted(Result<String, String>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Main,
    LocalDetail,
    Browse,
    RemoteDetail,
    Downloads,
    Options,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Downloads,
    Options,
    Add,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Grid,
    Button(Button),
    Nav(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Button(Button),
    Card(usize),
    Nav(usize),
    Row(usize),
    Tab(usize),
}

pub const AGE_FILTERS: &[(&str, Option<i64>)] = &[
    ("Any age", None),
    ("< 7 days", Some(7 * 86_400)),
    ("< 30 days", Some(30 * 86_400)),
    ("< 6 months", Some(182 * 86_400)),
    ("< 1 year", Some(365 * 86_400)),
];
pub const DL_FILTERS: &[(&str, u64)] = &[
    ("Any", 0),
    ("1K+", 1_000),
    ("10K+", 10_000),
    ("100K+", 100_000),
    ("1M+", 1_000_000),
];
pub const NAV_ITEMS: usize = 5; // repo, sort, age, downloads, search

/// One row of the Options popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opt {
    Theme,
    Bright,
    Images,
    FetchLogos,
    Remote,
    OllamaHost,
    HfToken,
    InstallPath,
    ResetPath,
    Rescan,
}

pub const OPTION_GROUPS: &[(&str, &[Opt])] = &[
    ("THEME", &[Opt::Theme, Opt::Bright]),
    ("IMAGES", &[Opt::Images, Opt::FetchLogos]),
    ("REMOTE", &[Opt::Remote, Opt::OllamaHost, Opt::HfToken]),
    ("FILES", &[Opt::InstallPath, Opt::ResetPath, Opt::Rescan]),
];

pub fn options() -> Vec<Opt> {
    OPTION_GROUPS
        .iter()
        .flat_map(|(_, o)| o.iter().copied())
        .collect()
}

/// Local sort orders, stepped with `s`.
pub const LOCAL_SORTS: &[&str] = &["recent", "name", "size"];

/// A question waiting for an answer (A6: confirmations name the action).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Confirm {
    DeleteModel(usize),
}

pub struct RemoteDetailState {
    pub model: RemoteModel,
    pub detail: Option<Result<RemoteDetail, String>>,
    pub sel: usize,
}

pub struct App {
    pub cfg: Config,
    pub choice: Choice,
    pub theme: Theme,
    palette_stamp: Vec<Option<SystemTime>>,
    palette_checked: Instant,
    pub logos: Logos,
    pub img_mode: Mode,
    pub stack: Vec<Screen>,
    pub quit: bool,
    pub tx: Sender<AppMsg>,
    pub rx: Receiver<AppMsg>,

    pub models: Vec<LocalModel>,
    pub scanning: bool,
    /// Index into [`App::visible_local`].
    pub sel: usize,
    pub scroll: usize,
    pub focus: Focus,
    pub grid_cols: usize,
    pub grid_rows: usize,
    pub info_cache: HashMap<PathBuf, Result<GgufInfo, String>>,
    pub detail_scroll: u16,
    /// Main screen filter tab (0 = ALL) and sort.
    pub filter: usize,
    pub lsort: usize,
    pub lquery: String,
    pub editing_lquery: bool,

    pub repo: Repo,
    pub sort: usize,
    pub age: usize,
    pub min_dl: usize,
    pub query: String,
    pub editing_query: bool,
    pub remote: Vec<RemoteModel>,
    pub remote_loading: bool,
    pub remote_status: Option<String>,
    pub rsel: usize,
    pub rscroll: usize,
    pub bfocus: Focus,
    req_gen: u64,
    pub rdetail: Option<RemoteDetailState>,

    pub dl: Manager,
    pub dl_sel: usize,

    pub opt_sel: usize,
    pub editing: Option<(Opt, String)>,

    pub help: bool,
    pub confirm: Option<Confirm>,
    pub toast: Option<(String, Instant)>,
    pub clicks: Vec<(Rect, Click)>,
    last_click: Option<(Click, Instant)>,
}

impl App {
    pub fn new(logos: Logos) -> Self {
        let cfg = Config::load();
        let (tx, rx) = std::sync::mpsc::channel();
        let choice = Choice::parse(&cfg.theme);
        let mut app = App {
            theme: choice.resolve(),
            choice,
            palette_stamp: theme::system_stamp(),
            palette_checked: Instant::now(),
            logos,
            img_mode: Mode::parse(&cfg.images),
            cfg,
            stack: vec![Screen::Main],
            quit: false,
            tx,
            rx,
            models: vec![],
            scanning: false,
            sel: 0,
            scroll: 0,
            focus: Focus::Grid,
            grid_cols: 1,
            grid_rows: 1,
            info_cache: HashMap::new(),
            detail_scroll: 0,
            filter: 0,
            lsort: 0,
            lquery: String::new(),
            editing_lquery: false,
            repo: Repo::HuggingFace,
            sort: 0,
            age: 0,
            min_dl: 0,
            query: String::new(),
            editing_query: false,
            remote: vec![],
            remote_loading: false,
            remote_status: None,
            rsel: 0,
            rscroll: 0,
            bfocus: Focus::Grid,
            req_gen: 0,
            rdetail: None,
            dl: Manager::default(),
            dl_sel: 0,
            opt_sel: 0,
            editing: None,
            help: false,
            confirm: None,
            toast: None,
            clicks: vec![],
            last_click: None,
        };
        app.rescan();
        app
    }

    pub fn t(&self) -> &Theme {
        &self.theme
    }
    pub fn screen(&self) -> Screen {
        *self.stack.last().unwrap()
    }
    /// The screen under the Options popup.
    pub fn base_screen(&self) -> Screen {
        self.stack
            .iter()
            .rev()
            .copied()
            .find(|s| *s != Screen::Options)
            .unwrap_or(Screen::Main)
    }
    fn push(&mut self, s: Screen) {
        if self.screen() != s {
            self.stack.push(s);
        }
    }
    fn back(&mut self) {
        // Esc never quits from the main screen (A5).
        if self.stack.len() > 1 {
            self.stack.pop();
        }
    }
    pub fn notify(&mut self, s: impl Into<String>) {
        self.toast = Some((s.into(), Instant::now()));
    }
    /// Logos may be fetched: remote pulling and logo fetching are both on.
    pub fn logo_network(&self) -> bool {
        self.cfg.remote_enabled && self.cfg.fetch_logos
    }
    /// Somewhere on screen a text input has the keyboard.
    pub fn typing(&self) -> bool {
        self.editing.is_some() || self.editing_query || self.editing_lquery
    }

    pub fn rescan(&mut self) {
        self.scanning = true;
        let cfg = self.cfg.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(AppMsg::Scanned(crate::scan::scan(&cfg)));
        });
    }

    fn save(&mut self) {
        self.cfg.theme = self.choice.to_config();
        self.cfg.images = self.img_mode.to_config().into();
        if let Err(e) = self.cfg.save() {
            self.notify(format!("Could not save config: {e}"));
        }
    }

    fn set_choice(&mut self, c: Choice) {
        self.choice = c;
        self.theme = c.resolve();
        self.logos.reset_encodings();
        self.save();
    }

    pub fn tick(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                AppMsg::Scanned(v) => {
                    self.models = v;
                    self.scanning = false;
                    self.sel = self.sel.min(self.visible_local().len().saturating_sub(1));
                }
                AppMsg::RemoteList(g, r) if g == self.req_gen => {
                    self.remote_loading = false;
                    match r {
                        Ok((v, note)) => {
                            self.remote = v;
                            self.remote_status = note;
                        }
                        Err(e) => {
                            self.remote.clear();
                            self.remote_status = Some(format!("Error: {e}"));
                        }
                    }
                    self.rsel = 0;
                    self.rscroll = 0;
                }
                AppMsg::RemoteList(..) => {}
                AppMsg::RemoteDetail(id, r) => {
                    if let Some(d) = self.rdetail.as_mut().filter(|d| d.model.id == id) {
                        d.detail = Some(r);
                    }
                }
                AppMsg::JobFinished => self.rescan(),
                AppMsg::Deleted(r) => {
                    match r {
                        Ok(name) => self.notify(format!("Deleted {name}")),
                        Err(e) => self.notify(format!("Could not delete: {e}")),
                    }
                    self.rescan();
                }
            }
        }
        self.logos.tick();
        // System theme: reload on SIGUSR1, or when Settings rewrites the palette (A4).
        if self.choice.theme.is_none() {
            let signalled = theme::RELOAD.swap(false, std::sync::atomic::Ordering::Relaxed);
            if signalled || self.palette_checked.elapsed().as_secs() >= 2 {
                self.palette_checked = Instant::now();
                let stamp = theme::system_stamp();
                if signalled || stamp != self.palette_stamp {
                    self.palette_stamp = stamp;
                    let t = theme::system_theme();
                    if t != self.theme {
                        self.theme = t;
                        self.logos.reset_encodings();
                    }
                }
            }
        }
        if self
            .toast
            .as_ref()
            .is_some_and(|(_, t)| t.elapsed().as_secs() > 4)
        {
            self.toast = None;
        }
    }

    // -------------------------------------------------------------- local ---

    /// Filter tabs: ALL, then each format present, with counts.
    pub fn tabs(&self) -> Vec<(String, Option<Format>, usize)> {
        let mut v = vec![("ALL".to_string(), None, self.models.len())];
        for f in [
            Format::Gguf,
            Format::Ollama,
            Format::Ggml,
            Format::SafeTensors,
        ] {
            let n = self.models.iter().filter(|m| m.format == f).count();
            if n > 0 {
                v.push((f.label().to_string(), Some(f), n));
            }
        }
        v
    }

    /// Model indices shown on the main screen, after the tab, search and sort.
    pub fn visible_local(&self) -> Vec<usize> {
        let tabs = self.tabs();
        let want = tabs.get(self.filter).and_then(|t| t.1);
        let q = self.lquery.to_lowercase();
        let mut v: Vec<usize> = self
            .models
            .iter()
            .enumerate()
            .filter(|(_, m)| want.is_none_or(|f| m.format == f))
            .filter(|(_, m)| {
                q.is_empty()
                    || m.name.to_lowercase().contains(&q)
                    || m.software.name().to_lowercase().contains(&q)
            })
            .map(|(i, _)| i)
            .collect();
        match self.lsort {
            0 => v.sort_by(|a, b| self.models[*b].modified.cmp(&self.models[*a].modified)),
            1 => v.sort_by_key(|i| self.models[*i].name.to_lowercase()),
            _ => v.sort_by(|a, b| self.models[*b].size.cmp(&self.models[*a].size)),
        }
        v
    }

    /// The selected local model's index into `models`.
    pub fn cur_local(&self) -> Option<usize> {
        self.visible_local().get(self.sel).copied()
    }

    fn set_filter(&mut self, i: usize) {
        if i < self.tabs().len() {
            self.filter = i;
            self.sel = 0;
            self.scroll = 0;
        }
    }

    pub fn local_info(&mut self, idx: usize) -> Option<&Result<GgufInfo, String>> {
        let w = self.models.get(idx)?.weights.clone()?;
        Some(
            self.info_cache
                .entry(w.clone())
                .or_insert_with(|| gguf::parse(&w).map_err(|e| e.to_string())),
        )
    }

    /// Copies text to the clipboard with OSC 52, which Ghostty, kitty, WezTerm,
    /// Windows Terminal and most others support.
    fn copy(&mut self, text: &str) {
        use std::io::Write;
        let b64 = base64(text.as_bytes());
        let mut out = std::io::stdout();
        let ok = write!(out, "\x1b]52;c;{b64}\x07").and_then(|_| out.flush());
        self.notify(if ok.is_ok() {
            "Path copied".to_string()
        } else {
            "Could not copy".to_string()
        });
    }

    /// Why a model can't be deleted from here, if it can't.
    pub fn delete_blocker(&self, idx: usize) -> Option<String> {
        let m = self.models.get(idx)?;
        if m.format == Format::Ollama {
            return None;
        }
        if m.software == crate::model::Software::HuggingFace {
            return Some("Hugging Face cache: remove it with `hf cache delete`".into());
        }
        match std::fs::metadata(&m.path) {
            Ok(md) if md.is_file() && md.len() == m.size => None,
            Ok(md) if md.is_file() => Some(format!(
                "split into parts: delete them in {}",
                parent(&m.path)
            )),
            _ => Some(format!("delete it in {}", parent(&m.path))),
        }
    }

    fn delete_model(&mut self, idx: usize) {
        let Some(m) = self.models.get(idx).cloned() else {
            return;
        };
        let host = self.cfg.ollama_host.clone();
        let install = self.cfg.gguf_install_path.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let r = if m.format == Format::Ollama {
                remote::ollama_delete(&host, &m.name).map_err(|e| format!("{e:#}"))
            } else {
                std::fs::remove_file(&m.path)
                    .map_err(|e| e.to_string())
                    .map(|_| {
                        // Tidy the empty <owner>__<repo> folder bot_killer made for it.
                        if let Some(dir) = m.path.parent()
                            && dir.parent() == Some(install.as_path())
                        {
                            let _ = std::fs::remove_dir(dir);
                        }
                    })
            };
            let _ = tx.send(AppMsg::Deleted(r.map(|_| m.name)));
        });
    }

    // ------------------------------------------------------------- remote ---

    pub fn fetch_remote(&mut self) {
        self.req_gen += 1;
        let (g, repo, query, tx) = (self.req_gen, self.repo, self.query.clone(), self.tx.clone());
        let token = self.cfg.hf_token().map(|(t, _)| t);
        let sort = repo.sorts()[self.sort.min(repo.sorts().len() - 1)]
            .1
            .to_string();
        self.remote_loading = true;
        self.remote_status = None;
        std::thread::spawn(move || {
            let r = match repo {
                Repo::HuggingFace => remote::hf_search(&sort, &query, token.as_deref())
                    .map(|v| (v, None))
                    .map_err(|e| e.to_string()),
                Repo::Ollama => Ok(remote::ollama_search(&sort, &query)),
            };
            let _ = tx.send(AppMsg::RemoteList(g, r));
        });
    }

    pub fn visible_remote(&self) -> Vec<usize> {
        let max_age = AGE_FILTERS[self.age].1;
        let min_dl = DL_FILTERS[self.min_dl].1;
        self.remote
            .iter()
            .enumerate()
            .filter(|(_, m)| {
                m.custom
                    || ((max_age.is_none() || m.age_secs.is_some_and(|a| a <= max_age.unwrap()))
                        && (min_dl == 0 || m.downloads.is_some_and(|d| d >= min_dl)))
            })
            .map(|(i, _)| i)
            .collect()
    }

    fn open_remote(&mut self, idx: usize) {
        let m = self.remote[idx].clone();
        let id = m.id.clone();
        match m.repo {
            Repo::Ollama => {
                let d = remote::ollama_detail(&m);
                self.rdetail = Some(RemoteDetailState {
                    model: m,
                    detail: Some(Ok(d)),
                    sel: 0,
                });
            }
            Repo::HuggingFace => {
                self.rdetail = Some(RemoteDetailState {
                    model: m,
                    detail: None,
                    sel: 0,
                });
                let tx = self.tx.clone();
                let token = self.cfg.hf_token().map(|(t, _)| t);
                std::thread::spawn(move || {
                    let r = remote::hf_detail(&id, token.as_deref()).map_err(|e| e.to_string());
                    let _ = tx.send(AppMsg::RemoteDetail(id, r));
                });
            }
        }
        self.detail_scroll = 0;
        self.push(Screen::RemoteDetail);
    }

    fn start_download(&mut self) {
        let Some(st) = &self.rdetail else { return };
        let Some(Ok(d)) = &st.detail else { return };
        let Some((choice, _)) = d.choices.get(st.sel) else {
            return;
        };
        match st.model.repo {
            Repo::HuggingFace => self.dl.start_hf(
                &st.model.id,
                choice,
                self.cfg.gguf_install_path.clone(),
                self.cfg.hf_token().map(|(t, _)| t),
                self.tx.clone(),
            ),
            Repo::Ollama => self
                .dl
                .start_ollama(&self.cfg.ollama_host, choice, self.tx.clone()),
        }
        let msg = format!("Queued {choice} · d shows downloads");
        self.notify(msg);
    }

    pub fn open_browse(&mut self) {
        if !self.cfg.remote_enabled {
            self.notify("Turn on remote pulling in Options (o) to get models");
            return;
        }
        self.push(Screen::Browse);
        if self.remote.is_empty() && !self.remote_loading {
            self.fetch_remote();
        }
    }

    // -------------------------------------------------------------- input ---

    /// The header buttons, left to right.
    pub fn buttons(&self) -> Vec<Button> {
        let mut v = vec![];
        if self.cfg.remote_enabled {
            v.push(Button::Add);
        }
        v.push(Button::Downloads);
        v.push(Button::Options);
        v
    }

    fn activate(&mut self, b: Button) {
        match b {
            Button::Downloads => {
                self.dl_sel = 0;
                self.push(Screen::Downloads)
            }
            Button::Options => {
                self.opt_sel = 0;
                self.push(Screen::Options)
            }
            Button::Add => self.open_browse(),
        }
    }

    pub fn on_key(&mut self, k: KeyEvent) {
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && matches!(k.code, KeyCode::Char('q' | 'c')) {
            self.quit = true;
            return;
        }
        if let Some(c) = self.confirm.clone() {
            match k.code {
                KeyCode::Enter | KeyCode::Char('y') => {
                    self.confirm = None;
                    match c {
                        Confirm::DeleteModel(i) => self.delete_model(i),
                    }
                }
                KeyCode::Esc | KeyCode::Char('n') => self.confirm = None,
                _ => {}
            }
            return;
        }
        if self.help {
            if matches!(k.code, KeyCode::Esc | KeyCode::F(1) | KeyCode::Enter) {
                self.help = false;
            }
            return;
        }
        if self.editing.is_some() {
            return self.edit_option_key(k);
        }
        if self.editing_query {
            return self.query_key(k);
        }
        if self.editing_lquery {
            return self.lquery_key(k);
        }
        match k.code {
            KeyCode::F(1) => {
                self.help = true;
                return;
            }
            KeyCode::Char('q') => {
                self.quit = true;
                return;
            }
            KeyCode::Char('o') if self.screen() != Screen::Options => {
                return self.activate(Button::Options);
            }
            _ => {}
        }
        match self.screen() {
            Screen::Main => self.main_key(k),
            Screen::LocalDetail => self.local_detail_key(k),
            Screen::Browse => self.browse_key(k),
            Screen::RemoteDetail => self.rdetail_key(k),
            Screen::Downloads => self.downloads_key(k),
            Screen::Options => self.options_key(k),
        }
    }

    fn grid_move(sel: &mut usize, len: usize, cols: usize, code: KeyCode) -> bool {
        if len == 0 {
            return false;
        }
        match code {
            KeyCode::Left | KeyCode::Char('h') if !(*sel).is_multiple_of(cols) => *sel -= 1,
            KeyCode::Right | KeyCode::Char('l')
                if *sel + 1 < len && !(*sel + 1).is_multiple_of(cols) =>
            {
                *sel += 1
            }
            KeyCode::Down | KeyCode::Char('j') if *sel + cols < len => *sel += cols,
            KeyCode::Down | KeyCode::Char('j') if *sel / cols < (len - 1) / cols => *sel = len - 1,
            KeyCode::Up | KeyCode::Char('k') if *sel >= cols => *sel -= cols,
            KeyCode::PageDown => *sel = (*sel + cols * 3).min(len - 1),
            KeyCode::PageUp => *sel = sel.saturating_sub(cols * 3),
            KeyCode::Home => *sel = 0,
            KeyCode::End => *sel = len - 1,
            _ => return false,
        }
        true
    }

    fn main_key(&mut self, k: KeyEvent) {
        match k.code {
            KeyCode::Esc => {
                if !self.lquery.is_empty() {
                    self.lquery.clear();
                    self.sel = 0;
                }
                return;
            }
            KeyCode::Char('d') => return self.activate(Button::Downloads),
            KeyCode::Char('a') => return self.activate(Button::Add),
            KeyCode::Char('/') => {
                self.editing_lquery = true;
                return;
            }
            KeyCode::Char('s') => {
                self.lsort = (self.lsort + 1) % LOCAL_SORTS.len();
                self.sel = 0;
                return;
            }
            KeyCode::Char('r') => {
                self.rescan();
                self.notify("Rescanning…");
                return;
            }
            KeyCode::Char(c @ '1'..='9') => {
                return self.set_filter(c as usize - '1' as usize);
            }
            _ => {}
        }
        let n = self.visible_local().len();
        match self.focus {
            Focus::Button(b) => {
                let bs = self.buttons();
                let i = bs.iter().position(|x| *x == b).unwrap_or(0);
                match k.code {
                    KeyCode::Left => self.focus = Focus::Button(bs[(i + bs.len() - 1) % bs.len()]),
                    KeyCode::Right => self.focus = Focus::Button(bs[(i + 1) % bs.len()]),
                    KeyCode::Down | KeyCode::Tab | KeyCode::BackTab => self.focus = Focus::Grid,
                    KeyCode::Enter | KeyCode::Char(' ') => self.activate(b),
                    _ => {}
                }
            }
            _ => match k.code {
                KeyCode::Enter if n > 0 => {
                    self.detail_scroll = 0;
                    self.push(Screen::LocalDetail)
                }
                KeyCode::Up if self.sel < self.grid_cols => {
                    self.focus = Focus::Button(self.buttons()[0])
                }
                KeyCode::Tab | KeyCode::BackTab => self.focus = Focus::Button(self.buttons()[0]),
                c => {
                    Self::grid_move(&mut self.sel, n, self.grid_cols, c);
                }
            },
        }
    }

    fn lquery_key(&mut self, k: KeyEvent) {
        match k.code {
            KeyCode::Enter => self.editing_lquery = false,
            KeyCode::Esc => {
                self.editing_lquery = false;
                self.lquery.clear();
            }
            KeyCode::Backspace => {
                self.lquery.pop();
            }
            KeyCode::Char(c) => self.lquery.push(c),
            _ => {}
        }
        self.sel = 0;
        self.scroll = 0;
    }

    fn local_detail_key(&mut self, k: KeyEvent) {
        let n = self.visible_local().len();
        match k.code {
            KeyCode::Esc | KeyCode::Backspace => self.back(),
            KeyCode::Down | KeyCode::Char('j') => {
                self.detail_scroll = self.detail_scroll.saturating_add(1)
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.detail_scroll = self.detail_scroll.saturating_sub(1)
            }
            KeyCode::Left | KeyCode::Char('h') if self.sel > 0 => {
                self.sel -= 1;
                self.detail_scroll = 0;
            }
            KeyCode::Right | KeyCode::Char('l') if self.sel + 1 < n => {
                self.sel += 1;
                self.detail_scroll = 0;
            }
            KeyCode::Char('d') => self.activate(Button::Downloads),
            KeyCode::Char('c') => {
                if let Some(m) = self.cur_local().map(|i| self.models[i].path.clone()) {
                    self.copy(&m.display().to_string());
                }
            }
            KeyCode::Char('x') | KeyCode::Delete => {
                if let Some(i) = self.cur_local() {
                    match self.delete_blocker(i) {
                        None => self.confirm = Some(Confirm::DeleteModel(i)),
                        Some(why) => self.notify(format!("Can't delete here: {why}")),
                    }
                }
            }
            _ => {}
        }
    }

    fn cycle_nav(&mut self, i: usize, dir: isize) {
        let step = |v: usize, n: usize| ((v as isize + dir).rem_euclid(n as isize)) as usize;
        match i {
            0 => {
                let r = if self.repo == Repo::HuggingFace {
                    Repo::Ollama
                } else {
                    Repo::HuggingFace
                };
                self.set_repo(r);
            }
            1 => {
                self.sort = step(self.sort, self.repo.sorts().len());
                self.fetch_remote();
            }
            2 => {
                self.age = step(self.age, AGE_FILTERS.len());
                self.rsel = 0;
                self.rscroll = 0;
            }
            3 => {
                self.min_dl = step(self.min_dl, DL_FILTERS.len());
                self.rsel = 0;
                self.rscroll = 0;
            }
            _ => self.editing_query = true,
        }
    }

    fn set_repo(&mut self, r: Repo) {
        if self.repo != r || self.remote.is_empty() {
            self.repo = r;
            self.sort = 0;
            self.remote.clear();
            self.fetch_remote();
        }
    }

    fn browse_key(&mut self, k: KeyEvent) {
        match k.code {
            KeyCode::Esc => {
                self.back();
                return;
            }
            KeyCode::Char('d') => return self.activate(Button::Downloads),
            KeyCode::Char('1') => return self.set_repo(Repo::HuggingFace),
            KeyCode::Char('2') => return self.set_repo(Repo::Ollama),
            KeyCode::Char('p') => return self.cycle_nav(0, 1),
            KeyCode::Char('s') => return self.cycle_nav(1, 1),
            KeyCode::Char('g') => return self.cycle_nav(2, 1),
            KeyCode::Char('m') => return self.cycle_nav(3, 1),
            KeyCode::Char('/') => {
                self.bfocus = Focus::Nav(4);
                self.editing_query = true;
                return;
            }
            KeyCode::Char('r') | KeyCode::F(5) => return self.fetch_remote(),
            _ => {}
        }
        let vis = self.visible_remote();
        match self.bfocus {
            Focus::Nav(i) => match k.code {
                KeyCode::Left => self.cycle_nav(i, -1),
                KeyCode::Right => self.cycle_nav(i, 1),
                KeyCode::Up => self.bfocus = Focus::Nav((i + NAV_ITEMS - 1) % NAV_ITEMS),
                KeyCode::Tab => self.bfocus = Focus::Nav((i + 1) % NAV_ITEMS),
                KeyCode::Down | KeyCode::BackTab => self.bfocus = Focus::Grid,
                KeyCode::Enter | KeyCode::Char(' ') => self.cycle_nav(i, 1),
                _ => {}
            },
            _ => match k.code {
                KeyCode::Enter => {
                    if let Some(&i) = vis.get(self.rsel) {
                        self.open_remote(i)
                    }
                }
                KeyCode::Up if self.rsel < self.grid_cols => self.bfocus = Focus::Nav(1),
                KeyCode::Tab => self.bfocus = Focus::Nav(1),
                c => {
                    Self::grid_move(&mut self.rsel, vis.len(), self.grid_cols, c);
                }
            },
        }
    }

    fn query_key(&mut self, k: KeyEvent) {
        match k.code {
            KeyCode::Enter => {
                self.editing_query = false;
                self.fetch_remote();
                self.bfocus = Focus::Grid;
            }
            KeyCode::Esc => self.editing_query = false,
            KeyCode::Backspace => {
                self.query.pop();
            }
            KeyCode::Char(c) => self.query.push(c),
            _ => {}
        }
    }

    fn rdetail_key(&mut self, k: KeyEvent) {
        let n = self
            .rdetail
            .as_ref()
            .and_then(|d| d.detail.as_ref())
            .and_then(|d| d.as_ref().ok())
            .map(|d| d.choices.len())
            .unwrap_or(0);
        match k.code {
            KeyCode::Esc | KeyCode::Backspace => self.back(),
            KeyCode::Char('d') => self.activate(Button::Downloads),
            KeyCode::Down | KeyCode::Char('j') => {
                if let Some(d) = &mut self.rdetail
                    && d.sel + 1 < n
                {
                    d.sel += 1
                }
            }
            KeyCode::Up | KeyCode::Char('k') => {
                if let Some(d) = &mut self.rdetail {
                    d.sel = d.sel.saturating_sub(1)
                }
            }
            KeyCode::Enter => self.start_download(),
            _ => {}
        }
    }

    fn downloads_key(&mut self, k: KeyEvent) {
        let jobs = self.dl.snapshot();
        match k.code {
            KeyCode::Esc | KeyCode::Backspace => self.back(),
            KeyCode::Down | KeyCode::Char('j') => {
                if self.dl_sel + 1 < jobs.len() {
                    self.dl_sel += 1
                }
            }
            KeyCode::Up | KeyCode::Char('k') => self.dl_sel = self.dl_sel.saturating_sub(1),
            KeyCode::Enter => {
                if let Some(j) = jobs.get(self.dl_sel)
                    && self.dl.retry(j.id, self.tx.clone())
                {
                    self.notify(format!("Retrying {}", j.label));
                    self.dl_sel = jobs.len().saturating_sub(1);
                }
            }
            KeyCode::Char('x') | KeyCode::Delete => {
                if let Some(j) = jobs.get(self.dl_sel) {
                    self.dl.cancel(j.id)
                }
            }
            KeyCode::Char('c') => {
                self.dl.clear_finished();
                self.dl_sel = 0;
            }
            KeyCode::Char('a') => self.open_browse(),
            _ => {}
        }
    }

    fn options_key(&mut self, k: KeyEvent) {
        let n = options().len();
        match k.code {
            KeyCode::Esc => self.back(),
            KeyCode::Down | KeyCode::Char('j') | KeyCode::Tab => {
                self.opt_sel = (self.opt_sel + 1) % n
            }
            KeyCode::Up | KeyCode::Char('k') | KeyCode::BackTab => {
                self.opt_sel = (self.opt_sel + n - 1) % n
            }
            KeyCode::Left | KeyCode::Char('h') => self.change_option(-1),
            KeyCode::Right | KeyCode::Char('l') | KeyCode::Char(' ') | KeyCode::Enter => {
                self.change_option(1)
            }
            _ => {}
        }
    }

    fn change_option(&mut self, dir: isize) {
        let Some(&o) = options().get(self.opt_sel) else {
            return;
        };
        match o {
            Opt::Theme => self.set_choice(self.choice.step(dir)),
            Opt::Bright => {
                if self.choice.theme.is_none() {
                    self.notify("System follows the desktop's Bright switch");
                } else {
                    self.set_choice(Choice {
                        bright: !self.choice.bright,
                        ..self.choice
                    });
                }
            }
            Opt::Images => {
                self.img_mode = self.img_mode.step(dir);
                self.logos.reset_encodings();
                self.save();
            }
            Opt::FetchLogos => {
                self.cfg.fetch_logos = !self.cfg.fetch_logos;
                self.logos.retry_missing();
                self.save();
            }
            Opt::Remote => {
                self.cfg.remote_enabled = !self.cfg.remote_enabled;
                if !self.cfg.remote_enabled && self.focus == Focus::Button(Button::Add) {
                    self.focus = Focus::Grid;
                }
                self.logos.retry_missing();
                self.save();
            }
            Opt::InstallPath => {
                self.editing = Some((o, self.cfg.gguf_install_path.display().to_string()))
            }
            Opt::ResetPath => {
                self.cfg.gguf_install_path = default_install_path();
                let _ = std::fs::create_dir_all(&self.cfg.gguf_install_path);
                self.save();
                self.rescan();
                self.notify("Install path reset to default");
            }
            Opt::OllamaHost => self.editing = Some((o, self.cfg.ollama_host.clone())),
            Opt::HfToken => self.editing = Some((o, String::new())),
            Opt::Rescan => {
                self.rescan();
                self.notify("Rescanning…");
            }
        }
    }

    fn edit_option_key(&mut self, k: KeyEvent) {
        let Some((which, buf)) = self.editing.as_mut() else {
            return;
        };
        match k.code {
            KeyCode::Esc => self.editing = None,
            KeyCode::Backspace => {
                buf.pop();
            }
            KeyCode::Char(c) => buf.push(c),
            KeyCode::Enter => {
                let (which, val) = (*which, buf.trim().to_string());
                self.editing = None;
                match which {
                    Opt::HfToken => {
                        self.cfg.hf_token = val;
                        self.save();
                        self.notify(if self.cfg.hf_token.is_empty() {
                            "Hugging Face token cleared"
                        } else {
                            "Hugging Face token saved"
                        });
                    }
                    Opt::InstallPath => {
                        let p = expand_tilde(&val);
                        match std::fs::create_dir_all(&p) {
                            Ok(()) => {
                                self.cfg.gguf_install_path = p;
                                self.save();
                                self.rescan();
                                self.notify("Install path updated");
                            }
                            Err(e) => self.notify(format!("Cannot use that path: {e}")),
                        }
                    }
                    _ => {
                        self.cfg.ollama_host = if val.starts_with("http") {
                            val
                        } else {
                            format!("http://{val}")
                        };
                        self.save();
                    }
                }
            }
            _ => {}
        }
    }

    /// Bracketed paste (e.g. pasting a token or path into an option being edited).
    pub fn on_paste(&mut self, s: &str) {
        let s = s.trim_end_matches(['\r', '\n']);
        if let Some((_, buf)) = self.editing.as_mut() {
            buf.push_str(s);
        } else if self.editing_query {
            self.query.push_str(s);
        } else if self.editing_lquery {
            self.lquery.push_str(s);
        }
    }

    pub fn on_mouse(&mut self, m: MouseEvent) {
        if self.help || self.confirm.is_some() {
            if matches!(m.kind, MouseEventKind::Down(_)) {
                self.help = false;
            }
            return;
        }
        let hit = self
            .clicks
            .iter()
            .rev()
            .find(|(r, _)| {
                m.column >= r.x
                    && m.column < r.x + r.width
                    && m.row >= r.y
                    && m.row < r.y + r.height
            })
            .map(|(_, c)| *c);
        match m.kind {
            MouseEventKind::ScrollDown => self.on_key(KeyEvent::from(KeyCode::Down)),
            MouseEventKind::ScrollUp => self.on_key(KeyEvent::from(KeyCode::Up)),
            MouseEventKind::Down(MouseButton::Left) => {
                let Some(c) = hit else { return };
                let double = self
                    .last_click
                    .is_some_and(|(p, t)| p == c && t.elapsed().as_millis() < 450);
                self.last_click = Some((c, Instant::now()));
                match c {
                    Click::Button(b) => self.activate(b),
                    Click::Tab(i) => self.set_filter(i),
                    Click::Card(i) => match self.screen() {
                        Screen::Main => {
                            self.focus = Focus::Grid;
                            self.sel = i;
                            if double {
                                self.on_key(KeyEvent::from(KeyCode::Enter))
                            }
                        }
                        Screen::Browse => {
                            self.bfocus = Focus::Grid;
                            self.rsel = i;
                            if double {
                                self.on_key(KeyEvent::from(KeyCode::Enter))
                            }
                        }
                        _ => {}
                    },
                    Click::Nav(i) => {
                        self.bfocus = Focus::Nav(i);
                        self.cycle_nav(i, 1);
                    }
                    Click::Row(i) => match self.screen() {
                        Screen::Options => {
                            let o = options().get(i).copied();
                            self.opt_sel = i;
                            let toggles = matches!(
                                o,
                                Some(
                                    Opt::Theme
                                        | Opt::Bright
                                        | Opt::Images
                                        | Opt::FetchLogos
                                        | Opt::Remote
                                )
                            );
                            if double || toggles {
                                self.change_option(1)
                            }
                        }
                        Screen::Downloads => self.dl_sel = i,
                        Screen::RemoteDetail => {
                            if let Some(d) = &mut self.rdetail {
                                d.sel = i;
                            }
                            if double {
                                self.start_download()
                            }
                        }
                        _ => {}
                    },
                }
            }
            _ => {}
        }
    }
}

fn parent(p: &std::path::Path) -> String {
    p.parent()
        .map(|d| d.display().to_string())
        .unwrap_or_default()
}

fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                out.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn expand_tilde(s: &str) -> PathBuf {
    match s.strip_prefix("~") {
        Some(rest) => dirs::home_dir()
            .unwrap_or_default()
            .join(rest.trim_start_matches('/')),
        None => PathBuf::from(s),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn base64_matches_rfc4648() {
        assert_eq!(super::base64(b""), "");
        assert_eq!(super::base64(b"f"), "Zg==");
        assert_eq!(super::base64(b"fo"), "Zm8=");
        assert_eq!(super::base64(b"foo"), "Zm9v");
        assert_eq!(super::base64(b"foobar"), "Zm9vYmFy");
    }
}
