//! Les feuilles : bibliothèque, playlists, réglages et file d'attente, posées au-dessus des
//! dispositions compacte et minimaliste (`.sheet` de styles.css).

use crate::app::{Echo, Sheet};
use crate::theme::alpha;
use crate::ui::*;
use gpui::{div, prelude::*, px, BoxShadow, Context, FontWeight, MouseButton, MouseDownEvent, AnyElement};

impl Echo {
    pub fn sheet_layer(&mut self, cx: &mut Context<Self>, vw: f32, vh: f32) -> Option<AnyElement> {
        let sheet = self.sheet?;
        let th = self.th;
        let inner_w = (vw - 68.0).min(1000.0);
        let title = match sheet {
            Sheet::Library => "Bibliothèque",
            Sheet::Playlists => "Playlists",
            Sheet::Settings => "Réglages",
            Sheet::Queue => "File d'attente",
        };
        let body: AnyElement = match sheet {
            Sheet::Library => div().flex().flex_col().size_full().pad4(20.0, 18.0, 20.0, 0.0).child(self.library_view(cx, inner_w + 250.0, true)).into_any_element(),
            Sheet::Playlists => div().flex().flex_col().size_full().pad4(20.0, 18.0, 20.0, 0.0).child(self.playlists_view(cx, true)).into_any_element(),
            Sheet::Queue => div().flex().flex_col().size_full().pad4(20.0, 18.0, 20.0, 0.0).child(self.queue_box(cx, true)).into_any_element(),
            Sheet::Settings => div()
                .flex()
                .size_full()
                .pad4(26.0, 20.0, 26.0, 0.0)
                .gap_of(8.0)
                .child(div().flex().flex_col().w(px(208.0)).flex_none().h_full().child(self.settings_nav(cx)))
                .child(div().flex_1().min_w_0().h_full().child(self.settings_view(cx, inner_w + 16.0, true)))
                .into_any_element(),
        };
        let head = div()
            .flex()
            .items_center()
            .justify_between()
            .pad_xy(18.0, 14.0)
            .border_b_1()
            .border_color(th.line)
            .child(div().text_size(px(th.rem(1.05))).font_weight(FontWeight::SEMIBOLD).child(title))
            .child(icon_btn(&th, "sheet-close", "close", 18.0, false).on_click(cx.listener(|this, _e, _w, cx| {
                this.sheet = None;
                cx.notify();
            })));
        let _ = vh;
        Some(
            div()
                .id("sheet-scrim")
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .p(px(34.0))
                .bg(alpha(th.bg, 0.78))
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _e: &MouseDownEvent, _w, cx| {
                    this.sheet = None;
                    cx.notify();
                }))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .w(px(inner_w))
                        .h_full()
                        .rounded(px(th.lg))
                        .bg(th.panel)
                        .border_1()
                        .border_color(th.line2)
                        .overflow_hidden()
                        .shadow(vec![BoxShadow { color: gpui::hsla(0.0, 0.0, 0.0, 0.4), offset: gpui::point(px(0.0), px(16.0)), blur_radius: px(40.0), spread_radius: px(0.0) }])
                        .on_mouse_down(MouseButton::Left, |_e: &MouseDownEvent, _w, cx| cx.stop_propagation())
                        .child(head)
                        .child(div().flex_1().min_h_0().overflow_hidden().child(body)),
                )
                .into_any_element(),
        )
    }
}
