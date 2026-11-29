//! Le visualiseur (barres ou courbe) vit dans sa propre vue : il se redessine à 20 images par
//! seconde, séparé du reste de l'interface.

use crate::app::Now;
use crate::theme::{alpha, mix, Theme};
use crate::ui::*;
use gpui::{div, prelude::*, px, Context, Div, IntoElement, Render, Window};
use std::sync::{Arc, Mutex};

pub struct Visual {
    pub now: Arc<Mutex<Now>>,
    pub shown: Vec<f32>,
    pub th: Theme,
    pub wave: bool,
    pub w: f32,
    pub h: f32,
}

impl Visual {
    pub fn new(now: Arc<Mutex<Now>>, th: Theme) -> Self {
        Visual { now, shown: vec![0.0; 32], th, wave: false, w: 200.0, h: 46.0 }
    }

    /// Spectre lissé : montée franche mais amortie, descente lente.
    pub fn smooth(&mut self) {
        let target = self.now.lock().map(|n| n.bands.clone()).unwrap_or_default();
        for (i, v) in self.shown.iter_mut().enumerate() {
            let t = target.get(i).copied().unwrap_or(0) as f32 / 255.0;
            *v += (t - *v) * if t > *v { 0.5 } else { 0.15 };
        }
    }

    fn wave(&self) -> Div {
        let (th, width, height) = (self.th, self.w, self.h);
        let n = self.shown.len().max(2);
        let step = width / (n as f32 - 1.0);
        // Une barre verticale par bande, jointes par un trait : lisible et bon marché.
        let mut row = div().relative().w(px(width)).h(px(height));
        for (i, v) in self.shown.iter().enumerate() {
            let x = i as f32 * step;
            let h = (v * height * 0.9).max(2.0);
            row = row.child(div().absolute().left(px(x)).bottom(px(0.0)).w(px((step * 0.55).max(2.0))).h(px(h)).rounded(px(1.5)).bg(alpha(th.accent, 0.55)));
        }
        row
    }

    fn bars(&self) -> Div {
        let (th, width, height) = (self.th, self.w, self.h);
        let n = self.shown.len();
        let gap = (width / n as f32 / 4.0).round().max(2.0);
        let bar = (width - gap * (n as f32 - 1.0)) / n as f32;
        let radius = (bar / 2.0).min(3.0);
        div().flex().items_end().gap_of(gap).h(px(height)).children(self.shown.iter().enumerate().map(|(i, v)| {
            let t = i as f32 / (n as f32 - 1.0);
            let c = mix(th.accent2, th.accent, t);
            div().w(px(bar)).h(px((v * height * 0.95).max(2.0))).rounded_tl(px(radius)).rounded_tr(px(radius)).bg(alpha(c, 0.75))
        }))
    }
}

impl Render for Visual {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let art = if self.wave { self.wave() } else { self.bars() };
        div().w(px(self.w)).h(px(self.h)).opacity(0.6).child(art)
    }
}
