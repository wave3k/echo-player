//! Disposition compacte : le carrousel de pochettes, le titre, le curseur, sept boutons et
//! le dock. Porté de `renderCarousel` (app.js) et de la section 5 de styles.css.

use crate::app::{Echo, Now, Sheet};
use crate::theme::alpha;
use crate::ui::*;
use crate::views::cover_box;
use gpui::{div, linear_color_stop, linear_gradient, prelude::*, px, AnyElement, BoxShadow, Context, FontWeight, MouseButton, MouseDownEvent, MouseMoveEvent};

impl Echo {
    fn carousel(&self, cx: &mut Context<Self>, playing: bool) -> AnyElement {
        let th = self.th;
        let total = self.queue.len();
        let pos = self.current_pos().unwrap_or(0) as i64;
        let mut row = div().flex().items_center().justify_center().gap_of(18.0).w_full();
        if total == 0 {
            // Rien en file : une pochette vide au centre.
            row = row.child(div().size(px(190.0)).flex_none().rounded(px(th.md)).bg(th.panel2).flex().items_center().justify_center().child(icon("note3", 40.0, th.muted2)));
        } else {
            // Nombre impair de pochettes pour que celle du morceau en cours reste centrée.
            let slots: i64 = if total >= 5 { 5 } else if total >= 3 { if total.is_multiple_of(2) { 3 } else { total as i64 } } else { 1 };
            for off in -(slots - 1) / 2..=(slots - 1) / 2 {
                let index = (pos + off).rem_euclid(total as i64) as usize;
                let it = &self.items[self.queue[index]];
                let now = off == 0;
                let size = if now { 190.0 } else if off.abs() == 1 { 138.0 } else { 104.0 };
                let mut cover = cover_box(&th, it.cover.as_ref(), size, th.md);
                if now {
                    cover = cover.relative().shadow(vec![BoxShadow {
                        color: gpui::hsla(0.0, 0.0, 0.0, if th.dark { 0.45 } else { 0.22 }),
                        offset: gpui::point(px(0.0), px(20.0)),
                        blur_radius: px(46.0),
                        spread_radius: px(0.0),
                    }]);
                    if playing {
                        cover = cover.child(div().absolute().left_0().right_0().bottom(px(10.0)).flex().justify_center().opacity(0.9).child(icon("waveform", 22.0, gpui::white())));
                    }
                }
                let cell = div()
                    .id(("car", (off + 2) as usize))
                    .flex_none()
                    .cursor_pointer()
                    .child(cover)
                    .on_click(cx.listener(move |this, _e, _w, cx| {
                        if now {
                            this.toggle_play();
                        } else {
                            this.play_at(index);
                        }
                        cx.notify();
                    }));
                row = row.child(if now { cell } else { cell.opacity(if th.dark { 0.42 } else { 0.72 }).hover(|s| s.opacity(0.8)) });
            }
        }
        // Le masque d'origine fond les bords : deux dégradés vers la couleur du fond.
        let fade = |left: bool| {
            let (a, b) = (th.bg, alpha(th.bg, 0.0));
            let g = if left { linear_gradient(90.0, linear_color_stop(a, 0.0), linear_color_stop(b, 1.0)) } else { linear_gradient(90.0, linear_color_stop(b, 0.0), linear_color_stop(a, 1.0)) };
            let d = div().absolute().top_0().bottom_0().w(gpui::relative(0.12)).bg(g);
            if left { d.left_0() } else { d.right_0() }
        };
        div()
            .relative()
            .w_full()
            .overflow_hidden()
            .pad4(0.0, 50.0, 0.0, 62.0)
            .mar4(0.0, -16.0, 0.0, -44.0)
            .child(row)
            .child(fade(true))
            .child(fade(false))
            .into_any_element()
    }

    pub fn compact_view(&self, cx: &mut Context<Self>, now: &Now, vw: f32, vh: f32) -> AnyElement {
        let th = self.th;
        let current = self.current_row();
        let it = current.map(|i| &self.items[i]);
        let title = it.map(|i| i.title.clone()).unwrap_or_else(|| "Rien en cours".into());
        let artist = it.map(|i| i.artist.clone()).unwrap_or_else(|| "Choisis un morceau dans ta bibliothèque".into());
        let ratio = if now.duration_ms > 0 { (now.position_ms as f32 / now.duration_ms as f32).clamp(0.0, 1.0) } else { 0.0 };
        let low = vh < 620.0;

        let top = div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_of(10.0)
                    .child(
                        div()
                            .size(px(28.0))
                            .rounded(px(th.soft))
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(linear_gradient(140.0, linear_color_stop(th.accent, 0.0), linear_color_stop(th.accent2, 1.0)))
                            .child(icon("waveform", 15.0, gpui::white())),
                    )
                    .child(div().text_size(px(th.rem(0.98))).font_weight(FontWeight::SEMIBOLD).child("Écho")),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_of(6.0)
                    .child(icon_btn(&th, "comp-theme", "moon", 18.0, false).on_click(cx.listener(|this, _e, _w, cx| this.toggle_theme(cx))))
                    .child(icon_btn(&th, "comp-settings", "settings", 18.0, false).on_click(cx.listener(|this, _e, _w, cx| {
                        this.sheet = Some(Sheet::Settings);
                        cx.notify();
                    }))),
            );

        let wide = 560.0f32.min(vw * 0.62);
        let titles = div()
            .flex()
            .flex_col()
            .items_center()
            .w_full()
            .child(div().max_w(px(720.0f32.min(vw * 0.9))).truncate().text_center().mt_of(if low { 10.0 } else { 26.0 }).text_size(px(th.rem(if low { 1.4 } else { 1.9 }))).font_weight(FontWeight::SEMIBOLD).child(title))
            .child(div().max_w(px(720.0f32.min(vw * 0.9))).truncate().text_center().mt_of(5.0).text_size(px(th.rem(0.95))).text_color(th.muted).child(artist));

        let bars = (self.settings.visualizer != "off").then(|| div().flex().justify_center().mt_of(18.0).child(self.spectrum(wide, 40.0)));

        let progress = div()
            .flex()
            .flex_col()
            .w(px(wide))
            .mt_of(24.0)
            .child(
                slider_track(&th, "seek", ratio, &self.seek_spot)
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, ev: &MouseDownEvent, _w, _cx| this.seek_to(this.seek_spot.ratio(ev.position.x))))
                    .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _w, _cx| {
                        if ev.pressed_button == Some(MouseButton::Left) {
                            this.seek_to(this.seek_spot.ratio(ev.position.x));
                        }
                    })),
            )
            .child(div().flex().justify_between().mt_of(6.0).text_size(px(th.rem(0.74))).text_color(th.muted2).child(mmss(now.position_ms)).child(mmss(now.duration_ms)));

        let controls = div()
            .flex()
            .items_center()
            .justify_center()
            .gap_of(26.0)
            .mt_of(if low { 10.0 } else { 22.0 })
            .child(icon_btn_px(&th, "comp-queue", "queue", 19.0, false, 40.0).on_click(cx.listener(|this, _e, _w, cx| {
                this.sheet = Some(Sheet::Queue);
                cx.notify();
            })))
            .child(icon_btn_px(&th, "comp-shuffle", "shuffle", 19.0, self.shuffle, 40.0).on_click(cx.listener(|this, _e, _w, cx| {
                let on = !this.shuffle;
                this.set_shuffle(on);
                cx.notify();
            })))
            .child(icon_btn_px(&th, "comp-prev", "prev", 22.0, false, 40.0).on_click(cx.listener(|this, _e, _w, _cx| {
                if let Some(p) = &this.player {
                    p.step(-1);
                }
            })))
            .child(icon_play(&th, "comp-play", now.playing, 20.0, 46.0).on_click(cx.listener(|this, _e, _w, cx| {
                this.toggle_play();
                cx.notify();
            })))
            .child(icon_btn_px(&th, "comp-next", "next", 22.0, false, 40.0).on_click(cx.listener(|this, _e, _w, _cx| {
                if let Some(p) = &this.player {
                    p.step(1);
                }
            })))
            .child(icon_btn_px(&th, "comp-lyrics", "mic", 19.0, self.lyrics_open, 40.0).on_click(cx.listener(|this, _e, _w, cx| {
                this.lyrics_open = !this.lyrics_open;
                cx.notify();
            })))
            .child(
                icon_btn_px(&th, "comp-sound", "gauge", 19.0, self.sound_effect(), 40.0)
                    .relative()
                    .child(self.sound_spot.marker())
                    .children(self.sound_badge())
                    .on_click(cx.listener(|this, _e, _w, cx| {
                        this.toggle_sound();
                        cx.notify();
                    })),
            );

        let dock = div().flex().justify_center().child(
            div()
                .flex()
                .items_center()
                .gap_of(24.0)
                .pad_xy(24.0, 10.0)
                .rounded(px(th.lg))
                .bg(th.panel)
                .border_1()
                .border_color(th.line)
                .shadow(vec![BoxShadow { color: gpui::hsla(0.0, 0.0, 0.0, 0.3), offset: gpui::point(px(0.0), px(10.0)), blur_radius: px(30.0), spread_radius: px(0.0) }])
                .child(icon_btn(&th, "dock-listen", "home", 19.0, self.sheet.is_none()).on_click(cx.listener(|this, _e, _w, cx| {
                    this.sheet = None;
                    cx.notify();
                })))
                .child(icon_btn(&th, "dock-search", "search", 19.0, false).on_click(cx.listener(|this, _e, _w, cx| {
                    this.sheet = Some(Sheet::Library);
                    this.search_focus = true;
                    cx.notify();
                })))
                .child(icon_btn(&th, "dock-library", "library", 19.0, self.sheet == Some(Sheet::Library)).on_click(cx.listener(|this, _e, _w, cx| {
                    this.sheet = Some(Sheet::Library);
                    cx.notify();
                })))
                .child(icon_btn(&th, "dock-playlists", "playlist", 19.0, self.sheet == Some(Sheet::Playlists)).on_click(cx.listener(|this, _e, _w, cx| {
                    this.sheet = Some(Sheet::Playlists);
                    cx.notify();
                })))
                .child(icon_btn(&th, "dock-settings", "settings", 19.0, self.sheet == Some(Sheet::Settings)).on_click(cx.listener(|this, _e, _w, cx| {
                    this.sheet = Some(Sheet::Settings);
                    cx.notify();
                })))
                .child(icon_btn(&th, "dock-volume", if self.muted { "volume_mute" } else { "volume_high" }, 19.0, self.muted).on_click(cx.listener(|this, _e, _w, cx| {
                    this.muted = !this.muted;
                    this.apply_volume();
                    cx.notify();
                }))),
        );

        div()
            .flex()
            .flex_col()
            .size_full()
            .pad4(26.0, if low { 10.0 } else { 18.0 }, 26.0, if low { 10.0 } else { 16.0 })
            .child(top)
            .child(div().flex_1())
            .child(self.carousel(cx, now.playing))
            .child(titles)
            .children(bars)
            .child(div().flex().justify_center().child(progress))
            .child(controls)
            .child(div().flex_1())
            .child(dock)
            .into_any_element()
    }
}
