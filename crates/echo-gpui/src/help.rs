//! L'aide de la recherche avancée : la fenêtre du bouton « ? » (`openSearchHelp`, app.js).

use crate::app::Echo;
use crate::ui::*;
use gpui::{deferred, div, prelude::*, px, AnyElement, BoxShadow, Context, FontWeight, MouseButton, MouseDownEvent, SharedString};

const HELP: [(&str, &str); 9] = [
    ("artist:ninho", "the artist, features included"),
    ("title:\"letter to\"", "quotes keep the spaces"),
    ("album:destin", "or genre:rap"),
    ("year>2018", "or year:2010-2015"),
    ("duration<3:00", "or duration>5m"),
    ("plays>10", "most played"),
    ("added<30d", "added this month (w, m, y)"),
    ("is:favorite", "or is:clip, is:never"),
    ("-live", "excludes a word (or -artist:x)"),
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
                        this.page_focus = false;
                        // La recherche globale a changé : on montre ses résultats.
                        if this.view != crate::app::View::Search {
                            this.remember();
                            this.view = crate::app::View::Search;
                        }
                        this.refilter();
                        cx.notify();
                    }))
                    .child(div().flex_none().text_size(px(th.rem(0.8))).text_color(th.accent).font_family("monospace").child(code))
                    .child(div().min_w_0().text_size(px(th.rem(0.74))).text_color(th.muted).child(desc)),
            );
        }
        let hint = |text: &str| div().text_size(px(th.rem(0.74))).text_color(th.muted).line_height(gpui::relative(1.4)).child(SharedString::from(text.to_string()));
        let panel = div()
            .occlude()
            .id("help-panel")
            .absolute()
            .right(px(right))
            .top(px(top.min(vh - 120.0)))
            .w(px(width))
            .max_h(px(vh - 24.0))
            // Une aide plus haute que l'écran défile, elle aussi.
            .overflow_y_scroll()
            .pad4(16.0, 12.0, 16.0, 14.0)
            .rounded(px(th.md))
            .bg(th.surface)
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
                    .child(div().font_weight(FontWeight::SEMIBOLD).text_size(px(th.rem(0.95))).child("Advanced search"))
                    .child(icon_btn(&th, "help-close", "close", 16.0, false).on_click(cx.listener(|this, _e, _w, cx| {
                        this.help_open = false;
                        cx.notify();
                    }))),
            )
            .child(hint("Combine filters separated by spaces: all of them must match. Click an example to add it."))
            .child(list)
            .child(hint("A search can be saved as a smart playlist: it fills itself, even with songs added later."));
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
