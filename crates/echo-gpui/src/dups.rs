//! La fenêtre « Doublons » : le même morceau en plusieurs fichiers, et les morceaux masqués.
//! Porté de `renderDuplicates` (app.js) et de la section « dup- » de styles.css.

use crate::app::Echo;
use crate::overlay::Overlay;
use crate::theme::alpha;
use crate::ui::*;
use echo_core::collection::DupGroup;
use gpui::{div, point, prelude::*, px, AnyElement, BoxShadow, Context, FontWeight, MouseButton, MouseDownEvent, ScrollHandle, SharedString};

pub struct HiddenEntry {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub path: String,
}

pub struct DupsState {
    pub groups: Vec<DupGroup>,
    pub hidden: Vec<HiddenEntry>,
    /// « Masquer les moins bons » attend une confirmation : les identifiants concernés.
    pub confirm: Option<Vec<String>>,
    pub scroll: ScrollHandle,
}

fn size_label(bytes: u64) -> String {
    let (mb, gb) = (1024.0 * 1024.0, 1024.0 * 1024.0 * 1024.0);
    let b = bytes as f64;
    let fr = |n: f64, d: usize| format!("{:.*}", d, n).replace('.', ",");
    if b >= gb {
        format!("{} Go", fr(b / gb, 1))
    } else if b >= mb {
        format!("{} Mo", fr(b / mb, if b >= 100.0 * mb { 0 } else { 1 }))
    } else if b >= 1024.0 {
        format!("{} Ko", fr(b / 1024.0, 0))
    } else {
        format!("{bytes} o")
    }
}

/// Un chemin trop long garde sa fin, la plus utile.
fn tail(path: &str) -> String {
    let n = path.chars().count();
    if n <= 78 {
        path.to_string()
    } else {
        format!("…{}", path.chars().skip(n - 76).collect::<String>())
    }
}

fn count(n: usize) -> String {
    if n == 1 { "1 morceau".to_string() } else { format!("{n} morceaux") }
}

impl Echo {
    fn hidden_list(&self) -> Vec<HiddenEntry> {
        let mut v: Vec<HiddenEntry> = self
            .overrides
            .iter()
            .filter(|(_, o)| o.hidden)
            .filter_map(|(id, _)| {
                let t = self.core.get(id)?;
                let o = self.overrides.get(id);
                Some(HiddenEntry {
                    id: id.clone(),
                    title: o.and_then(|o| o.title.clone()).unwrap_or_else(|| t.title.clone()),
                    artist: o.and_then(|o| o.artist.clone()).unwrap_or_else(|| t.artist.clone()),
                    path: t.path.clone(),
                })
            })
            .collect();
        v.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
        v
    }

    fn find_dups(&self) -> Vec<DupGroup> {
        // Les titres et artistes corrigés comptent : on cherche sur ce qu'on voit.
        let tracks: Vec<echo_core::library::Track> = self
            .items
            .iter()
            .filter_map(|it| {
                let mut t = self.core.get(&it.id)?.clone();
                t.title = it.title.to_string();
                t.artist = it.artist.to_string();
                Some(t)
            })
            .collect();
        echo_core::collection::duplicates(&tracks)
    }

    pub fn open_dups(&mut self) {
        let state = DupsState { groups: self.find_dups(), hidden: self.hidden_list(), confirm: None, scroll: ScrollHandle::new() };
        self.overlay = Some(Overlay::Dups(state));
    }

    /// Masque ou réaffiche des morceaux : les fichiers ne sont jamais touchés.
    pub fn set_hidden(&mut self, ids: &[String], hidden: bool) {
        if ids.is_empty() {
            return;
        }
        for id in ids {
            let o = self.overrides.entry(id.clone()).or_default();
            o.hidden = hidden;
            if o.is_empty() {
                self.overrides.remove(id);
            }
        }
        echo_core::store::save_overrides(&self.dirs.config, &self.overrides);
        self.rebuild_library();
        let n = ids.len();
        self.toast(format!("{} {}.", count(n), if hidden { if n > 1 { "masqués" } else { "masqué" } } else if n > 1 { "réaffichés" } else { "réaffiché" }));
        let (groups, hid) = (self.find_dups(), self.hidden_list());
        if let Some(Overlay::Dups(d)) = &mut self.overlay {
            d.groups = groups;
            d.hidden = hid;
            d.confirm = None;
        }
    }

    pub fn dups_layer(&self, cx: &mut Context<Self>, d: &DupsState, vw: f32, vh: f32) -> AnyElement {
        let th = self.th;
        let advised: Vec<String> = d.groups.iter().filter(|g| !g.mixed).flat_map(|g| g.items.iter().filter(|i| !i.keep).map(|i| i.id.clone())).collect();

        let mut body = div().id("dups-body").track_scroll(&d.scroll).overflow_y_scroll().flex().flex_col().min_h(px(120.0)).pad4(0.0, 0.0, 12.0, 0.0);
        if d.groups.is_empty() {
            body = body.child(div().pad_xy(0.0, 28.0).text_center().text_color(th.muted).child("Aucun doublon dans ta bibliothèque."));
        } else {
            let adv = advised.clone();
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_of(12.0)
                    .pad_xy(0.0, 10.0)
                    .text_size(px(th.rem(0.88)))
                    .child(format!("{} en plusieurs exemplaires.", count(d.groups.len())))
                    .children((!advised.is_empty()).then(|| {
                        primary_btn(&th, "dups-advised", None, &format!("Masquer les {} moins bons", advised.len())).on_click(cx.listener(move |this, _e, _w, cx| {
                            if let Some(Overlay::Dups(d)) = &mut this.overlay {
                                d.confirm = Some(adv.clone());
                            }
                            cx.notify();
                        }))
                    })),
            );
            for (gi, g) in d.groups.iter().enumerate() {
                let first = &g.items[0];
                let mut group = div()
                    .flex()
                    .flex_col()
                    .pad_xy(0.0, 12.0)
                    .border_t_1()
                    .border_color(th.line)
                    .child(div().font_weight(FontWeight::SEMIBOLD).mb_of(6.0).child(first.title.clone()).child(div().text_color(th.muted).font_weight(FontWeight::NORMAL).child(format!("— {}", if first.artist.is_empty() { "Artiste inconnu" } else { &first.artist }))));
                if g.mixed {
                    group = group.child(div().mb_of(6.0).text_size(px(th.rem(0.8))).text_color(th.muted).child("Le même morceau en audio et en clip : garde les deux si tu regardes le clip."));
                }
                for (ii, i) in g.items.iter().enumerate() {
                    let meta = [i.format.clone(), if i.size > 0 { size_label(i.size) } else { String::new() }, if i.duration_ms > 0 { mmss(i.duration_ms) } else { String::new() }].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
                    let badge: Option<&str> = if i.keep { Some("Meilleure qualité") } else if g.mixed && i.video { Some("Clip") } else { None };
                    let id = i.id.clone();
                    group = group.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_of(12.0)
                            .pad_xy(0.0, 6.0)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_of(8.0)
                                            .text_size(px(th.rem(0.84)))
                                            .child(div().child(meta))
                                            .children(badge.map(|b| {
                                                let keep = i.keep;
                                                div()
                                                    .pad_xy(7.0, 1.0)
                                                    .rounded(px(20.0))
                                                    .border_1()
                                                    .border_color(if keep { alpha(th.accent, 0.5) } else { th.line2 })
                                                    .text_color(if keep { th.accent } else { th.muted })
                                                    .text_size(px(th.rem(0.68)))
                                                    .child(b)
                                            })),
                                    )
                                    .child(div().truncate().text_size(px(th.rem(0.74))).text_color(th.muted2).child(tail(&i.path))),
                            )
                            .child(ghost_btn(&th, ("dup-hide", gi * 64 + ii), None, "Masquer", false).flex_none().on_click(cx.listener(move |this, _e, _w, cx| {
                                this.set_hidden(&[id.clone()], true);
                                cx.notify();
                            }))),
                    );
                }
                body = body.child(group);
            }
        }
        if !d.hidden.is_empty() {
            let all: Vec<String> = d.hidden.iter().map(|h| h.id.clone()).collect();
            let mut sec = div().flex().flex_col().pad_xy(0.0, 12.0).border_t_1().border_color(th.line).child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_of(12.0)
                    .mb_of(6.0)
                    .text_size(px(th.rem(0.88)))
                    .child(div().font_weight(FontWeight::MEDIUM).child(format!("Morceaux masqués ({})", d.hidden.len())))
                    .child(ghost_btn(&th, "dups-show-all", None, "Tout réafficher", false).on_click(cx.listener(move |this, _e, _w, cx| {
                        this.set_hidden(&all, false);
                        cx.notify();
                    }))),
            );
            for (hi, h) in d.hidden.iter().enumerate() {
                let id = h.id.clone();
                sec = sec.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_of(12.0)
                        .pad_xy(0.0, 6.0)
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(div().truncate().text_size(px(th.rem(0.84))).child(format!("{} — {}", h.title, if h.artist.is_empty() { "—" } else { &h.artist })))
                                .child(div().truncate().text_size(px(th.rem(0.74))).text_color(th.muted2).child(tail(&h.path))),
                        )
                        .child(ghost_btn(&th, ("dup-show", hi), None, "Réafficher", false).flex_none().on_click(cx.listener(move |this, _e, _w, cx| {
                            this.set_hidden(&[id.clone()], false);
                            cx.notify();
                        }))),
                );
            }
            body = body.child(sec);
        }

        let boxed = div()
            .flex()
            .flex_col()
            .w(px(720.0f32.min(vw - 48.0)))
            .max_h(px(vh - 48.0))
            .pad4(20.0, 18.0, 20.0, 16.0)
            .rounded(px(th.lg))
            .bg(th.panel)
            .border_1()
            .border_color(th.line2)
            .shadow(vec![BoxShadow { color: gpui::hsla(0.0, 0.0, 0.0, 0.4), offset: point(px(0.0), px(14.0)), blur_radius: px(34.0), spread_radius: px(0.0) }])
            .on_mouse_down(MouseButton::Left, |_e: &MouseDownEvent, _w, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap_of(12.0)
                    .mb_of(10.0)
                    .child(
                        div()
                            .child(div().text_size(px(th.rem(1.1))).font_weight(FontWeight::SEMIBOLD).child("Doublons"))
                            .child(div().mt_of(4.0).text_size(px(th.rem(0.8))).text_color(th.muted).child("Un morceau masqué disparaît de la bibliothèque, mais son fichier reste sur le disque.")),
                    )
                    .child(icon_btn(&th, "dups-close", "close", 16.0, false).on_click(cx.listener(|this, _e, _w, cx| {
                        this.overlay = None;
                        cx.notify();
                    }))),
            )
            .child(div().flex().flex_col().flex_1().min_h_0().child(body));

        let confirm = d.confirm.as_ref().map(|ids| {
            let ids2 = ids.clone();
            div()
                .id("dups-confirm")
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .p(px(16.0))
                .bg(alpha(th.bg, 0.7))
                .on_mouse_down(MouseButton::Left, |_e: &MouseDownEvent, _w, cx| cx.stop_propagation())
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .w(px(380.0))
                        .max_w_full()
                        .p(px(22.0))
                        .rounded(px(th.lg))
                        .bg(th.panel)
                        .border_1()
                        .border_color(th.line2)
                        .shadow(vec![BoxShadow { color: gpui::hsla(0.0, 0.0, 0.0, 0.4), offset: point(px(0.0), px(14.0)), blur_radius: px(34.0), spread_radius: px(0.0) }])
                        .child(div().text_size(px(th.rem(1.1))).font_weight(FontWeight::SEMIBOLD).child(SharedString::from(format!("Masquer {} ?", count(ids.len())))))
                        .child(div().mt_of(8.0).text_size(px(th.rem(0.88))).text_color(th.muted).line_height(gpui::relative(1.5)).child("Pour chaque doublon, le fichier de meilleure qualité reste dans la bibliothèque. Les autres sont masqués, sans être supprimés : tu peux les réafficher ici."))
                        .child(
                            div()
                                .flex()
                                .justify_end()
                                .gap_of(10.0)
                                .mt_of(20.0)
                                .child(ghost_btn(&th, "dups-no", None, "Annuler", false).on_click(cx.listener(|this, _e, _w, cx| {
                                    if let Some(Overlay::Dups(d)) = &mut this.overlay {
                                        d.confirm = None;
                                    }
                                    cx.notify();
                                })))
                                .child(primary_btn(&th, "dups-yes", None, "Masquer").pad_xy(18.0, 11.0).on_click(cx.listener(move |this, _e, _w, cx| {
                                    this.set_hidden(&ids2, true);
                                    cx.notify();
                                }))),
                        ),
                )
        });

        div()
            .id("dups-scrim")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .p(px(24.0))
            .bg(alpha(th.bg, 0.72))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _e: &MouseDownEvent, _w, cx| {
                this.overlay = None;
                cx.notify();
            }))
            .child(boxed)
            .children(confirm)
            .into_any_element()
    }
}
