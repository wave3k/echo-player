//! Petits éléments d'interface réutilisables : icônes, boutons, interrupteurs, curseurs,
//! infobulles. Les valeurs viennent de `theme.rs`.

use crate::theme::{alpha, Theme};
use gpui::{
    canvas, div, prelude::*, px, svg, AnyView, App, Bounds, Context, Div, ElementId, FontWeight, Hsla, Pixels, Render, SharedString,
    Stateful, Styled, Svg, Window,
};
use std::cell::Cell;
use std::rc::Rc;

/// Des mesures en pixels arbitraires (la feuille de style en utilise beaucoup), là où
/// GPUI n'offre que l'échelle de Tailwind.
pub trait Measure: Styled + Sized {
    fn gap_of(mut self, v: f32) -> Self {
        let g = px(v);
        self.style().gap.width = Some(g.into());
        self.style().gap.height = Some(g.into());
        self
    }
    fn pad4(mut self, l: f32, t: f32, r: f32, b: f32) -> Self {
        let s = self.style();
        s.padding.left = Some(px(l).into());
        s.padding.top = Some(px(t).into());
        s.padding.right = Some(px(r).into());
        s.padding.bottom = Some(px(b).into());
        self
    }
    fn pad_xy(self, x: f32, y: f32) -> Self {
        self.pad4(x, y, x, y)
    }
    fn mar4(mut self, l: f32, t: f32, r: f32, b: f32) -> Self {
        let s = self.style();
        s.margin.left = Some(px(l).into());
        s.margin.top = Some(px(t).into());
        s.margin.right = Some(px(r).into());
        s.margin.bottom = Some(px(b).into());
        self
    }
    fn mt_of(mut self, v: f32) -> Self {
        self.style().margin.top = Some(px(v).into());
        self
    }
    fn mb_of(mut self, v: f32) -> Self {
        self.style().margin.bottom = Some(px(v).into());
        self
    }
}
impl<T: Styled + Sized> Measure for T {}

/// Une icône (Hugeicons), dessinée dans la couleur donnée.
pub fn icon(name: &str, size: f32, color: impl Into<Hsla>) -> Svg {
    svg().path(SharedString::from(format!("icons/{name}.svg"))).size(px(size)).flex_none().text_color(color)
}

/// Une icône qui change de couleur quand on survole le groupe `group` de son parent.
pub fn icon_hover(name: &str, size: f32, color: impl Into<Hsla>, hover: impl Into<Hsla>, group: &'static str) -> Stateful<Svg> {
    let hover = hover.into();
    icon(name, size, color).id(SharedString::from(format!("{group}-{name}"))).group_hover(group, move |s| s.text_color(hover))
}

/// Une image qui remplit sa case en gardant ses proportions (« cover »). GPUI ne rogne pas
/// l'image aux coins arrondis du cadre : le rayon se donne à l'image elle-même.
pub fn fit_img(path: &std::path::PathBuf, radius: f32) -> gpui::Img {
    use gpui::StyledImage;
    gpui::img(path.clone()).size_full().object_fit(gpui::ObjectFit::Cover).rounded(px(radius))
}

/// `.icon-btn` : carré de 34 px, couleur atténuée, survol plus marqué.
pub fn icon_btn(th: &Theme, id: impl Into<ElementId>, name: &str, icon_size: f32, on: bool) -> Stateful<Div> {
    icon_btn_px(th, id, name, icon_size, on, 34.0)
}

/// `.icon-btn` d'une autre taille (40 px dans la disposition compacte).
pub fn icon_btn_px(th: &Theme, id: impl Into<ElementId>, name: &str, icon_size: f32, on: bool, side: f32) -> Stateful<Div> {
    let line = th.line;
    let b = div().id(id).group("ib").flex().items_center().justify_center().size(px(side)).flex_none().rounded(px(th.soft)).cursor_pointer().hover(move |s| s.bg(line));
    if on {
        b.child(icon(name, icon_size, th.accent))
    } else {
        b.child(icon_hover(name, icon_size, th.muted, th.text, "ib"))
    }
}

/// `.ctl` : bouton rond de la barre de lecture.
/// Le texte d'une infobulle. GPUI n'expose pas de libellé accessible : c'est
/// l'infobulle qui donne son nom à un bouton-icône.
struct Hint {
    th: Theme,
    text: SharedString,
}

impl Render for Hint {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let th = self.th;
        div()
            .pad_xy(10.0, 6.0)
            .rounded(px(th.soft))
            .bg(th.surface2)
            .border_1()
            .border_color(th.line2)
            .text_color(th.text)
            .text_size(px(th.rem(0.78)))
            .child(self.text.clone())
    }
}

/// Le constructeur d'une infobulle, à passer à `.tooltip(...)`.
/// `ctl(&th, "play", ...).tooltip(hint(&th, "Play / pause"))`
pub fn hint(th: &Theme, text: &'static str) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let th = *th;
    move |_window, app| AnyView::from(app.new(|_| Hint { th, text: SharedString::from(text.to_string()) }))
}

pub fn ctl(th: &Theme, id: impl Into<ElementId>, name: &str, icon_size: f32, on: bool) -> Stateful<Div> {
    let line = th.line;
    let b = div().id(id).group("ctl").flex().items_center().justify_center().size(px(36.0)).flex_none().rounded_full().cursor_pointer().hover(move |s| s.bg(line));
    if on {
        b.child(icon(name, icon_size, th.accent))
    } else {
        b.child(icon_hover(name, icon_size, th.muted, th.text, "ctl"))
    }
}

/// `.ctl-play` : le gros bouton lecture/pause de la barre.
pub fn ctl_play(th: &Theme, id: impl Into<ElementId>, playing: bool) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(44.0))
        .flex_none()
        .rounded_full()
        .cursor_pointer()
        .bg(th.accent)
        .text_color(th.accent_ink)
        .child(icon(if playing { "pause_fill" } else { "play_fill" }, 18.0, th.accent_ink))
}

/// `.ghost-btn` : bouton à contour (icône et texte).
pub fn ghost_btn(th: &Theme, id: impl Into<ElementId>, name: Option<&str>, label: &str, small: bool) -> Stateful<Div> {
    let (text, line) = (th.text, th.line);
    let mut b = div()
        .id(id)
        .group("ghost")
        .flex()
        .items_center()
        .justify_center()
        .gap_of(7.0)
        .flex_none()
        .rounded(px(th.soft))
        .border_1()
        .border_color(th.line)
        .cursor_pointer()
        .text_color(th.muted)
        .text_size(px(th.rem(0.84)))
        .whitespace_nowrap()
        .hover(move |s| s.bg(line).text_color(text));
    b = if small { b.pad_xy(10.0, 5.0).text_size(px(th.rem(0.78))) } else { b.pad_xy(12.0, 8.0) };
    if let Some(name) = name {
        b = b.child(icon_hover(name, if small { 14.0 } else { 15.0 }, th.muted, th.text, "ghost"));
    }
    b.child(SharedString::from(label.to_string()))
}

/// `.primary-btn`.
pub fn primary_btn(th: &Theme, id: impl Into<ElementId>, name: Option<&str>, label: &str) -> Stateful<Div> {
    let mut b = div()
        .id(id)
        .flex()
        .items_center()
        .gap_of(8.0)
        .pad_xy(18.0, 11.0)
        .rounded(px(th.soft))
        .cursor_pointer()
        .bg(th.accent)
        .text_color(th.accent_ink)
        .text_size(px(th.rem(0.95)))
        .whitespace_nowrap();
    if let Some(name) = name {
        b = b.child(icon(name, 15.0, th.accent_ink));
    }
    b.child(SharedString::from(label.to_string()))
}

/// `.switch` : interrupteur de 40 × 23 px.
pub fn switch(th: &Theme, id: impl Into<ElementId>, on: bool) -> Stateful<Div> {
    div()
        .id(id)
        .relative()
        .w(px(40.0))
        .h(px(23.0))
        .flex_none()
        .rounded(px(20.0))
        .cursor_pointer()
        .bg(if on { th.accent } else { th.line2 })
        .child(
            div()
                .absolute()
                .top(px(3.0))
                .left(px(if on { 20.0 } else { 3.0 }))
                .size(px(17.0))
                .rounded_full()
                .bg(if on { th.accent_ink } else { th.muted2 }),
        )
}

/// `.seg` : une rangée de choix, un seul actif. Chaque élément est rendu par `item`.
pub fn seg_frame(th: &Theme) -> Div {
    div().flex().flex_none().bg(th.bg).border_1().border_color(th.line).rounded(px(th.soft)).p(px(3.0))
}

/// Un bouton de `.seg`.
pub fn seg_item(th: &Theme, id: impl Into<ElementId>, label: &str, on: bool) -> Stateful<Div> {
    let (text, hover) = (th.text, th.hover);
    let b = div()
        .id(id)
        .rounded(px(th.soft))
        .pad_xy(12.0, 6.0)
        .cursor_pointer()
        .text_size(px(th.rem(0.82)))
        .whitespace_nowrap();
    if on {
        b.bg(th.accent).text_color(th.accent_ink)
    } else {
        b.text_color(th.muted).hover(move |s| s.bg(hover).text_color(text))
    }
    .child(SharedString::from(label.to_string()))
}

/// `.chip`.
pub fn chip(th: &Theme, id: impl Into<ElementId>, label: &str, on: bool) -> Stateful<Div> {
    let b = div()
        .id(id)
        .pad_xy(12.0, 5.0)
        .rounded(px(20.0))
        .border_1()
        .cursor_pointer()
        .text_size(px(th.rem(0.8)))
        .whitespace_nowrap();
    if on {
        b.border_color(alpha(th.accent, 0.45)).bg(alpha(th.accent, 0.14)).text_color(th.accent)
    } else {
        b.border_color(th.line2).text_color(th.muted)
    }
    .child(SharedString::from(label.to_string()))
}

/// Mémorise l'emplacement d'un élément à l'écran : sert aux curseurs, qui doivent savoir
/// où l'on a cliqué par rapport à leur largeur.
#[derive(Clone, Default)]
pub struct Spot(pub Rc<Cell<Bounds<Pixels>>>);

impl Spot {
    /// Un élément invisible qui remplit son parent et note sa place.
    pub fn marker(&self) -> impl IntoElement {
        let cell = self.0.clone();
        canvas(move |bounds, _, _| cell.set(bounds), |_, _, _, _| {}).absolute().size_full()
    }

    /// Où est `x` (position de la souris), de 0 à 1, dans la largeur de l'élément.
    pub fn ratio(&self, x: Pixels) -> f32 {
        let b = self.0.get();
        let w: f32 = b.size.width.into();
        if w <= 0.0 {
            return 0.0;
        }
        let dx: f32 = (x - b.origin.x).into();
        (dx / w).clamp(0.0, 1.0)
    }
}

/// `.bar` et `input[type=range]` : une piste de 4 px remplie jusqu'à `ratio`.
/// La zone cliquable est plus haute que la piste (la souris n'a pas à viser 4 px).
pub fn slider_track(th: &Theme, id: impl Into<ElementId>, ratio: f32, spot: &Spot) -> Stateful<Div> {
    slider_between(th, id, 0.0, ratio, spot)
}

/// Un curseur rempli entre `from` et `to` (le milieu pour la tonalité et le volume), de 0 à 1.
pub fn slider_between(th: &Theme, id: impl Into<ElementId>, from: f32, to: f32, spot: &Spot) -> Stateful<Div> {
    let (lo, hi) = (from.min(to).clamp(0.0, 1.0), from.max(to).clamp(0.0, 1.0));
    let r = to.clamp(0.0, 1.0);
    div()
        .id(id)
        .group("slider")
        .relative()
        .flex_1()
        .h(px(18.0))
        .cursor_pointer()
        .child(spot.marker())
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(7.0))
                .h(px(4.0))
                .rounded(px(4.0))
                .bg(th.line2)
                .child(div().absolute().top_0().h_full().left(gpui::relative(lo)).w(gpui::relative(hi - lo)).rounded(px(4.0)).bg(th.accent)),
        )
        .child(
            div()
                .absolute()
                .top(px(2.0))
                .left(gpui::relative(r))
                .ml(px(-7.0))
                .size(px(14.0))
                .rounded_full()
                .bg(th.text)
                .opacity(0.0)
                .group_hover("slider", |s| s.opacity(1.0)),
        )
}

/// `.view-title`.
pub fn view_title(th: &Theme, text: &str) -> Div {
    div().text_size(px(th.rem(1.45))).font_weight(FontWeight::SEMIBOLD).child(SharedString::from(text.to_string()))
}

pub fn mmss(ms: u64) -> String {
    let s = ms / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

/// `.icon-btn.play` : le rond d'accent de la disposition compacte.
pub fn icon_play(th: &Theme, id: impl Into<ElementId>, playing: bool, icon_size: f32, side: f32) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(side))
        .flex_none()
        .rounded_full()
        .cursor_pointer()
        .bg(th.accent)
        .child(icon(if playing { "pause_fill" } else { "play_fill" }, icon_size, th.accent_ink))
}
