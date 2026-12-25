// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 kaiju_killer
//! bot_killer: a terminal browser for locally installed LLMs.
mod app;
mod config;
mod downloads;
mod gguf;
mod logos;
mod model;
mod remote;
mod scan;
mod theme;
mod ui;

use crossterm::event::{
    self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
    Event, KeyEventKind,
};
use crossterm::execute;
use std::time::Duration;

const HELP: &str = concat!(
    "bot_killer ",
    env!("CARGO_PKG_VERSION"),
    "\n",
    "Terminal browser for local LLM models (Ollama, GGUF, GGML, safetensors).\n\n",
    "Usage: bot_killer [OPTIONS]\n\n",
    "Options:\n",
    "  --list                                 Print detected models and exit\n",
    "  --hf-download <org/repo> <file> <dir>  Download one Hugging Face file (troubleshooting)\n",
    "  --licenses                             Print where the license notices are and exit\n",
    "  -V, --version                          Print version\n",
    "  -h, --help                             Print this help\n\n",
    "Config: ~/.config/bot_killer/config.json (OS config dir)\n",
    "Theme: \"System\" follows ~/.config/entropy/palette.toml and reloads on SIGUSR1\n",
    "License: MIT OR Apache-2.0. Third-party notices: THIRD-PARTY-NOTICES.txt\n"
);

fn main() -> anyhow::Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("-V" | "--version") => {
            println!("bot_killer {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        Some("-h" | "--help") => {
            print!("{HELP}");
            return Ok(());
        }
        Some("--licenses") => {
            println!("bot_killer is licensed under MIT OR Apache-2.0.");
            println!("License texts and third-party notices ship alongside the program:");
            println!(
                "  Linux packages:   /usr/share/licenses/bot_killer/ or /usr/share/doc/bot-killer/"
            );
            println!(
                "  Portable archives and the Windows install folder: LICENSE-MIT, LICENSE-APACHE,"
            );
            println!("  THIRD-PARTY-NOTICES.txt");
            return Ok(());
        }
        Some(a) if a.starts_with('-') && !matches!(a, "--list" | "--hf-download") => {
            eprintln!("unknown option: {a}\n\n{HELP}");
            std::process::exit(2);
        }
        _ => {}
    }
    if std::env::args().any(|a| a == "--list") {
        // Non-interactive listing, handy for scripts and debugging.
        use std::io::Write;
        let mut out = std::io::stdout().lock();
        for m in scan::scan(&config::Config::load()) {
            let line = format!(
                "{:<12} {:<13} {:>10}  {}",
                m.format.label(),
                m.software.name(),
                model::human_size(m.size),
                m.name
            );
            if writeln!(out, "{line}").is_err() {
                break; // e.g. piped into `head`
            }
        }
        return Ok(());
    }
    // Hidden debug helper: bot_killer --hf-download <org/repo> <file> <dir>
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--hf-download") && args.len() == 5 {
        let m = downloads::Manager::default();
        let dest = std::path::PathBuf::from(&args[4]).join(&args[3]);
        let (id, cancel) = m.add(args[3].clone(), "Hugging Face", Some(dest.clone()));
        let url = downloads::hf_file_url(&args[2], &args[3]);
        let token = config::Config::load().hf_token().map(|(t, _)| t);
        let r = m.run_http(id, &url, &dest, token.as_deref(), &cancel);
        match r {
            Ok(()) => println!("saved {}", dest.display()),
            Err(e) => {
                eprintln!("download failed: {e:#}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    let mut terminal = ratatui::init();
    // Ask the terminal once whether it can show real images (kitty graphics in
    // Ghostty and kitty, sixel, iTerm2) and how big a cell is in pixels.
    let picker = ratatui_image::picker::Picker::from_query_stdio()
        .unwrap_or_else(|_| ratatui_image::picker::Picker::halfblocks());
    theme::listen_for_reload();
    execute!(std::io::stdout(), EnableMouseCapture, EnableBracketedPaste)?;
    let logos = logos::Logos::new(picker, theme::truecolor());
    let res = run(&mut terminal, logos);
    let _ = execute!(
        std::io::stdout(),
        DisableMouseCapture,
        DisableBracketedPaste
    );
    ratatui::restore();
    res
}

fn run(terminal: &mut ratatui::DefaultTerminal, logos: logos::Logos) -> anyhow::Result<()> {
    let mut app = app::App::new(logos);
    while !app.quit {
        app.tick();
        terminal.draw(|f| ui::draw(f, &mut app))?;
        if event::poll(Duration::from_millis(150))? {
            match event::read()? {
                Event::Key(k) if k.kind == KeyEventKind::Press => app.on_key(k),
                Event::Mouse(m) => app.on_mouse(m),
                Event::Paste(s) => app.on_paste(&s),
                _ => {}
            }
        }
    }
    Ok(())
}
