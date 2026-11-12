//! L'aide de la recherche avancée : la fenêtre du bouton « ? » (`openSearchHelp`, app.js).

use crate::app::Echo;
use crate::ui::*;
use gpui::{deferred, div, prelude::*, px, AnyElement, BoxShadow, Context, FontWeight, MouseButton, MouseDownEvent, SharedString};

const HELP: [(&str, &str); 9] = [
    ("artiste:ninho", "l'artiste, featurings compris"),
    ("titre:\"lettre à\"", "guillemets pour garder les espaces"),
    ("album:destin", "ou genre:rap"),
    ("année>2018", "ou année:2010-2015"),
    ("durée<3:00", "ou durée>5m"),
    ("écoutes>10", "les plus écoutés"),
    ("ajouté<30j", "arrivés ce mois-ci (sem, mois, an)"),
    ("est:favori", "ou est:clip, est:jamais"),
    ("-live", "exclut un mot (ou -artiste:x)"),
];

impl Echo {
    pub fn help_layer(&self, cx: &mut Context<Self>, vw: f32, vh: f32) -> Option<AnyElement> {
        if !self.help_open {
            return None;
        }
        let th = self.th;
        let width = 340.0f32.min(vw - 16.0);
        let b = self.help_spot.0.get();
        let (bx, by, bw, bh): (f32, f32, f32, f32) = (b.origin.x.into(), b.origin.y.into(), b.size.width.into(), b.size.height.into());
        let right = if bw > 0.0 { (vw - (bx + bw)).clamp(8.0, (vw - width - 8.0).max(8.0)) } else { 16.0 };
        let top = if bw > 0.0 { by + bh + 8.0 } else { 80.0 };

        let mut list = div().flex().flex_col().gap_of(2.0).my(px(6.0));
        for (i, &(code, desc)) in HELP.iter().enumerate() {
            let hover = th.hover;
            list = list.child(
                div()
                    .id(("help", i))
                    .flex()
                    .items_baseline()
                    .gap_of(10.0)
                    .pad_xy(8.0, 6.0)
                    .rounded(px(th.soft))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .on_click(cx.listener(move |this, _e, _w, cx| {
                        if !this.query.is_empty() && !this.query.ends_with(' ') {
                            this.query.push(' ');
                        }
                        this.query.push_str(code);
                        this.query_cur = this.query.chars().count();
                        this.search_focus = true;
                        this.refilter();
                        cx.notify();
                    }))
                    .child(div().flex_none().text_size(px(th.rem(0.8))).text_color(th.accent).font_family("monospace").child(code))
                    .child(div().min_w_0().text_size(px(th.rem(0.74))).text_color(th.muted).child(desc)),
            );
        }
        let hint = |text: &str| div().text_size(px(th.rem(0.74))).text_color(th.muted).line_height(gpui::relative(1.4)).child(SharedString::from(text.to_string()));
        let panel = div()
            .absolute()
            .right(px(right))
            .top(px(top.min(vh - 120.0)))
            .w(px(width))
            .pad4(16.0, 12.0, 16.0, 14.0)
            .rounded(px(th.md))
            .bg(th.panel)
            .border_1()
            .border_color(th.line)
            .shadow(vec![BoxShadow { color: gpui::hsla(0.0, 0.0, 0.0, 0.35), offset: gpui::point(px(0.0), px(18.0)), blur_radius: px(44.0), spread_radius: px(0.0) }])
            .on_mouse_down(MouseButton::Left, |_e: &MouseDownEvent, _w, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .mb_of(8.0)
                    .child(div().font_weight(FontWeight::SEMIBOLD).text_size(px(th.rem(0.95))).child("Recherche avancée"))
                    .child(icon_btn(&th, "help-close", "close", 16.0, false).on_click(cx.listener(|this, _e, _w, cx| {
                        this.help_open = false;
                        cx.notify();
                    }))),
            )
            .child(hint("Combine des filtres séparés par des espaces : tous doivent correspondre. Clique un exemple pour l'ajouter."))
            .child(list)
            .child(hint("Une recherche se garde en playlist intelligente : elle se remplit seule, même avec les morceaux ajoutés plus tard."));
        Some(
            deferred(
                div()
                    .id("help-scrim")
                    .absolute()
                    .inset_0()
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _e: &MouseDownEvent, _w, cx| {
                        this.help_open = false;
                        cx.notify();
                    }))
                    .child(panel),
            )
            .with_priority(4)
            .into_any_element(),
        )
    }
}
