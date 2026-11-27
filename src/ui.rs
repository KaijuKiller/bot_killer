// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 kaiju_killer
use crate::app::*;
use crate::downloads::Status;
use crate::model::{
    Format, Software, family_blurb, human_age_secs, human_count, human_size, truncate,
};
use crate::remote::Repo;
use crate::theme::{THEMES, Theme};
use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Gauge, Padding, Paragraph, Wrap};

const CARD_W: u16 = 36;
const CARD_H: u16 = 5;
const INK: Color = Color::Rgb(0, 0, 0); // badge text: exact black, immune to terminal palette themes

/// Black text on light badges, white on dark ones (perceived luminance).
fn ink_on(bg: Color) -> Color {
    match bg {
        Color::Rgb(r, g, b) if (299 * r as u32 + 587 * g as u32 + 114 * b as u32) / 1000 < 110 => {
            Color::Rgb(255, 255, 255)
        }
        _ => INK,
    }
}
const GREY: Color = Color::Rgb(105, 105, 105);
const GREY_HI: Color = Color::Rgb(160, 160, 160);

pub fn draw(f: &mut Frame, app: &mut App) {
    app.clicks.clear();
    let t = app.t();
    f.render_widget(
        Block::default().style(Style::default().bg(t.bg).fg(t.fg)),
        f.area(),
    );
    let [body, footer] =
        Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(f.area());
    match app.screen() {
        Screen::Main => draw_main(f, body, app),
        Screen::LocalDetail => draw_local_detail(f, body, app),
        Screen::Browse => draw_browse(f, body, app),
        Screen::RemoteDetail => draw_remote_detail(f, body, app),
        Screen::Downloads => draw_downloads(f, body, app),
        Screen::Options => draw_options(f, body, app),
    }
    draw_footer(f, footer, app);
}

fn st(fg: Color) -> Style {
    Style::default().fg(fg)
}

// ------------------------------------------------------------------ chrome ---

fn draw_header(f: &mut Frame, area: Rect, app: &mut App, crumb: &str) {
    let t = app.t();
    let title = Line::from(vec![
        Span::styled(" ▄██▄ ", st(t.accent)),
        Span::styled("bot_killer", st(t.accent).add_modifier(Modifier::BOLD)),
        Span::styled(format!("  {crumb}"), st(t.muted)),
    ]);
    let skull2 = Line::from(vec![
        Span::styled(" █▀██▀█", st(t.accent)),
        Span::styled("  local LLM browser", st(t.muted)),
    ]);
    f.render_widget(
        Paragraph::new(vec![title, skull2]),
        Rect {
            y: area.y,
            height: 2,
            ..area
        },
    );

    // Downloads + Options buttons, top right.
    let active = app.dl.active_count();
    let items = [
        (
            Button::Downloads,
            if active > 0 {
                format!("⇣ Downloads ({active})")
            } else {
                "⇣ Downloads".to_string()
            },
        ),
        (Button::Options, "≡ Options".to_string()),
    ];
    let mut x = area.x + area.width;
    for (b, label) in items.iter().rev() {
        let w = label.chars().count() as u16 + 4;
        if x < area.x + w {
            break;
        }
        x -= w;
        let r = Rect {
            x,
            y: area.y,
            width: w,
            height: 3,
        };
        let focused = app.screen() == Screen::Main && app.focus == Focus::Button(*b)
            || matches!(
                (app.screen(), b),
                (Screen::Downloads, Button::Downloads) | (Screen::Options, Button::Options)
            );
        button(f, r, label, focused, t);
        app.clicks.push((r, Click::Button(*b)));
        x -= 1;
    }
}

fn button(f: &mut Frame, r: Rect, label: &str, focused: bool, t: &Theme) {
    let (border, bg, bt) = if focused {
        (t.accent, t.sel_bg, BorderType::Thick)
    } else {
        (t.border, t.bg, BorderType::Rounded)
    };
    f.render_widget(
        Paragraph::new(label)
            .alignment(Alignment::Center)
            .style(
                Style::default()
                    .fg(if focused { t.fg } else { t.muted })
                    .bg(bg),
            )
            .block(Block::bordered().border_type(bt).border_style(st(border))),
        r,
    );
}

/// Grey button with a download arrow inside.
fn add_button(f: &mut Frame, r: Rect, focused: bool, t: &Theme) {
    let bg = if focused { GREY_HI } else { GREY };
    let s = Style::default()
        .fg(Color::White)
        .bg(bg)
        .add_modifier(Modifier::BOLD);
    let lines = vec![
        Line::styled("   ┃   ", s),
        Line::styled("  ╲┃╱  ", s),
        Line::styled("  ▀▀▀  ", s),
    ];
    f.render_widget(Paragraph::new(lines).style(Style::default().bg(bg)), r);
    if focused {
        // little accent marker under/left of the button so focus is obvious in every theme
        let m = Rect {
            x: r.x.saturating_sub(2),
            y: r.y + 1,
            width: 2,
            height: 1,
        };
        f.render_widget(Paragraph::new("▶").style(st(t.accent)), m);
    }
}

fn draw_footer(f: &mut Frame, area: Rect, app: &App) {
    let t = app.t();
    let hints = match app.screen() {
        _ if app.editing.is_some() => "type a value · Enter save · Esc cancel",
        _ if app.editing_query => "type to search · Enter apply · Esc cancel",
        Screen::Main if app.cfg.remote_enabled => {
            "←↑↓→ move · Enter open · a add · d downloads · o options · r rescan · q quit"
        }
        Screen::Main => "←↑↓→ move · Enter open · d downloads · o options · r rescan · q quit",
        Screen::LocalDetail => "↑↓ scroll · Esc back",
        Screen::Browse => {
            "Enter open · ↑ nav menu · p repo · s sort · g age · m min downloads · / search · r refresh · Esc back"
        }
        Screen::RemoteDetail => "↑↓ choose file · Enter download · d downloads · Esc back",
        Screen::Downloads => "↑↓ select · x cancel · c clear finished · Esc back",
        Screen::Options => "↑↓ select · Enter/←→ change · Esc back",
    };
    f.render_widget(
        Paragraph::new(Line::styled(format!(" {hints}"), st(t.muted))),
        area,
    );
    if let Some((msg, _)) = &app.toast {
        let w = (msg.chars().count() as u16 + 2).min(area.width);
        let r = Rect {
            x: area.x + area.width - w,
            width: w,
            ..area
        };
        f.render_widget(Clear, r);
        f.render_widget(
            Paragraph::new(format!(" {msg} ")).style(Style::default().fg(t.bg).bg(t.accent)),
            r,
        );
    }
}

// -------------------------------------------------------------------- grid ---

struct Card {
    logo: [&'static str; 3],
    logo_color: Color,
    title: String,
    badge: (&'static str, Color),
    line2: String,
    line3: String,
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
    let cols = (area.width / CARD_W).max(1) as usize;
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
    let card_w = area.width / cols as u16;
    let t = app.t();
    for vr in 0..rows {
        for c in 0..cols {
            let i = (*scroll + vr) * cols + c;
            if i >= n {
                break;
            }
            let r = Rect {
                x: area.x + c as u16 * card_w,
                y: area.y + vr as u16 * CARD_H,
                width: card_w,
                height: CARD_H,
            };
            render_card(f, r, &card(app, i), focused && i == sel, i == sel, t);
            app.clicks.push((r, Click::Card(i)));
        }
    }
    let total_rows = n.div_ceil(cols);
    if total_rows > rows {
        let s = format!(
            " {}–{} of {} ",
            *scroll + 1,
            (*scroll + rows).min(total_rows),
            total_rows
        );
        let w = s.len() as u16;
        let r = Rect {
            x: area.x + area.width.saturating_sub(w + 1),
            y: area.y + area.height.saturating_sub(1),
            width: w,
            height: 1,
        };
        f.render_widget(Paragraph::new(Line::styled(s + "rows", st(t.muted))), r);
    }
}

fn render_card(f: &mut Frame, r: Rect, c: &Card, focused: bool, selected: bool, t: &Theme) {
    let (border, bt, bg) = if focused {
        (t.accent, BorderType::Thick, t.sel_bg)
    } else if selected {
        (t.accent_dim, BorderType::Rounded, t.card_bg)
    } else {
        (t.border, BorderType::Rounded, t.card_bg)
    };
    let block = Block::bordered()
        .border_type(bt)
        .border_style(st(border))
        .style(Style::default().bg(bg));
    let inner = block.inner(r);
    f.render_widget(block, r);
    let [logo_r, _, text_r] = Layout::horizontal([
        Constraint::Length(6),
        Constraint::Length(2),
        Constraint::Min(0),
    ])
    .areas(inner);
    f.render_widget(
        Paragraph::new(
            c.logo
                .iter()
                .map(|l| Line::styled(*l, st(c.logo_color)))
                .collect::<Vec<_>>(),
        ),
        logo_r,
    );
    let w = text_r.width as usize;
    let badge = format!(" {} ", c.badge.0);
    let l2w = w.saturating_sub(badge.len() + 1);
    let lines = vec![
        Line::styled(truncate(&c.title, w), st(t.fg).add_modifier(Modifier::BOLD)),
        Line::from(vec![
            Span::styled(
                badge,
                Style::default()
                    .fg(INK)
                    .bg(c.badge.1)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" "),
            Span::styled(truncate(&c.line2, l2w), st(t.fg)),
        ]),
        Line::styled(truncate(&c.line3, w), st(t.muted)),
    ];
    f.render_widget(Paragraph::new(lines), text_r);
}

fn empty_msg(f: &mut Frame, area: Rect, t: &Theme, lines: Vec<String>) {
    let ls: Vec<Line> = lines
        .into_iter()
        .enumerate()
        .map(|(i, s)| {
            Line::styled(
                s,
                if i == 0 {
                    st(t.fg).add_modifier(Modifier::BOLD)
                } else {
                    st(t.muted)
                },
            )
        })
        .collect();
    let h = ls.len() as u16;
    let r = Rect {
        y: area.y + area.height.saturating_sub(h) / 2,
        height: h.min(area.height),
        ..area
    };
    f.render_widget(Paragraph::new(ls).alignment(Alignment::Center), r);
}

// -------------------------------------------------------------------- main ---

fn draw_main(f: &mut Frame, area: Rect, app: &mut App) {
    let [head, tool, grid] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Length(3),
        Constraint::Min(0),
    ])
    .areas(area);
    draw_header(f, head, app, "› installed models");
    let t = app.t();

    let count = if app.scanning {
        "scanning…".to_string()
    } else {
        format!("{} models found", app.models.len())
    };
    let mut fmt_counts: Vec<(Format, usize)> = vec![];
    for m in &app.models {
        match fmt_counts.iter_mut().find(|(f, _)| *f == m.format) {
            Some(e) => e.1 += 1,
            None => fmt_counts.push((m.format, 1)),
        }
    }
    let mut l2: Vec<Span> = vec![Span::raw(" ")];
    for (fm, c) in fmt_counts {
        l2.push(Span::styled(
            format!(" {} ", fm.label()),
            Style::default().fg(INK).bg(fm.color()),
        ));
        l2.push(Span::styled(format!(" {c}  "), st(t.muted)));
    }
    let lines = vec![
        Line::from(vec![
            Span::styled(
                " INSTALLED ",
                Style::default()
                    .fg(t.bg)
                    .bg(t.accent)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!("  {count}"), st(t.fg)),
        ]),
        Line::from(l2),
    ];
    f.render_widget(
        Paragraph::new(lines),
        Rect {
            y: tool.y + 1,
            height: 2,
            ..tool
        },
    );

    if app.cfg.remote_enabled {
        let r = Rect {
            x: tool.x + tool.width.saturating_sub(7),
            y: tool.y,
            width: 7.min(tool.width),
            height: 3,
        };
        add_button(f, r, app.focus == Focus::Button(Button::Add), t);
        let lbl = "get models";
        let lr = Rect {
            x: r.x.saturating_sub(lbl.len() as u16 + 3),
            y: tool.y + 1,
            width: lbl.len() as u16,
            height: 1,
        };
        f.render_widget(Paragraph::new(Line::styled(lbl, st(t.muted))), lr);
        app.clicks.push((r, Click::Button(Button::Add)));
    }

    let grid = Rect {
        y: grid.y + 1,
        height: grid.height.saturating_sub(1),
        ..grid
    };
    if app.models.is_empty() {
        let mut msg = vec![
            if app.scanning { "Scanning for models…".into() } else { "No local models found".into() },
            "Searched Ollama, LM Studio, Hugging Face cache, GPT4All, Jan, llama.cpp, ~/models, Downloads".into(),
            format!("and the install folder {}", app.cfg.gguf_install_path.display()),
        ];
        if !app.cfg.remote_enabled {
            msg.push("Enable remote pulling in Options (o) to download models.".into());
        }
        return empty_msg(f, grid, t, msg);
    }
    let (n, sel, mut scroll, focused) = (
        app.models.len(),
        app.sel,
        app.scroll,
        app.focus == Focus::Grid,
    );
    draw_grid(f, grid, app, n, sel, &mut scroll, focused, |app, i| {
        let m = &app.models[i];
        let quant = m
            .extra
            .iter()
            .find(|(k, _)| k == "Quantization" || k == "Parameters")
            .map(|(_, v)| v.clone())
            .or_else(|| quant_from_name(&m.name));
        Card {
            logo: m.software.logo(),
            logo_color: m.software.color(),
            title: m.name.clone(),
            badge: (m.format.label(), m.format.color()),
            line2: human_size(m.size),
            line3: match quant {
                Some(q) => format!("{} · {q}", m.software.name()),
                None => m.software.name().into(),
            },
        }
    });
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

// ------------------------------------------------------------ local detail ---

fn hero(
    f: &mut Frame,
    area: Rect,
    t: &Theme,
    sw: Software,
    title: &str,
    badges: Vec<(String, Color)>,
    sub: String,
) {
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(st(t.border))
        .style(Style::default().bg(t.card_bg));
    let inner = block.inner(area);
    f.render_widget(block, area);
    let [lr, _, tr] = Layout::horizontal([
        Constraint::Length(7),
        Constraint::Length(2),
        Constraint::Min(0),
    ])
    .areas(inner);
    f.render_widget(
        Paragraph::new(
            sw.logo()
                .iter()
                .map(|l| Line::styled(format!(" {l}"), st(sw.color())))
                .collect::<Vec<_>>(),
        ),
        lr,
    );
    let mut bl = vec![];
    for (b, c) in badges {
        bl.push(Span::styled(
            format!(" {b} "),
            Style::default()
                .fg(ink_on(c))
                .bg(c)
                .add_modifier(Modifier::BOLD),
        ));
        bl.push(Span::raw(" "));
    }
    f.render_widget(
        Paragraph::new(vec![
            Line::styled(title.to_string(), st(t.accent).add_modifier(Modifier::BOLD)),
            Line::from(bl),
            Line::styled(sub, st(t.muted)),
        ]),
        tr,
    );
}

fn kv_lines<'a>(t: &Theme, kv: &[(String, String)], key_w: usize) -> Vec<Line<'a>> {
    kv.iter()
        .map(|(k, v)| {
            Line::from(vec![
                Span::styled(format!("{:<key_w$}", k), st(t.muted)),
                Span::styled(v.clone(), st(t.fg)),
            ])
        })
        .collect()
}

fn section(t: &Theme, title: &str) -> Block<'static> {
    let b = section_raw(t, title);
    b.padding(Padding::horizontal(1))
}

fn section_raw(t: &Theme, title: &str) -> Block<'static> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(st(t.border))
        .title(Span::styled(
            format!(" {title} "),
            st(t.accent).add_modifier(Modifier::BOLD),
        ))
}

fn fmt_params(n: u64) -> String {
    if n >= 1_000_000_000 {
        format!("{:.2}B", n as f64 / 1e9)
    } else {
        format!("{:.0}M", n as f64 / 1e6)
    }
}

fn draw_local_detail(f: &mut Frame, area: Rect, app: &mut App) {
    let [head, hr, body] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Length(5),
        Constraint::Min(0),
    ])
    .areas(area);
    draw_header(f, head, app, "› model details");
    let idx = app.sel;
    let info = app.local_info(idx).cloned();
    let t = app.t();
    let Some(m) = app.models.get(idx).cloned() else {
        return;
    };

    let mut specs: Vec<(String, String)> = vec![];
    let mut arch = None;
    let mut desc_from_file = None;
    let (mut params, mut quant, mut ctx) = (None, None, None);
    match &info {
        Some(Ok(i)) => {
            arch = i.arch().map(String::from);
            desc_from_file = i.get("general.description").map(String::from);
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
            add("Model name", i.get("general.name"));
            add("Architecture", i.arch());
            add("Parameters", params.as_deref());
            add("Size label", i.get("general.size_label"));
            add("Quantization", quant.as_deref());
            add("Context length", ctx.as_deref());
            add("Embedding length", i.arch_get("embedding_length"));
            add("Layers", i.arch_get("block_count"));
            add("Attention heads", i.arch_get("attention.head_count"));
            add("KV heads", i.arch_get("attention.head_count_kv"));
            add("Feed-forward", i.arch_get("feed_forward_length"));
            add("Experts", i.arch_get("expert_count"));
            add("Experts used", i.arch_get("expert_used_count"));
            add("RoPE base", i.arch_get("rope.freq_base"));
            add("Tokenizer", i.get("tokenizer.ggml.model"));
            add(
                "Vocabulary",
                i.get("tokenizer.ggml.tokens")
                    .map(|s| s.trim_matches(|c| c == '[' || c == ']')),
            );
            add(
                "Chat template",
                i.get("tokenizer.chat_template").map(|_| "embedded"),
            );
            add(
                "Author",
                i.get("general.author").or(i.get("general.organization")),
            );
            add("License", i.get("general.license"));
            add(
                "Base model",
                i.get("general.base_model.0.name")
                    .or(i.get("general.basename")),
            );
            specs.push(("Tensors".into(), i.tensor_count.to_string()));
            specs.push(("GGUF version".into(), i.version.to_string()));
        }
        Some(Err(e)) => specs.push(("Header".into(), format!("unreadable: {e}"))),
        None if m.format == Format::Ggml => specs.push((
            "Header".into(),
            "legacy GGML (pre-GGUF); convert with llama.cpp to use with current runtimes".into(),
        )),
        None => {}
    }
    for (k, v) in &m.extra {
        if !specs.iter().any(|(sk, _)| sk == k) {
            specs.push((k.clone(), v.clone()));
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

    let mut badges = vec![
        (m.format.label().to_string(), m.format.color()),
        (human_size(m.size), t.accent_dim),
    ];
    if let Some(p) = &params {
        badges.push((p.clone(), Color::Rgb(200, 200, 200)));
    }
    if let Some(q) = &quant {
        badges.push((q.clone(), Color::Rgb(160, 160, 160)));
    }
    hero(
        f,
        hr,
        t,
        m.software,
        &m.name,
        badges,
        format!("via {}", m.software.name()),
    );

    // description
    let mut desc = String::new();
    let a = arch.clone().unwrap_or_else(|| "transformer".into());
    desc.push_str(&format!(
        "{} is a {}{} model",
        m.name,
        params
            .as_ref()
            .map(|p| format!("{p}-parameter "))
            .unwrap_or_default(),
        a
    ));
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

    let [left, right] =
        Layout::horizontal([Constraint::Percentage(52), Constraint::Percentage(48)]).areas(body);
    let [dr, fr] = Layout::vertical([Constraint::Min(6), Constraint::Length(10)]).areas(left);
    let mut dl = vec![Line::styled(desc, st(t.fg)), Line::raw("")];
    if let Some(b) = blurb {
        dl.push(Line::styled(b, st(t.muted)));
    }
    f.render_widget(
        Paragraph::new(dl)
            .wrap(Wrap { trim: true })
            .block(section(t, "Description")),
        dr,
    );

    let modified = m
        .modified
        .and_then(|t| t.elapsed().ok())
        .map(|d| human_age_secs(d.as_secs() as i64))
        .unwrap_or("—".into());
    let file = vec![
        ("Software".to_string(), m.software.name().to_string()),
        ("Format".into(), m.format.label().into()),
        ("Size on disk".into(), human_size(m.size)),
        ("Modified".into(), modified),
        ("Path".into(), tilde(&m.path)),
    ];
    f.render_widget(
        Paragraph::new(kv_lines(t, &file, 14))
            .wrap(Wrap { trim: false })
            .block(section(t, "File")),
        fr,
    );

    if specs.is_empty() {
        specs.push(("Specs".into(), "not available for this format".into()));
    }
    let max = specs
        .len()
        .saturating_sub(right.height.saturating_sub(2) as usize) as u16;
    app.detail_scroll = app.detail_scroll.min(max);
    f.render_widget(
        Paragraph::new(kv_lines(t, &specs, 18))
            .wrap(Wrap { trim: false })
            .scroll((app.detail_scroll, 0))
            .block(section(t, "Specs")),
        right,
    );
}

// ------------------------------------------------------------------ browse ---

fn draw_browse(f: &mut Frame, area: Rect, app: &mut App) {
    let [head, nav, status, grid] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Length(3),
        Constraint::Length(1),
        Constraint::Min(0),
    ])
    .areas(area);
    draw_header(f, head, app, "› get models");
    let t = app.t();

    let sorts = app.repo.sorts();
    let q = if app.editing_query {
        format!("{}▏", app.query)
    } else if app.query.is_empty() {
        "search…".into()
    } else {
        app.query.clone()
    };
    let items = [
        ("Repository", app.repo.name().to_string()),
        ("Sort", sorts[app.sort.min(sorts.len() - 1)].0.to_string()),
        ("Age", AGE_FILTERS[app.age].0.to_string()),
        ("Min downloads", DL_FILTERS[app.min_dl].0.to_string()),
        ("Search", q),
    ];
    let widths: Vec<Constraint> = items
        .iter()
        .enumerate()
        .map(|(i, (k, v))| {
            if i == 4 {
                Constraint::Min(16)
            } else {
                Constraint::Length((k.len() + v.chars().count() + 8) as u16)
            }
        })
        .collect();
    let rects = Layout::horizontal(widths).spacing(1).split(nav);
    for (i, ((k, v), r)) in items.iter().zip(rects.iter()).enumerate() {
        let focused = app.bfocus == Focus::Nav(i);
        let (b, bt) = if focused {
            (t.accent, BorderType::Thick)
        } else {
            (t.border, BorderType::Rounded)
        };
        let arrows = if i < 4 { ("‹ ", " ›") } else { ("", "") };
        let line = Line::from(vec![
            Span::styled(format!("{k}: "), st(t.muted)),
            Span::styled(arrows.0, st(t.accent_dim)),
            Span::styled(
                v.clone(),
                st(if focused { t.accent } else { t.fg }).add_modifier(Modifier::BOLD),
            ),
            Span::styled(arrows.1, st(t.accent_dim)),
        ]);
        f.render_widget(
            Paragraph::new(line)
                .block(Block::bordered().border_type(bt).border_style(st(b)))
                .style(Style::default().bg(if focused { t.sel_bg } else { t.bg })),
            *r,
        );
        app.clicks.push((*r, Click::Nav(i)));
    }

    let vis = app.visible_remote();
    let stat = if app.remote_loading {
        format!(" Loading from {}…", app.repo.name())
    } else {
        format!(
            " {} of {} models{}",
            vis.len(),
            app.remote.len(),
            app.remote_status
                .as_ref()
                .map(|s| format!(" · {s}"))
                .unwrap_or_default()
        )
    };
    let stat_color = if app
        .remote_status
        .as_ref()
        .is_some_and(|s| s.starts_with("Error"))
    {
        t.err
    } else {
        t.muted
    };
    f.render_widget(Paragraph::new(Line::styled(stat, st(stat_color))), status);
    let grid = Rect {
        y: grid.y + 1,
        height: grid.height.saturating_sub(1),
        ..grid
    };

    if vis.is_empty() {
        if !app.remote_loading {
            empty_msg(
                f,
                grid,
                t,
                vec![
                    "Nothing to show".into(),
                    "Try another repository, sort or a looser filter.".into(),
                ],
            );
        }
        return;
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
            let (sw, badge) = match m.repo {
                Repo::HuggingFace => (
                    Software::HuggingFace,
                    (Format::Gguf.label(), Format::Gguf.color()),
                ),
                Repo::Ollama => (
                    Software::Ollama,
                    (Format::Ollama.label(), Format::Ollama.color()),
                ),
            };
            let mut l2 = vec![];
            if let Some(d) = m.downloads {
                l2.push(format!("⇣ {}", human_count(d)));
            }
            if let Some(l) = m.likes {
                l2.push(format!("♥ {}", human_count(l)));
            }
            if let Some(a) = m.age_secs {
                l2.push(human_age_secs(a));
            }
            if l2.is_empty() && m.custom {
                l2.push("custom pull".into());
            }
            if l2.is_empty() {
                l2.push(
                    m.tags
                        .iter()
                        .take(5)
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(" · "),
                );
            }
            // Ollama cards show their one-line summary; HF cards show tags when they have any.
            let l3 = if (m.repo == Repo::Ollama && !m.summary.is_empty()) || m.tags.is_empty() {
                m.summary.clone()
            } else {
                m.tags.join(" · ")
            };
            Card {
                logo: sw.logo(),
                logo_color: sw.color(),
                title: m.id.clone(),
                badge,
                line2: l2.join("  "),
                line3: l3,
            }
        },
    );
    app.rscroll = scroll;
}

fn draw_remote_detail(f: &mut Frame, area: Rect, app: &mut App) {
    let [head, hr, body] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Length(5),
        Constraint::Min(0),
    ])
    .areas(area);
    draw_header(f, head, app, "› get models › details");
    let t = app.t();
    let Some(stt) = &app.rdetail else { return };
    let m = &stt.model;
    let (sw, fmt) = match m.repo {
        Repo::HuggingFace => (Software::HuggingFace, Format::Gguf),
        Repo::Ollama => (Software::Ollama, Format::Ollama),
    };
    let mut badges = vec![(fmt.label().to_string(), fmt.color())];
    if let Some(d) = m.downloads {
        badges.push((format!("⇣ {}", human_count(d)), t.accent_dim));
    }
    if let Some(a) = m.age_secs {
        badges.push((human_age_secs(a), Color::Rgb(160, 160, 160)));
    }
    hero(
        f,
        hr,
        t,
        sw,
        &m.id,
        badges,
        format!("from {}", m.repo.name()),
    );

    let [left, right] =
        Layout::horizontal([Constraint::Percentage(52), Constraint::Percentage(48)]).areas(body);
    let d = match &stt.detail {
        None => return empty_msg(f, body, t, vec!["Loading details…".into()]),
        Some(Err(e)) => {
            return empty_msg(f, body, t, vec!["Could not load details".into(), e.clone()]);
        }
        Some(Ok(d)) => d.clone(),
    };
    let sel = stt.sel;
    let repo = m.repo;
    let [dr, sr] =
        Layout::vertical([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(left);
    f.render_widget(
        Paragraph::new(d.description.clone())
            .wrap(Wrap { trim: true })
            .style(st(t.fg))
            .block(section(t, "Description")),
        dr,
    );
    f.render_widget(
        Paragraph::new(kv_lines(t, &d.specs, 17))
            .wrap(Wrap { trim: false })
            .block(section(t, "Specs")),
        sr,
    );

    let title = if repo == Repo::HuggingFace {
        "GGUF files · Enter to download"
    } else {
        "Tags · Enter to pull"
    };
    let block = section(t, title);
    let inner = block.inner(right);
    f.render_widget(block, right);
    let target = match repo {
        Repo::HuggingFace => format!("→ {}", app.cfg.gguf_install_path.display()),
        Repo::Ollama => format!("→ ollama @ {}", app.cfg.ollama_host),
    };
    f.render_widget(
        Paragraph::new(Line::styled(
            truncate(&target, inner.width as usize),
            st(t.muted),
        )),
        Rect { height: 1, ..inner },
    );
    if d.gated {
        let msg = if app.cfg.hf_token().is_some() {
            "Gated: accept its license on huggingface.co first"
        } else {
            "Gated: needs accepted license + token (Options)"
        };
        f.render_widget(
            Paragraph::new(Line::styled(
                truncate(msg, inner.width as usize),
                st(t.warn),
            )),
            Rect {
                y: inner.y + 1,
                height: 1,
                ..inner
            },
        );
    }
    let list = Rect {
        y: inner.y + 2,
        height: inner.height.saturating_sub(2),
        ..inner
    };
    if d.choices.is_empty() {
        f.render_widget(
            Paragraph::new(Line::styled(
                "No GGUF files in this repository.",
                st(t.muted),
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
        let w = (r.width as usize).saturating_sub(sz.len() + 4);
        let line = Line::from(vec![
            Span::styled(if selected { "▶ " } else { "  " }, st(t.accent)),
            Span::styled(
                format!("{:<w$}", truncate(name, w)),
                st(if selected { t.fg } else { t.muted }),
            ),
            Span::styled(format!(" {sz}"), st(t.muted)),
        ]);
        f.render_widget(
            Paragraph::new(line).style(Style::default().bg(if selected { t.sel_bg } else { t.bg })),
            r,
        );
        app.clicks.push((r, Click::Row(i)));
    }
}

// --------------------------------------------------------------- downloads ---

fn draw_downloads(f: &mut Frame, area: Rect, app: &mut App) {
    let [head, body] = Layout::vertical([Constraint::Length(3), Constraint::Min(0)]).areas(area);
    draw_header(f, head, app, "› downloads & installs");
    let t = app.t();
    let jobs = app.dl.snapshot();
    let body = Rect {
        y: body.y + 1,
        height: body.height.saturating_sub(1),
        ..body
    };
    if jobs.is_empty() {
        let mut v = vec!["No downloads yet".to_string()];
        v.push(if app.cfg.remote_enabled {
            "Press a to browse Hugging Face and Ollama models.".into()
        } else {
            "Enable remote pulling in Options to download models.".into()
        });
        return empty_msg(f, body, t, v);
    }
    app.dl_sel = app.dl_sel.min(jobs.len() - 1);
    // Full error for the selected failed download, wrapped, at the bottom.
    let body = if let Some(Status::Failed(e)) = jobs.get(app.dl_sel).map(|j| &j.status) {
        let h = 6.min(body.height / 2);
        let r = Rect {
            y: body.y + body.height - h,
            height: h,
            ..body
        };
        f.render_widget(
            Paragraph::new(e.clone())
                .wrap(Wrap { trim: true })
                .style(st(t.err))
                .block(section(t, "Error")),
            r,
        );
        Rect {
            height: body.height - h,
            ..body
        }
    } else {
        body
    };
    let per = 4u16;
    let fit = (body.height / per).max(1) as usize;
    let start = app.dl_sel.saturating_sub(fit - 1);
    for (row, (i, j)) in jobs.iter().enumerate().skip(start).take(fit).enumerate() {
        let r = Rect {
            y: body.y + row as u16 * per,
            height: per,
            ..body
        };
        let selected = i == app.dl_sel;
        let (sc, stxt) = match &j.status {
            Status::Starting => (t.warn, "starting".to_string()),
            Status::Downloading => (t.accent, j.phase.clone()),
            Status::Done => (t.ok, "installed ✓".into()),
            Status::Failed(e) => (t.err, format!("failed: {e}")),
            Status::Cancelled => (t.muted, "cancelled".into()),
        };
        let block = Block::bordered()
            .border_type(if selected {
                BorderType::Thick
            } else {
                BorderType::Rounded
            })
            .border_style(st(if selected { t.accent } else { t.border }))
            .title(Line::from(vec![
                Span::styled(
                    format!(" {} ", j.source),
                    Style::default().fg(INK).bg(if j.source == "Ollama" {
                        Format::Ollama.color()
                    } else {
                        Format::Gguf.color()
                    }),
                ),
                Span::styled(
                    format!(" {} ", j.label),
                    st(t.fg).add_modifier(Modifier::BOLD),
                ),
            ]));
        let inner = block.inner(r);
        f.render_widget(block, r);
        let size = if j.total > 0 {
            format!("{} / {}", human_size(j.done), human_size(j.total))
        } else if j.done > 0 {
            human_size(j.done)
        } else {
            String::new()
        };
        let speed = if j.speed > 0.0 {
            format!("  {}/s", human_size(j.speed as u64))
        } else {
            String::new()
        };
        let eta = if j.speed > 0.0 && j.total > j.done {
            format!("  ETA {}", eta((j.total - j.done) as f64 / j.speed))
        } else {
            String::new()
        };
        let dest = j
            .dest
            .as_ref()
            .map(|d| format!("  → {}", d.display()))
            .unwrap_or_default();
        f.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    truncate(&stxt, (inner.width as usize).saturating_sub(36).max(24)),
                    st(sc),
                ),
                Span::styled(format!("  {size}{speed}{eta}"), st(t.fg)),
                Span::styled(dest, st(t.muted)),
            ])),
            Rect { height: 1, ..inner },
        );
        let gauge = Gauge::default()
            .gauge_style(Style::default().fg(sc).bg(t.card_bg))
            .ratio(if j.status == Status::Done {
                1.0
            } else {
                j.ratio()
            })
            .label(Span::styled(format!("{:.0}%", j.ratio() * 100.0), st(t.fg)));
        f.render_widget(
            gauge,
            Rect {
                y: inner.y + 1,
                height: 1,
                ..inner
            },
        );
        app.clicks.push((r, Click::Row(i)));
    }
}

fn eta(secs: f64) -> String {
    let s = secs as u64;
    if s >= 3600 {
        format!("{}h{:02}m", s / 3600, (s % 3600) / 60)
    } else {
        format!("{}m{:02}s", s / 60, s % 60)
    }
}

// ----------------------------------------------------------------- options ---

fn draw_options(f: &mut Frame, area: Rect, app: &mut App) {
    let [head, body] = Layout::vertical([Constraint::Length(3), Constraint::Min(0)]).areas(area);
    draw_header(f, head, app, "› options");
    let t = app.t();
    let w = body.width.min(96);
    let panel = Rect {
        x: body.x + (body.width - w) / 2,
        y: body.y + 1,
        width: w,
        height: (OPTIONS.len() as u16 * 3 + 4).min(body.height.saturating_sub(1)),
    };
    let block = section(t, "Options");
    let inner = block.inner(panel);
    f.render_widget(block, panel);

    for (i, label) in OPTIONS.iter().enumerate() {
        let r = Rect {
            x: inner.x + 1,
            y: inner.y + 1 + i as u16 * 3,
            width: inner.width.saturating_sub(2),
            height: 2,
        };
        if r.y + 1 >= inner.y + inner.height {
            break;
        }
        let sel = i == app.opt_sel;
        let editing = app
            .editing
            .as_ref()
            .filter(|(w, _)| *w == i)
            .map(|(_, b)| b.clone());
        let value: Vec<Span> = match i {
            0 => {
                let mut v = vec![Span::styled(
                    format!("‹ {} › ", THEMES[app.theme].name),
                    st(t.accent).add_modifier(Modifier::BOLD),
                )];
                for c in [t.accent, t.accent_dim, t.sel_bg, t.bg] {
                    v.push(Span::styled("  ", Style::default().bg(c)));
                }
                v
            }
            1 => vec![if app.cfg.remote_enabled {
                Span::styled(
                    " ON  ",
                    Style::default()
                        .fg(INK)
                        .bg(t.ok)
                        .add_modifier(Modifier::BOLD),
                )
            } else {
                Span::styled(
                    " OFF ",
                    Style::default()
                        .fg(t.fg)
                        .bg(GREY)
                        .add_modifier(Modifier::BOLD),
                )
            }],
            2 => vec![Span::styled(
                editing
                    .map(|b| format!("{b}▏"))
                    .unwrap_or_else(|| tilde(&app.cfg.gguf_install_path)),
                st(t.fg),
            )],
            3 => vec![Span::styled(
                tilde(&crate::config::default_install_path()),
                st(t.muted),
            )],
            4 => vec![Span::styled(
                editing
                    .map(|b| format!("{b}▏"))
                    .unwrap_or_else(|| app.cfg.ollama_host.clone()),
                st(t.fg),
            )],
            5 => match (editing, app.cfg.hf_token()) {
                (Some(b), _) => vec![Span::styled(
                    format!("{}▏", "•".repeat(b.chars().count())),
                    st(t.fg),
                )],
                (None, Some((tok, src))) => {
                    let tail: String = tok
                        .chars()
                        .rev()
                        .take(4)
                        .collect::<Vec<_>>()
                        .into_iter()
                        .rev()
                        .collect();
                    vec![Span::styled(format!("set (…{tail}, from {src})"), st(t.ok))]
                }
                (None, None) => vec![Span::styled("not set", st(t.muted))],
            },
            _ => vec![Span::styled(
                if app.scanning {
                    "scanning…".to_string()
                } else {
                    format!("{} models", app.models.len())
                },
                st(t.muted),
            )],
        };
        let help = match i {
            0 => "Crimson is the default red & black scheme",
            1 => "Shows the grey ⇣ add button above the model grid",
            2 => "Where downloaded GGUF files are saved (Enter to edit)",
            3 => "Restores the default models folder in Downloads",
            4 => "Ollama daemon used for pulls (Enter to edit)",
            5 => "Needed for gated models. Enter, paste, Enter (empty clears)",
            _ => "Look for newly installed models",
        };
        let label_line = Line::from(
            vec![
                Span::styled(if sel { "▶ " } else { "  " }, st(t.accent)),
                Span::styled(
                    format!("{label:<31}"),
                    st(if sel { t.fg } else { t.muted }).add_modifier(if sel {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
                ),
            ]
            .into_iter()
            .chain(value)
            .collect::<Vec<_>>(),
        );
        f.render_widget(
            Paragraph::new(vec![
                label_line,
                Line::styled(
                    format!("    {help}"),
                    st(t.muted).add_modifier(Modifier::ITALIC),
                ),
            ])
            .style(Style::default().bg(if sel { t.sel_bg } else { t.bg })),
            r,
        );
        app.clicks.push((r, Click::Row(i)));
    }
}

fn tilde(p: &std::path::Path) -> String {
    match dirs::home_dir().and_then(|h| p.strip_prefix(h).ok().map(|r| r.to_path_buf())) {
        Some(r) => format!("~/{}", r.display()),
        None => p.display().to_string(),
    }
}
