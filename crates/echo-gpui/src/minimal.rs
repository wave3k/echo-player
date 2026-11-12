//! Disposition minimaliste : un album à la fois (pochette, voisins, pistes), la recherche en
//! haut, un lecteur en bas. Porté de `renderMinimal` (app.js) et de la section 6 de styles.css.

use crate::app::{Echo, Now, Sheet};
use crate::browse::{artist_key, norm, Browse};
use crate::theme::alpha;
use crate::ui::*;
use crate::views::cover_box;
use echo_core::library::Track as CoreTrack;
use gpui::{
    div, linear_color_stop, linear_gradient, prelude::*, px, uniform_list, AnyElement, BoxShadow, Context, Div, FontWeight, MouseButton,
    MouseDownEvent, MouseMoveEvent, SharedString,
};
use std::collections::HashMap;
use std::rc::Rc;

/// Un album du mode minimaliste : ceux de la vue Albums, puis les morceaux sans album,
/// regroupés par artiste.
pub struct MiniAlbum {
    pub key: String,
    pub name: String,
    pub artist: String,
    pub rows: Vec<usize>,
    pub cover_row: Option<usize>,
}

pub fn build_albums(items: &[crate::app::Item], core: &HashMap<String, CoreTrack>, browse: &Browse) -> Vec<MiniAlbum> {
    let mut albums: Vec<MiniAlbum> = browse
        .albums
        .iter()
        .map(|a| MiniAlbum { key: a.key.clone(), name: a.name.clone(), artist: a.artist.clone(), rows: a.rows.clone(), cover_row: a.cover_row })
        .collect();
    albums.sort_by(|a, b| norm(&a.name).cmp(&norm(&b.name)).then_with(|| norm(&a.artist).cmp(&norm(&b.artist))));

    let mut groups: HashMap<String, (String, Vec<usize>)> = HashMap::new();
    for (row, it) in items.iter().enumerate() {
        let Some(t) = core.get(&it.id) else { continue };
        if !t.has_audio || !it.album.trim().is_empty() {
            continue;
        }
        let artist = t.artists.first().cloned().filter(|a| !a.is_empty()).unwrap_or_else(|| it.artist.to_string());
        groups.entry(format!("sans-album::{}", artist_key(&artist))).or_insert_with(|| (artist, Vec::new())).1.push(row);
    }
    let mut loose: Vec<MiniAlbum> = groups
        .into_iter()
        .map(|(key, (artist, mut rows))| {
            rows.sort_by_cached_key(|&r| norm(&items[r].title));
            let cover_row = rows.iter().copied().find(|&r| items[r].cover.is_some()).or_else(|| rows.first().copied());
            MiniAlbum { key, name: "Sans album".into(), artist, rows, cover_row }
        })
        .collect();
    loose.sort_by(|a, b| norm(&a.artist).cmp(&norm(&b.artist)).then_with(|| a.key.cmp(&b.key)));
    albums.extend(loose);
    albums
}

fn count_label(n: usize) -> String {
    match n {
        0 => "Aucun morceau".into(),
        1 => "1 morceau".into(),
        n => format!("{n} morceaux"),
    }
}

fn total_label(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

impl Echo {
    /// L'album qu'on regarde : celui qu'on a choisi, sinon celui du morceau en cours.
    fn mini_current(&self) -> Option<usize> {
        if self.mini_albums.is_empty() {
            return None;
        }
        if let Some(k) = &self.mini_album {
            if let Some(i) = self.mini_albums.iter().position(|a| &a.key == k) {
                return Some(i);
            }
        }
        if let Some(row) = self.current_row() {
            if let Some(i) = self.mini_albums.iter().position(|a| a.rows.contains(&row)) {
                return Some(i);
            }
        }
        Some(0)
    }

    fn peek(&self, cx: &mut Context<Self>, id: &'static str, album: Option<&MiniAlbum>, current: &str, h: f32) -> Option<AnyElement> {
        let th = self.th;
        let album = album.filter(|a| a.key != current)?;
        let key = album.key.clone();
        let cover = album.cover_row.and_then(|r| self.items[r].cover.as_ref());
        let face: AnyElement = match cover {
            Some(p) => fit_img(p, th.md).into_any_element(),
            None => div().size_full().bg(linear_gradient(140.0, linear_color_stop(th.accent, 0.0), linear_color_stop(th.accent2, 1.0))).into_any_element(),
        };
        Some(
            div()
                .id(id)
                .w(px(52.0))
                .h(px(h))
                .flex_none()
                .rounded(px(th.md))
                .overflow_hidden()
                .bg(th.panel2)
                .border_1()
                .border_color(th.line)
                .opacity(0.6)
                .cursor_pointer()
                .hover(|s| s.opacity(1.0))
                .on_click(cx.listener(move |this, _e, _w, cx| {
                    this.mini_album = Some(key.clone());
                    cx.notify();
                }))
                .child(face)
                .into_any_element(),
        )
    }

    fn mini_tracks(&self, cx: &mut Context<Self>, rows: Vec<usize>, results: bool) -> AnyElement {
        let rows = Rc::new(rows);
        let n = rows.len();
        let list_rows = rows.clone();
        uniform_list(
            ("min-tracks", self.mini_current().unwrap_or(0) + if results { 100_000 } else { 0 }),
            n,
            cx.processor(move |this, range: std::ops::Range<usize>, _w, cx| {
                let th = this.th;
                let current = this.current_row();
                let playing = this.now.lock().unwrap().playing;
                range
                    .map(|k| {
                        let row = list_rows[k];
                        let it = &this.items[row];
                        let is_cur = current == Some(row);
                        let hover = th.hover;
                        let all = list_rows.clone();
                        let r = div()
                            .id(("mt", k))
                            .flex()
                            .items_center()
                            .gap_of(12.0)
                            .w_full()
                            .h(px(40.0))
                            .pad_xy(12.0, 0.0)
                            .rounded(px(th.soft))
                            .cursor_pointer()
                            .text_size(px(th.rem(0.9)))
                            .on_click(cx.listener(move |this, _e, _w, cx| {
                                if results {
                                    this.play_from_list(row);
                                } else {
                                    this.play_rows(&all, Some(row), false);
                                }
                                cx.notify();
                            }))
                            .on_mouse_down(MouseButton::Right, cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                                this.open_menu(row, ev.position, None, None);
                                cx.notify();
                            }));
                        let r = if is_cur { r.bg(alpha(th.accent, 0.12)) } else { r.hover(move |s| s.bg(hover)) };
                        r.child(
                            div()
                                .w(px(30.0))
                                .flex_none()
                                .flex()
                                .justify_center()
                                .text_size(px(th.rem(0.8)))
                                .text_color(if is_cur { th.accent } else { th.muted2 })
                                .child(if is_cur && playing { icon("waveform", 15.0, th.accent).into_any_element() } else { div().child(format!("{}", k + 1)).into_any_element() }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_baseline()
                                .gap_of(6.0)
                                .child(div().truncate().text_color(if is_cur { th.accent } else { th.text }).child(it.title.clone()))
                                .children((results && !it.album.is_empty()).then(|| div().truncate().text_size(px(th.rem(0.78))).text_color(th.muted2).child(it.album.clone()))),
                        )
                        .child(div().flex_none().text_size(px(th.rem(0.82))).text_color(th.muted2).child(it.duration.clone()))
                        .child(
                            div()
                                .id(("mt-more", k))
                                .group("mtm")
                                .w(px(30.0))
                                .flex_none()
                                .flex()
                                .justify_end()
                                .on_mouse_down(MouseButton::Left, cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                                    cx.stop_propagation();
                                    this.open_menu(row, gpui::point(ev.position.x - px(180.0), ev.position.y + px(10.0)), None, None);
                                    cx.notify();
                                }))
                                .child(icon_hover("more", 15.0, th.muted2, th.text, "mtm")),
                        )
                    })
                    .collect()
            }),
        )
        .h_full()
        .into_any_element()
    }

    fn open_library_sheet(&mut self) {
        if self.tab == crate::app::Tab::Songs {
            self.tab = crate::app::Tab::Albums;
        }
        self.lib_open = None;
        self.sheet = Some(Sheet::Library);
    }

    pub fn minimal_view(&self, cx: &mut Context<Self>, now: &Now, vw: f32, vh: f32) -> AnyElement {
        let th = self.th;
        let searching = !self.query.trim().is_empty();

        // --- haut : recherche et raccourcis
        let top = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_of(20.0)
            .pad4(26.0, 18.0, 26.0, 14.0)
            .child(self.search_box(cx, (vw * 0.42).min(420.0), Some("Rechercher un morceau, un artiste…")))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_of(8.0)
                    .child(icon_btn(&th, "min-theme", "moon", 18.0, false).on_click(cx.listener(|this, _e, _w, cx| this.toggle_theme(cx))))
                    .child(icon_btn(&th, "min-library", "album", 18.0, false).on_click(cx.listener(|this, _e, _w, cx| {
                        this.open_library_sheet();
                        cx.notify();
                    })))
                    .child(icon_btn(&th, "min-playlists", "playlist", 18.0, false).on_click(cx.listener(|this, _e, _w, cx| {
                        this.sheet = Some(Sheet::Playlists);
                        cx.notify();
                    })))
                    .child(icon_btn(&th, "min-settings", "settings", 18.0, false).on_click(cx.listener(|this, _e, _w, cx| {
                        this.sheet = Some(Sheet::Settings);
                        cx.notify();
                    }))),
            );

        // --- corps : pochette et voisins à gauche, fiche à droite
        let cs = (vw * 0.34).min(400.0).min(vh - 230.0).max(140.0);
        let cur = self.mini_current();
        let album = cur.map(|i| &self.mini_albums[i]);
        let mut left = div().flex().items_center().gap_of(18.0).flex_none().h(px(cs)).mt_of(6.0);
        let mut right = div().flex().flex_col().flex_1().min_w_0().max_w(px(920.0)).overflow_hidden();
        if searching {
            let rows: Vec<usize> = self.visible.iter().copied().take(200).collect();
            let capped = if self.visible.len() > rows.len() { " · 200 premiers affichés" } else { "" };
            right = right
                .child(div().text_size(px(th.rem(1.8))).font_weight(FontWeight::SEMIBOLD).child("Résultats"))
                .child(div().mt_of(6.0).text_size(px(th.rem(0.88))).text_color(th.muted).child(format!("{} pour « {} »{}", count_label(self.visible.len()), self.query, capped)))
                .child(div().flex_1().min_h_0().mt_of(16.0).child(self.mini_tracks(cx, rows, true)));
        } else if let Some(a) = album {
            let total: u64 = a.rows.iter().map(|&r| self.items[r].duration_ms).sum();
            let meta = format!("{}{} · {}", if a.artist.is_empty() { String::new() } else { format!("{} · ", a.artist) }, count_label(a.rows.len()), total_label(total));
            right = right
                .child(div().truncate().text_size(px(th.rem(1.8))).font_weight(FontWeight::SEMIBOLD).child(SharedString::from(a.name.clone())))
                .child(div().mt_of(6.0).text_size(px(th.rem(0.88))).text_color(th.muted).child(meta))
                .child(div().flex_1().min_h_0().mt_of(16.0).child(self.mini_tracks(cx, a.rows.clone(), false)));
        } else {
            right = right
                .child(div().text_size(px(th.rem(1.8))).font_weight(FontWeight::SEMIBOLD).child("Aucun album"))
                .child(div().mt_of(6.0).text_size(px(th.rem(0.88))).text_color(th.muted).child("Choisis un dossier dans les réglages, ou ajoute un morceau à ta bibliothèque."));
        }
        if let (Some(i), Some(a)) = (cur, album) {
            let n = self.mini_albums.len();
            let prev = self.mini_albums.get((i + n - 1) % n);
            let next = self.mini_albums.get((i + 1) % n);
            left = left.children(self.peek(cx, "peek-left", prev, &a.key, cs * 0.9));
            let path = a.cover_row.and_then(|r| self.items[r].cover.as_ref());
            left = left.child(
                cover_box(&th, path, cs, th.lg).shadow(vec![BoxShadow { color: gpui::hsla(0.0, 0.0, 0.0, 0.4), offset: gpui::point(px(0.0), px(16.0)), blur_radius: px(40.0), spread_radius: px(0.0) }]),
            );
            left = left.children(self.peek(cx, "peek-right", next, &a.key, cs * 0.9));
        } else {
            left = left.child(cover_box(&th, None, cs, th.lg));
        }
        let body = div().flex().gap_of(30.0).pad4(26.0, 6.0, 26.0, 0.0).flex_1().min_h_0().child(left).child(right);

        // --- bas : visualiseur et lecteur
        let bars = (self.settings.visualizer != "off").then(|| div().flex_none().pad_xy(22.0, 0.0).child(self.spectrum((vw - 44.0).max(100.0), 34.0)));
        let player = self.min_player(cx, now);

        div().flex().flex_col().size_full().child(top).child(body).children(bars).child(player).into_any_element()
    }

    fn min_player(&self, cx: &mut Context<Self>, now: &Now) -> Div {
        let th = self.th;
        let current = self.current_row();
        let (title, artist, cover) = match current.map(|i| &self.items[i]) {
            Some(it) => (it.title.clone(), if it.artist.is_empty() { SharedString::from("—") } else { it.artist.clone() }, it.cover.as_ref()),
            None => ("Aucun morceau".into(), "—".into(), None),
        };
        let ratio = if now.duration_ms > 0 { (now.position_ms as f32 / now.duration_ms as f32).clamp(0.0, 1.0) } else { 0.0 };
        let mut left = div().flex().flex_1().min_w(px(250.0)).items_center().gap_of(12.0).child(cover_box(&th, cover, 42.0, th.soft)).child(
            div()
                .min_w_0()
                .flex_1()
                .child(div().truncate().text_size(px(th.rem(0.9))).child(title))
                .child(div().truncate().text_size(px(th.rem(0.8))).text_color(th.muted).child(artist)),
        );
        left = left
            .child(icon_btn(&th, "min-prev", "prev", 18.0, false).on_click(cx.listener(|this, _e, _w, _cx| {
                if let Some(p) = &this.player {
                    p.step(-1);
                }
            })))
            .child(icon_btn(&th, "min-play", if now.playing { "pause" } else { "play" }, 18.0, false).on_click(cx.listener(|this, _e, _w, cx| {
                this.toggle_play();
                cx.notify();
            })))
            .child(icon_btn(&th, "min-next", "next", 18.0, false).on_click(cx.listener(|this, _e, _w, _cx| {
                if let Some(p) = &this.player {
                    p.step(1);
                }
            })));

        let mut center = div().flex().flex_col().min_w(px(240.0)).min_w_0().child(
            slider_track(&th, "seek", ratio, &self.seek_spot)
                .on_mouse_down(MouseButton::Left, cx.listener(|this, ev: &MouseDownEvent, _w, _cx| this.seek_to(this.seek_spot.ratio(ev.position.x))))
                .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _w, _cx| {
                    if ev.pressed_button == Some(MouseButton::Left) {
                        this.seek_to(this.seek_spot.ratio(ev.position.x));
                    }
                })),
        );
        center = center.child(
            div().flex().justify_between().mt_of(6.0).text_size(px(th.rem(0.74))).text_color(th.muted2).child(mmss(now.position_ms)).child(mmss(now.duration_ms)),
        );
        center.style().flex_grow = Some(2.2);
        center.style().flex_shrink = Some(1.0);

        let right = div()
            .flex()
            .flex_1()
            .items_center()
            .justify_end()
            .gap_of(6.0)
            .child(icon_btn(&th, "min-lyrics", "mic", 18.0, self.lyrics_open).on_click(cx.listener(|this, _e, _w, cx| {
                this.lyrics_open = !this.lyrics_open;
                cx.notify();
            })))
            .child(icon_btn(&th, "min-queue", "queue", 18.0, false).on_click(cx.listener(|this, _e, _w, cx| {
                this.sheet = Some(Sheet::Queue);
                cx.notify();
            })))
            .child(
                icon_btn(&th, "min-sound", "gauge", 18.0, self.sound_effect())
                    .relative()
                    .child(self.sound_spot.marker())
                    .children(self.sound_badge())
                    .on_click(cx.listener(|this, _e, _w, cx| {
                        this.toggle_sound();
                        cx.notify();
                    })),
            )
            .child(icon_btn(&th, "min-volume", if self.muted { "volume_mute" } else { "volume_high" }, 18.0, self.muted).on_click(cx.listener(|this, _e, _w, cx| {
                this.muted = !this.muted;
                this.apply_volume();
                cx.notify();
            })));

        div().flex().items_center().gap_of(18.0).pad4(26.0, 12.0, 26.0, 16.0).bg(th.panel).border_t_1().border_color(th.line).child(left).child(center).child(right)
    }
}
