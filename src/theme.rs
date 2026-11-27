// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 kaiju_killer
use ratatui::style::Color;

#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub name: &'static str,
    pub bg: Color,
    pub fg: Color,
    pub muted: Color,
    pub accent: Color,
    pub accent_dim: Color,
    pub sel_bg: Color,
    pub card_bg: Color,
    pub border: Color,
    pub ok: Color,
    pub warn: Color,
    pub err: Color,
}

pub const THEMES: &[Theme] = &[
    Theme {
        name: "Crimson",
        bg: Color::Rgb(8, 0, 0),
        fg: Color::Rgb(235, 225, 225),
        muted: Color::Rgb(140, 100, 100),
        accent: Color::Rgb(220, 20, 60),
        accent_dim: Color::Rgb(120, 10, 30),
        sel_bg: Color::Rgb(60, 0, 12),
        card_bg: Color::Rgb(18, 4, 6),
        border: Color::Rgb(90, 20, 30),
        ok: Color::Rgb(120, 200, 120),
        warn: Color::Rgb(240, 170, 60),
        err: Color::Rgb(255, 70, 70),
    },
    Theme {
        name: "Midnight",
        bg: Color::Rgb(4, 6, 18),
        fg: Color::Rgb(220, 228, 245),
        muted: Color::Rgb(100, 115, 150),
        accent: Color::Rgb(80, 140, 255),
        accent_dim: Color::Rgb(30, 60, 130),
        sel_bg: Color::Rgb(16, 30, 70),
        card_bg: Color::Rgb(10, 14, 30),
        border: Color::Rgb(40, 55, 100),
        ok: Color::Rgb(110, 210, 150),
        warn: Color::Rgb(240, 190, 90),
        err: Color::Rgb(255, 95, 110),
    },
    Theme {
        name: "Matrix",
        bg: Color::Rgb(0, 6, 0),
        fg: Color::Rgb(190, 255, 190),
        muted: Color::Rgb(70, 130, 70),
        accent: Color::Rgb(40, 230, 90),
        accent_dim: Color::Rgb(15, 100, 40),
        sel_bg: Color::Rgb(5, 45, 15),
        card_bg: Color::Rgb(3, 16, 5),
        border: Color::Rgb(20, 80, 30),
        ok: Color::Rgb(140, 255, 140),
        warn: Color::Rgb(220, 230, 80),
        err: Color::Rgb(255, 90, 90),
    },
    Theme {
        name: "Amber",
        bg: Color::Rgb(12, 8, 0),
        fg: Color::Rgb(255, 225, 170),
        muted: Color::Rgb(150, 115, 60),
        accent: Color::Rgb(255, 165, 0),
        accent_dim: Color::Rgb(130, 80, 0),
        sel_bg: Color::Rgb(60, 38, 0),
        card_bg: Color::Rgb(22, 15, 2),
        border: Color::Rgb(100, 70, 20),
        ok: Color::Rgb(160, 210, 110),
        warn: Color::Rgb(255, 210, 90),
        err: Color::Rgb(255, 90, 60),
    },
    Theme {
        name: "Mono",
        bg: Color::Black,
        fg: Color::Rgb(230, 230, 230),
        muted: Color::Rgb(120, 120, 120),
        accent: Color::White,
        accent_dim: Color::Rgb(90, 90, 90),
        sel_bg: Color::Rgb(45, 45, 45),
        card_bg: Color::Rgb(14, 14, 14),
        border: Color::Rgb(70, 70, 70),
        ok: Color::Rgb(200, 200, 200),
        warn: Color::Rgb(200, 200, 200),
        err: Color::Rgb(255, 255, 255),
    },
];

pub fn by_name(name: &str) -> usize {
    THEMES
        .iter()
        .position(|t| t.name.eq_ignore_ascii_case(name))
        .unwrap_or(0)
}
