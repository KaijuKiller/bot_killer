// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 kaiju_killer
use crate::config::{Config, default_install_path};
use crate::downloads::Manager;
use crate::gguf::{self, GgufInfo};
use crate::model::LocalModel;
use crate::remote::{self, RemoteDetail, RemoteModel, Repo};
use crate::theme::{self, THEMES, Theme};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};
use std::time::Instant;

pub enum AppMsg {
    Scanned(Vec<LocalModel>),
    RemoteList(u64, Result<(Vec<RemoteModel>, Option<String>), String>),
    RemoteDetail(String, Result<RemoteDetail, String>),
    JobFinished,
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

pub const OPTIONS: &[&str] = &[
    "Color theme",
    "Remote pulling (Ollama / HF)",
    "GGUF install path",
    "Reset install path to default",
    "Ollama host",
    "Hugging Face token",
    "Rescan local models",
];

pub struct RemoteDetailState {
    pub model: RemoteModel,
    pub detail: Option<Result<RemoteDetail, String>>,
    pub sel: usize,
}

pub struct App {
    pub cfg: Config,
    pub theme: usize,
    pub stack: Vec<Screen>,
    pub quit: bool,
    pub tx: Sender<AppMsg>,
    pub rx: Receiver<AppMsg>,

    pub models: Vec<LocalModel>,
    pub scanning: bool,
    pub sel: usize,
    pub scroll: usize,
    pub focus: Focus,
    pub grid_cols: usize,
    pub grid_rows: usize,
    pub info_cache: HashMap<PathBuf, Result<GgufInfo, String>>,
    pub detail_scroll: u16,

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
    pub editing: Option<(usize, String)>,

    pub toast: Option<(String, Instant)>,
    pub clicks: Vec<(Rect, Click)>,
    last_click: Option<(Click, Instant)>,
}

impl App {
    pub fn new() -> Self {
        let cfg = Config::load();
        let (tx, rx) = std::sync::mpsc::channel();
        let mut app = App {
            theme: theme::by_name(&cfg.theme),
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
            toast: None,
            clicks: vec![],
            last_click: None,
        };
        app.rescan();
        app
    }

    pub fn t(&self) -> &'static Theme {
        &THEMES[self.theme]
    }
    pub fn screen(&self) -> Screen {
        *self.stack.last().unwrap()
    }
    fn push(&mut self, s: Screen) {
        if self.screen() != s {
            self.stack.push(s);
        }
    }
    fn back(&mut self) {
        if self.stack.len() > 1 {
            self.stack.pop();
        } else {
            self.quit = true;
        }
    }
    pub fn notify(&mut self, s: impl Into<String>) {
        self.toast = Some((s.into(), Instant::now()));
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
        self.cfg.theme = THEMES[self.theme].name.to_string();
        if let Err(e) = self.cfg.save() {
            self.notify(format!("Could not save config: {e}"));
        }
    }

    pub fn tick(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                AppMsg::Scanned(v) => {
                    self.models = v;
                    self.scanning = false;
                    self.sel = self.sel.min(self.models.len().saturating_sub(1));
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
        let msg = format!("Queued {choice} (press d to view downloads)");
        self.notify(msg);
    }

    pub fn open_browse(&mut self) {
        if !self.cfg.remote_enabled {
            return;
        }
        self.push(Screen::Browse);
        if self.remote.is_empty() && !self.remote_loading {
            self.fetch_remote();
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

    // -------------------------------------------------------------- input ---

    pub fn buttons(&self) -> Vec<Button> {
        let mut v = vec![Button::Downloads, Button::Options];
        if self.cfg.remote_enabled {
            v.push(Button::Add);
        }
        v
    }

    fn activate(&mut self, b: Button) {
        match b {
            Button::Downloads => {
                self.dl_sel = 0;
                self.push(Screen::Downloads)
            }
            Button::Options => self.push(Screen::Options),
            Button::Add => self.open_browse(),
        }
    }

    pub fn on_key(&mut self, k: KeyEvent) {
        if k.code == KeyCode::Char('c') && k.modifiers.contains(KeyModifiers::CONTROL) {
            self.quit = true;
            return;
        }
        if self.editing.is_some() {
            return self.edit_option_key(k);
        }
        if self.editing_query {
            return self.query_key(k);
        }
        match self.screen() {
            Screen::Main => self.main_key(k),
            Screen::LocalDetail => match k.code {
                KeyCode::Esc | KeyCode::Backspace | KeyCode::Char('q') => self.back(),
                KeyCode::Down | KeyCode::Char('j') => {
                    self.detail_scroll = self.detail_scroll.saturating_add(1)
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    self.detail_scroll = self.detail_scroll.saturating_sub(1)
                }
                KeyCode::Char('d') => self.activate(Button::Downloads),
                _ => {}
            },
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
            KeyCode::Char('q') | KeyCode::Esc => self.quit = true,
            KeyCode::Char('o') => self.activate(Button::Options),
            KeyCode::Char('d') => self.activate(Button::Downloads),
            KeyCode::Char('a') => self.activate(Button::Add),
            KeyCode::Char('r') => {
                self.rescan();
                self.notify("Rescanning…");
            }
            _ => {}
        }
        match self.focus {
            Focus::Button(b) => {
                let bs = self.buttons();
                let i = bs.iter().position(|x| *x == b).unwrap_or(0);
                match k.code {
                    KeyCode::Left => self.focus = Focus::Button(bs[(i + bs.len() - 1) % bs.len()]),
                    KeyCode::Right | KeyCode::Tab => {
                        self.focus = Focus::Button(bs[(i + 1) % bs.len()])
                    }
                    KeyCode::Down => self.focus = Focus::Grid,
                    KeyCode::Enter | KeyCode::Char(' ') => self.activate(b),
                    _ => {}
                }
            }
            _ => match k.code {
                KeyCode::Enter if !self.models.is_empty() => {
                    self.detail_scroll = 0;
                    self.push(Screen::LocalDetail)
                }
                KeyCode::Up if self.sel < self.grid_cols => {
                    self.focus = Focus::Button(if self.cfg.remote_enabled {
                        Button::Add
                    } else {
                        Button::Downloads
                    })
                }
                KeyCode::Tab => self.focus = Focus::Button(Button::Downloads),
                c => {
                    Self::grid_move(&mut self.sel, self.models.len(), self.grid_cols, c);
                }
            },
        }
    }

    fn cycle_nav(&mut self, i: usize, dir: isize) {
        let step = |v: usize, n: usize| ((v as isize + dir).rem_euclid(n as isize)) as usize;
        match i {
            0 => {
                self.repo = if self.repo == Repo::HuggingFace {
                    Repo::Ollama
                } else {
                    Repo::HuggingFace
                };
                self.sort = 0;
                self.remote.clear();
                self.fetch_remote();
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

    fn browse_key(&mut self, k: KeyEvent) {
        match k.code {
            KeyCode::Esc | KeyCode::Char('q') => {
                self.back();
                return;
            }
            KeyCode::Char('d') => return self.activate(Button::Downloads),
            KeyCode::Char('o') => return self.activate(Button::Options),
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
                KeyCode::Left => self.bfocus = Focus::Nav((i + NAV_ITEMS - 1) % NAV_ITEMS),
                KeyCode::Right | KeyCode::Tab => self.bfocus = Focus::Nav((i + 1) % NAV_ITEMS),
                KeyCode::Down => self.bfocus = Focus::Grid,
                KeyCode::Enter | KeyCode::Char(' ') => self.cycle_nav(i, 1),
                KeyCode::Backspace => self.cycle_nav(i, -1),
                _ => {}
            },
            _ => match k.code {
                KeyCode::Enter => {
                    if let Some(&i) = vis.get(self.rsel) {
                        self.open_remote(i)
                    }
                }
                KeyCode::Up if self.rsel < self.grid_cols => self.bfocus = Focus::Nav(0),
                KeyCode::Tab => self.bfocus = Focus::Nav(0),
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
            KeyCode::Esc | KeyCode::Backspace | KeyCode::Char('q') => self.back(),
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
            KeyCode::Esc | KeyCode::Backspace | KeyCode::Char('q') => self.back(),
            KeyCode::Down | KeyCode::Char('j') => {
                if self.dl_sel + 1 < jobs.len() {
                    self.dl_sel += 1
                }
            }
            KeyCode::Up | KeyCode::Char('k') => self.dl_sel = self.dl_sel.saturating_sub(1),
            KeyCode::Char('x') | KeyCode::Delete => {
                if let Some(j) = jobs.get(self.dl_sel) {
                    self.dl.cancel(j.id)
                }
            }
            KeyCode::Char('c') => {
                self.dl.clear_finished();
                self.dl_sel = 0;
            }
            KeyCode::Char('a') if self.cfg.remote_enabled => self.open_browse(),
            _ => {}
        }
    }

    fn options_key(&mut self, k: KeyEvent) {
        match k.code {
            KeyCode::Esc | KeyCode::Char('q') => self.back(),
            KeyCode::Down | KeyCode::Char('j') => {
                self.opt_sel = (self.opt_sel + 1).min(OPTIONS.len() - 1)
            }
            KeyCode::Up | KeyCode::Char('k') => self.opt_sel = self.opt_sel.saturating_sub(1),
            KeyCode::Left if self.opt_sel == 0 => {
                self.theme = (self.theme + THEMES.len() - 1) % THEMES.len();
                self.save();
            }
            KeyCode::Right | KeyCode::Left | KeyCode::Enter | KeyCode::Char(' ') => {
                self.activate_option()
            }
            _ => {}
        }
    }

    fn activate_option(&mut self) {
        match self.opt_sel {
            0 => {
                self.theme = (self.theme + 1) % THEMES.len();
                self.save();
            }
            1 => {
                self.cfg.remote_enabled = !self.cfg.remote_enabled;
                if !self.cfg.remote_enabled && self.focus == Focus::Button(Button::Add) {
                    self.focus = Focus::Grid;
                }
                self.save();
            }
            2 => self.editing = Some((2, self.cfg.gguf_install_path.display().to_string())),
            3 => {
                self.cfg.gguf_install_path = default_install_path();
                let _ = std::fs::create_dir_all(&self.cfg.gguf_install_path);
                self.save();
                self.rescan();
                self.notify("Install path reset to default");
            }
            4 => self.editing = Some((4, self.cfg.ollama_host.clone())),
            5 => self.editing = Some((5, String::new())),
            _ => {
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
                if which == 5 {
                    self.cfg.hf_token = val;
                    self.save();
                    self.notify(if self.cfg.hf_token.is_empty() {
                        "Hugging Face token cleared"
                    } else {
                        "Hugging Face token saved"
                    });
                } else if which == 2 {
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
                } else {
                    self.cfg.ollama_host = if val.starts_with("http") {
                        val
                    } else {
                        format!("http://{val}")
                    };
                    self.save();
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
        }
    }

    pub fn on_mouse(&mut self, m: MouseEvent) {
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
                            self.opt_sel = i;
                            if double || i < 2 {
                                self.activate_option()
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

fn expand_tilde(s: &str) -> PathBuf {
    match s.strip_prefix("~") {
        Some(rest) => dirs::home_dir()
            .unwrap_or_default()
            .join(rest.trim_start_matches('/')),
        None => PathBuf::from(s),
    }
}
