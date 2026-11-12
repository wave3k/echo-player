//! Les couleurs, rayons et tailles d'Écho : quatre palettes, claires et sombres, comme
//! dans la feuille de style de la version Tauri (styles.css, section « Couleurs »).

use gpui::{rgba, Rgba};

#[derive(Clone, Copy)]
pub struct Theme {
    pub dark: bool,
    pub bg: Rgba,
    pub panel: Rgba,
    pub panel2: Rgba,
    pub sidebar: Rgba,
    pub text: Rgba,
    pub muted: Rgba,
    pub muted2: Rgba,
    pub line: Rgba,
    pub line2: Rgba,
    pub accent: Rgba,
    pub accent2: Rgba,
    pub accent_ink: Rgba,
    pub danger: Rgba,
    /// Survol d'une ligne : le texte à 6 % sur le fond.
    pub hover: Rgba,
    /// Fond sous une pochette qui charge.
    pub cover_bg: Rgba,
    #[allow(dead_code)]
    pub radius: f32,
    pub soft: f32,
    pub md: f32,
    pub lg: f32,
    /// Taille de base du texte (1 rem), en pixels.
    pub rem: f32,
}

fn hex(c: u32) -> Rgba {
    rgba((c << 8) | 0xff)
}

/// Une couleur avec sa transparence (0 à 1).
pub fn alpha(c: Rgba, a: f32) -> Rgba {
    Rgba { a, ..c }
}

/// `a` mélangée à `b` : `t` de `a`.
pub fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    Rgba { r: a.r * t + b.r * (1.0 - t), g: a.g * t + b.g * (1.0 - t), b: a.b * t + b.b * (1.0 - t), a: 1.0 }
}

struct Pal {
    bg: u32,
    panel: u32,
    panel2: u32,
    sidebar: u32,
    text: u32,
    muted: u32,
    muted2: u32,
    accent: u32,
    accent2: u32,
    ink: u32,
    /// Couleur de base des traits en thème clair.
    line_base: u32,
}

const NUIT: (Pal, Pal) = (
    Pal { bg: 0x0d0d12, panel: 0x15151c, panel2: 0x101018, sidebar: 0x0b0b10, text: 0xf1f1f5, muted: 0x8d8d9c, muted2: 0x7d7d8c, accent: 0x38bdf8, accent2: 0x8b5cf6, ink: 0x06121a, line_base: 0xffffff },
    Pal { bg: 0xeef0f7, panel: 0xffffff, panel2: 0xf6f7fb, sidebar: 0xf2f3f9, text: 0x14141c, muted: 0x6b6b7b, muted2: 0x6e6e7e, accent: 0x0369a1, accent2: 0x7c3aed, ink: 0xffffff, line_base: 0x0f0f19 },
);
const AURORE: (Pal, Pal) = (
    Pal { bg: 0x131011, panel: 0x1c1917, panel2: 0x171413, sidebar: 0x100e0d, text: 0xf6f1ee, muted: 0xa39b95, muted2: 0x8a817b, accent: 0xfb7185, accent2: 0xfbbf24, ink: 0x2b0a10, line_base: 0xffffff },
    Pal { bg: 0xfdf8f4, panel: 0xffffff, panel2: 0xfbf4ee, sidebar: 0xf7efe8, text: 0x1c1917, muted: 0x78716c, muted2: 0x787068, accent: 0xe11d48, accent2: 0xd97706, ink: 0xffffff, line_base: 0x1c1917 },
);
const MENTHE: (Pal, Pal) = (
    Pal { bg: 0x0a1211, panel: 0x131c1a, panel2: 0x0f1817, sidebar: 0x08100f, text: 0xeef6f3, muted: 0x8ba39d, muted2: 0x768f88, accent: 0x34d399, accent2: 0x22d3ee, ink: 0x04110d, line_base: 0xffffff },
    Pal { bg: 0xf4fbf8, panel: 0xffffff, panel2: 0xeef8f4, sidebar: 0xe9f4ef, text: 0x0f172a, muted: 0x64748b, muted2: 0x677589, accent: 0x047857, accent2: 0x0891b2, ink: 0xffffff, line_base: 0x0f172a },
);
const PRUNE: (Pal, Pal) = (
    Pal { bg: 0x0f0b14, panel: 0x181124, panel2: 0x130e1c, sidebar: 0x0b0810, text: 0xf3eefb, muted: 0x9d90b3, muted2: 0x85799a, accent: 0xa78bfa, accent2: 0xf472b6, ink: 0x160b28, line_base: 0xffffff },
    Pal { bg: 0xfaf7fd, panel: 0xffffff, panel2: 0xf5f0fa, sidebar: 0xf1eaf7, text: 0x1a1029, muted: 0x6d6383, muted2: 0x71678a, accent: 0x7c3aed, accent2: 0xdb2777, ink: 0xffffff, line_base: 0x1a1029 },
);

impl Theme {
    /// `palette` : nuit, aurore, menthe, prune. `radius` : le réglage « coins arrondis ».
    /// `text_size` : petit, normal, grand.
    pub fn new(palette: &str, dark: bool, radius: u32, text_size: &str) -> Self {
        let set = match palette {
            "aurore" => AURORE,
            "menthe" => MENTHE,
            "prune" => PRUNE,
            _ => NUIT,
        };
        let p = if dark { set.0 } else { set.1 };
        let (line_a, line2_a) = if dark { (0.07, 0.13) } else { (0.08, 0.16) };
        let radius = radius as f32;
        let text = hex(p.text);
        let panel = hex(p.panel);
        Theme {
            dark,
            bg: hex(p.bg),
            panel,
            panel2: hex(p.panel2),
            sidebar: hex(p.sidebar),
            text,
            muted: hex(p.muted),
            muted2: hex(p.muted2),
            line: alpha(hex(p.line_base), line_a),
            line2: alpha(hex(p.line_base), line2_a),
            accent: hex(p.accent),
            accent2: hex(p.accent2),
            accent_ink: hex(p.ink),
            danger: if dark { hex(0xf87171) } else { hex(0xdc2626) },
            hover: alpha(text, 0.06),
            cover_bg: mix(text, panel, 0.07),
            radius,
            soft: radius * 0.83,
            md: radius * 1.17,
            lg: radius * 1.5,
            rem: match text_size {
                "petit" => 13.8,
                "grand" => 16.4,
                _ => 15.0,
            },
        }
    }

    /// Taille en pixels pour un texte exprimé en rem (comme dans la feuille de style).
    pub fn rem(&self, factor: f32) -> f32 {
        self.rem * factor
    }
}
