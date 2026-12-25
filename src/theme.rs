// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 kaiju_killer
//! Colours by role, following the Entropy_OS style guide (F1, F2, A4).
//!
//! Six themes, each calm and Bright, plus System, which reads the desktop
//! palette (`$XDG_CONFIG_HOME/entropy/palette.toml`, then
//! `/etc/entropy/theme/palette.toml`) and falls back to calm Entropy.
use ratatui::style::Color;
use std::path::PathBuf;

/// The colour roles of the style guide (F1). Code colours by role, never by value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub void: Color,
    pub bg: Color,
    pub surface: Color,
    pub raised: Color,
    pub border: Color,
    pub fg: Color,
    pub dim: Color,
    pub muted: Color,
    pub accent: Color,
    pub bright: Color,
    pub mid: Color,
    pub bar: Color,
    pub select: Color,
    pub ok: Color,
    pub warn: Color,
    pub error: Color,
    pub info: Color,
}

pub struct ThemeDef {
    pub name: &'static str,
    pub blurb: &'static str,
    pub calm: Palette,
    pub bright: Palette,
}

const fn rgb(v: u32) -> Color {
    Color::Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub const THEMES: &[ThemeDef] = &[
    ThemeDef {
        name: "Entropy",
        blurb: "red & black (the fallback for System)",
        calm: Palette {
            void: rgb(0x000000),
            bg: rgb(0x0b0a0a),
            surface: rgb(0x110e0f),
            raised: rgb(0x1c1819),
            border: rgb(0x8a1420),
            fg: rgb(0xd8d0d0),
            dim: rgb(0xaa9fa1),
            muted: rgb(0x857b7d),
            accent: rgb(0xd41f2f),
            bright: rgb(0xff3d4f),
            mid: rgb(0x8a1420),
            bar: rgb(0x3b0a10),
            select: rgb(0x3b0a10),
            ok: rgb(0x7fa36b),
            warn: rgb(0xd9a441),
            error: rgb(0xd27891),
            info: rgb(0x8a9bb3),
        },
        bright: Palette {
            void: rgb(0x000000),
            bg: rgb(0x080404),
            surface: rgb(0x0e0002),
            raised: rgb(0x241214),
            border: rgb(0x5a141e),
            fg: rgb(0xece2e2),
            dim: rgb(0xc0acac),
            muted: rgb(0x877070),
            accent: rgb(0xe11622),
            bright: rgb(0xff4e4e),
            mid: rgb(0xa8101b),
            bar: rgb(0x7d0c12),
            select: rgb(0x5a0a12),
            ok: rgb(0x78c878),
            warn: rgb(0xf0aa3c),
            error: rgb(0xff4e4e),
            info: rgb(0x8a9bb3),
        },
    },
    ThemeDef {
        name: "Cobalt",
        blurb: "blue & black",
        calm: Palette {
            void: rgb(0x000000),
            bg: rgb(0x0a0a0b),
            surface: rgb(0x0e1011),
            raised: rgb(0x181a1c),
            border: rgb(0x14438a),
            fg: rgb(0xd0d2d8),
            dim: rgb(0x9fa4aa),
            muted: rgb(0x7b8085),
            accent: rgb(0x2f6fd4),
            bright: rgb(0x3d89ff),
            mid: rgb(0x14438a),
            bar: rgb(0x0a1f3b),
            select: rgb(0x0a1f3b),
            ok: rgb(0x7fa36b),
            warn: rgb(0xd9a441),
            error: rgb(0xd27891),
            info: rgb(0x8a9bb3),
        },
        bright: Palette {
            void: rgb(0x000000),
            bg: rgb(0x040508),
            surface: rgb(0x00060e),
            raised: rgb(0x121924),
            border: rgb(0x14335a),
            fg: rgb(0xe2e5ec),
            dim: rgb(0xacb2c0),
            muted: rgb(0x707787),
            accent: rgb(0x2f6fe0),
            bright: rgb(0x4e84ff),
            mid: rgb(0x1049a8),
            bar: rgb(0x0c347d),
            select: rgb(0x0a2a5a),
            ok: rgb(0x78c878),
            warn: rgb(0xf0aa3c),
            error: rgb(0xff6b7a),
            info: rgb(0x8a9bb3),
        },
    },
    ThemeDef {
        name: "Emerald",
        blurb: "green & black",
        calm: Palette {
            void: rgb(0x000000),
            bg: rgb(0x0a0b0a),
            surface: rgb(0x0e110e),
            raised: rgb(0x181c18),
            border: rgb(0x148a20),
            fg: rgb(0xd0d8d2),
            dim: rgb(0x9faa9f),
            muted: rgb(0x7b857b),
            accent: rgb(0x3f9e4a),
            bright: rgb(0x3dff53),
            mid: rgb(0x148a20),
            bar: rgb(0x0a3b0e),
            select: rgb(0x0a3b0e),
            ok: rgb(0x7fa36b),
            warn: rgb(0xd9a441),
            error: rgb(0xd27891),
            info: rgb(0x8a9bb3),
        },
        bright: Palette {
            void: rgb(0x000000),
            bg: rgb(0x040806),
            surface: rgb(0x000e05),
            raised: rgb(0x122419),
            border: rgb(0x145a2c),
            fg: rgb(0xe2ece7),
            dim: rgb(0xacc0b6),
            muted: rgb(0x70877b),
            accent: rgb(0x16b85a),
            bright: rgb(0x4effa3),
            mid: rgb(0x10a84e),
            bar: rgb(0x0c7d3c),
            select: rgb(0x0a5a28),
            ok: rgb(0x78c878),
            warn: rgb(0xf0aa3c),
            error: rgb(0xff6b7a),
            info: rgb(0x8a9bb3),
        },
    },
    ThemeDef {
        name: "Amber",
        blurb: "orange & black",
        calm: Palette {
            void: rgb(0x000000),
            bg: rgb(0x0b0b0a),
            surface: rgb(0x110f0e),
            raised: rgb(0x1c1a18),
            border: rgb(0x8a5e14),
            fg: rgb(0xd8d6d0),
            dim: rgb(0xaaa59f),
            muted: rgb(0x85807b),
            accent: rgb(0xe0a43a),
            bright: rgb(0xffb83d),
            mid: rgb(0x8a5e14),
            bar: rgb(0x3b280a),
            select: rgb(0x3b280a),
            ok: rgb(0x7fa36b),
            warn: rgb(0xd9a441),
            error: rgb(0xd27891),
            info: rgb(0x8a9bb3),
        },
        bright: Palette {
            void: rgb(0x000000),
            bg: rgb(0x080604),
            surface: rgb(0x0e0600),
            raised: rgb(0x241b12),
            border: rgb(0x5a3414),
            fg: rgb(0xece8e2),
            dim: rgb(0xc0b8ac),
            muted: rgb(0x877e70),
            accent: rgb(0xe8891a),
            bright: rgb(0xffb84e),
            mid: rgb(0xa86010),
            bar: rgb(0x7d4a0c),
            select: rgb(0x5a320a),
            ok: rgb(0x78c878),
            warn: rgb(0xf0aa3c),
            error: rgb(0xff6b7a),
            info: rgb(0x8a9bb3),
        },
    },
    ThemeDef {
        name: "Amethyst",
        blurb: "purple & black",
        calm: Palette {
            void: rgb(0x000000),
            bg: rgb(0x0b0a0b),
            surface: rgb(0x0f0e11),
            raised: rgb(0x1a181c),
            border: rgb(0x55148a),
            fg: rgb(0xd5d0d8),
            dim: rgb(0xa49faa),
            muted: rgb(0x807b85),
            accent: rgb(0x9a4fd4),
            bright: rgb(0xaa3dff),
            mid: rgb(0x55148a),
            bar: rgb(0x240a3b),
            select: rgb(0x240a3b),
            ok: rgb(0x7fa36b),
            warn: rgb(0xd9a441),
            error: rgb(0xd27891),
            info: rgb(0x8a9bb3),
        },
        bright: Palette {
            void: rgb(0x000000),
            bg: rgb(0x060408),
            surface: rgb(0x06000e),
            raised: rgb(0x1b1224),
            border: rgb(0x34145a),
            fg: rgb(0xe8e2ec),
            dim: rgb(0xb8acc0),
            muted: rgb(0x7e7087),
            accent: rgb(0x9a3ee6),
            bright: rgb(0xb94eff),
            mid: rgb(0x6110a8),
            bar: rgb(0x4b0c7d),
            select: rgb(0x330a5a),
            ok: rgb(0x78c878),
            warn: rgb(0xf0aa3c),
            error: rgb(0xff6b7a),
            info: rgb(0x8a9bb3),
        },
    },
    ThemeDef {
        name: "Mono",
        blurb: "greys only",
        calm: Palette {
            void: rgb(0x000000),
            bg: rgb(0x0a0a0a),
            surface: rgb(0x101010),
            raised: rgb(0x1a1a1a),
            border: rgb(0x4f4f4f),
            fg: rgb(0xd8d4d4),
            dim: rgb(0xa4a4a4),
            muted: rgb(0x808080),
            accent: rgb(0xb5abac),
            bright: rgb(0xd8d0d0),
            mid: rgb(0x4f4f4f),
            bar: rgb(0x232323),
            select: rgb(0x232323),
            ok: rgb(0x7fa36b),
            warn: rgb(0xd9a441),
            error: rgb(0xd27891),
            info: rgb(0x8a9bb3),
        },
        bright: Palette {
            void: rgb(0x000000),
            bg: rgb(0x060606),
            surface: rgb(0x070707),
            raised: rgb(0x1b1b1b),
            border: rgb(0x373737),
            fg: rgb(0xe7e7e7),
            dim: rgb(0xb6b6b6),
            muted: rgb(0x7c7c7c),
            accent: rgb(0xc8c8c8),
            bright: rgb(0xe6e6e6),
            mid: rgb(0x5c5c5c),
            bar: rgb(0x444444),
            select: rgb(0x323232),
            ok: rgb(0x78c878),
            warn: rgb(0xf0aa3c),
            error: rgb(0xff6b6b),
            info: rgb(0x8a9bb3),
        },
    },
];

/// The theme in use: a palette plus whether the Bright details apply (F2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Theme {
    pub p: Palette,
    /// The Bright details apply (badge titles, heavy focus borders…).
    pub is_bright: bool,
}

impl std::ops::Deref for Theme {
    type Target = Palette;
    fn deref(&self) -> &Palette {
        &self.p
    }
}

/// A theme setting as stored in the config: `System`, or a theme name with an
/// optional ` bright` suffix (`Cobalt bright`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice {
    /// `None` = System.
    pub theme: Option<usize>,
    pub bright: bool,
}

impl Choice {
    pub fn parse(s: &str) -> Choice {
        let s = s.trim().to_lowercase();
        let (base, bright) = match s.strip_suffix("bright") {
            Some(b) => (b.trim().to_string(), true),
            None => (s.clone(), false),
        };
        let alias = match base.as_str() {
            "crimson" => "entropy",
            "ocean" | "midnight" => "cobalt",
            "forest" | "matrix" => "emerald",
            "violet" => "amethyst",
            b => b,
        };
        let theme = if alias == "system" || alias.is_empty() {
            None
        } else {
            Some(
                THEMES
                    .iter()
                    .position(|t| t.name.eq_ignore_ascii_case(alias))
                    .unwrap_or(0),
            )
        };
        Choice { theme, bright }
    }

    pub fn name(self) -> &'static str {
        self.theme.map(|i| THEMES[i].name).unwrap_or("System")
    }

    /// The value written back to the config.
    pub fn to_config(self) -> String {
        match (self.theme, self.bright) {
            (None, _) => "System".into(),
            (Some(i), false) => THEMES[i].name.into(),
            (Some(i), true) => format!("{} bright", THEMES[i].name),
        }
    }

    /// Steps through System, Entropy … Mono.
    pub fn step(self, dir: isize) -> Choice {
        let n = THEMES.len() as isize + 1;
        let cur = self.theme.map(|i| i as isize + 1).unwrap_or(0);
        let next = (cur + dir).rem_euclid(n);
        Choice {
            theme: (next > 0).then(|| next as usize - 1),
            ..self
        }
    }

    pub fn resolve(self) -> Theme {
        match self.theme {
            Some(i) => Theme {
                p: if self.bright {
                    THEMES[i].bright
                } else {
                    THEMES[i].calm
                },
                is_bright: self.bright,
            },
            None => system_theme(),
        }
    }
}

// ------------------------------------------------------------ System (A4) ---

pub fn system_palette_paths() -> Vec<PathBuf> {
    let mut v = vec![];
    let xdg = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| dirs::home_dir().map(|h| h.join(".config")));
    if let Some(x) = xdg {
        v.push(x.join("entropy/palette.toml"));
    }
    v.push(PathBuf::from("/etc/entropy/theme/palette.toml"));
    v
}

/// The desktop's theme, or calm Entropy when there is no palette file.
pub fn system_theme() -> Theme {
    system_palette_paths()
        .iter()
        .find_map(|p| std::fs::read_to_string(p).ok())
        .map(|s| parse_palette(&s))
        .unwrap_or(Theme {
            p: THEMES[0].calm,
            is_bright: false,
        })
}

/// Reads the palette keys of F1 (`bg.base`, `red.primary`, `status.ok` …) from a
/// palette.toml. Unknown keys are ignored; missing ones fall back to Entropy, in
/// the Bright values when `[meta] bright = true`.
pub fn parse_palette(src: &str) -> Theme {
    let mut kv: Vec<(String, String)> = vec![];
    let mut section = String::new();
    for raw in src.lines() {
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if let Some(s) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = s.trim().trim_matches('"').to_string();
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let k = k.trim().trim_matches('"');
        let key = if section.is_empty() {
            k.to_string()
        } else {
            format!("{section}.{k}")
        };
        kv.push((
            key,
            v.trim().trim_matches('"').trim_matches('\'').to_string(),
        ));
    }
    let get = |k: &str| kv.iter().rev().find(|(key, _)| key == k).map(|(_, v)| v);
    let bright = get("meta.bright").is_some_and(|v| v == "true");
    let mut p = if bright {
        THEMES[0].bright
    } else {
        THEMES[0].calm
    };
    let roles: [(&str, &mut Color); 17] = [
        ("bg.void", &mut p.void),
        ("bg.base", &mut p.bg),
        ("bg.surface", &mut p.surface),
        ("bg.raised", &mut p.raised),
        ("bg.line", &mut p.border),
        ("fg.primary", &mut p.fg),
        ("fg.secondary", &mut p.dim),
        ("fg.muted", &mut p.muted),
        ("red.primary", &mut p.accent),
        ("red.bright", &mut p.bright),
        ("red.mid", &mut p.mid),
        ("red.dim", &mut p.bar),
        ("red.deep", &mut p.select),
        ("status.ok", &mut p.ok),
        ("status.warn", &mut p.warn),
        ("status.error", &mut p.error),
        ("status.info", &mut p.info),
    ];
    for (k, slot) in roles {
        if let Some(c) = get(k).and_then(|v| hex(v)) {
            *slot = c;
        }
    }
    Theme {
        p,
        is_bright: bright,
    }
}

fn strip_comment(l: &str) -> &str {
    // A '#' starts a comment unless it is inside quotes ("#d41f2f").
    let mut quoted = false;
    for (i, c) in l.char_indices() {
        match c {
            '"' | '\'' => quoted = !quoted,
            '#' if !quoted => return &l[..i],
            _ => {}
        }
    }
    l
}

fn hex(v: &str) -> Option<Color> {
    let h = v.trim().trim_start_matches('#');
    if h.len() != 6 {
        return None;
    }
    u32::from_str_radix(h, 16).ok().map(rgb)
}

/// The modification times of the palette files, to notice when Settings rewrites them.
pub fn system_stamp() -> Vec<Option<std::time::SystemTime>> {
    system_palette_paths()
        .iter()
        .map(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok())
        .collect()
}

/// Set by SIGUSR1: Settings asks running apps to reload the palette (A4).
pub static RELOAD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn listen_for_reload() {
    #[cfg(unix)]
    {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};
        let flag = Arc::new(AtomicBool::new(false));
        if signal_hook::flag::register(signal_hook::consts::SIGUSR1, flag.clone()).is_ok() {
            std::thread::spawn(move || {
                loop {
                    std::thread::sleep(std::time::Duration::from_millis(200));
                    if flag.swap(false, Ordering::Relaxed) {
                        RELOAD.store(true, Ordering::Relaxed);
                    }
                }
            });
        }
    }
}

// ------------------------------------------------- 256-colour fallback (A3) ---

/// True when the terminal says it can show 24-bit colour.
pub fn truecolor() -> bool {
    let ct = std::env::var("COLORTERM")
        .unwrap_or_default()
        .to_lowercase();
    ct == "truecolor"
        || ct == "24bit"
        || std::env::var_os("WT_SESSION").is_some()
        || cfg!(windows)
        || matches!(
            std::env::var("TERM_PROGRAM").as_deref(),
            Ok("ghostty" | "WezTerm" | "iTerm.app" | "vscode")
        )
        || std::env::var("TERM").is_ok_and(|t| t.contains("kitty") || t.contains("ghostty"))
}

/// The nearest colour of the xterm 256-colour cube or grey ramp.
pub fn to_indexed(c: Color) -> Color {
    let Color::Rgb(r, g, b) = c else { return c };
    let level = |v: u8| -> (u8, u8) {
        const STEPS: [u8; 6] = [0, 95, 135, 175, 215, 255];
        let i = STEPS
            .iter()
            .enumerate()
            .min_by_key(|(_, s)| (**s as i32 - v as i32).abs())
            .map(|(i, _)| i)
            .unwrap_or(0);
        (i as u8, STEPS[i])
    };
    let ((ri, rv), (gi, gv), (bi, bv)) = (level(r), level(g), level(b));
    let cube = 16 + 36 * ri + 6 * gi + bi;
    let avg = (r as u32 + g as u32 + b as u32) / 3;
    let gi2 = ((avg.saturating_sub(8)) / 10).min(23) as u8;
    let gv2 = 8 + 10 * gi2 as u32;
    let d = |a: u32, b: u32| (a as i32 - b as i32).pow(2) as u32;
    let dc = d(r as u32, rv as u32) + d(g as u32, gv as u32) + d(b as u32, bv as u32);
    let dg = d(r as u32, gv2) + d(g as u32, gv2) + d(b as u32, gv2);
    Color::Indexed(if dg < dc { 232 + gi2 } else { cube })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_names_are_aliases() {
        assert_eq!(Choice::parse("Crimson").name(), "Entropy");
        assert_eq!(Choice::parse("Midnight").name(), "Cobalt");
        assert_eq!(Choice::parse("Matrix").name(), "Emerald");
        assert_eq!(Choice::parse("Amber").name(), "Amber");
        assert_eq!(Choice::parse("system").name(), "System");
        let c = Choice::parse("cobalt bright");
        assert!(c.bright);
        assert_eq!(c.to_config(), "Cobalt bright");
        assert_eq!(c.resolve().accent, THEMES[1].bright.accent);
    }

    #[test]
    fn step_cycles_through_system() {
        let mut c = Choice::parse("System");
        for _ in 0..=THEMES.len() {
            c = c.step(1);
        }
        assert_eq!(c.name(), "System");
        assert_eq!(Choice::parse("System").step(-1).name(), "Mono");
    }

    #[test]
    fn palette_file_maps_keys_to_roles() {
        let t = parse_palette(
            "# desktop palette\n[meta]\nbright = true\n[red]\nprimary = \"#2f6fe0\" # cobalt\n\
             [bg]\nbase = '#010203'\nunknown = \"#ffffff\"\nstatus.ok = \"#00ff00\"\n",
        );
        assert!(t.is_bright);
        assert_eq!(t.accent, Color::Rgb(0x2f, 0x6f, 0xe0));
        assert_eq!(t.bg, Color::Rgb(1, 2, 3));
        // missing keys fall back to Entropy Bright
        assert_eq!(t.p.bright, THEMES[0].bright.bright);
        let top = parse_palette("\"status.ok\" = \"#00ff00\"\n");
        assert_eq!(top.ok, Color::Rgb(0, 255, 0));
        assert!(!top.is_bright);
    }

    #[test]
    fn indexed_fallback() {
        assert_eq!(to_indexed(Color::Rgb(0, 0, 0)), Color::Indexed(16));
        assert_eq!(to_indexed(Color::Rgb(255, 0, 0)), Color::Indexed(196));
        assert_eq!(to_indexed(Color::Rgb(128, 128, 128)), Color::Indexed(244));
    }
}
