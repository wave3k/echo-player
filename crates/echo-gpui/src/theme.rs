//! Les couleurs, rayons, tailles et échelle typographique de Groove.
//!
//! Trois palettes (Carbon, Ember, Iris), chacune en sombre et en clair. Les valeurs viennent
//! des maquettes (`design/groove/`), mesurées au pixel.

use gpui::{rgba, Rgba};

#[derive(Clone, Copy)]
pub struct Theme {
    pub dark: bool,

    /// Fond de fenêtre.
    pub bg: Rgba,
    /// Cartes, barre du haut, barre de lecture.
    pub surface: Rgba,
    /// Champs de recherche, survols.
    pub surface2: Rgba,
    /// Carte mise en avant, ligne en lecture.
    pub highlight: Rgba,
    /// Carte mise en avant plus claire, morceaux à venir.
    pub highlight2: Rgba,
    /// Badge de format (« FLAC », « LOSSLESS »).
    pub chip: Rgba,

    pub text: Rgba,
    pub muted: Rgba,
    pub muted2: Rgba,

    pub accent: Rgba,
    /// Une seconde teinte, pour les dégradés de pochette.
    pub accent2: Rgba,
    /// Texte posé sur l'accent.
    pub accent_ink: Rgba,

    pub line: Rgba,
    pub line2: Rgba,
    pub danger: Rgba,
    /// Survol d'une ligne : le texte à 6 % sur le fond.
    pub hover: Rgba,
    /// Fond sous une pochette qui charge.
    pub cover_bg: Rgba,

    pub radius: f32,
    pub soft: f32,
    pub md: f32,
    pub lg: f32,
    /// Taille de base du texte (1 rem), en pixels.
    pub rem: f32,
    /// Famille choisie dans les réglages.
    pub family_name: &'static str,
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

/// Une palette : les six teintes de fond, le texte et l'accent, en sombre et en clair.
struct Pal {
    bg: u32,
    surface: u32,
    surface2: u32,
    highlight: u32,
    highlight2: u32,
    chip: u32,
    text: u32,
    muted: u32,
    muted2: u32,
    accent: u32,
    accent2: u32,
    ink: u32,
    /// Couleur de base des traits (les transparences sont appliquées par `Theme`).
    line_base: u32,
}

/// Carbon & Lime : la palette des maquettes.
const CARBON: (Pal, Pal) = (
    Pal {
        bg: 0x101214,
        surface: 0x151719,
        surface2: 0x181c1b,
        highlight: 0x20291f,
        highlight2: 0x262e22,
        chip: 0x262b27,
        text: 0xf3f5ef,
        muted: 0xa2aba3,
        muted2: 0x8a938b,
        accent: 0xd4f77d,
        accent2: 0xa8d45c,
        ink: 0x101214,
        line_base: 0xffffff,
    },
    Pal {
        bg: 0xf7f8f4,
        surface: 0xffffff,
        surface2: 0xf0f2ec,
        highlight: 0xeaf1dc,
        highlight2: 0xe0ead0,
        chip: 0xe8ebe3,
        text: 0x141614,
        muted: 0x5f665f,
        muted2: 0x6f766f,
        accent: 0x6c8e1f,
        accent2: 0x93b04a,
        ink: 0xffffff,
        line_base: 0x0f110f,
    },
);

/// Ember : la même structure, accent ambre et fonds chauds.
const EMBER: (Pal, Pal) = (
    Pal {
        bg: 0x14110f,
        surface: 0x1a1714,
        surface2: 0x1e1a16,
        highlight: 0x2b231a,
        highlight2: 0x33291e,
        chip: 0x2a241f,
        text: 0xf7f1ea,
        muted: 0xa89e94,
        muted2: 0x766c63,
        accent: 0xf5c56b,
        accent2: 0xe0a44f,
        ink: 0x1a1409,
        line_base: 0xffffff,
    },
    Pal {
        bg: 0xfaf6f0,
        surface: 0xffffff,
        surface2: 0xf4efe7,
        highlight: 0xf6ead4,
        highlight2: 0xefdfc2,
        chip: 0xefe8de,
        text: 0x1a1512,
        muted: 0x6b6058,
        muted2: 0x8a7f75,
        accent: 0x9a6212,
        accent2: 0xbb8235,
        ink: 0xffffff,
        line_base: 0x1a1512,
    },
);

/// Iris : la même structure, accent violet et fonds froids.
const IRIS: (Pal, Pal) = (
    Pal {
        bg: 0x0f1014,
        surface: 0x14161a,
        surface2: 0x181a1f,
        highlight: 0x232335,
        highlight2: 0x2b2b40,
        chip: 0x252633,
        text: 0xf1f1f7,
        muted: 0x9a9aab,
        muted2: 0x6e6e80,
        accent: 0xc4b5fd,
        accent2: 0xa18bfc,
        ink: 0x14101f,
        line_base: 0xffffff,
    },
    Pal {
        bg: 0xf6f5fb,
        surface: 0xffffff,
        surface2: 0xf0eff8,
        highlight: 0xeae7fb,
        highlight2: 0xdfdaf5,
        chip: 0xe9e7f2,
        text: 0x16131f,
        muted: 0x605c72,
        muted2: 0x817c93,
        accent: 0x6a4fd1,
        accent2: 0x8f74e8,
        ink: 0xffffff,
        line_base: 0x16131f,
    },
);

/// Les palettes proposées dans les réglages, avec les couleurs de leur vignette.
pub const PALETTES: [(&str, &str, [u32; 3]); 3] = [
    ("carbon", "Carbon", [0x101214, 0xd4f77d, 0x20291f]),
    ("ember", "Ember", [0x14110f, 0xf5c56b, 0x2b231a]),
    ("iris", "Iris", [0x0f1014, 0xc4b5fd, 0x232335]),
];

/// Comment lire les anciennes valeurs des réglages (« nuit », « aurore »…).
pub fn palette_id(name: &str) -> &'static str {
    match name {
        "ember" => "ember",
        "iris" => "iris",
        // Les palettes d'Écho n'existent plus : Carbon est la nouvelle identité.
        _ => "carbon",
    }
}

impl Theme {
    /// `palette` : carbon, ember, iris. `radius` : le réglage « coins arrondis ».
    /// `text_size` : petit, normal, grand.
    pub fn new(palette: &str, dark: bool, radius: u32, text_size: &str) -> Self {
        Self::with_zoom(palette, dark, radius, text_size, 100, "geist")
    }

    /// Comme `new`, avec le zoom de l'interface et la famille de police choisis.
    pub fn with_zoom(palette: &str, dark: bool, radius: u32, text_size: &str, zoom: u32, font: &str) -> Self {
        let set = match palette_id(palette) {
            "ember" => EMBER,
            "iris" => IRIS,
            _ => CARBON,
        };
        let p = if dark { set.0 } else { set.1 };
        let (line_a, line2_a) = if dark { (0.07, 0.13) } else { (0.09, 0.16) };
        let radius = radius as f32;
        let text = hex(p.text);
        let surface = hex(p.surface);
        Theme {
            dark,
            bg: hex(p.bg),
            surface,
            surface2: hex(p.surface2),
            highlight: hex(p.highlight),
            highlight2: hex(p.highlight2),
            chip: hex(p.chip),
            text,
            muted: hex(p.muted),
            muted2: hex(p.muted2),
            accent: hex(p.accent),
            accent2: hex(p.accent2),
            accent_ink: hex(p.ink),
            line: alpha(hex(p.line_base), line_a),
            line2: alpha(hex(p.line_base), line2_a),
            danger: if dark { hex(0xf87171) } else { hex(0xdc2626) },
            hover: alpha(text, 0.06),
            cover_bg: mix(text, surface, 0.07),
            radius,
            soft: radius * 0.83,
            md: radius * 1.17,
            lg: radius * 1.5,
            rem: match text_size {
                "petit" => 13.8,
                "grand" => 16.4,
                _ => 15.0,
            } * (zoom.clamp(80, 150) as f32 / 100.0),
            family_name: if font == "system" { "system-ui" } else { "Geist" },
        }
    }

    /// Taille en pixels pour un texte exprimé en rem (comme dans la feuille de style).
    pub fn rem(&self, factor: f32) -> f32 {
        self.rem * factor
    }

    // ------------------------------------------------------------ échelle typographique

    /// « Your library » : le grand titre d'une page.
    pub fn display(&self) -> f32 {
        self.rem(2.27)
    }

    /// « Back in rotation » : le titre d'une section.
    pub fn section(&self) -> f32 {
        self.rem(1.6)
    }

    /// Le titre d'une carte, d'une ligne de morceau.
    pub fn body(&self) -> f32 {
        self.rem(0.94)
    }

    /// Métadonnées d'une carte.
    pub fn meta(&self) -> f32 {
        self.rem(0.87)
    }

    /// « COLLECTION », « PLAYLISTS » : un libellé de groupe.
    pub fn label(&self) -> f32 {
        self.rem(0.73)
    }

    /// Temps, positions, nombres alignés.
    pub fn mono(&self) -> f32 {
        self.rem(0.8)
    }

    /// Famille des nombres et des durées.
    pub fn mono_family(&self) -> &'static str {
        "Geist Mono"
    }

    /// La famille du texte : Geist, ou la police du système si on la préfère.
    pub fn family(&self) -> &'static str {
        self.family_name
    }
}
