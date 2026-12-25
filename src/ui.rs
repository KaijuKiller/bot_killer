// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 kaiju_killer
//! Drawing, in the Entropy_OS style (A1 Card and Pane layouts, F1 colour roles,
//! F2 Bright details, F3 square borders, F5 symbols, A6 popups).
use crate::app::*;
use crate::downloads::Status;
use crate::logos;
use crate::model::{
    Format, LocalModel, Software, family_blurb, human_age_secs, human_count, human_size, truncate,
};
use crate::remote::Repo;
use crate::theme::{THEMES, Theme};
use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Paragraph, Wrap};

const CARD_W: u16 = 40;
const CARD_H: u16 = 6;
const LOGO_W: u16 = 8;
const WHITE: Color = Color::Rgb(255, 255, 255);

pub fn draw(f: &mut Frame, app: &mut App) {
    app.clicks.clear();
    let t = app.t().clone();
    f.render_widget(
        Block::default().style(Style::default().bg(t.bg).fg(t.fg)),
        f.area(),
    );
    let [body, status, footer] = Layout::vertical([
        Constraint::Min(0),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(f.area());
    let body = Rect {
        x: body.x + 1,
        width: body.width.saturating_sub(2),
        ..body
    };
    match app.base_screen() {
        Screen::Main | Screen::Options => draw_main(f, body, app),
        Screen::LocalDetail => draw_local_detail(f, body, app),
        Screen::Browse => draw_browse(f, body, app),
        Screen::RemoteDetail => draw_remote_detail(f, body, app),
        Screen::Downloads => draw_downloads(f, body, app),
    }
    draw_status(f, status, app);
    draw_footer(f, footer, app);
    if app.screen() == Screen::Options {
        draw_options(f, f.area(), app);
    }
    if app.help {
        draw_help(f, f.area(), app);
    }
    if let Some(c) = app.confirm.clone() {
        draw_confirm(f, f.area(), app, &c);
    }
    if !crate::theme::truecolor() {
        indexed_fallback(f);
    }
}

/// A3: keep 256-colour indexes only as a fallback for terminals without truecolor.
fn indexed_fallback(f: &mut Frame) {
    for cell in f.buffer_mut().content.iter_mut() {
        cell.fg = crate::theme::to_indexed(cell.fg);
        cell.bg = crate::theme::to_indexed(cell.bg);
    }
}

fn st(fg: Color) -> Style {
    Style::default().fg(fg)
}
fn bold(fg: Color) -> Style {
    st(fg).add_modifier(Modifier::BOLD)
}
/// Key hints and the current place in a path: accent, bright in Bright (F2).
fn key_color(t: &Theme) -> Color {
    if t.is_bright { t.bright } else { t.accent }
}

// ------------------------------------------------------------------ chrome ---

/// A titled box. Calm: accent capitals in the border. Bright: a badge, white on
/// `bar`, or on `accent` for the focused pane, and a heavy border when focused.
fn pane<'a>(t: &Theme, title: &str, focused: bool) -> Block<'a> {
    let mut b = Block::bordered()
        .border_type(if focused && t.is_bright {
            BorderType::Thick
        } else {
            BorderType::Plain
        })
        .border_style(st(if focused { t.accent } else { t.border }))
        .style(Style::default().bg(t.bg));
    if !title.is_empty() {
        let span = if t.is_bright {
            Span::styled(
                format!(" {title} "),
                Style::default()
                    .fg(WHITE)
                    .bg(if focused { t.accent } else { t.bar })
                    .add_modifier(Modifier::BOLD),
            )
        } else {
            Span::styled(format!(" {title} "), bold(t.accent))
        };
        b = b.title(span);
    }
    b
}

/// The ◆ bot_killer box (header in the Card layout, top box in the Pane layout).
fn top_box(f: &mut Frame, area: Rect, t: &Theme, content: Line) {
    let title = if t.is_bright {
        Span::styled(
            " ◆ bot_killer ",
            Style::default()
                .fg(WHITE)
                .bg(t.bar)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(" ◆ bot_killer ", bold(t.fg))
    };
    let b = Block::bordered()
        .border_style(st(t.border))
        .title(title)
        .style(Style::default().bg(t.bg));
    let inner = b.inner(area);
    f.render_widget(b, area);
    f.render_widget(
        Paragraph::new(content),
        Rect {
            x: inner.x + 1,
            width: inner.width.saturating_sub(1),
            ..inner
        },
    );
}

/// Header row: the top box with `content`, then the buttons on its right.
fn header(f: &mut Frame, area: Rect, app: &mut App, content: Line, buttons: &[Button]) {
    let t = app.t().clone();
    let labels: Vec<(Button, String)> = buttons
        .iter()
        .map(|b| {
            (
                *b,
                match b {
                    Button::Add => "⇣ Get models".to_string(),
                    Button::Downloads => match app.dl.active_count() {
                        0 => "Downloads".to_string(),
                        n => format!("Downloads {n}"),
                    },
                    Button::Options => "Options".to_string(),
                },
            )
        })
        .collect();
    let total: u16 = labels
        .iter()
        .map(|(_, l)| l.chars().count() as u16 + 5)
        .sum();
    let show_buttons = area.width > total + 30;
    let box_w = if show_buttons {
        area.width - total
    } else {
        area.width
    };
    top_box(
        f,
        Rect {
            width: box_w,
            ..area
        },
        &t,
        content,
    );
    if !show_buttons {
        return;
    }
    let mut x = area.x + box_w + 1;
    for (b, label) in labels {
        let w = label.chars().count() as u16 + 4;
        let r = Rect {
            x,
            y: area.y,
            width: w,
            height: 3,
        };
        let focused = app.screen() == Screen::Main && app.focus == Focus::Button(b);
        button(f, r, &label, b, focused, &t);
        app.clicks.push((r, Click::Button(b)));
        x += w + 1;
    }
}

/// Neutral buttons are `raised`; Options is filled with `accent` (A1).
fn button(f: &mut Frame, r: Rect, label: &str, b: Button, focused: bool, t: &Theme) {
    let options = b == Button::Options;
    let bg = if options { t.accent } else { t.raised };
    let fg = if options { WHITE } else { t.fg };
    let edge = if focused {
        if options { t.bright } else { t.accent }
    } else if options && t.is_bright {
        t.bright
    } else {
        bg
    };
    let block = Block::bordered()
        .border_type(if focused && t.is_bright {
            BorderType::Thick
        } else {
            BorderType::Plain
        })
        .border_style(Style::default().fg(edge).bg(bg))
        .style(Style::default().bg(bg));
    // "Downloads 2": the count as a small badge.
    let line = match label.rsplit_once(' ') {
        Some((l, n)) if b == Button::Downloads && n.chars().all(|c| c.is_ascii_digit()) => {
            Line::from(vec![
                Span::styled(format!("{l} "), bold(fg)),
                Span::styled(n.to_string(), Style::default().fg(t.bright).bg(t.bar)),
            ])
        }
        _ => Line::styled(label.to_string(), bold(fg)),
    };
    f.render_widget(
        Paragraph::new(line)
            .alignment(Alignment::Center)
            .block(block),
        r,
    );
}

/// A bordered search box; `editing` shows a cursor.
fn search_box(f: &mut Frame, r: Rect, t: &Theme, query: &str, editing: bool, hint: &str) {
    let b = Block::bordered()
        .border_style(st(if editing { t.accent } else { t.border }))
        .style(Style::default().bg(t.surface));
    let inner = b.inner(r);
    f.render_widget(b, r);
    let w = inner.width.saturating_sub(3) as usize;
    let mut spans = vec![Span::styled("/ ", bold(key_color(t)))];
    if query.is_empty() && !editing {
        spans.push(Span::styled(hint.to_string(), st(t.muted)));
    } else {
        let shown: String = {
            let n = query.chars().count();
            query
                .chars()
                .skip(n.saturating_sub(w.saturating_sub(1)))
                .collect()
        };
        spans.push(Span::styled(shown, st(t.fg)));
        if editing {
            spans.push(Span::styled(" ", Style::default().bg(t.fg)));
        }
    }
    f.render_widget(Paragraph::new(Line::from(spans)), inner);
}

/// One status bar on `bar`: [bracketed] first field, │ between sections (F5).
fn draw_status(f: &mut Frame, area: Rect, app: &App) {
    let t = app.t();
    f.render_widget(Block::default().style(Style::default().bg(t.bar)), area);
    let (head, rest, right) = status_text(app);
    let mut spans = vec![Span::raw(" ")];
    if !head.is_empty() {
        spans.push(Span::styled("[", st(t.mid)));
        spans.push(Span::styled(head, st(WHITE)));
        spans.push(Span::styled("]", st(t.mid)));
    }
    for s in rest {
        spans.push(Span::styled(" │ ", st(t.mid)));
        spans.push(Span::styled(s, st(t.dim)));
    }
    f.render_widget(Paragraph::new(Line::from(spans)), area);
    let right = match &app.toast {
        Some((msg, _)) => Some((msg.clone(), true)),
        None => right.map(|r| (r, false)),
    };
    if let Some((msg, toast)) = right {
        let w = (msg.chars().count() as u16 + 2).min(area.width);
        let r = Rect {
            x: area.x + area.width - w,
            width: w,
            ..area
        };
        let style = if toast {
            Style::default()
                .fg(WHITE)
                .bg(t.accent)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(t.dim).bg(t.bar)
        };
        f.render_widget(Clear, r);
        f.render_widget(Paragraph::new(format!(" {msg} ")).style(style), r);
    }
}

fn status_text(app: &App) -> (String, Vec<String>, Option<String>) {
    let active = app.dl.snapshot();
    let running: Vec<_> = active.iter().filter(|j| j.active()).collect();
    let dl_note = (!running.is_empty()).then(|| {
        let pct = running.iter().map(|j| j.ratio()).sum::<f64>() / running.len() as f64;
        format!("↓ {} · {:.0}%", running.len(), pct * 100.0)
    });
    match app.base_screen() {
        Screen::Main | Screen::Options => {
            let remote = if app.cfg.remote_enabled {
                "remote pulling on"
            } else {
                "remote pulling off"
            };
            match app.cur_local().map(|i| &app.models[i]) {
                Some(m) => (
                    m.name.clone(),
                    [
                        Some(format!("{} · {}", m.software.name(), location(&m.path))),
                        dl_note,
                    ]
                    .into_iter()
                    .flatten()
                    .collect(),
                    Some(remote.into()),
                ),
                None => (
                    String::new(),
                    dl_note.into_iter().collect(),
                    Some(remote.into()),
                ),
            }
        }
        Screen::LocalDetail => {
            let n = app.visible_local().len();
            let mut v = vec![];
            if let Some(m) = app.cur_local().map(|i| &app.models[i]) {
                v.push(format!("{} · {}", m.format.label(), human_size(m.size)));
                v.push(m.software.name().to_string());
            }
            (format!("{}/{}", app.sel + 1, n), v, dl_note)
        }
        Screen::Browse => {
            let host = match app.repo {
                Repo::HuggingFace => "huggingface.co",
                Repo::Ollama => "ollama.com",
            };
            let mut v = vec![];
            if app.remote_loading {
                v.push("loading…".into());
            } else {
                v.push(format!(
                    "{} of {} shown",
                    app.visible_remote().len(),
                    app.remote.len()
                ));
            }
            if let Some(s) = &app.remote_status {
                v.push(s.clone());
            }
            if app.repo == Repo::HuggingFace {
                v.push(if app.cfg.hf_token().is_some() {
                    "token set".into()
                } else {
                    "no token".into()
                });
            }
            (host.into(), v, dl_note)
        }
        Screen::RemoteDetail => {
            let m = app
                .rdetail
                .as_ref()
                .map(|d| d.model.id.clone())
                .unwrap_or_default();
            let target = match app.repo {
                Repo::HuggingFace => format!("saves to {}", tilde(&app.cfg.gguf_install_path)),
                Repo::Ollama => format!("pulls with ollama at {}", app.cfg.ollama_host),
            };
            (m, vec![target], dl_note)
        }
        Screen::Downloads => {
            let jobs = app.dl.snapshot();
            let speed: f64 = jobs.iter().filter(|j| j.active()).map(|j| j.speed).sum();
            let (done, total) = jobs
                .iter()
                .filter(|j| j.active())
                .fold((0, 0), |(d, t), j| (d + j.done, t + j.total));
            let mut v = vec![];
            if total > 0 {
                v.push(format!("{} of {}", human_size(done), human_size(total)));
            }
            v.push(format!("saving to {}", tilde(&app.cfg.gguf_install_path)));
            (format!("↓ {}/s", human_size(speed as u64)), v, None)
        }
    }
}

/// Key hints: the key in accent bold, its label in muted (A1, A5).
fn draw_footer(f: &mut Frame, area: Rect, app: &App) {
    let t = app.t();
    let hints: Vec<(&str, &str)> = if app.confirm.is_some() {
        vec![("⏎", "delete"), ("Esc", "cancel")]
    } else if app.help {
        vec![("Esc", "close help")]
    } else if app.typing() {
        vec![("type", "to search"), ("⏎", "done"), ("Esc", "cancel")]
    } else {
        match app.screen() {
            Screen::Main => {
                let mut v = vec![
                    ("←↑↓→", "move"),
                    ("Enter", "details"),
                    ("/", "search"),
                    ("1-9", "filter"),
                    ("s", "sort"),
                ];
                if app.cfg.remote_enabled {
                    v.push(("a", "get models"));
                }
                v.extend([
                    ("d", "downloads"),
                    ("o", "options"),
                    ("F1", "help"),
                    ("q", "quit"),
                ]);
                v
            }
            Screen::LocalDetail => vec![
                ("←→", "previous / next"),
                ("↑↓", "scroll"),
                ("c", "copy path"),
                ("x", "delete"),
                ("Esc", "back"),
                ("F1", "help"),
                ("q", "quit"),
            ],
            Screen::Browse => vec![
                ("←↑↓→", "move"),
                ("Enter", "files"),
                ("1-2", "source"),
                ("s", "sort"),
                ("g", "age"),
                ("m", "downloads"),
                ("/", "search"),
                ("Esc", "back"),
                ("F1", "help"),
            ],
            Screen::RemoteDetail => vec![
                ("↑↓", "choose file"),
                ("Enter", "download"),
                ("d", "downloads"),
                ("Esc", "back"),
                ("F1", "help"),
                ("q", "quit"),
            ],
            Screen::Downloads => vec![
                ("↑↓", "select"),
                ("Enter", "retry"),
                ("x", "cancel"),
                ("c", "clear finished"),
                ("Esc", "back"),
                ("F1", "help"),
                ("q", "quit"),
            ],
            Screen::Options => vec![
                ("↑↓", "select"),
                ("←→", "change"),
                ("⏎", "edit"),
                ("Esc", "close"),
            ],
        }
    };
    f.render_widget(Paragraph::new(hint_line(t, &hints, 1)), area);
}

fn hint_line(t: &Theme, hints: &[(&str, &str)], pad: usize) -> Line<'static> {
    let mut spans = vec![Span::raw(" ".repeat(pad))];
    for (i, (k, v)) in hints.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled(" · ", st(t.muted)));
        }
        spans.push(Span::styled(k.to_string(), bold(key_color(t))));
        spans.push(Span::styled(format!(" {v}"), st(t.muted)));
    }
    Line::from(spans)
}

// -------------------------------------------------------------------- logos ---

/// The logo tile: the organisation's picture, or its initials, or the
/// software's block-art drawing.
fn draw_logo(
    f: &mut Frame,
    area: Rect,
    app: &mut App,
    org: Option<&str>,
    sw: Software,
    selected: bool,
) {
    let t = app.t().clone();
    let tile = if selected { t.surface } else { t.raised };
    // Card-sized tiles are always filled; on the detail page a picture stands on its own, and the
    // initials fallback gets a small tile instead of a large empty block.
    let large = area.height > 8;
    if !large {
        f.render_widget(Block::default().style(Style::default().bg(tile)), area);
    }
    let (mode, net) = (app.img_mode, app.logo_network());
    if app.logos.draw(f, area, org, mode, net) {
        return;
    }
    let area = if large {
        let (w, h) = (area.width.min(16), area.height.min(7));
        let small = Rect {
            x: area.x + (area.width - w) / 2,
            y: area.y + (area.height - h) / 2,
            width: w,
            height: h,
        };
        f.render_widget(Block::default().style(Style::default().bg(tile)), small);
        small
    } else {
        area
    };
    let ink = if selected { t.bright } else { t.dim };
    let lines: Vec<Line> = match org {
        Some(o) => vec![Line::styled(initials(o), bold(ink))],
        None => sw
            .logo()
            .iter()
            .map(|l| Line::styled(*l, st(ink)))
            .collect(),
    };
    let h = (lines.len() as u16).min(area.height);
    f.render_widget(
        Paragraph::new(lines).alignment(Alignment::Center),
        Rect {
            y: area.y + area.height.saturating_sub(h) / 2,
            height: h,
            ..area
        },
    );
}

fn initials(org: &str) -> String {
    let mut c = org.chars().filter(|c| c.is_ascii_alphanumeric());
    let a = c.next().map(|c| c.to_ascii_uppercase());
    let b = c.next().map(|c| c.to_ascii_lowercase());
    a.into_iter().chain(b).collect()
}

// -------------------------------------------------------------------- grid ---

struct Card {
    org: Option<String>,
    software: Software,
    title: String,
    lines: Vec<Line<'static>>,
}

/// Lays out `n` cards in a responsive grid, keeping `sel` scrolled into view.
#[allow(clippy::too_many_arguments)] // layout helper: area, state and closure are all needed
fn draw_grid(
    f: &mut Frame,
    area: Rect,
    app: &mut App,
    n: usize,
    sel: usize,
    scroll: &mut usize,
    focused: bool,
    card: impl Fn(&App, usize) -> Card,
) {
    let cols = ((area.width + 1) / (CARD_W + 1)).max(1) as usize;
    let rows = (area.height / CARD_H).max(1) as usize;
    app.grid_cols = cols;
    app.grid_rows = rows;
    let sel_row = sel / cols;
    if sel_row < *scroll {
        *scroll = sel_row;
    }
    if sel_row >= *scroll + rows {
        *scroll = sel_row + 1 - rows;
    }
    let gap = 1u16;
    let card_w = (area.width + gap) / cols as u16 - gap;
    for vr in 0..rows {
        for c in 0..cols {
            let i = (*scroll + vr) * cols + c;
            if i >= n {
                break;
            }
            let r = Rect {
                x: area.x + c as u16 * (card_w + gap),
                y: area.y + vr as u16 * CARD_H,
                width: card_w,
                height: CARD_H,
            };
            let cd = card(app, i);
            render_card(f, r, app, cd, i == sel, focused);
            app.clicks.push((r, Click::Card(i)));
        }
    }
    let total_rows = n.div_ceil(cols);
    if total_rows > rows {
        let t = app.t();
        let s = format!(
            " rows {}–{} of {} ",
            *scroll + 1,
            (*scroll + rows).min(total_rows),
            total_rows
        );
        let w = s.chars().count() as u16;
        let r = Rect {
            x: area.x + area.width.saturating_sub(w + 1),
            y: (area.y + (rows as u16) * CARD_H).min(area.y + area.height.saturating_sub(1)),
            width: w,
            height: 1,
        };
        f.render_widget(Paragraph::new(Line::styled(s, st(t.muted))), r);
    }
}

/// Square border in `border`; the selected card gets an accent border and
/// `select` behind it (A1). In Bright the selection's edge is heavy.
fn render_card(f: &mut Frame, r: Rect, app: &mut App, c: Card, selected: bool, focused: bool) {
    let t = app.t().clone();
    let (edge, bt, bg) = match (selected, focused) {
        (true, true) => (
            t.accent,
            if t.is_bright {
                BorderType::Thick
            } else {
                BorderType::Plain
            },
            t.select,
        ),
        (true, false) => (
            if t.is_bright { t.mid } else { t.border },
            BorderType::Plain,
            t.select,
        ),
        _ => (t.border, BorderType::Plain, t.bg),
    };
    let block = Block::bordered()
        .border_type(bt)
        .border_style(st(edge))
        .style(Style::default().bg(bg));
    let inner = block.inner(r);
    f.render_widget(block, r);
    let inner = Rect {
        x: inner.x + 1,
        width: inner.width.saturating_sub(2),
        ..inner
    };
    let [logo_r, _, text_r] = Layout::horizontal([
        Constraint::Length(LOGO_W),
        Constraint::Length(2),
        Constraint::Min(0),
    ])
    .areas(inner);
    draw_logo(f, logo_r, app, c.org.as_deref(), c.software, selected);
    let w = text_r.width as usize;
    let mut lines = vec![Line::styled(truncate(&c.title, w), bold(t.fg))];
    lines.extend(c.lines.into_iter().map(|l| fit_line(l, w)));
    f.render_widget(Paragraph::new(lines), text_r);
}

/// Cuts a styled line to `w` columns, ending in … when it had to cut.
fn fit_line(l: Line<'static>, w: usize) -> Line<'static> {
    let total: usize = l.spans.iter().map(|s| s.content.chars().count()).sum();
    if total <= w {
        return l;
    }
    let mut left = w;
    let mut out = vec![];
    for s in l.spans {
        if left == 0 {
            break;
        }
        let n = s.content.chars().count();
        if n < left {
            left -= n;
            out.push(s);
        } else {
            out.push(Span::styled(truncate(&s.content, left), s.style));
            left = 0;
        }
    }
    Line::from(out)
}

fn empty_msg(f: &mut Frame, area: Rect, t: &Theme, lines: Vec<String>) {
    let ls: Vec<Line> = lines
        .into_iter()
        .enumerate()
        .map(|(i, s)| Line::styled(s, if i == 0 { bold(t.fg) } else { st(t.dim) }))
        .collect();
    let h = ls.len() as u16;
    let r = Rect {
        y: area.y + area.height.saturating_sub(h) / 2,
        height: h.min(area.height),
        ..area
    };
    f.render_widget(
        Paragraph::new(ls)
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
        r,
    );
}

// -------------------------------------------------------------------- main ---

fn local_spec(m: &LocalModel) -> String {
    let get = |k: &str| {
        m.extra
            .iter()
            .find(|(key, _)| key == k)
            .map(|(_, v)| v.clone())
    };
    let mut parts = vec![];
    parts.extend(get("Parameters"));
    parts.extend(get("Quantization").or_else(|| quant_from_name(&m.name)));
    parts.push(human_size(m.size));
    parts.join(" · ")
}

fn draw_main(f: &mut Frame, area: Rect, app: &mut App) {
    let [head, tool, grid] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Length(3),
        Constraint::Min(0),
    ])
    .areas(area);
    let t = app.t().clone();
    let total: u64 = app.models.iter().map(|m| m.size).sum();
    let summary = if app.scanning && app.models.is_empty() {
        Line::styled("scanning for models…", st(t.dim))
    } else {
        Line::from(vec![
            Span::styled(
                format!(
                    "{} models · {} on disk",
                    app.models.len(),
                    human_size(total)
                ),
                st(t.fg),
            ),
            Span::styled(
                " · drop a .gguf in the install folder to add it",
                st(t.muted),
            ),
        ])
    };
    let buttons = app.buttons();
    header(f, head, app, summary, &buttons);

    // Search box, numbered filter tabs, sort.
    let sw = 30.min(tool.width / 3);
    let search = Rect { width: sw, ..tool };
    search_box(
        f,
        search,
        &t,
        &app.lquery,
        app.editing_lquery,
        "search models",
    );
    let mut x = tool.x + sw + 2;
    let y = tool.y + 1;
    for (i, (name, _, n)) in app.tabs().into_iter().enumerate().take(9) {
        let label = format!(" {} {name} ({n}) ", i + 1);
        let w = label.chars().count() as u16;
        if x + w > tool.x + tool.width.saturating_sub(18) {
            break;
        }
        let style = if i == app.filter {
            Style::default()
                .fg(WHITE)
                .bg(t.accent)
                .add_modifier(Modifier::BOLD)
        } else {
            st(t.fg)
        };
        let r = Rect {
            x,
            y,
            width: w,
            height: 1,
        };
        f.render_widget(Paragraph::new(Span::styled(label, style)), r);
        app.clicks.push((r, Click::Tab(i)));
        x += w + 1;
    }
    let sort = Line::from(vec![
        Span::styled("sort ", st(t.muted)),
        Span::styled("◂ ", st(t.mid)),
        Span::styled(LOCAL_SORTS[app.lsort], st(t.fg)),
        Span::styled(" ▸", st(t.mid)),
    ]);
    f.render_widget(
        Paragraph::new(sort).alignment(Alignment::Right),
        Rect {
            y,
            height: 1,
            ..tool
        },
    );

    let vis = app.visible_local();
    if vis.is_empty() {
        let msg = if app.models.is_empty() {
            let mut msg = vec![
                if app.scanning {
                    "Scanning for models…".into()
                } else {
                    "No local models found".into()
                },
                "Searched Ollama, LM Studio, the Hugging Face cache, GPT4All, Jan, llama.cpp, ~/models and Downloads".into(),
                format!("and the install folder {}", tilde(&app.cfg.gguf_install_path)),
            ];
            if !app.cfg.remote_enabled {
                msg.push("Turn on remote pulling in Options (o) to download models.".into());
            }
            msg
        } else {
            vec![
                "No models match".into(),
                "Esc clears the search · 1 shows all".into(),
            ]
        };
        return empty_msg(f, grid, &t, msg);
    }
    app.sel = app.sel.min(vis.len() - 1);
    let (sel, mut scroll, focused) = (app.sel, app.scroll, app.focus == Focus::Grid);
    draw_grid(
        f,
        grid,
        app,
        vis.len(),
        sel,
        &mut scroll,
        focused,
        |app, i| {
            let m = &app.models[vis[i]];
            let t = app.t();
            Card {
                org: logos::local_org(m),
                software: m.software,
                title: m.name.clone(),
                lines: vec![
                    Line::from(vec![
                        Span::styled(m.format.label(), bold(m.format.color(t))),
                        Span::styled(format!(" · {}", m.software.name()), st(t.muted)),
                    ]),
                    Line::styled(local_spec(m), st(t.dim)),
                    Line::styled(location(&m.path), st(t.muted)),
                ],
            }
        },
    );
    app.scroll = scroll;
}

fn quant_from_name(name: &str) -> Option<String> {
    let u = name.to_uppercase();
    [
        "IQ1", "IQ2", "IQ3", "IQ4", "Q2_K", "Q3_K", "Q4_K", "Q5_K", "Q6_K", "Q4_0", "Q4_1", "Q5_0",
        "Q5_1", "Q8_0", "F16", "BF16", "F32",
    ]
    .iter()
    .find_map(|q| {
        let i = u.find(q)?;
        Some(u[i..].split(['.', '-', ' ']).next()?.to_string())
    })
}

// ------------------------------------------------------------ detail panes ---

/// Top box of the Pane layout: ◂ path / current place, and Options on the right.
fn pane_top(f: &mut Frame, area: Rect, app: &mut App, path: &str, place: &str, note: &str) {
    let t = app.t().clone();
    let line = Line::from(vec![
        Span::styled("◂ ", st(t.mid)),
        Span::styled(format!("{path} / "), st(t.dim)),
        Span::styled(place.to_string(), bold(key_color(&t))),
        Span::styled(
            if note.is_empty() {
                String::new()
            } else {
                format!(" · {note}")
            },
            st(t.muted),
        ),
    ]);
    header(f, area, app, line, &[Button::Options]);
}

/// The MODEL pane: a big logo, the name, tags, and a line of actions.
#[allow(clippy::too_many_arguments)]
fn model_pane(
    f: &mut Frame,
    area: Rect,
    app: &mut App,
    org: Option<&str>,
    sw: Software,
    name: &str,
    tags: Vec<Span<'static>>,
    actions: &[(&str, &str)],
) {
    let t = app.t().clone();
    let b = pane(&t, "MODEL", false);
    let inner = b.inner(area);
    f.render_widget(b, area);
    let text_h = 2 + u16::from(!actions.is_empty()) * 2;
    let logo_h = inner.height.saturating_sub(text_h + 2).min(inner.width / 2);
    let logo_w = (logo_h * 2).min(inner.width.saturating_sub(2));
    let logo = Rect {
        x: inner.x + (inner.width - logo_w) / 2,
        y: inner.y + 1,
        width: logo_w,
        height: logo_h,
    };
    if logo_h >= 3 {
        draw_logo(f, logo, app, org, sw, false);
    }
    let mut lines = vec![
        Line::styled(truncate(name, inner.width as usize), bold(t.fg)),
        fit_line(Line::from(tags), inner.width as usize),
    ];
    if !actions.is_empty() {
        lines.push(Line::raw(""));
        let mut a = vec![];
        for (i, (k, v)) in actions.iter().enumerate() {
            if i > 0 {
                a.push(Span::raw("  "));
            }
            a.push(Span::styled(
                format!(" {k} "),
                Style::default()
                    .fg(key_color(&t))
                    .bg(t.raised)
                    .add_modifier(Modifier::BOLD),
            ));
            a.push(Span::styled(
                format!("{v} "),
                Style::default().fg(t.fg).bg(t.raised),
            ));
        }
        lines.push(Line::from(a));
    }
    f.render_widget(Paragraph::new(lines).alignment(Alignment::Center), {
        let y = if logo_h >= 3 {
            logo.y + logo_h + 1
        } else {
            inner.y
        };
        Rect {
            y,
            height: (inner.y + inner.height).saturating_sub(y),
            ..inner
        }
    });
}

/// Spec rows: labels in muted, values in fg, in two columns when there's room.
fn spec_lines(t: &Theme, kv: &[(String, String)], width: u16) -> Vec<Line<'static>> {
    let two = width >= 76 && kv.len() > 6;
    let key_w = 18usize;
    if !two {
        return kv
            .iter()
            .map(|(k, v)| {
                Line::from(vec![
                    Span::styled(format!("{:<key_w$}", truncate(k, key_w - 1)), st(t.muted)),
                    Span::styled(v.clone(), st(t.fg)),
                ])
            })
            .collect();
    }
    let col = (width as usize - 2) / 2;
    let val_w = col.saturating_sub(key_w + 2);
    let half = kv.len().div_ceil(2);
    (0..half)
        .map(|i| {
            let mut spans = vec![];
            for (j, (k, v)) in [kv.get(i), kv.get(i + half)]
                .into_iter()
                .flatten()
                .enumerate()
            {
                if j == 1 {
                    spans.push(Span::raw("  "));
                }
                spans.push(Span::styled(
                    format!("{:<key_w$}", truncate(k, key_w - 1)),
                    st(t.muted),
                ));
                spans.push(Span::styled(
                    format!("{:<val_w$}", truncate(v, val_w)),
                    st(t.fg),
                ));
            }
            Line::from(spans)
        })
        .collect()
}

fn fmt_params(n: u64) -> String {
    if n >= 1_000_000_000 {
        format!("{:.2}B", n as f64 / 1e9)
    } else {
        format!("{:.0}M", n as f64 / 1e6)
    }
}

fn draw_local_detail(f: &mut Frame, area: Rect, app: &mut App) {
    let [head, body] = Layout::vertical([Constraint::Length(3), Constraint::Min(0)]).areas(area);
    let Some(idx) = app.cur_local() else {
        pane_top(f, head, app, "models", "—", "");
        return;
    };
    let info = app.local_info(idx).cloned();
    let t = app.t().clone();
    let m = app.models[idx].clone();
    let n = app.visible_local().len();
    pane_top(
        f,
        head,
        app,
        "models",
        &m.name,
        &format!("{}/{}", app.sel + 1, n),
    );

    let mut specs: Vec<(String, String)> = vec![];
    let mut arch = None;
    let mut desc_from_file = None;
    let mut org_hint: Option<String> = None;
    let (mut params, mut quant, mut ctx) = (None, None, None);
    match &info {
        Some(Ok(i)) => {
            arch = i.arch().map(String::from);
            desc_from_file = i.get("general.description").map(String::from);
            org_hint = i
                .get("general.base_model.0.repo_url")
                .or(i.get("general.repo_url"))
                .and_then(logos::owner_of)
                .map(String::from);
            params = if i.param_count > 0 {
                Some(fmt_params(i.param_count))
            } else {
                i.get("general.size_label").map(String::from)
            };
            quant = i
                .get("general.file_type")
                .and_then(|v| v.parse().ok())
                .map(|v| crate::gguf::file_type_name(v).to_string());
            ctx = i.arch_get("context_length").map(String::from);
            let mut add = |k: &str, v: Option<&str>| {
                if let Some(v) = v {
                    specs.push((k.into(), v.into()))
                }
            };
            add("architecture", i.arch());
            add("parameters", params.as_deref());
            add("quantization", quant.as_deref());
            add("context length", ctx.as_deref());
            add("embedding", i.arch_get("embedding_length"));
            add("layers", i.arch_get("block_count"));
            add("attention heads", i.arch_get("attention.head_count"));
            add("KV heads", i.arch_get("attention.head_count_kv"));
            add("feed-forward", i.arch_get("feed_forward_length"));
            add("experts", i.arch_get("expert_count"));
            add("experts used", i.arch_get("expert_used_count"));
            add("rope base", i.arch_get("rope.freq_base"));
            add("tokenizer", i.get("tokenizer.ggml.model"));
            add(
                "vocabulary",
                i.get("tokenizer.ggml.tokens")
                    .map(|s| s.trim_matches(|c| c == '[' || c == ']')),
            );
            add(
                "chat template",
                i.get("tokenizer.chat_template").map(|_| "embedded"),
            );
            add("model name", i.get("general.name"));
            add(
                "author",
                i.get("general.author").or(i.get("general.organization")),
            );
            add("license", i.get("general.license"));
            add(
                "base model",
                i.get("general.base_model.0.name")
                    .or(i.get("general.basename")),
            );
            specs.push(("tensors".into(), i.tensor_count.to_string()));
            specs.push(("format".into(), format!("GGUF v{}", i.version)));
        }
        Some(Err(e)) => specs.push(("header".into(), format!("unreadable: {e}"))),
        None if m.format == Format::Ggml => specs.push((
            "header".into(),
            "legacy GGML (pre-GGUF); convert with llama.cpp to use with current runtimes".into(),
        )),
        None => {}
    }
    for (k, v) in &m.extra {
        let kl = k.to_lowercase();
        if !specs.iter().any(|(sk, _)| *sk == kl) {
            specs.push((kl.clone(), v.clone()));
        }
        if k == "Family" || k == "Architecture" {
            arch.get_or_insert(v.clone());
        }
        if k == "Parameters" {
            params.get_or_insert(v.clone());
        }
        if k == "Quantization" || k == "Dtype" {
            quant.get_or_insert(v.clone());
        }
        if k == "Context length" {
            ctx.get_or_insert(v.clone());
        }
    }
    let modified = m
        .modified
        .and_then(|t| t.elapsed().ok())
        .map(|d| human_age_secs(d.as_secs() as i64))
        .unwrap_or("—".into());
    specs.push(("size on disk".into(), human_size(m.size)));
    specs.push(("installed".into(), modified));
    if specs.is_empty() {
        specs.push(("specs".into(), "not available for this format".into()));
    }

    // description
    let a = arch.clone().unwrap_or_else(|| "transformer".into());
    let mut desc = format!(
        "{} is a {}{} model",
        m.name,
        params
            .as_ref()
            .map(|p| format!("{p}-parameter "))
            .unwrap_or_default(),
        a
    );
    if let Some(q) = &quant {
        desc.push_str(&format!(", stored as {q}"));
    }
    desc.push_str(&format!(" in {} format", m.format.label()));
    if let Some(c) = &ctx {
        desc.push_str(&format!(" with a {c}-token context window"));
    }
    desc.push_str(&format!(". Installed through {}.", m.software.name()));
    let blurb = desc_from_file.or_else(|| {
        arch.as_deref()
            .and_then(family_blurb)
            .or_else(|| family_blurb(&m.name))
            .map(String::from)
    });

    let left_w = (body.width / 3).clamp(26, 44);
    let [left, right] =
        Layout::horizontal([Constraint::Length(left_w), Constraint::Min(0)]).areas(body);
    let org = org_hint.or_else(|| logos::local_org(&m));
    let mut tags = vec![Span::styled(m.format.label(), bold(m.format.color(&t)))];
    tags.push(Span::styled(
        format!(" · {}", m.software.name()),
        st(t.muted),
    ));
    if let Some(o) = &org {
        tags.push(Span::styled(format!(" · {o}"), st(t.muted)));
    }
    let actions: &[(&str, &str)] = if app.delete_blocker(idx).is_none() {
        &[("c", "copy path"), ("x", "delete")]
    } else {
        &[("c", "copy path")]
    };
    model_pane(
        f,
        left,
        app,
        org.as_deref(),
        m.software,
        &m.name,
        tags,
        actions,
    );

    let desc_lines = {
        let mut v = vec![Line::styled(desc, st(t.fg))];
        if let Some(b) = blurb {
            v.push(Line::raw(""));
            v.push(Line::styled(b, st(t.dim)));
        }
        v
    };
    let [dr, sr, fr] = Layout::vertical([
        Constraint::Length(8),
        Constraint::Min(4),
        Constraint::Length(3),
    ])
    .areas(right);
    f.render_widget(
        Paragraph::new(desc_lines).wrap(Wrap { trim: true }).block(
            pane(&t, "DESCRIPTION", false).padding(ratatui::widgets::Padding::horizontal(1)),
        ),
        dr,
    );
    let sb = pane(&t, "SPECS", true)
        .title_top(
            Line::styled(
                if info.as_ref().is_some_and(|i| i.is_ok()) {
                    " read from the GGUF header "
                } else {
                    " from the model files "
                },
                st(t.muted),
            )
            .right_aligned(),
        )
        .padding(ratatui::widgets::Padding::horizontal(1));
    let sinner = sb.inner(sr);
    let lines = spec_lines(&t, &specs, sinner.width);
    let max = (lines.len() as u16).saturating_sub(sinner.height);
    app.detail_scroll = app.detail_scroll.min(max);
    f.render_widget(
        Paragraph::new(lines)
            .scroll((app.detail_scroll, 0))
            .block(sb),
        sr,
    );
    let fb = pane(&t, "", false);
    let finner = fb.inner(fr);
    f.render_widget(fb, fr);
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(" file ", st(t.muted)),
            Span::styled(
                truncate(&tilde(&m.path), finner.width.saturating_sub(7) as usize),
                st(t.dim),
            ),
        ])),
        finner,
    );
}

// ------------------------------------------------------------------ browse ---

fn draw_browse(f: &mut Frame, area: Rect, app: &mut App) {
    let [head, nav, grid] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Length(3),
        Constraint::Min(0),
    ])
    .areas(area);
    let t = app.t().clone();
    let summary = Line::from(vec![
        Span::styled("◂ ", st(t.mid)),
        Span::styled("get models / ", st(t.dim)),
        Span::styled(app.repo.name(), bold(key_color(&t))),
        Span::styled(
            match app.repo {
                Repo::HuggingFace => format!(
                    " · {} GGUF repos · saves to {}",
                    app.remote.len(),
                    tilde(&app.cfg.gguf_install_path)
                ),
                Repo::Ollama => format!(" · {} models · pulls with ollama", app.remote.len()),
            },
            st(t.muted),
        ),
    ]);
    header(f, head, app, summary, &[Button::Downloads, Button::Options]);

    // Search, repository tabs, then the ◂ value ▸ steppers.
    let sw = 30.min(nav.width / 4);
    let search = Rect { width: sw, ..nav };
    let q = app.query.clone();
    search_box(f, search, &t, &q, app.editing_query, "search");
    app.clicks.push((search, Click::Nav(4)));
    let y = nav.y + 1;
    let mut x = nav.x + sw + 2;
    for (i, (label, repo)) in [
        (" 1 HUGGING FACE ", Repo::HuggingFace),
        (" 2 OLLAMA ", Repo::Ollama),
    ]
    .into_iter()
    .enumerate()
    {
        let w = label.chars().count() as u16;
        let on = app.repo == repo;
        let focused = app.bfocus == Focus::Nav(0);
        let style = if on {
            Style::default()
                .fg(WHITE)
                .bg(t.accent)
                .add_modifier(Modifier::BOLD)
        } else if focused {
            bold(t.fg)
        } else {
            st(t.fg)
        };
        let r = Rect {
            x,
            y,
            width: w,
            height: 1,
        };
        f.render_widget(Paragraph::new(Span::styled(label, style)), r);
        if !on {
            app.clicks.push((r, Click::Nav(0)));
        }
        x += w + 1 + i as u16;
    }
    let sorts = app.repo.sorts();
    let steppers = [
        (
            "sort",
            sorts[app.sort.min(sorts.len() - 1)].0.to_lowercase(),
        ),
        ("age", AGE_FILTERS[app.age].0.to_lowercase()),
        ("downloads", DL_FILTERS[app.min_dl].0.to_lowercase()),
    ];
    x += 2;
    for (i, (k, v)) in steppers.iter().enumerate() {
        let focused = app.bfocus == Focus::Nav(i + 1);
        let line = Line::from(vec![
            Span::styled(format!("{k} "), st(t.muted)),
            Span::styled("◂ ", st(if focused { t.accent } else { t.mid })),
            Span::styled(v.clone(), if focused { bold(t.fg) } else { st(t.fg) }),
            Span::styled(" ▸", st(if focused { t.accent } else { t.mid })),
        ]);
        let w = line.width() as u16;
        if x + w > nav.x + nav.width {
            break;
        }
        let r = Rect {
            x,
            y,
            width: w,
            height: 1,
        };
        f.render_widget(Paragraph::new(line), r);
        app.clicks.push((r, Click::Nav(i + 1)));
        x += w + 3;
    }

    let vis = app.visible_remote();
    if vis.is_empty() {
        let msg = if app.remote_loading {
            vec![format!("Loading from {}…", app.repo.name())]
        } else if let Some(e) = app
            .remote_status
            .as_ref()
            .filter(|s| s.starts_with("Error"))
        {
            vec!["Could not load models".into(), e.clone()]
        } else {
            vec![
                "Nothing to show".into(),
                "Try another source, sort or a looser filter.".into(),
            ]
        };
        return empty_msg(f, grid, &t, msg);
    }
    app.rsel = app.rsel.min(vis.len() - 1);
    let (sel, mut scroll, focused) = (app.rsel, app.rscroll, app.bfocus == Focus::Grid);
    draw_grid(
        f,
        grid,
        app,
        vis.len(),
        sel,
        &mut scroll,
        focused,
        |app, i| {
            let m = &app.remote[vis[i]];
            let t = app.t();
            let (sw, fmt) = match m.repo {
                Repo::HuggingFace => (Software::HuggingFace, Format::Gguf),
                Repo::Ollama => (Software::Ollama, Format::Ollama),
            };
            let (owner, name) = match m.id.split_once('/') {
                Some((o, n)) if m.repo == Repo::HuggingFace => (Some(o), n),
                _ => (None, m.id.as_str()),
            };
            let mut stats = vec![];
            if let Some(d) = m.downloads {
                stats.push(Span::styled("↓ ", st(t.mid)));
                stats.push(Span::styled(format!("{} ", human_count(d)), st(t.dim)));
            }
            if let Some(l) = m.likes {
                stats.push(Span::styled("♥ ", st(t.mid)));
                stats.push(Span::styled(format!("{} ", human_count(l)), st(t.dim)));
            }
            if let Some(a) = m.age_secs {
                stats.push(Span::styled(format!("· {}", human_age_secs(a)), st(t.dim)));
            }
            if stats.is_empty() && m.custom {
                stats.push(Span::styled("pull exactly this name", st(t.dim)));
            }
            let about = match owner {
                Some(o) => format!("by {o}"),
                None if !m.summary.is_empty() => m.summary.clone(),
                None => m.tags.join(" · "),
            };
            let tags = if m.repo == Repo::HuggingFace {
                m.tags
                    .iter()
                    .filter(|t| !t.eq_ignore_ascii_case("gguf"))
                    .take(4)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(" · ")
            } else {
                m.tags
                    .iter()
                    .take(5)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(" · ")
            };
            Card {
                org: logos::remote_org(m),
                software: sw,
                title: name.to_string(),
                lines: vec![
                    Line::styled(about, st(t.muted)),
                    Line::from(vec![
                        Span::styled(fmt.label(), bold(fmt.color(t))),
                        Span::styled(
                            if tags.is_empty() {
                                String::new()
                            } else {
                                format!(" · {tags}")
                            },
                            st(t.dim),
                        ),
                    ]),
                    Line::from(stats),
                ],
            }
        },
    );
    app.rscroll = scroll;
}

fn draw_remote_detail(f: &mut Frame, area: Rect, app: &mut App) {
    let [head, body] = Layout::vertical([Constraint::Length(3), Constraint::Min(0)]).areas(area);
    let t = app.t().clone();
    let Some(stt) = &app.rdetail else { return };
    let m = stt.model.clone();
    let detail = stt.detail.clone();
    let sel = stt.sel;
    pane_top(f, head, app, "get models", &m.id, m.repo.name());

    let (sw, fmt) = match m.repo {
        Repo::HuggingFace => (Software::HuggingFace, Format::Gguf),
        Repo::Ollama => (Software::Ollama, Format::Ollama),
    };
    // The base model's owner, once the details say what it is.
    let base_org = detail
        .as_ref()
        .and_then(|d| d.as_ref().ok())
        .and_then(|d| d.specs.iter().find(|(k, _)| k == "Base model"))
        .and_then(|(_, v)| logos::owner_of(v).map(String::from));
    let org = logos::org_for(m.id.rsplit('/').next().unwrap_or(&m.id), &[])
        .map(String::from)
        .or(base_org)
        .or_else(|| logos::remote_org(&m));
    let mut tags = vec![Span::styled(fmt.label(), bold(fmt.color(&t)))];
    if let Some(d) = m.downloads {
        tags.push(Span::styled(format!(" · ↓ {}", human_count(d)), st(t.dim)));
    }
    if let Some(a) = m.age_secs {
        tags.push(Span::styled(format!(" · {}", human_age_secs(a)), st(t.dim)));
    }
    let left_w = (body.width / 3).clamp(26, 44);
    let [left, right] =
        Layout::horizontal([Constraint::Length(left_w), Constraint::Min(0)]).areas(body);
    model_pane(f, left, app, org.as_deref(), sw, &m.id, tags, &[]);

    let d = match detail {
        None => return empty_msg(f, right, &t, vec!["Loading details…".into()]),
        Some(Err(e)) => {
            return empty_msg(f, right, &t, vec!["Could not load details".into(), e]);
        }
        Some(Ok(d)) => d,
    };
    let [top, files] =
        Layout::vertical([Constraint::Percentage(55), Constraint::Percentage(45)]).areas(right);
    let [dr, sr] =
        Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(top);
    f.render_widget(
        Paragraph::new(d.description.clone())
            .wrap(Wrap { trim: true })
            .style(st(t.fg))
            .block(
                pane(&t, "DESCRIPTION", false).padding(ratatui::widgets::Padding::horizontal(1)),
            ),
        dr,
    );
    let specs: Vec<(String, String)> = d
        .specs
        .iter()
        .map(|(k, v)| (k.to_lowercase(), v.clone()))
        .collect();
    let sb = pane(&t, "SPECS", false).padding(ratatui::widgets::Padding::horizontal(1));
    let sw_ = sb.inner(sr).width;
    f.render_widget(Paragraph::new(spec_lines(&t, &specs, sw_)).block(sb), sr);

    let title = if m.repo == Repo::HuggingFace {
        "GGUF FILES"
    } else {
        "TAGS"
    };
    let block = pane(&t, title, true)
        .title_top(Line::styled(format!(" {} ", d.choices.len()), st(t.muted)).right_aligned());
    let inner = block.inner(files);
    f.render_widget(block, files);
    let mut list = inner;
    if d.gated {
        let msg = if app.cfg.hf_token().is_some() {
            " gated · accept its license on huggingface.co first"
        } else {
            " gated · needs an accepted license and a token (Options)"
        };
        f.render_widget(
            Paragraph::new(Line::styled(msg, st(t.warn))),
            Rect { height: 1, ..inner },
        );
        list = Rect {
            y: inner.y + 1,
            height: inner.height.saturating_sub(1),
            ..inner
        };
    }
    if d.choices.is_empty() {
        f.render_widget(
            Paragraph::new(Line::styled(
                " No GGUF files in this repository.",
                st(t.dim),
            )),
            list,
        );
        return;
    }
    let h = list.height as usize;
    let start = sel.saturating_sub(h.saturating_sub(1));
    for (row, (i, (name, size))) in d.choices.iter().enumerate().skip(start).take(h).enumerate() {
        let r = Rect {
            y: list.y + row as u16,
            height: 1,
            ..list
        };
        let selected = i == sel;
        let sz = size.map(human_size).unwrap_or_default();
        let w = (r.width as usize).saturating_sub(sz.chars().count() + 3);
        let style = if selected {
            Style::default()
                .fg(WHITE)
                .bg(t.accent)
                .add_modifier(Modifier::BOLD)
        } else {
            st(t.fg)
        };
        let line = Line::from(vec![
            Span::raw(" "),
            Span::raw(format!("{:<w$}", truncate(name, w))),
            Span::raw(format!(" {sz} ")),
        ]);
        f.render_widget(Paragraph::new(line).style(style), r);
        app.clicks.push((r, Click::Row(i)));
    }
}

// --------------------------------------------------------------- downloads ---

fn draw_downloads(f: &mut Frame, area: Rect, app: &mut App) {
    let [head, body] = Layout::vertical([Constraint::Length(3), Constraint::Min(0)]).areas(area);
    let t = app.t().clone();
    let jobs = app.dl.snapshot();
    let count = |p: fn(&Status) -> bool| jobs.iter().filter(|j| p(&j.status)).count();
    let note = format!(
        "{} running · {} failed · {} done",
        count(|s| matches!(s, Status::Starting | Status::Downloading)),
        count(|s| matches!(s, Status::Failed(_))),
        count(|s| matches!(s, Status::Done)),
    );
    pane_top(f, head, app, "models", "downloads", &note);
    if jobs.is_empty() {
        let mut v = vec!["No downloads yet".to_string()];
        v.push(if app.cfg.remote_enabled {
            "Press a to get models from Hugging Face and Ollama.".into()
        } else {
            "Turn on remote pulling in Options (o) to download models.".into()
        });
        return empty_msg(f, body, &t, v);
    }
    app.dl_sel = app.dl_sel.min(jobs.len() - 1);
    let failed = match jobs.get(app.dl_sel).map(|j| &j.status) {
        Some(Status::Failed(e)) => Some(e.clone()),
        _ => None,
    };
    let err_h = if failed.is_some() {
        7.min(body.height / 2)
    } else {
        0
    };
    let [list_r, err_r] =
        Layout::vertical([Constraint::Min(0), Constraint::Length(err_h)]).areas(body);
    let block = pane(&t, "DOWNLOADS", true)
        .title_top(Line::styled(format!(" {} ", jobs.len()), st(t.muted)).right_aligned());
    let inner = block.inner(list_r);
    f.render_widget(block, list_r);
    let per = 3u16;
    let fit = (inner.height / per).max(1) as usize;
    let start = app.dl_sel.saturating_sub(fit - 1);
    for (row, (i, j)) in jobs.iter().enumerate().skip(start).take(fit).enumerate() {
        let r = Rect {
            y: inner.y + row as u16 * per,
            height: per.min(inner.height.saturating_sub(row as u16 * per)),
            ..inner
        };
        if r.height < 2 {
            break;
        }
        let selected = i == app.dl_sel;
        if selected {
            f.render_widget(Block::default().style(Style::default().bg(t.select)), r);
        }
        let (sc, bar, state, sub) = match &j.status {
            Status::Starting => (t.warn, t.warn, "starting".to_string(), j.phase.clone()),
            Status::Downloading => {
                let eta = if j.speed > 0.0 && j.total > j.done {
                    format!("{} left", eta((j.total - j.done) as f64 / j.speed))
                } else {
                    j.phase.clone()
                };
                (
                    t.bright,
                    t.accent,
                    format!("{:.0}%", j.ratio() * 100.0),
                    eta,
                )
            }
            Status::Done => (t.ok, t.ok, "done".into(), "installed".into()),
            Status::Failed(_) => (
                t.error,
                t.error,
                "failed".into(),
                if selected {
                    "details below".into()
                } else {
                    "select for details".into()
                },
            ),
            Status::Cancelled => (t.muted, t.muted, "cancelled".into(), "⏎ retries".into()),
        };
        let [logo_r, _, text_r, _, bar_r, _, state_r] = Layout::horizontal([
            Constraint::Length(4),
            Constraint::Length(2),
            Constraint::Min(10),
            Constraint::Length(2),
            Constraint::Length(30.min(r.width / 3)),
            Constraint::Length(2),
            Constraint::Length(18),
        ])
        .areas(Rect {
            x: r.x + 1,
            width: r.width.saturating_sub(2),
            height: 2,
            ..r
        });
        let (sw, org) = if j.source == "Ollama" {
            (
                Software::Ollama,
                logos::org_for(&j.label, &[]).map(String::from),
            )
        } else {
            (
                Software::HuggingFace,
                logos::org_for(&j.label, &[])
                    .map(String::from)
                    .or_else(|| logos::owner_of(&j.label).map(String::from)),
            )
        };
        draw_logo(f, logo_r, app, org.as_deref(), sw, selected);
        let (name, mut from) = match j.label.rsplit_once(" / ") {
            Some((repo, file)) => (file.to_string(), format!("{} · {repo}", j.source)),
            None => (j.label.clone(), j.source.to_string()),
        };
        if let (Status::Done, Some(d)) = (&j.status, &j.dest) {
            from = format!("saved to {}", tilde(d.parent().unwrap_or(d)));
        }
        let w = text_r.width as usize;
        f.render_widget(
            Paragraph::new(vec![
                Line::styled(truncate(&name, w), bold(t.fg)),
                Line::styled(truncate(&from, w), st(t.muted)),
            ]),
            text_r,
        );
        // Progress bar: one line of ▬ in the state's colour on raised.
        let ratio = if j.status == Status::Done {
            1.0
        } else {
            j.ratio()
        };
        let filled = (bar_r.width as f64 * ratio).round() as usize;
        let size = if j.total > 0 {
            format!("{} of {}", human_size(j.done), human_size(j.total))
        } else if j.done > 0 {
            human_size(j.done)
        } else {
            String::new()
        };
        f.render_widget(
            Paragraph::new(vec![
                Line::from(vec![
                    Span::styled("▀".repeat(filled), Style::default().fg(bar).bg(t.raised)),
                    Span::styled(
                        "▀".repeat((bar_r.width as usize).saturating_sub(filled)),
                        Style::default().fg(t.raised).bg(t.raised),
                    ),
                ]),
                Line::styled(size, st(t.dim)),
            ]),
            bar_r,
        );
        f.render_widget(
            Paragraph::new(vec![
                Line::styled(state, bold(sc)),
                Line::styled(truncate(&sub, state_r.width as usize), st(t.muted)),
            ])
            .alignment(Alignment::Right),
            state_r,
        );
        app.clicks.push((r, Click::Row(i)));
    }
    if let (Some(e), true) = (failed, err_h > 0) {
        let label = jobs[app.dl_sel].label.clone();
        let b = pane(&t, "ERROR", false).title_top(
            Line::styled(format!(" {} ", truncate(&label, 60)), st(t.muted)).right_aligned(),
        );
        let resumable = jobs[app.dl_sel].done > 0;
        let mut lines = vec![Line::styled(e, bold(t.error))];
        lines.push(Line::raw(""));
        lines.push(Line::styled(
            if resumable {
                format!(
                    "Enter retries · the {} already fetched is kept and resumed",
                    human_size(jobs[app.dl_sel].done)
                )
            } else {
                "Enter retries".to_string()
            },
            st(t.dim),
        ));
        f.render_widget(
            Paragraph::new(lines)
                .wrap(Wrap { trim: true })
                .block(b.padding(ratatui::widgets::Padding::horizontal(1))),
            err_r,
        );
    }
}

fn eta(secs: f64) -> String {
    let s = secs as u64;
    if s >= 3600 {
        format!("{}h {:02}m", s / 3600, (s % 3600) / 60)
    } else if s >= 60 {
        format!("{} min", s.div_ceil(60))
    } else {
        format!("{s} s")
    }
}

// ------------------------------------------------------------------ popups ---

/// A6: centred, square, accent border with the title in it, on `surface`.
fn popup(f: &mut Frame, screen: Rect, t: &Theme, title: &str, w: u16, h: u16) -> Rect {
    let w = w.min(screen.width.saturating_sub(2));
    let h = h.min(screen.height.saturating_sub(2));
    let r = Rect {
        x: screen.x + (screen.width - w) / 2,
        y: screen.y + (screen.height.saturating_sub(h)) / 2,
        width: w,
        height: h,
    };
    f.render_widget(Clear, r);
    let title = if t.is_bright {
        Span::styled(
            format!(" {title} "),
            Style::default()
                .fg(WHITE)
                .bg(t.accent)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(format!(" {title} "), bold(t.accent))
    };
    let b = Block::bordered()
        .border_type(if t.is_bright {
            BorderType::Thick
        } else {
            BorderType::Plain
        })
        .border_style(st(t.accent))
        .title(title)
        .style(Style::default().bg(t.surface).fg(t.fg));
    let inner = b.inner(r);
    f.render_widget(b, r);
    inner
}

fn draw_options(f: &mut Frame, screen: Rect, app: &mut App) {
    let t = app.t().clone();
    let opts = options();
    let rows = OPTION_GROUPS.len() + opts.len();
    let h = rows as u16 + 6;
    let inner = popup(f, screen, &t, "Options", 76, h);
    let mut y = inner.y;
    let mut idx = 0;
    for (group, items) in OPTION_GROUPS {
        if y >= inner.y + inner.height {
            break;
        }
        f.render_widget(
            Paragraph::new(Line::styled(format!(" {group}"), bold(t.accent))),
            Rect {
                y,
                height: 1,
                ..inner
            },
        );
        y += 1;
        for o in items.iter() {
            if y >= inner.y + inner.height.saturating_sub(3) {
                break;
            }
            let r = Rect {
                y,
                height: 1,
                ..inner
            };
            let sel = idx == app.opt_sel;
            let (label, value) = option_text(app, *o);
            let (fg, vfg, bg) = if sel {
                (WHITE, WHITE, t.accent)
            } else {
                (t.fg, t.dim, t.surface)
            };
            let vw = value.chars().count();
            let lw = (r.width as usize).saturating_sub(vw + 4);
            let line = Line::from(vec![
                Span::raw("  "),
                Span::styled(format!("{:<lw$}", truncate(&label, lw)), st(fg)),
                Span::styled(value, st(vfg)),
                Span::raw("  "),
            ]);
            let mut style = Style::default().bg(bg);
            if sel {
                style = style.add_modifier(Modifier::BOLD);
            }
            f.render_widget(Paragraph::new(line).style(style), r);
            app.clicks.push((r, Click::Row(idx)));
            y += 1;
            idx += 1;
        }
    }
    // Note for the selected row, then the hint line.
    let note_r = Rect {
        y: inner.y + inner.height.saturating_sub(3),
        height: 2,
        ..inner
    };
    let o = opts.get(app.opt_sel).copied();
    let note: Line = match o {
        Some(Opt::Theme) => {
            let mut spans = vec![Span::raw(" ")];
            for c in [t.accent, t.bright, t.bar, t.raised, t.bg] {
                spans.push(Span::styled("  ", Style::default().bg(c)));
            }
            let blurb = match app.choice.theme {
                Some(i) => format!("  {}: {}", THEMES[i].name, THEMES[i].blurb),
                None => "  System: follows the desktop's theme".into(),
            };
            spans.push(Span::styled(blurb, st(t.dim)));
            Line::from(spans)
        }
        Some(o) => Line::styled(format!(" {}", option_help(app, o)), st(t.dim)),
        None => Line::raw(""),
    };
    f.render_widget(
        Paragraph::new(vec![Line::raw(""), note]).wrap(Wrap { trim: false }),
        note_r,
    );
    let hints: &[(&str, &str)] = if app.editing.is_some() {
        &[("⏎", "save"), ("Esc", "cancel")]
    } else {
        &[
            ("↑↓", "select"),
            ("←→", "change"),
            ("⏎", "edit"),
            ("Esc", "close"),
        ]
    };
    f.render_widget(
        Paragraph::new(hint_line(&t, hints, 1)),
        Rect {
            y: inner.y + inner.height.saturating_sub(1),
            height: 1,
            ..inner
        },
    );
}

fn check(on: bool) -> String {
    if on {
        "[x] on".into()
    } else {
        "[ ] off".into()
    }
}

fn option_text(app: &App, o: Opt) -> (String, String) {
    let editing = app
        .editing
        .as_ref()
        .filter(|(w, _)| *w == o)
        .map(|(_, b)| b.clone());
    match o {
        Opt::Theme => ("Theme".into(), format!("◂ {} ▸", app.choice.name())),
        Opt::Bright => (
            "Bright details".into(),
            if app.choice.theme.is_none() {
                format!(
                    "{} (from desktop)",
                    if app.theme.is_bright { "on" } else { "off" }
                )
            } else {
                check(app.choice.bright)
            },
        ),
        Opt::Images => (
            "Model and software logos".into(),
            format!("◂ {} ▸", app.logos.describe(app.img_mode)),
        ),
        Opt::FetchLogos => (
            "Fetch model logos from Hugging Face".into(),
            check(app.cfg.fetch_logos),
        ),
        Opt::Remote => (
            "Remote pulling (Ollama / Hugging Face)".into(),
            check(app.cfg.remote_enabled),
        ),
        Opt::OllamaHost => (
            "Ollama host".into(),
            editing
                .map(|b| format!("{b}▏"))
                .unwrap_or_else(|| app.cfg.ollama_host.clone()),
        ),
        Opt::HfToken => (
            "Hugging Face token".into(),
            match (editing, app.cfg.hf_token()) {
                (Some(b), _) => format!("{}▏", "•".repeat(b.chars().count())),
                (None, Some((tok, _))) => {
                    let tail: String = tok
                        .chars()
                        .rev()
                        .take(3)
                        .collect::<Vec<_>>()
                        .into_iter()
                        .rev()
                        .collect();
                    format!("hf_{}{tail}", "•".repeat(10))
                }
                (None, None) => "not set".into(),
            },
        ),
        Opt::InstallPath => (
            "GGUF install path".into(),
            editing
                .map(|b| format!("{b}▏"))
                .unwrap_or_else(|| tilde(&app.cfg.gguf_install_path)),
        ),
        Opt::ResetPath => ("Reset install path to default".into(), "⏎".into()),
        Opt::Rescan => (
            "Rescan now".into(),
            if app.scanning {
                "scanning…".into()
            } else {
                format!("{} models  ⏎", app.models.len())
            },
        ),
    }
}

fn option_help(app: &App, o: Opt) -> String {
    match o {
        Opt::Theme => String::new(),
        Opt::Bright => "Badge titles, heavy focus borders and louder colours (F2)".into(),
        Opt::Images => match app.img_mode {
            crate::logos::Mode::Auto => {
                "Real images in Ghostty and kitty; half-block pixels in other truecolor terminals"
                    .into()
            }
            crate::logos::Mode::HalfBlocks => "Half-block pixels in every terminal".into(),
            crate::logos::Mode::Off => "Block-art drawings only, no pictures".into(),
        },
        Opt::FetchLogos => {
            if app.cfg.remote_enabled {
                "Downloads each organisation's picture from huggingface.co once, into ~/.cache/bot_killer"
                    .into()
            } else {
                "Needs remote pulling on; cached logos still show".into()
            }
        }
        Opt::Remote => "Adds Get models: browse and download from Hugging Face and Ollama".into(),
        Opt::OllamaHost => "The Ollama daemon used for pulls and deletes · ⏎ to edit".into(),
        Opt::HfToken => match app.cfg.hf_token() {
            Some((_, src)) => format!("Set, from {src} · needed for gated models · ⏎ to change"),
            None => "Needed for gated models · ⏎, paste, ⏎ (empty clears)".into(),
        },
        Opt::InstallPath => "Where downloaded GGUF files are saved · ⏎ to edit".into(),
        Opt::ResetPath => format!("Back to {}", tilde(&crate::config::default_install_path())),
        Opt::Rescan => "Look for newly installed models".into(),
    }
}

fn draw_help(f: &mut Frame, screen: Rect, app: &App) {
    let t = app.t().clone();
    let common: &[(&str, &str)] = &[
        ("F1", "this help"),
        ("Esc", "back, or close a popup"),
        ("q / Ctrl+Q", "quit"),
        ("o", "options"),
        ("d", "downloads"),
        ("←↑↓→ hjkl", "move"),
        ("Tab", "next area"),
        ("mouse", "click selects, double-click opens, wheel scrolls"),
    ];
    let screen_keys: &[(&str, &str)] = match app.base_screen() {
        Screen::Main | Screen::Options => &[
            ("Enter", "model details"),
            ("/", "search your models"),
            ("1-9", "filter tabs"),
            ("s", "sort: recent, name, size"),
            ("a", "get models (with remote pulling on)"),
            ("r", "rescan"),
        ],
        Screen::LocalDetail => &[
            ("←→", "previous / next model"),
            ("↑↓", "scroll the specs"),
            ("c", "copy the file path"),
            ("x", "delete the model (asks first)"),
        ],
        Screen::Browse => &[
            ("Enter", "files and details"),
            ("1 / 2", "Hugging Face / Ollama"),
            ("s g m", "sort, age, minimum downloads"),
            ("/", "search"),
            ("r", "refresh"),
        ],
        Screen::RemoteDetail => &[("↑↓", "choose a file or tag"), ("Enter", "download it")],
        Screen::Downloads => &[
            ("Enter", "retry a failed download (resumes)"),
            ("x", "cancel"),
            ("c", "clear finished"),
        ],
    };
    let h = (common.len() + screen_keys.len() + 5) as u16;
    let inner = popup(f, screen, &t, "Help", 64, h);
    let row = |k: &str, v: &str| {
        Line::from(vec![
            Span::styled(format!("  {k:<12}"), bold(key_color(&t))),
            Span::styled(v.to_string(), st(t.fg)),
        ])
    };
    let mut lines = vec![Line::styled(" THIS SCREEN", bold(t.accent))];
    lines.extend(screen_keys.iter().map(|(k, v)| row(k, v)));
    lines.push(Line::styled(" EVERYWHERE", bold(t.accent)));
    lines.extend(common.iter().map(|(k, v)| row(k, v)));
    f.render_widget(Paragraph::new(lines), inner);
    f.render_widget(
        Paragraph::new(hint_line(&t, &[("Esc", "close")], 1)),
        Rect {
            y: inner.y + inner.height.saturating_sub(1),
            height: 1,
            ..inner
        },
    );
}

fn draw_confirm(f: &mut Frame, screen: Rect, app: &App, c: &Confirm) {
    let t = app.t().clone();
    let Confirm::DeleteModel(i) = c;
    let Some(m) = app.models.get(*i) else { return };
    let how = if m.format == Format::Ollama {
        "Ollama removes it and any layers no other model uses.".to_string()
    } else {
        format!(
            "The file is removed from {}.",
            tilde(m.path.parent().unwrap_or(&m.path))
        )
    };
    let inner = popup(f, screen, &t, "Delete", 64, 9);
    let w = inner.width as usize;
    let lines = vec![
        Line::raw(""),
        Line::styled(
            format!(" Delete {}?", truncate(&m.name, w.saturating_sub(10))),
            bold(t.fg),
        ),
        Line::styled(format!(" {how}"), st(t.dim)),
        Line::raw(""),
        Line::from(vec![
            Span::raw(" "),
            Span::styled(
                " Delete ",
                Style::default()
                    .fg(WHITE)
                    .bg(t.bright)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("  "),
            Span::styled(" Cancel ", Style::default().fg(t.fg).bg(t.raised)),
        ]),
    ];
    f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
    f.render_widget(
        Paragraph::new(hint_line(&t, &[("⏎", "delete"), ("Esc", "cancel")], 1)),
        Rect {
            y: inner.y + inner.height.saturating_sub(1),
            height: 1,
            ..inner
        },
    );
}

/// Where a model lives, short: the Ollama or Hugging Face store rather than
/// the manifest or snapshot folder deep inside it.
fn location(p: &std::path::Path) -> String {
    let mut cur = p.parent().unwrap_or(p);
    for a in p.ancestors() {
        match a.file_name().and_then(|n| n.to_str()) {
            Some("manifests") | Some("hub") => {
                cur = a.parent().unwrap_or(a);
                if a.ends_with("hub") {
                    cur = a;
                }
                break;
            }
            _ => {}
        }
    }
    tilde(cur)
}

fn tilde(p: &std::path::Path) -> String {
    match dirs::home_dir().and_then(|h| p.strip_prefix(h).ok().map(|r| r.to_path_buf())) {
        Some(r) if r.as_os_str().is_empty() => "~".into(),
        Some(r) => format!("~/{}", r.display()),
        None => p.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    fn sample_app() -> App {
        let mut app = App::new(crate::logos::Logos::offline());
        app.models = vec![LocalModel {
            name: "Qwen2.5-7B-Instruct-Q4_K_M".into(),
            format: Format::Gguf,
            software: Software::BotKiller,
            path: "/tmp/models/bartowski__Qwen2.5-7B-Instruct-GGUF/q.gguf".into(),
            weights: None,
            size: 4_700_000_000,
            modified: None,
            extra: vec![("Parameters".into(), "7.6B".into())],
        }];
        let (id, _) = app.dl.add(
            "bartowski/Qwen2.5-7B-Instruct-GGUF / q.gguf".into(),
            "Hugging Face",
            None,
        );
        let _ = id;
        app.dl.add("deepseek-r1:14b".into(), "Ollama", None);
        app
    }

    /// Every screen and popup draws at sizes from roomy down to tiny without panicking.
    #[test]
    fn every_screen_draws_at_any_size() {
        let mut app = sample_app();
        let screens = [
            Screen::Main,
            Screen::LocalDetail,
            Screen::Browse,
            Screen::Downloads,
            Screen::Options,
        ];
        for (w, h) in [(150, 44), (80, 24), (40, 12), (20, 6), (1, 1)] {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            for s in screens {
                app.stack = vec![Screen::Main, s];
                for (help, confirm) in [
                    (false, None),
                    (true, None),
                    (false, Some(Confirm::DeleteModel(0))),
                ] {
                    app.help = help;
                    app.confirm = confirm;
                    term.draw(|f| draw(f, &mut app)).unwrap();
                }
            }
        }
        app.help = false;
        app.confirm = None;
        // Leave a picture of the downloads screen for a person to look at.
        if let Ok(path) = std::env::var("BK_DUMP") {
            app.stack = vec![Screen::Main, Screen::Downloads];
            let mut term = Terminal::new(TestBackend::new(150, 30)).unwrap();
            term.draw(|f| draw(f, &mut app)).unwrap();
            let buf = term.backend().buffer().clone();
            let mut out = String::new();
            for y in 0..buf.area.height {
                for x in 0..buf.area.width {
                    let c = &buf[(x, y)];
                    let rgb = |col: Color| match col {
                        Color::Rgb(r, g, b) => format!("{r};{g};{b}"),
                        _ => "0;0;0".into(),
                    };
                    let b = if c.modifier.contains(Modifier::BOLD) {
                        "1;"
                    } else {
                        "22;"
                    };
                    out.push_str(&format!(
                        "\x1b[{b}38;2;{}m\x1b[48;2;{}m{}",
                        rgb(c.fg),
                        rgb(c.bg),
                        c.symbol()
                    ));
                }
                out.push_str("\x1b[0m\n");
            }
            std::fs::write(path, out).unwrap();
        }
    }
}
