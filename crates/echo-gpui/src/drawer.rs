//! Le tiroir de droite, façon Spotify : il glisse depuis la droite, par-dessus la page,
//! et montre la file d'attente, les paroles du morceau, ou ses informations.
//! Ouvert par le bouton de la barre de lecture, refermé par la croix ou Échap.

use crate::app::{Echo, Now};
use crate::pages::quality_badge;
use crate::ui::*;
use echo_core::lyrics::{self, Line};
use gpui::{div, prelude::*, px, AnyElement, Context, FontWeight, MouseButton, SharedString};

/// Largeur du tiroir.
pub const WIDTH: f32 = 340.0;

impl Echo {
    /// Le tiroir complet : en-tête à onglets, puis le contenu de l'onglet.
    pub fn drawer(&self, cx: &mut Context<Self>, now: &Now, vh: f32) -> AnyElement {
        let th = self.th;
        let anim = self.anim();
        let tab = self.right_tab.min(2);

        // Les onglets : Queue / Lyrics / Info.
        let tab_btn = |id: &'static str, label: &'static str, index: usize| {
            let on = tab == index;
            div()
                .id(id)
                .flex_1()
                .flex()
                .justify_center()
                .pb(px(9.0))
                .pt(px(6.0))
                .cursor_pointer()
                .text_size(px(th.meta()))
                .font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                .text_color(if on { th.text } else { th.muted })
                .border_b_2()
                .border_color(if on { th.accent } else { gpui::rgba(0x00000000) })
                .hover(|s| s.text_color(th.text))
                .on_click(cx.listener(move |this, _e, _w, cx| {
                    this.right_tab = index;
                    cx.notify();
                }))
                .child(label)
        };

        let head = div()
            .flex()
            .items_center()
            .gap_of(10.0)
            .px(px(18.0))
            .pt(px(14.0))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_end()
                    .child(tab_btn("drawer-queue", "Queue", 0))
                    .child(tab_btn("drawer-lyrics", "Lyrics", 1))
                    .child(tab_btn("drawer-info", "Info", 2)),
            )
            .child(icon_btn(&th, "drawer-close", "close", 17.0, false).tooltip(hint(&th, "Close (Esc)")).on_click(cx.listener(|this, _e, _w, cx| {
                this.queue_open = false;
                this.settings.queue_open = false;
                echo_core::store::save_settings(&this.dirs.config, &this.settings);
                cx.notify();
            })));

        let body: AnyElement = match tab {
            1 => self.drawer_lyrics(cx, now),
            2 => self.drawer_info(now),
            _ => div().flex().flex_col().flex_1().min_h_0().px(px(14.0)).pb(px(10.0)).child(self.queue_box(cx, false)).into_any_element(),
        };

        let panel = div()
            .id("drawer")
            .occlude()
            .on_mouse_down(MouseButton::Left, cx.listener(|_this, _e, _w, cx| cx.stop_propagation()))
            .flex_none()
            .h_full()
            .w(px(WIDTH))
            .flex()
            .flex_col()
            .bg(th.surface)
            .border_l_1()
            .border_color(th.line)
            .child(head)
            .child(body);

        // Glissement d'entrée depuis la droite, et fondu, si les animations sont actives.
        if anim {
            crate::motion::slide_in(panel, "drawer-open", vh).into_any_element()
        } else {
            panel.into_any_element()
        }
    }

    /// L'onglet Paroles du tiroir : les paroles du morceau, en petit, avec la ligne chantée.
    fn drawer_lyrics(&self, cx: &mut Context<Self>, now: &Now) -> AnyElement {
        let th = self.th;
        let current = self.current_row();
        let (title, artist) = match current.map(|i| &self.items[i]) {
            Some(it) => (it.title.clone(), it.artist.clone()),
            None => (SharedString::from("Nothing playing"), SharedString::new("")),
        };
        let head = div()
            .px(px(18.0))
            .py(px(14.0))
            .child(div().truncate().text_size(px(th.rem(1.0))).font_weight(FontWeight::SEMIBOLD).child(title))
            .child(div().truncate().text_size(px(th.meta())).text_color(th.muted).child(artist));

        let body: AnyElement = match &self.lyrics {
            Some(l) if l.synced.as_ref().is_some_and(|s| !s.is_empty()) => {
                let lines: &Vec<Line> = l.synced.as_ref().unwrap();
                let t = lyrics::lyric_time(&self.lyrics_anchors, now.pos());
                // `t` négatif = avant la première ligne chantée (intro d'un clip) :
                // aucune ligne n'est active.
                let cur = if t < 0 { None } else { lines.iter().rposition(|line| (line.ms as i64) <= t) };
                let from = cur.unwrap_or(0).saturating_sub(2);
                let to = (cur.unwrap_or(0) + 6).min(lines.len());
                div()
                    .id("drawer-lyrics")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .px(px(18.0))
                    .children((from..to).map(|i| {
                        let Line { ms, text } = lines[i].clone();
                        let dist = cur.map(|c| i.abs_diff(c));
                        let color = match dist {
                            Some(0) => th.accent,
                            Some(1) => th.text,
                            _ => th.muted2,
                        };
                        div()
                            .id(("dly", i))
                            .mb(px(10.0))
                            .cursor_pointer()
                            .text_size(px(if dist == Some(0) { th.rem(1.02) } else { th.rem(0.9) }))
                            .font_weight(if dist == Some(0) { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                            .line_height(gpui::relative(1.35))
                            .text_color(color)
                            .on_click(cx.listener(move |this, _e, _w, _cx| {
                                if let Some(p) = &this.player {
                                    let now = this.now.lock().unwrap().pos();
                                    p.seek(lyrics::file_time(&this.lyrics_anchors, ms, now));
                                }
                            }))
                            .child(if text.trim().is_empty() { SharedString::from("♪") } else { SharedString::from(text) })
                    }))
                    .into_any_element()
            }
            Some(l) if l.plain.is_some() => div()
                .id("drawer-plain")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px(px(18.0))
                .pb(px(14.0))
                .text_size(px(th.meta()))
                .line_height(gpui::relative(1.55))
                .text_color(th.muted)
                .child(SharedString::from(l.plain.clone().unwrap_or_default()))
                .into_any_element(),
            _ => div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .px(px(18.0))
                .text_size(px(th.meta()))
                .text_color(th.muted2)
                .child(if self.lyrics_busy.is_some() { "Looking for lyrics…" } else { "No lyrics for this song." })
                .into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(head)
            .child(body)
            .child(
                div()
                    .px(px(18.0))
                    .py(px(10.0))
                    .border_t_1()
                    .border_color(th.line)
                    .child(
                        ghost_btn(&th, "drawer-full-lyrics", Some("mic"), "Full screen", true).on_click(cx.listener(|this, _e, _w, cx| {
                            this.lyrics_open = true;
                            cx.notify();
                        })),
                    ),
            )
            .into_any_element()
    }

    /// L'onglet Info : l'essentiel du morceau — pochette, titre, artiste, album, année,
    /// genre, format et qualité, durée, chemin, et les actions utiles.
    fn drawer_info(&self, now: &Now) -> AnyElement {
        let th = self.th;
        let current = self.current_row();
        let Some(it) = current.map(|i| &self.items[i]) else {
            return div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(th.meta()))
                .text_color(th.muted2)
                .child("Nothing playing")
                .into_any_element();
        };
        let core = self.core.get(&it.id);
        let quality = core.and_then(quality_badge);
        let mut rows: Vec<(String, String)> = Vec::new();
        if !it.album.is_empty() {
            rows.push(("Album".into(), it.album.to_string()));
        }
        if let Some(t) = core {
            if t.year > 0 {
                rows.push(("Year".into(), t.year.to_string()));
            }
            if !t.genre.is_empty() {
                rows.push(("Genre".into(), t.genre.clone()));
            }
            if t.track_no > 0 {
                rows.push(("Track".into(), t.track_no.to_string()));
            }
            if let Some(q) = &quality {
                rows.push(("Quality".into(), q.clone()));
            }
            rows.push(("Duration".into(), mmss(t.duration_ms)));
            rows.push(("File".into(), t.path.clone()));
        }
        let mut list = div().flex().flex_col().gap_of(8.0);
        for (label, value) in rows {
            list = list.child(
                div()
                    .flex()
                    .items_start()
                    .gap_of(10.0)
                    .child(div().w(px(78.0)).flex_none().text_size(px(th.meta())).text_color(th.muted2).child(SharedString::from(label)))
                    .child(div().flex_1().min_w_0().text_size(px(th.meta())).child(SharedString::from(value))),
            );
        }
        let _ = now;
        div()
            .id("drawer-info")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(18.0))
            .pb(px(14.0))
            .child(
                // 340 de large, 2×18 de marge : la pochette carrée fait 304 px.
                div()
                    .w_full()
                    .h(px(304.0))
                    .rounded(px(th.md))
                    .overflow_hidden()
                    .mb(px(14.0))
                    .bg(th.surface2)
                    .child(crate::browse_ui::cover_fill(&th, it.cover.as_ref(), th.md)),
            )
            .child(div().truncate().text_size(px(th.rem(1.05))).font_weight(FontWeight::SEMIBOLD).child(it.title.clone()))
            .child(div().truncate().text_size(px(th.meta())).text_color(th.muted).child(it.artist.clone()))
            .child(div().mt_of(18.0).child(list))
            .into_any_element()
    }
}
