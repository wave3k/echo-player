//! L'affichage d'Écho en mode normal : menu, barre de lecture, Écouter, Bibliothèque,
//! Playlists, Réglages. Les dimensions viennent de styles.css (mode normal).

use crate::app::{AlbumSort, ArtistSort, Echo, Item, Now, Sort, Tab, View};
use crate::pages::{size_label, thousands as thousand};
use crate::theme::{alpha, Theme};
use crate::ui::*;
use gpui::{
    deferred, div, Div, Stateful, linear_color_stop, linear_gradient, prelude::*, px, uniform_list, AnyElement, BoxShadow, Context,
    FontWeight, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, Render, SharedString, Window,
};
use std::path::PathBuf;

/// Ce qu'on tient en glissant un morceau de la file.
#[derive(Clone)]
pub struct DraggedQueueItem(pub usize);

/// L'aperçu qui suit la souris pendant un glissement.
pub struct DragGhost {
    pub label: SharedString,
    pub th: Theme,
}

impl Render for DragGhost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .pad_xy(14.0, 8.0)
            .rounded(px(self.th.soft))
            .bg(self.th.surface)
            .border_1()
            .border_color(self.th.line2)
            .text_color(self.th.text)
            .text_size(px(self.th.rem(0.88)))
            .child(self.label.clone())
    }
}

/// Un choix de tri, pour l'un des trois onglets.
#[derive(Clone, Copy)]
enum SortPick {
    Song(Sort),
    Album(AlbumSort),
    Artist(ArtistSort),
}

impl SortPick {
    fn is_current(&self, e: &Echo) -> bool {
        match self {
            SortPick::Song(s) => e.tab == Tab::Songs && e.sort == *s,
            SortPick::Album(s) => e.tab == Tab::Albums && e.album_sort == *s,
            SortPick::Artist(s) => e.tab == Tab::Artists && e.artist_sort == *s,
        }
    }

    fn apply(&self, e: &mut Echo) {
        match self {
            SortPick::Song(s) => {
                e.sort = *s;
                e.refilter();
            }
            SortPick::Album(s) => e.album_sort = *s,
            SortPick::Artist(s) => e.artist_sort = *s,
        }
    }
}

/// Une pochette carrée : l'image rognée, ou le dégradé de la palette.
pub fn cover_box(th: &Theme, path: Option<&PathBuf>, side: f32, radius: f32) -> Div {
    let base = div().size(px(side)).flex_none().rounded(px(radius)).overflow_hidden();
    match path {
        Some(p) => base.bg(th.cover_bg).child(fit_img(p, radius)),
        None => base.bg(linear_gradient(
            140.0,
            linear_color_stop(th.accent, 0.0),
            linear_color_stop(th.accent2, 1.0),
        )),
    }
}

/// La vignette d'une ligne (36 px) : la pochette, ou une note sur fond uni.
fn thumb(th: &Theme, path: Option<&PathBuf>) -> Div {
    let base = div().size(px(36.0)).flex_none().rounded(px(th.soft)).overflow_hidden();
    match path {
        Some(p) => base.bg(th.line).child(fit_img(p, th.soft)),
        None => base.bg(th.line).flex().items_center().justify_center().text_color(th.muted2).child(icon("note", 15.0, th.muted2)),
    }
}

impl Echo {
    // ---------------------------------------------------------------- menu

    fn nav_item(&self, cx: &mut Context<Self>, name: &'static str, label: &'static str, view: View, count: Option<usize>) -> impl IntoElement {
        let th = self.th;
        let active = self.view == view && self.lib_open.is_none();
        let (text, line) = (th.text, th.line);
        let b = div()
            .id(label)
            .group("nav")
            .flex()
            .items_center()
            .gap_of(12.0)
            .pad_xy(12.0, 9.0)
            .rounded(px(th.soft))
            .cursor_pointer()
            .text_size(px(th.body()))
            .child(if active { icon(name, 18.0, th.accent).into_any_element() } else { icon_hover(name, 18.0, th.muted, th.text, "nav").into_any_element() })
            .child(div().flex_1().min_w_0().truncate().child(label))
            .children(count.filter(|c| *c > 0).map(|c| div().flex_none().text_size(px(th.meta())).text_color(if active { th.accent } else { th.muted2 }).child(c.to_string())))
            .on_click(cx.listener(move |this, _ev, _window, cx| {
                this.go(view);
                this.lyrics_open = false;
                cx.notify();
            }));
        if active {
            b.bg(th.highlight).text_color(th.accent)
        } else {
            b.text_color(th.muted).hover(move |s| s.bg(line).text_color(text))
        }
    }

    /// Le pictogramme de Groove : un carré lime, trois barres verticales arrondies.
    fn logo_mark(&self, side: f32) -> Div {
        let th = self.th;
        let bar = side * 0.09;
        let gap = side * 0.07;
        div()
            .flex()
            .items_center()
            .justify_center()
            .gap_of(gap)
            .size(px(side))
            .flex_none()
            .rounded(px(side * 0.26))
            .bg(th.accent)
            .children([0.5f32, 1.0, 0.68].into_iter().map(|h| div().w(px(bar)).h(px(side * 0.42 * h)).rounded(px(bar)).bg(th.accent_ink)))
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let th = self.th;
        let n = self.items.len();
        let label = |text: &'static str| div().pad4(14.0, 0.0, 12.0, 6.0).text_size(px(th.label())).font_weight(FontWeight::MEDIUM).text_color(th.muted2).child(text);

        // Les playlists de l'utilisateur, avec leur pastille de couleur.
        let dots = [th.accent, th.accent2, th.danger, th.muted];
        let mut lists = div().flex().flex_col().gap_of(1.0);
        for (i, pl) in self.playlists.iter().take(6).enumerate() {
            let id = pl.id.clone();
            let name = pl.name.clone();
            let on = self.view == View::Playlists && self.pl_open == id;
            let (line, text) = (th.line, th.text);
            let dot = dots[i % dots.len()];
            lists = lists.child(
                div()
                    .id(("side-pl", i))
                    .flex()
                    .items_center()
                    .gap_of(11.0)
                    .pad4(12.0, 7.0, 12.0, 7.0)
                    .rounded(px(th.soft))
                    .cursor_pointer()
                    .text_size(px(th.body()))
                    .when(on, |d| d.bg(th.highlight).text_color(th.accent))
                    .when(!on, |d| d.text_color(th.muted).hover(move |s| s.bg(line).text_color(text)))
                    .on_click(cx.listener(move |this, _e, _w, cx| {
                        this.pl_open = id.clone();
                        this.go(View::Playlists);
                        cx.notify();
                    }))
                    .child(div().size(px(7.0)).flex_none().rounded_full().bg(dot))
                    .child(div().flex_1().min_w_0().truncate().child(SharedString::from(name))),
            );
        }

        div()
            .flex()
            .flex_col()
            .w(px(216.0))
            .flex_none()
            .h_full()
            .pad4(20.0, 20.0, 16.0, 14.0)
            .bg(th.bg)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_of(10.0)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_of(9.0)
                            .child(self.logo_mark(30.0))
                            .child(div().text_size(px(th.rem(1.42))).font_weight(FontWeight::BOLD).child("groove")),
                    )
                    .child(div().text_size(px(th.label())).font_weight(FontWeight::MEDIUM).text_color(th.muted2).child("YOUR MUSIC. YOUR SPACE.")),
            )
            .child(label("COLLECTION").mt_of(26.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_of(1.0)
                    .child(self.nav_item(cx, "library", "Your library", View::Library, Some(n)))
                    .child(self.nav_item(cx, "heart", "Favorites", View::Favorites, Some(self.stats.favorites.len())))
                    .child(self.nav_item(cx, "clock", "Recently played", View::Recent, None))
                    .child(self.nav_item(cx, "folder", "Local folders", View::Folders, None)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .mt_of(24.0)
                    .child(div().pad4(0.0, 0.0, 8.0, 6.0).text_size(px(th.label())).font_weight(FontWeight::MEDIUM).text_color(th.muted2).child("PLAYLISTS"))
                    .child(icon_btn(&th, "side-new-pl", "plus", 15.0, false).on_click(cx.listener(|this, _e, _w, cx| {
                        this.ask_new_playlist(Vec::new());
                        cx.notify();
                    }))),
            )
            .child(lists)
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_of(8.0)
                    .p(px(14.0))
                    .rounded(px(th.md))
                    .bg(th.surface)
                    .child(div().text_size(px(th.body())).font_weight(FontWeight::SEMIBOLD).child("Made by you."))
                    .child(
                        div()
                            .id("side-smart")
                            .text_size(px(th.meta()))
                            .text_color(th.muted)
                            .cursor_pointer()
                            .hover(|s| s.text_color(th.accent))
                            .child("Create a smart playlist +")
                            .on_click(cx.listener(|this, _e, _w, cx| {
                                this.ask_new_playlist(Vec::new());
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_of(8.0)
                    .mt_of(16.0)
                    .pad4(0.0, 0.0, 0.0, 10.0)
                    .child(div().size(px(7.0)).flex_none().rounded_full().bg(th.accent))
                    .child(div().text_size(px(th.meta())).text_color(th.muted).child("All music on this device")),
            )
            .child(self.nav_item(cx, "settings", "Settings", View::Settings, None))
    }

    // ---------------------------------------------------- barre de lecture

    fn player_bar(&self, cx: &mut Context<Self>, now: &Now, vw: f32) -> impl IntoElement {
        let th = self.th;
        let current = self.current_row();
        let (title, artist, mini) = match current.map(|i| &self.items[i]) {
            Some(it) => (it.title.clone(), if it.artist.is_empty() { SharedString::from("—") } else { it.artist.clone() }, it.cover.as_ref()),
            None => ("Nothing playing".into(), "—".into(), None),
        };
        let fav = current.map(|i| self.is_favorite(&self.items[i].id)).unwrap_or(false);
        let ratio = if now.duration_ms > 0 { (now.position_ms as f32 / now.duration_ms as f32).clamp(0.0, 1.0) } else { 0.0 };
        let repeat_on = self.repeat != "off";

        let left = div()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap_of(12.0)
            .child(if self.anim() {
                crate::motion::fade(cover_box(&th, mini, 52.0, th.soft), SharedString::from(format!("now-cover-{}", title)), true)
            } else {
                cover_box(&th, mini, 52.0, th.soft).into_any_element()
            })
            .child(if self.anim() {
                let key = SharedString::from(format!("now-text-{}-{}", title, artist));
                crate::motion::rise(
                    div()
                        .min_w_0()
                        .child(div().truncate().text_size(px(th.body())).font_weight(FontWeight::MEDIUM).child(title.clone()))
                        .child(div().truncate().text_size(px(th.meta())).text_color(th.muted).child(artist.clone())),
                    key,
                    true,
                )
            } else {
                div()
                    .min_w_0()
                    .child(div().truncate().text_size(px(th.body())).font_weight(FontWeight::MEDIUM).child(title))
                    .child(div().truncate().text_size(px(th.meta())).text_color(th.muted).child(artist))
                    .into_any_element()
            })
            .child({
                let b = ctl(&th, "love", if fav { "heart_fill" } else { "heart" }, 17.0, fav).on_click(cx.listener(|this, _ev, _window, cx| {
                    if let Some(i) = this.current_row() {
                        let id = this.items[i].id.clone();
                        this.toggle_favorite(&id);
                        cx.notify();
                    }
                }));
                if current.is_none() { b.opacity(0.4) } else { b }
            });

        let repeat = ctl(&th, "repeat", "repeat", 17.0, repeat_on)
            .relative()
            .on_click(cx.listener(|this, _ev, _window, cx| {
                let next = match this.repeat.as_str() {
                    "off" => "all",
                    "all" => "one",
                    _ => "off",
                };
                this.set_repeat(next);
                cx.notify();
            }))
            .when(self.repeat == "one", |b| {
                b.child(div().absolute().right(px(7.0)).bottom(px(6.0)).text_size(px(th.rem(0.55))).font_weight(FontWeight::BOLD).text_color(th.accent).child("1"))
            });

        let progress_w = 420.0f32.min(vw * 0.34);
        let center = div()
            .flex()
            .flex_col()
            .flex_none()
            .items_center()
            .gap_of(8.0)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_of(10.0)
                    .child(ctl(&th, "shuffle", "shuffle", 17.0, self.shuffle).on_click(cx.listener(|this, _ev, _window, cx| {
                        let on = !this.shuffle;
                        this.set_shuffle(on);
                        cx.notify();
                    })))
                    .child(ctl(&th, "prev", "prev", 19.0, false).on_click(cx.listener(|this, _ev, _window, _cx| {
                        if let Some(p) = &this.player {
                            p.step(-1);
                        }
                    })))
                    .child(ctl_play(&th, "play", now.playing).on_click(cx.listener(|this, _ev, _window, cx| {
                        this.toggle_play();
                        cx.notify();
                    })))
                    .child(ctl(&th, "next", "next", 19.0, false).on_click(cx.listener(|this, _ev, _window, _cx| {
                        if let Some(p) = &this.player {
                            p.step(1);
                        }
                    })))
                    .child(repeat),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_of(10.0)
                    .w(px(progress_w))
                    .child(time_label(&th, mmss(now.position_ms)))
                    .child(
                        slider_track(&th, "seek", ratio, &self.seek_spot)
                            .on_mouse_down(MouseButton::Left, cx.listener(|this, ev: &MouseDownEvent, _window, _cx| this.seek_to(this.seek_spot.ratio(ev.position.x))))
                            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _window, _cx| {
                                if ev.pressed_button == Some(MouseButton::Left) {
                                    this.seek_to(this.seek_spot.ratio(ev.position.x));
                                }
                            })),
                    )
                    .child(time_label(&th, mmss(now.duration_ms))),
            );

        let right = div()
            .flex()
            .flex_1()
            .items_center()
            .justify_end()
            .gap_of(10.0)
            .child(
                ctl(&th, "sound", "gauge", 17.0, self.sound_effect())
                    .relative()
                    .child(self.sound_spot.marker())
                    .children(self.sound_badge())
                    .on_click(cx.listener(|this, _e, _w, cx| {
                        this.toggle_sound();
                        cx.notify();
                    })),
            )
            .child(ctl(&th, "queue-btn", "queue", 17.0, self.queue_open).on_click(cx.listener(|this, _ev, _window, cx| {
                this.queue_open = !this.queue_open;
                cx.notify();
            })))
            .child(ctl(&th, "lyrics-btn", "mic", 17.0, self.lyrics_open).on_click(cx.listener(|this, _ev, _window, cx| {
                this.lyrics_open = !this.lyrics_open;
                cx.notify();
            })))
            .child(ctl(&th, "mute", if self.muted { "volume_mute" } else { "volume_high" }, 17.0, false).on_click(cx.listener(|this, _ev, _window, cx| {
                this.muted = !this.muted;
                this.apply_volume();
                cx.notify();
            })))
            .child(
                div().w(px(96.0)).flex().child(
                    slider_track(&th, "volume", if self.muted { 0.0 } else { self.volume }, &self.vol_spot)
                        .on_mouse_down(MouseButton::Left, cx.listener(|this, ev: &MouseDownEvent, _window, cx| this.set_volume(this.vol_spot.ratio(ev.position.x), cx)))
                        .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _window, cx| {
                            if ev.pressed_button == Some(MouseButton::Left) {
                                this.set_volume(this.vol_spot.ratio(ev.position.x), cx);
                            }
                        })),
                ),
            );

        div()
            .flex()
            .items_center()
            .gap_of(18.0)
            .h(px(96.0))
            .flex_none()
            .pad4(24.0, 12.0, 24.0, 16.0)
            .bg(th.surface)
            .border_t_1()
            .border_color(th.line)
            .child(left)
            .child(center)
            .child(right)
    }

    pub fn seek_to(&mut self, ratio: f32) {
        let dur = self.now.lock().unwrap().duration_ms;
        if let (Some(p), true) = (&self.player, dur > 0) {
            p.seek((ratio as f64 * dur as f64) as u64);
        }
    }

    pub fn set_volume(&mut self, ratio: f32, cx: &mut Context<Self>) {
        self.volume = ratio;
        self.muted = false;
        self.apply_volume();
        let pct = (ratio * 100.0).round() as u32;
        if pct != self.settings.volume {
            self.settings.volume = pct;
            echo_core::store::save_settings(&self.dirs.config, &self.settings);
        }
        cx.notify();
    }

    // ------------------------------------------------------------ barre du haut

    /// La barre du haut, commune à toutes les pages : historique, recherche, import.
    fn top_bar(&self, cx: &mut Context<Self>, vw: f32) -> Div {
        let th = self.th;
        let can_back = !self.history.is_empty();
        let back = div()
            .id("nav-back")
            .flex()
            .items_center()
            .justify_center()
            .size(px(30.0))
            .flex_none()
            .rounded_full()
            .cursor_pointer()
            .when(can_back, |d| d.hover(|s| s.bg(th.line)).on_click(cx.listener(|this, _e, _w, cx| {
                this.back();
                cx.notify();
            })))
            .when(!can_back, |d| d.opacity(0.35))
            .child(icon("arrow_left", 17.0, if can_back { th.muted } else { th.muted2 }));
        let fwd = div()
            .id("nav-fwd")
            .flex()
            .items_center()
            .justify_center()
            .size(px(30.0))
            .flex_none()
            .rounded_full()
            .opacity(0.35)
            .child(icon("arrow_right", 17.0, th.muted2));
        let search_w = (vw * 0.38).clamp(240.0, 560.0);
        div()
            .flex()
            .items_center()
            .gap_of(14.0)
            .h(px(76.0))
            .flex_none()
            .pad4(24.0, 0.0, 24.0, 0.0)
            .child(div().flex().items_center().gap_of(2.0).child(back).child(fwd))
            .child(div().flex_1().min_w_0().flex().justify_center().child(self.search_box(cx, search_w, Some("Search songs, artists, albums…"))))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_of(16.0)
                    .child(div().text_size(px(th.label())).font_weight(FontWeight::MEDIUM).text_color(th.muted2).child("LOCAL LIBRARY"))
                    .child(primary_btn(&th, "import-music", Some("plus"), "Import music").on_click(cx.listener(|this, _e, _w, cx| this.add_folders(cx)))),
            )
    }

    /// La file d'attente : en-tête (enregistrer, vider) et liste. Dans une feuille, le titre est
    /// déjà celui de la feuille.
    pub fn queue_box(&self, cx: &mut Context<Self>, in_sheet: bool) -> Div {
        let th = self.th;
        let count = self.queue.len();
        let queue_head = div()
            .flex()
            .items_center()
            .gap_of(10.0)
            .mb_of(10.0)
            .children((!in_sheet).then(|| div().font_weight(FontWeight::SEMIBOLD).text_size(px(th.rem(1.1))).child("Play queue")))
            .child(div().text_size(px(th.rem(0.82))).text_color(th.muted).child(if count == 0 { String::new() } else if count == 1 { "1 song".to_string() } else { format!("{count} songs") }))
            .child(div().flex_1())
            .child(ghost_btn(&th, "queue-save", Some("save"), "Save", true).on_click(cx.listener(|this, _ev, _window, cx| {
                this.ask_save_queue();
                cx.notify();
            })))
            .child(ghost_btn(&th, "queue-clear", Some("trash"), "Clear", true).on_click(cx.listener(|this, _ev, _window, cx| {
                this.clear_queue();
                cx.notify();
            })));

        let queue_body: AnyElement = if self.queue.is_empty() {
            div().text_size(px(th.rem(0.82))).text_color(th.muted).child("The queue is empty. Pick a song in your library.").into_any_element()
        } else {
            uniform_list(
                "queue",
                self.queue.len(),
                cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
                    let th = this.th;
                    let cur = this.current_pos();
                    range
                        .map(|k| {
                            let row = this.queue[k];
                            let it = &this.items[row];
                            let is_cur = cur == Some(k);
                            let name = if it.artist.is_empty() { it.title.to_string() } else { format!("{} — {}", it.title, it.artist) };
                            let (text, hover) = (th.text, th.hover);
                            let r = div()
                                .id(("q", k))
                                .group("qrow")
                                .flex()
                                .items_center()
                                .gap_of(10.0)
                                .w_full()
                                .h(px(40.0))
                                .pad_xy(12.0, 9.0)
                                .rounded(px(th.soft))
                                .cursor_pointer()
                                .text_size(px(th.rem(0.88)))
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    this.play_at(k);
                                    cx.notify();
                                }))
                                .on_mouse_down(MouseButton::Right, cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                                    this.open_menu(row, ev.position, None, Some(k));
                                    cx.notify();
                                }))
                                .on_drag(DraggedQueueItem(k), {
                                    let label = SharedString::from(name.clone());
                                    move |_, _, _, cx| cx.new(|_| DragGhost { label: label.clone(), th })
                                })
                                .on_drop(cx.listener(move |this, d: &DraggedQueueItem, _window, cx| {
                                    this.move_in_queue(d.0, k);
                                    cx.notify();
                                }));
                            let r = if is_cur { r.bg(alpha(th.accent, 0.11)).text_color(th.accent) } else { r.text_color(th.muted).hover(move |s| s.bg(hover).text_color(text)) };
                            r.child(div().w(px(14.0)).flex_none().text_color(th.muted2).opacity(0.0).group_hover("qrow", |s| s.opacity(0.8)).child(icon("grip", 14.0, th.muted2)))
                                .child(div().w(px(26.0)).flex_none().text_size(px(th.rem(0.78))).text_color(th.muted2).child(format!("{}", k + 1)))
                                .child(div().flex_1().min_w_0().truncate().child(name))
                                .child(div().flex_none().text_size(px(th.rem(0.88))).child(it.duration.clone()))
                                .child(
                                    div()
                                        .id(("qx", k))
                                        .group("qx")
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .size(px(24.0))
                                        .flex_none()
                                        .rounded_full()
                                        .text_color(th.muted2)
                                        .opacity(0.0)
                                        .group_hover("qrow", |s| s.opacity(1.0))
                                        .hover(move |s| s.bg(th.line).text_color(text))
                                        .when(is_cur, |d| d.invisible())
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            cx.stop_propagation();
                                            this.remove_from_queue(k);
                                            cx.notify();
                                        }))
                                        .child(icon_hover("close", 13.0, th.muted2, th.text, "qx")),
                                )
                        })
                        .collect()
                }),
            )
            .h_full()
            .into_any_element()
        };

        // La carte « Keep the music going » de la maquette, sous la file.
        let th2 = self.th;
        let keep = self.settings.keep_going;
        let card = div()
            .flex()
            .items_center()
            .gap_of(12.0)
            .mt_of(12.0)
            .p(px(14.0))
            .rounded(px(th2.md))
            .bg(th2.surface)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .child(div().text_size(px(th2.body())).font_weight(FontWeight::SEMIBOLD).child("Keep the music going"))
                    .child(div().text_size(px(th2.meta())).text_color(th2.muted).child("Autoplay similar local tracks")),
            )
            .child(switch(&th2, "keep-going", keep).on_click(cx.listener(|this, _e, _w, cx| {
                this.settings.keep_going = !this.settings.keep_going;
                this.settings_changed(cx);
            })));

        div().flex().flex_col().flex_1().min_h_0().child(queue_head).child(div().flex_1().min_h_0().child(queue_body)).child(card)
    }

    /// Le visualiseur : une barre par bande, dégradé de la palette, haut arrondi.
    pub fn spectrum(&self, width: f32, height: f32) -> Div {
        let th = self.th;
        let n = self.shown.len();
        let gap = (width / n as f32 / 4.0).round().max(2.0);
        let bar = (width - gap * (n as f32 - 1.0)) / n as f32;
        let radius = (bar / 2.0).min(3.0);
        div().flex().items_end().gap_of(gap).h(px(height)).children(self.shown.iter().enumerate().map(|(i, v)| {
            let t = i as f32 / (n as f32 - 1.0);
            let c = crate::theme::mix(th.accent2, th.accent, t);
            div().w(px(bar)).h(px((v * height * 0.95).max(2.0))).rounded_tl(px(radius)).rounded_tr(px(radius)).bg(alpha(c, 0.75))
        }))
    }

    // --------------------------------------------------------- Bibliothèque

    fn sort_label(&self) -> &'static str {
        match self.tab {
            Tab::Songs => match self.sort {
                Sort::Title => "Title",
                Sort::Artist => "Artist",
                Sort::Album => "Album",
                Sort::Duration => "Duration",
            },
            Tab::Albums => match self.album_sort {
                AlbumSort::Name => "Title",
                AlbumSort::Artist => "Artist",
                AlbumSort::Year => "Year",
                AlbumSort::Added => "Recently added",
            },
            Tab::Artists => match self.artist_sort {
                ArtistSort::Name => "Name",
                ArtistSort::Count => "Songs",
                ArtistSort::Plays => "Plays",
            },
            Tab::Genres => "Songs",
        }
    }

    /// Les choix du tri : ils dépendent de l'onglet.
    fn sort_choices(&self) -> Vec<(&'static str, SortPick)> {
        match self.tab {
            Tab::Songs => vec![("Title", SortPick::Song(Sort::Title)), ("Artist", SortPick::Song(Sort::Artist)), ("Album", SortPick::Song(Sort::Album)), ("Duration", SortPick::Song(Sort::Duration))],
            Tab::Albums => vec![("Title", SortPick::Album(AlbumSort::Name)), ("Artist", SortPick::Album(AlbumSort::Artist)), ("Year", SortPick::Album(AlbumSort::Year)), ("Recently added", SortPick::Album(AlbumSort::Added))],
            Tab::Artists => vec![("Name", SortPick::Artist(ArtistSort::Name)), ("Songs", SortPick::Artist(ArtistSort::Count)), ("Plays", SortPick::Artist(ArtistSort::Plays))],
            Tab::Genres => vec![("Songs", SortPick::Song(Sort::Title))],
        }
    }

    /// Le champ de recherche de la bibliothèque (et de la disposition minimaliste).
    pub fn search_box(&self, cx: &mut Context<Self>, width: f32, placeholder: Option<&'static str>) -> Stateful<Div> {
        let th = self.th;
        let searching = self.search_focus;
        div()
            .id("search")
            .flex()
            .items_center()
            .gap_of(9.0)
            .min_w_0()
            .w(px(width))
            .pad_xy(12.0, 8.0)
            .rounded(px(th.soft))
            .bg(th.surface2)
            .border_1()
            .border_color(if searching { alpha(th.accent, 0.6) } else { th.line })
            .text_color(th.muted2)
            .cursor_text()
            .on_click(cx.listener(|this, _e, _w, cx| {
                this.search_focus = true;
                cx.notify();
            }))
            .child(icon("search", 15.0, th.muted2))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(th.rem(0.88)))
                    .text_color(th.text)
                    .child(crate::field::render(
                        &th,
                        &crate::field::Field { text: self.query.clone(), cur: self.query_cur.min(self.query.chars().count()) },
                        searching,
                        if let Some(p) = placeholder { p } else { match self.tab {
                            Tab::Albums => "Search albums…",
                            Tab::Artists => "Search artists…",
                            Tab::Genres => "Search genres…",
                            Tab::Songs => "Search songs, artists…",
                        } }
                    )),
            )
            .child(
                div()
                    .id("search-help")
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(20.0))
                    .flex_none()
                    .rounded_full()
                    .border_1()
                    .border_color(if self.help_open { alpha(th.accent, 0.6) } else { th.line2 })
                    .text_color(if self.help_open { th.accent } else { th.muted2 })
                    .text_size(px(th.rem(0.72)))
                    .cursor_pointer()
                    .child(self.help_spot.marker())
                    .child("?")
                    .on_click(cx.listener(|this, _e, _w, cx| {
                        cx.stop_propagation();
                        this.help_open = !this.help_open;
                        cx.notify();
                    })),
            )
    }

    pub fn library_view(&self, cx: &mut Context<Self>, vw: f32, _in_sheet: bool) -> AnyElement {
        let th = self.th;
        // Les onglets éditoriaux de la maquette : un soulignement lime sous l'actif.
        let tab = |id: &'static str, label: &'static str, which: Tab| {
            let on = self.tab == which;
            div()
                .id(id)
                .relative()
                .flex()
                .flex_col()
                .gap_of(6.0)
                .pb(px(7.0))
                .mr(px(26.0))
                .cursor_pointer()
                .text_size(px(th.body()))
                .font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                .text_color(if on { th.accent } else { th.muted })
                .hover(|s| s.text_color(th.text))
                .on_click(cx.listener(move |this, _e, _w, cx| {
                    this.tab = which;
                    this.lib_open = None;
                    cx.notify();
                }))
                .child(SharedString::from(label))
                .children(on.then(|| div().absolute().left_0().right_0().bottom_0().h(px(2.0)).rounded_full().bg(th.accent)))
        };
        let tabs = div()
            .flex()
            .items_end()
            .border_b_1()
            .border_color(th.line)
            .child(tab("tab-albums", "Albums", Tab::Albums))
            .child(tab("tab-songs", "Songs", Tab::Songs))
            .child(tab("tab-artists", "Artists", Tab::Artists))
            .child(tab("tab-genres", "Genres", Tab::Genres));

        let sort_btn = div()
            .id("sort")
            .flex()
            .items_center()
            .gap_of(8.0)
            .cursor_pointer()
            .text_size(px(th.meta()))
            .text_color(th.muted)
            .hover(|s| s.text_color(th.text))
            .child(self.sort_label())
            .child(icon("arrow_down", 13.0, th.muted2))
            .on_click(cx.listener(|this, _e, _w, cx| {
                this.sort_open = !this.sort_open;
                cx.notify();
            }));
        let sort_menu = if self.sort_open {
            let mut menu = div()
                .absolute()
                .top(px(26.0))
                .right_0()
                .w(px(160.0))
                .p(px(5.0))
                .rounded(px(th.md))
                .bg(th.surface)
                .border_1()
                .border_color(th.line2)
                .shadow_lg();
            for (label, pick) in self.sort_choices() {
                let on = pick.is_current(self);
                let hover = th.hover;
                menu = menu.child(
                    div()
                        .id(label)
                        .pad_xy(10.0, 7.0)
                        .rounded(px(th.soft))
                        .cursor_pointer()
                        .text_size(px(th.meta()))
                        .text_color(if on { th.accent } else { th.text })
                        .hover(move |s| s.bg(hover))
                        .on_click(cx.listener(move |this, _e, _w, cx| {
                            pick.apply(this);
                            this.sort_open = false;
                            cx.notify();
                        }))
                        .child(label),
                );
            }
            Some(deferred(menu).with_priority(1))
        } else {
            None
        };

        let store = div()
            .flex()
            .flex_col()
            .items_end()
            .gap_of(2.0)
            .p(px(12.0))
            .rounded(px(th.md))
            .bg(th.surface)
            .child(div().text_size(px(th.rem(1.05))).font_weight(FontWeight::SEMIBOLD).child(format!("{} songs", thousand(self.items.len() as u64))))
            .child(
                div()
                    .text_size(px(th.meta()))
                    .text_color(th.muted)
                    .child(format!("{} albums / {} artists / {}", self.browse.albums.len(), self.browse.artists.len(), size_label(self.core.values().map(|t| t.size).sum()))),
            );

        let head = div()
            .flex()
            .items_start()
            .justify_between()
            .gap_of(20.0)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(div().text_size(px(th.display())).font_weight(FontWeight::SEMIBOLD).child("Your library"))
                    .child(div().mt_of(4.0).text_size(px(th.meta())).text_color(th.muted).child("A good day starts with your music.")),
            )
            .child(store);

        let tools = div()
            .flex()
            .items_end()
            .justify_between()
            .gap_of(16.0)
            .mt_of(26.0)
            .child(tabs)
            .child(div().relative().pb(px(7.0)).flex().items_center().gap_of(18.0).child(div().child(sort_btn).children(sort_menu)));

        let body: AnyElement = match self.tab {
            Tab::Songs => self.songs_list(cx, vw),
            Tab::Genres => self.genres_body(cx, vw),
            _ => self.browse_body(cx, vw),
        };

        div().flex().flex_col().size_full().child(head).child(tools).child(body).into_any_element()
    }

    /// L'onglet Genres : une carte par genre, avec le nombre de morceaux.
    fn genres_body(&self, cx: &mut Context<Self>, vw: f32) -> AnyElement {
        let th = self.th;
        let words: Vec<String> = crate::browse::norm(&self.query).split_whitespace().map(str::to_string).collect();
        let genres: Vec<&crate::browse::Genre> = self.browse.genres.iter().filter(|g| words.iter().all(|w| crate::browse::norm(&g.name).contains(w))).collect();
        if genres.is_empty() {
            return div().mt_of(30.0).text_size(px(th.meta())).text_color(th.muted2).child("No genres in your files yet.").into_any_element();
        }
        let cols = (((vw - 216.0 - 48.0 + 12.0) / 192.0).floor() as usize).max(2);
        div()
            .id("genre-grid")
            .overflow_y_scroll()
            .flex()
            .flex_wrap()
            .gap_of(12.0)
            .pt(px(18.0))
            .children(genres.iter().enumerate().map(|(i, g)| {
                let name = g.name.clone();
                let count = g.rows.len();
                let label = name.clone();
                div()
                    .id(("genre", i))
                    .flex()
                    .flex_col()
                    .gap_of(6.0)
                    .w(px(180.0))
                    .flex_none()
                    .p(px(16.0))
                    .rounded(px(th.md))
                    .bg(th.surface)
                    .cursor_pointer()
                    .hover(|s| s.bg(th.surface2))
                    .on_click(cx.listener(move |this, _e, _w, cx| {
                        this.remember();
                        this.query = name.clone();
                        this.tab = Tab::Songs;
                        this.refilter();
                        cx.notify();
                    }))
                    .child(div().truncate().text_size(px(th.rem(1.1))).font_weight(FontWeight::SEMIBOLD).child(SharedString::from(label)))
                    .child(div().text_size(px(th.meta())).text_color(th.muted).child(format!("{} songs", count)))
            }))
            .child(div().w(px(0.0)).flex_none().h(px(cols as f32 * 0.0)))
            .into_any_element()
    }

    fn songs_list(&self, cx: &mut Context<Self>, vw: f32) -> AnyElement {
        let th = self.th;
        let results = if self.query.is_empty() {
            None
        } else {
            Some(match self.visible.len() {
                0 => "No results".to_string(),
                1 => "1 result".to_string(),
                n => format!("{n} results"),
            } + if echo_core::search::parse(&self.query).advanced { " · advanced search" } else { "" })
        };
        let search_bar = results.map(|label| {
            div()
                .flex()
                .items_center()
                .gap_of(10.0)
                .mb_of(10.0)
                .text_size(px(th.rem(0.88)))
                .child(label)
                .child(div().flex_1())
                .child(ghost_btn(&th, "search-play", Some("play"), "Play all", true).on_click(cx.listener(|this, _e, _w, cx| {
                    if let Some(&first) = this.visible.first() {
                        this.play_from_list(first);
                    }
                    cx.notify();
                })))
                .child(ghost_btn(&th, "search-save", Some("sparkles"), "Smart playlist", true).on_click(cx.listener(|this, _e, _w, cx| {
                    let q = this.query.clone();
                    this.ask_smart_playlist(q);
                    cx.notify();
                })))
        });
        // La colonne Album n'a pas sa place dans une fenêtre étroite : le titre passe devant.
        // Colonne Album : seulement si la fenêtre le permet et si les fichiers en ont un.
        let show_album = vw > 980.0 && self.items.iter().any(|i| !i.album.is_empty());
        let list_head = div()
            .flex()
            .items_center()
            .gap_of(14.0)
            .pad4(12.0, 0.0, 12.0, 8.0)
            .border_b_1()
            .border_color(th.line)
            .text_size(px(th.rem(0.72)))
            .text_color(th.muted2)
            .child(div().w(px(34.0)).flex_none())
            .child(div().flex_1().min_w_0().child("TITLE"))
            .children(show_album.then(|| div().flex_1().min_w_0().child("ALBUM")))
            .child(div().w(px(62.0)).flex_none().text_right().child("DURATION"));

        let list = uniform_list(
            "songs",
            self.visible.len(),
            cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
                let th = this.th;
                let current = this.current_row();
                let playing = this.now.lock().unwrap().playing;
                range
                    .map(|k| {
                        let row = this.visible[k];
                        let it: &Item = &this.items[row];
                        let is_cur = current == Some(row);
                        let hover = th.hover;
                        let r = div()
                            .id(("row", k))
                            .flex()
                            .items_center()
                            .gap_of(14.0)
                            .w_full()
                            .h(px(52.0))
                            .pad_xy(12.0, 0.0)
                            .rounded(px(th.soft))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _e, _w, cx| {
                                this.play_from_list(row);
                                cx.notify();
                            }))
                            .on_mouse_down(MouseButton::Right, cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                                this.open_menu(row, ev.position, None, None);
                                cx.notify();
                            }));
                        let r = if is_cur { r.bg(alpha(th.accent, 0.10)) } else { r.hover(move |s| s.bg(hover)) };
                        r.child(
                            div()
                                .w(px(34.0))
                                .flex_none()
                                .flex()
                                .justify_center()
                                .text_size(px(th.rem(0.8)))
                                .text_color(if is_cur { th.accent } else { th.muted2 })
                                .child(if is_cur && playing { "♪".to_string() } else { format!("{}", k + 1) }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap_of(12.0)
                                .child(thumb(&th, it.thumb.as_ref()))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .child(div().truncate().text_size(px(th.body())).text_color(if is_cur { th.accent } else { th.text }).child(it.title.clone()))
                                        .child(div().truncate().text_size(px(th.meta())).text_color(th.muted).child(it.artist.clone())),
                                ),
                        )
                        .children(show_album.then(|| div().flex_1().min_w_0().truncate().text_size(px(th.meta())).text_color(th.muted2).child(it.album.clone())))
                        .child(div().w(px(62.0)).flex_none().text_right().text_size(px(th.mono())).text_color(th.muted2).child(it.duration.clone()))
                    })
                    .collect()
            }),
        )
        .h_full();

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .children(search_bar)
            .child(list_head)
            .child(div().flex_1().min_h_0().child(list))
            .into_any_element()
    }

    // ---------------------------------------------------------------- paroles

    fn lyrics_overlay(&self, cx: &mut Context<Self>, now: &Now) -> AnyElement {
        use echo_core::lyrics::{Line, Lyrics};
        let th = self.th;
        let anim = self.anim();
        let current = self.current_row();
        let (title, artist) = match current.map(|i| &self.items[i]) {
            Some(it) => (it.title.clone(), it.artist.clone()),
            None => (SharedString::from("Nothing playing"), SharedString::from("")),
        };

        let head = div()
            .flex()
            .items_center()
            .justify_between()
            .pad_xy(24.0, 18.0)
            .child(
                div()
                    .child(div().text_size(px(th.rem(1.2))).font_weight(FontWeight::SEMIBOLD).child("Lyrics"))
                    .child(div().mt_of(2.0).text_size(px(th.meta())).text_color(th.muted).child(if artist.is_empty() { title.clone() } else { SharedString::from(format!("{} · {}", title, artist)) })),
            )
            .child(icon_btn(&th, "lyrics-close", "close", 18.0, false).on_click(cx.listener(|this, _e, _w, cx| {
                this.lyrics_open = false;
                cx.notify();
            })));

        // L'état : chargement, paroles synchronisées, texte simple, instrumental ou rien.
        let loading = self.lyrics_busy.is_some();
        let body: AnyElement = match &self.lyrics {
            Some(Lyrics { synced: Some(lines), .. }) if !lines.is_empty() => {
                // Avant la première ligne (intro), aucune n'est active : rien n'est surligné.
                let cur = lines.iter().rposition(|l| l.ms <= now.position_ms);
                let from = cur.unwrap_or(0).saturating_sub(4);
                let to = (cur.unwrap_or(0) + 7).min(lines.len());
                div()
                    .id("lyrics-lines")
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_of(14.0)
                    .pad_xy(24.0, 40.0)
                    .children((from..to).map(|i| {
                        let Line { ms, text } = lines[i].clone();
                        let dist = cur.map(|c| i.abs_diff(c));
                        let color = match dist {
                            Some(0) => th.accent,
                            Some(1) => th.text,
                            _ => th.muted,
                        };
                        let line = div()
                            .id(("ly", i))
                            .max_w(px(860.0))
                            .text_center()
                            .cursor_pointer()
                            .text_color(color)
                            .opacity(match dist {
                                Some(0) | Some(1) => 1.0,
                                Some(2) => 0.7,
                                _ => 0.45,
                            })
                            .text_size(px(if dist == Some(0) { th.rem(1.75) } else { th.rem(1.28) }))
                            .font_weight(if dist == Some(0) { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                            .on_click(cx.listener(move |this, _e, _w, _cx| {
                                if let Some(p) = &this.player {
                                    p.seek(ms);
                                }
                            }))
                            .child(if text.trim().is_empty() { "♪".to_string() } else { text });
                        // La ligne active respire : elle monte et s'éclaire à chaque changement.
                        if anim && dist == Some(0) {
                            crate::motion::rise(line, SharedString::from(format!("ly-current-{}", i)), true)
                        } else if anim {
                            crate::motion::fade(line, SharedString::from(format!("ly-{}", i)), true)
                        } else {
                            line.into_any_element()
                        }
                    }))
                    .into_any_element()
            }
            Some(Lyrics { plain: Some(text), .. }) => {
                let block = div()
                    .id("plain")
                    .overflow_y_scroll()
                    .flex_1()
                    .pad_xy(24.0, 8.0)
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .max_w(px(760.0))
                            .text_size(px(th.rem(1.05)))
                            .line_height(gpui::relative(1.7))
                            .text_color(th.text)
                            .child(text.clone()),
                    );
                if anim { crate::motion::rise(block, "lyrics-plain", true) } else { block.into_any_element() }
            }
            Some(Lyrics { instrumental: true, .. }) => div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(th.rem(1.1)))
                .text_color(th.muted)
                .child("Instrumental track")
                .into_any_element(),
            _ if loading => div()
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_of(14.0)
                .child(div().size(px(18.0)).rounded_full().border_2().border_color(alpha(th.accent, 0.85)).child(div().size(px(6.0)).rounded_full().bg(th.accent)))
                .child(div().text_size(px(th.meta())).text_color(th.muted).child("Looking for lyrics…"))
                .into_any_element(),
            _ => {
                let hint = if self.settings.lyrics_online {
                    "No lyrics found for this song."
                } else {
                    "No lyrics for this song. Turn on “Look up lyrics online” in Settings to search LRCLIB."
                };
                let msg = div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_of(12.0)
                    .child(div().text_size(px(th.rem(1.05))).text_color(th.muted).child(hint))
                    .child(
                        ghost_btn(&th, "lyrics-online", Some("search"), "Search online", false).on_click(cx.listener(|this, _e, _w, cx| {
                            this.settings.lyrics_online = true;
                            this.settings_changed(cx);
                            this.lyrics_for = None;
                            this.refresh_lyrics(cx);
                            cx.notify();
                        })),
                    );
                if anim { crate::motion::fade(msg, "lyrics-empty", true) } else { msg.into_any_element() }
            }
        };

        let page = div()
            .id("lyrics-page")
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .bg(th.bg)
            .child(head)
            .child(body);
        if anim {
            crate::motion::pop(page, "lyrics-open", true)
        } else {
            page.into_any_element()
        }
    }
}

fn time_label(th: &Theme, text: String) -> Div {
    div().w(px(34.0)).flex_none().text_center().text_size(px(th.rem(0.74))).text_color(th.muted2).child(text)
}

impl Echo {
    /// La pastille « Lecture de la bibliothèque… ».
    fn scan_pill(&self) -> Option<AnyElement> {
        let th = self.th;
        if !self.scanning {
            return None;
        }
        Some(
            div()
                .absolute()
                .top(px(14.0))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_of(10.0)
                        .pad_xy(14.0, 9.0)
                        .rounded_full()
                        .bg(th.surface)
                        .border_1()
                        .border_color(th.line2)
                        .text_size(px(th.rem(0.82)))
                        .text_color(th.muted)
                        .child(icon("refresh", 14.0, th.accent))
                        .child("Scanning your library…"),
                )
                .into_any_element(),
        )
    }
}

impl Render for Echo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let th = self.th;
        let now = self.now.lock().unwrap().clone();
        let vw: f32 = window.viewport_size().width.into();
        let vh: f32 = window.viewport_size().height.into();
        if !self.focus.is_focused(window) {
            window.focus(&self.focus);
        }
        self.services.window_active.store(window.is_window_active(), std::sync::atomic::Ordering::Relaxed);
        if self.raise.swap(false, std::sync::atomic::Ordering::SeqCst) {
            window.activate_window();
        }

        let want_visual = self.settings.visualizer != "off" && self.view == View::Library && self.lib_open.is_none();
        if want_visual != self.visual_on {
            self.visual_on = want_visual;
            if let Some(p) = &self.player {
                p.visual(want_visual);
            }
        }

        // Une clé par page : changer de vue (ou d'album, d'artiste, de playlist) rejoue le fondu.
        let page_key = format!(
            "page-{}-{}-{}",
            match self.view {
                View::Search => "search",
                View::Library => "library",
                View::Favorites => "favorites",
                View::Recent => "recent",
                View::Folders => "folders",
                View::Playlists => "playlists",
                View::Settings => "settings",
            },
            match &self.lib_open {
                Some(crate::app::Open::Album(k)) => format!("a{k}"),
                Some(crate::app::Open::Artist(k)) => format!("r{k}"),
                None => String::new(),
            },
            self.pl_open,
        );
        let animate = self.settings.animations;

        let main: AnyElement = match self.view {
            View::Search => self.search_view(cx, vw),
            View::Library => self.library_view(cx, vw, false),
            View::Favorites => self.favorites_view(cx, vw),
            View::Recent => self.recent_view(cx, vw),
            View::Folders => self.folders_view(cx, vw),
            View::Playlists => self.playlists_view(cx, false),
            View::Settings => self.settings_view(cx, vw, false),
        };
        let main = crate::motion::rise(div().size_full().child(main), gpui::SharedString::from(page_key), animate);

        div()
            .relative()
            .flex()
            .size_full()
            .bg(th.bg)
            .text_color(th.text)
            .font_family(self.font())
            .text_size(px(th.rem))
            .line_height(gpui::relative(1.28))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _window, cx| this.key_down(ev, cx)))
            .child(self.sidebar(cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(self.top_bar(cx, vw))
                    .child(div().flex_1().min_h_0().overflow_hidden().pad4(24.0, 0.0, 24.0, 0.0).child(main))
                    .child(self.player_bar(cx, &now, vw)),
            )
            .children(if self.lyrics_open { Some(self.lyrics_overlay(cx, &now)) } else { None })
            .children(self.scan_pill())
            .children(self.sound_layer(cx, vw, vh))
            .children(self.help_layer(cx, vw, vh))
            .children(self.overlay_layer(cx, vw, vh))
            .into_any_element()
    }
}
