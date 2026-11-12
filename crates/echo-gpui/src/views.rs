//! L'affichage d'Écho en mode normal : menu, barre de lecture, Écouter, Bibliothèque,
//! Playlists, Réglages. Les dimensions viennent de styles.css (mode normal).

use crate::app::{AlbumSort, ArtistSort, Echo, Item, Now, Sort, Tab, View};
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
            .bg(self.th.panel)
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

    fn nav_item(&self, cx: &mut Context<Self>, name: &'static str, label: &'static str, view: View) -> impl IntoElement {
        let th = self.th;
        let active = self.view == view;
        let (text, line) = (th.text, th.line);
        let b = div()
            .id(label)
            .group("nav")
            .flex()
            .items_center()
            .gap_of(11.0)
            .pad_xy(11.0, 10.0)
            .rounded(px(th.soft))
            .cursor_pointer()
            .text_size(px(th.rem(0.92)))
            .child(if active { icon(name, 17.0, th.accent).into_any_element() } else { icon_hover(name, 17.0, th.muted, th.text, "nav").into_any_element() })
            .child(label)
            .on_click(cx.listener(move |this, _ev, _window, cx| {
                this.view = view;
                this.lyrics_open = false;
                cx.notify();
            }));
        if active {
            b.bg(alpha(th.accent, 0.13)).text_color(th.accent)
        } else {
            b.text_color(th.muted).hover(move |s| s.bg(line).text_color(text))
        }
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let th = self.th;
        let count = self.items.len();
        let label = match count {
            0 => "Aucun morceau".to_string(),
            1 => "1 morceau".to_string(),
            n => format!("{n} morceaux"),
        };
        div()
            .flex()
            .flex_col()
            .w(px(232.0))
            .flex_none()
            .h_full()
            .pad_xy(12.0, 18.0)
            .bg(th.sidebar)
            .border_r_1()
            .border_color(th.line)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_of(10.0)
                    .pad_xy(8.0, 0.0)
                    .child(
                        div()
                            .size(px(28.0))
                            .rounded(px(th.soft))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(gpui::white())
                            .bg(linear_gradient(140.0, linear_color_stop(th.accent, 0.0), linear_color_stop(th.accent2, 1.0)))
                            .child(icon("waveform", 16.0, gpui::white())),
                    )
                    .child(div().text_size(px(th.rem(1.06))).font_weight(FontWeight::SEMIBOLD).child("Écho")),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_of(3.0)
                    .mt_of(18.0)
                    .child(self.nav_item(cx, "home", "Écouter", View::Listen))
                    .child(self.nav_item(cx, "library", "Bibliothèque", View::Library))
                    .child(self.nav_item(cx, "playlist", "Playlists", View::Playlists))
                    .child(self.nav_item(cx, "settings", "Réglages", View::Settings)),
            )
            .child(if self.view == View::Settings { self.settings_nav(cx).into_any_element() } else { div().flex_1().into_any_element() })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_of(8.0)
                    .child(div().pad4(8.0, 0.0, 8.0, 4.0).text_size(px(th.rem(0.78))).text_color(th.muted).child(label))
                    .child(ghost_btn(&th, "rescan", Some("refresh"), "Actualiser", false).on_click(cx.listener(|this, _e, _w, cx| {
                        this.rescan(cx);
                        cx.notify();
                    })))
                    .child(ghost_btn(&th, "add-folder", Some("plus"), "Ajouter un dossier", false).on_click(cx.listener(|this, _e, _w, cx| this.add_folders(cx)))),
            )
    }

    // ---------------------------------------------------- barre de lecture

    fn player_bar(&self, cx: &mut Context<Self>, now: &Now, vw: f32) -> impl IntoElement {
        let th = self.th;
        let current = self.current_row();
        let (title, artist, mini) = match current.map(|i| &self.items[i]) {
            Some(it) => (it.title.clone(), if it.artist.is_empty() { SharedString::from("—") } else { it.artist.clone() }, it.cover.as_ref()),
            None => ("Aucun morceau".into(), "—".into(), None),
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
            .child(cover_box(&th, mini, 42.0, th.soft))
            .child(
                div()
                    .min_w_0()
                    .child(div().truncate().text_size(px(th.rem(0.9))).child(title))
                    .child(div().truncate().text_size(px(th.rem(0.8))).text_color(th.muted).child(artist)),
            )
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
            .pad4(20.0, 12.0, 20.0, 16.0)
            .bg(th.panel2)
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

    // ------------------------------------------------------------- Écouter

    fn listen_view(&self, cx: &mut Context<Self>, now: &Now, vw: f32) -> AnyElement {
        let th = self.th;
        let current = self.current_row();
        let it = current.map(|i| &self.items[i]);
        let title = it.map(|i| i.title.clone()).unwrap_or_else(|| "Rien en cours".into());
        let artist = it.map(|i| i.artist.clone()).unwrap_or_else(|| "Choisis un morceau dans ta bibliothèque".into());

        let play_big = div()
            .id("play-big")
            .flex()
            .items_center()
            .justify_center()
            .size(px(56.0))
            .flex_none()
            .rounded_full()
            .cursor_pointer()
            .bg(th.accent)
            .text_color(th.accent_ink)
            .shadow(vec![BoxShadow { color: alpha(th.accent, 0.35).into(), offset: gpui::point(px(0.0), px(10.0)), blur_radius: px(26.0), spread_radius: px(0.0) }])
            .child(icon(if now.playing { "pause_fill" } else { "play_fill" }, 20.0, th.accent_ink))
            .on_click(cx.listener(|this, _ev, _window, cx| {
                this.toggle_play();
                cx.notify();
            }));

        let card = div()
            .flex()
            .items_center()
            .gap_of(22.0)
            .p(px(20.0))
            .mb_of(24.0)
            .rounded(px(th.lg))
            .bg(th.panel)
            .border_1()
            .border_color(th.line)
            .child(
                div()
                    .id("listen-cover")
                    .group("lcover")
                    .relative()
                    .flex_none()
                    .cursor_pointer()
                    .child(cover_box(&th, it.and_then(|i| i.cover.as_ref()), 150.0, th.md))
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .rounded(px(th.md))
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(gpui::hsla(0.0, 0.0, 0.0, 0.4))
                            .opacity(0.0)
                            .group_hover("lcover", |s| s.opacity(1.0))
                            .child(icon("sliders", 22.0, gpui::white())),
                    )
                    .on_click(cx.listener(|this, _e, _w, cx| {
                        if let Some(row) = this.current_row() {
                            this.open_cover(row, None, cx);
                        }
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(div().text_size(px(th.rem(0.72))).text_color(th.muted2).child("EN COURS DE LECTURE"))
                    .child(div().mt_of(6.0).truncate().text_size(px(th.rem(1.7))).font_weight(FontWeight::SEMIBOLD).child(title))
                    .child(div().mt_of(4.0).truncate().text_color(th.muted).child(artist))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_of(12.0)
                            .mt_of(18.0)
                            .child(play_big)
                            .child(ghost_btn(&th, "shuffle-listen", Some("shuffle"), "Aléatoire", false).on_click(cx.listener(|this, _ev, _window, cx| {
                                this.play_shuffled();
                                cx.notify();
                            })))
                            .child(ghost_btn(&th, "edit-listen", Some("sliders"), "Modifier", false).on_click(cx.listener(|this, _ev, _window, cx| {
                                if let Some(row) = this.current_row() {
                                    this.open_editor(row);
                                }
                                cx.notify();
                            }))),
                    ),
            );

        let bars = if self.settings.visualizer == "off" {
            None
        } else {
            Some(self.spectrum((vw - 232.0 - 48.0).max(100.0), 44.0).mar4(0.0, 14.0, 0.0, 18.0))
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .child(view_title(&th, "Écouter").mb_of(16.0))
            .child(card)
            .children(bars)
            .child(self.queue_box(cx, false))
            .into_any_element()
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
            .children((!in_sheet).then(|| div().font_weight(FontWeight::SEMIBOLD).text_size(px(th.rem(1.0))).child("File d'attente")))
            .child(div().text_size(px(th.rem(0.82))).text_color(th.muted).child(if count == 0 { String::new() } else if count == 1 { "1 morceau".to_string() } else { format!("{count} morceaux") }))
            .child(div().flex_1())
            .child(ghost_btn(&th, "queue-save", Some("save"), "Enregistrer", true).on_click(cx.listener(|this, _ev, _window, cx| {
                this.ask_save_queue();
                cx.notify();
            })))
            .child(ghost_btn(&th, "queue-clear", Some("trash"), "Vider", true).on_click(cx.listener(|this, _ev, _window, cx| {
                this.clear_queue();
                cx.notify();
            })));

        let queue_body: AnyElement = if self.queue.is_empty() {
            div().text_size(px(th.rem(0.82))).text_color(th.muted).child("La file est vide. Choisis un morceau dans la bibliothèque.").into_any_element()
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

        div().flex().flex_col().flex_1().min_h_0().child(queue_head).child(div().flex_1().min_h_0().child(queue_body))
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
                Sort::Title => "Titre",
                Sort::Artist => "Artiste",
                Sort::Album => "Album",
                Sort::Duration => "Durée",
            },
            Tab::Albums => match self.album_sort {
                AlbumSort::Name => "Titre",
                AlbumSort::Artist => "Artiste",
                AlbumSort::Year => "Année",
                AlbumSort::Added => "Ajout récent",
            },
            Tab::Artists => match self.artist_sort {
                ArtistSort::Name => "Nom",
                ArtistSort::Count => "Morceaux",
                ArtistSort::Plays => "Écoutes",
            },
        }
    }

    /// Les choix du tri : ils dépendent de l'onglet.
    fn sort_choices(&self) -> Vec<(&'static str, SortPick)> {
        match self.tab {
            Tab::Songs => vec![("Titre", SortPick::Song(Sort::Title)), ("Artiste", SortPick::Song(Sort::Artist)), ("Album", SortPick::Song(Sort::Album)), ("Durée", SortPick::Song(Sort::Duration))],
            Tab::Albums => vec![("Titre", SortPick::Album(AlbumSort::Name)), ("Artiste", SortPick::Album(AlbumSort::Artist)), ("Année", SortPick::Album(AlbumSort::Year)), ("Ajout récent", SortPick::Album(AlbumSort::Added))],
            Tab::Artists => vec![("Nom", SortPick::Artist(ArtistSort::Name)), ("Morceaux", SortPick::Artist(ArtistSort::Count)), ("Écoutes", SortPick::Artist(ArtistSort::Plays))],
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
            .bg(th.panel2)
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
                            Tab::Albums => "Rechercher un album…",
                            Tab::Artists => "Rechercher un artiste…",
                            Tab::Songs => "Rechercher un titre, un artiste…",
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

    pub fn library_view(&self, cx: &mut Context<Self>, vw: f32, in_sheet: bool) -> AnyElement {
        let th = self.th;
        let tabs = seg_frame(&th)
            .child(seg_item(&th, "tab-songs", "Morceaux", self.tab == Tab::Songs).on_click(cx.listener(|this, _e, _w, cx| {
                this.tab = Tab::Songs;
                this.lib_open = None;
                cx.notify();
            })))
            .child(seg_item(&th, "tab-albums", "Albums", self.tab == Tab::Albums).on_click(cx.listener(|this, _e, _w, cx| {
                this.tab = Tab::Albums;
                this.lib_open = None;
                cx.notify();
            })))
            .child(seg_item(&th, "tab-artists", "Artistes", self.tab == Tab::Artists).on_click(cx.listener(|this, _e, _w, cx| {
                this.tab = Tab::Artists;
                this.lib_open = None;
                cx.notify();
            })));

        let search = self.search_box(cx, 300.0, None);

        let sort_btn = div()
            .id("sort")
            .flex()
            .items_center()
            .gap_of(10.0)
            .pad4(13.0, 9.0, 11.0, 9.0)
            .rounded(px(th.soft))
            .bg(th.panel2)
            .border_1()
            .border_color(th.line)
            .cursor_pointer()
            .text_size(px(th.rem(0.86)))
            .child(self.sort_label())
            .child(icon("arrow_down", 14.0, th.muted2))
            .on_click(cx.listener(|this, _e, _w, cx| {
                this.sort_open = !this.sort_open;
                cx.notify();
            }));
        let sort_menu = if self.sort_open {
            let mut menu = div()
                .absolute()
                .top(px(40.0))
                .right_0()
                .w(px(150.0))
                .p(px(4.0))
                .rounded(px(th.soft))
                .bg(th.panel)
                .border_1()
                .border_color(th.line2)
                .shadow_lg();
            for (key, pick) in self.sort_choices().into_iter().map(|(l, p)| (l, p)) {
                let label = key;
                let on = pick.is_current(self);
                let hover = th.hover;
                menu = menu.child(
                    div()
                        .id(label)
                        .pad_xy(10.0, 7.0)
                        .rounded(px(th.soft))
                        .cursor_pointer()
                        .text_size(px(th.rem(0.86)))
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

        let head = div()
            .flex()
            .items_center()
            .when(in_sheet, |d| d.justify_end())
            .when(!in_sheet, |d| d.justify_between())
            .gap_of(16.0)
            .mb_of(10.0)
            .children((!in_sheet).then(|| view_title(&th, "Bibliothèque")))
            .child(tabs)
            .child(div().flex().items_center().gap_of(10.0).child(search).child(div().relative().child(sort_btn).children(sort_menu)));

        let body: AnyElement = match self.tab {
            Tab::Songs => self.songs_list(cx),
            _ => self.browse_body(cx, vw),
        };

        div().flex().flex_col().size_full().child(head).child(body).into_any_element()
    }

    fn songs_list(&self, cx: &mut Context<Self>) -> AnyElement {
        let th = self.th;
        let results = if self.query.is_empty() {
            None
        } else {
            Some(match self.visible.len() {
                0 => "Aucun résultat".to_string(),
                1 => "1 résultat".to_string(),
                n => format!("{n} résultats"),
            } + if echo_core::search::parse(&self.query).advanced { " · recherche avancée" } else { "" })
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
                .child(ghost_btn(&th, "search-play", Some("play"), "Tout lire", true).on_click(cx.listener(|this, _e, _w, cx| {
                    if let Some(&first) = this.visible.first() {
                        this.play_from_list(first);
                    }
                    cx.notify();
                })))
                .child(ghost_btn(&th, "search-save", Some("sparkles"), "Playlist intelligente", true).on_click(cx.listener(|this, _e, _w, cx| {
                    let q = this.query.clone();
                    this.ask_smart_playlist(q);
                    cx.notify();
                })))
        });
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
            .child(div().flex_1().min_w_0().child("TITRE"))
            .child(div().flex_1().min_w_0().child("ALBUM"))
            .child(div().w(px(62.0)).flex_none().text_right().child("DURÉE"));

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
                                        .min_w_0()
                                        .child(div().truncate().text_size(px(th.rem(0.92))).text_color(if is_cur { th.accent } else { th.text }).child(it.title.clone()))
                                        .child(div().truncate().text_size(px(th.rem(0.82))).text_color(th.muted).child(it.artist.clone())),
                                ),
                        )
                        .child(div().flex_1().min_w_0().truncate().text_size(px(th.rem(0.82))).text_color(th.muted2).child(it.album.clone()))
                        .child(div().w(px(62.0)).flex_none().text_right().text_size(px(th.rem(0.82))).text_color(th.muted2).child(it.duration.clone()))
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
        let current = self.current_row();
        let title = current.map(|i| format!("{} · {}", self.items[i].title, self.items[i].artist)).unwrap_or_default();
        let head = div()
            .flex()
            .items_center()
            .justify_between()
            .pad_xy(24.0, 18.0)
            .child(div().child(div().text_size(px(th.rem(1.1))).font_weight(FontWeight::SEMIBOLD).child("Paroles")).child(div().text_size(px(th.rem(0.8))).text_color(th.muted).child(title)))
            .child(icon_btn(&th, "lyrics-close", "close", 18.0, false).on_click(cx.listener(|this, _e, _w, cx| {
                this.lyrics_open = false;
                cx.notify();
            })));
        let body: AnyElement = match &self.lyrics {
            Some(Lyrics { synced: Some(lines), .. }) => {
                let cur = lines.iter().rposition(|l| l.ms <= now.position_ms).unwrap_or(0);
                let from = cur.saturating_sub(4);
                let to = (cur + 7).min(lines.len());
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_of(14.0)
                    .pad_xy(24.0, 40.0)
                    .children((from..to).map(|i| {
                        let Line { ms, text } = lines[i].clone();
                        let dist = i.abs_diff(cur);
                        let color = match dist {
                            0 => th.accent,
                            1 => th.text,
                            _ => th.muted,
                        };
                        div()
                            .id(("ly", i))
                            .cursor_pointer()
                            .text_color(color)
                            .opacity(if dist <= 1 { 1.0 } else if dist == 2 { 0.7 } else { 0.45 })
                            .text_size(px(if dist == 0 { th.rem(1.7) } else { th.rem(1.3) }))
                            .font_weight(if dist == 0 { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                            .on_click(cx.listener(move |this, _e, _w, _cx| {
                                if let Some(p) = &this.player {
                                    p.seek(ms);
                                }
                            }))
                            .child(if text.trim().is_empty() { "♪".to_string() } else { text })
                    }))
                    .into_any_element()
            }
            Some(Lyrics { plain: Some(text), .. }) => div().id("plain").overflow_y_scroll().flex_1().pad_xy(24.0, 8.0).child(text.clone()).into_any_element(),
            Some(Lyrics { instrumental: true, .. }) => div().pad_xy(24.0, 40.0).text_color(th.muted).child("Morceau instrumental").into_any_element(),
            _ => div().pad_xy(24.0, 40.0).text_color(th.muted).child("Pas de paroles pour ce morceau.").into_any_element(),
        };
        div().absolute().inset_0().flex().flex_col().bg(th.bg).child(head).child(body).into_any_element()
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
                        .bg(th.panel)
                        .border_1()
                        .border_color(th.line2)
                        .text_size(px(th.rem(0.82)))
                        .text_color(th.muted)
                        .child(icon("refresh", 14.0, th.accent))
                        .child("Lecture de la bibliothèque…"),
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

        let mode = self.settings.mode.clone();
        let want_visual = self.settings.visualizer != "off"
            && match mode.as_str() {
                "compact" | "minimal" => self.sheet.is_none(),
                _ => self.view == View::Listen,
            };
        if want_visual != self.visual_on {
            self.visual_on = want_visual;
            if let Some(p) = &self.player {
                p.visual(want_visual);
            }
        }

        if mode == "compact" || mode == "minimal" {
            let page = if mode == "compact" { self.compact_view(cx, &now, vw, vh) } else { self.minimal_view(cx, &now, vw, vh) };
            let sheet = self.sheet_layer(cx, vw, vh);
            return div()
                .relative()
                .size_full()
                .bg(th.bg)
                .text_color(th.text)
                .font_family(self.font())
                .text_size(px(th.rem))
                .line_height(gpui::relative(1.28))
                .track_focus(&self.focus)
                .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _window, cx| this.key_down(ev, cx)))
                .child(page)
                .children(sheet)
                .children(if self.lyrics_open { Some(self.lyrics_overlay(cx, &now)) } else { None })
                .children(self.scan_pill())
                .children(self.sound_layer(cx, vw, vh))
                .children(self.help_layer(cx, vw, vh))
                .children(self.overlay_layer(cx, vw, vh))
                .into_any_element();
        }

        let main: AnyElement = match self.view {
            View::Listen => self.listen_view(cx, &now, vw),
            View::Library => self.library_view(cx, vw, false),
            View::Playlists => self.playlists_view(cx, false),
            View::Settings => self.settings_view(cx, vw, false),
        };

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
                    .child(div().flex_1().min_h_0().overflow_hidden().pad4(24.0, 22.0, 24.0, 0.0).child(main))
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
