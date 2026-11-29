//! L'affichage d'Écho en mode normal : menu, barre de lecture, Écouter, Bibliothèque,
//! Playlists, Réglages. Les dimensions viennent de styles.css (mode normal).

use crate::app::{AlbumSort, ArtistSort, Echo, Item, Now, Sort, Tab, View};
use crate::pages::{size_label, thousands as thousand};
use crate::theme::{alpha, Theme};
use crate::ui::*;
use gpui::{
    canvas, deferred, div, Div, Stateful, prelude::*, px, uniform_list, AnyElement, Context,
    FontWeight, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Render, SharedString, Window,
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

/// Le signe de Groove, à la taille demandée : la tuile et ses trois barres.
/// Sert de pochette de repli, et de logo partout où l'app le montre.
pub fn logo_sign(th: &Theme, side: f32) -> Div {
    let bar = side * (54.0 / 512.0);
    let gap = side * (38.0 / 512.0);
    div()
        .flex()
        .items_center()
        .justify_center()
        .gap_of(gap)
        .size(px(side))
        .flex_none()
        .rounded(px(side * (116.0 / 512.0)))
        .bg(th.accent)
        .children([118.0f32, 236.0, 160.0].into_iter().map(|h| div().w(px(bar)).h(px(side * (h / 512.0))).rounded(px(bar)).bg(th.accent_ink)))
}

/// « 1 album », « 2 albums » : jamais « 1 albums ».
pub fn plural(n: usize, one: &str, many: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {many}") }
}

/// Une pochette carrée : l'image rognée, ou le signe de Groove sur un fond uni.
/// (Avant : un simple aplat lime sans rien dedans, qui ressemblait à une image cassée.)
pub fn cover_box(th: &Theme, path: Option<&PathBuf>, side: f32, radius: f32) -> Div {
    let base = div().size(px(side)).flex_none().rounded(px(radius)).overflow_hidden();
    match path {
        Some(p) => base.bg(th.cover_bg).child(fit_img(p, radius)),
        // Le signe occupe 46 % de la case : assez présent pour dire « pas de pochette »,
        // assez discret pour ne pas crier plus fort que la musique.
        None => base.flex().items_center().justify_center().bg(th.surface2).child(logo_sign(th, side * 0.46)),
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
        // Une playlist précise ouverte garde l'allumage pour elle : « All playlists » ne
        // s'allume que sur la grille.
        let active = self.view == view && self.lib_open.is_none() && (view != View::Playlists || self.pl_open.is_empty());
        let (text, line) = (th.text, th.line);
        let compact = self.sidebar_compact;
        let b = div()
            .id(label)
            .group("nav")
            .flex()
            .items_center()
            .gap_of(if compact { 0.0 } else { 12.0 })
            .when(compact, |d| d.justify_center().p(px(11.0)))
            .when(!compact, |d| d.pad_xy(12.0, 9.0))
            .rounded(px(th.soft))
            .cursor_pointer()
            .text_size(px(th.body()))
            .child(if active { icon(name, 18.0, th.accent).into_any_element() } else { icon_hover(name, 18.0, th.muted, th.text, "nav").into_any_element() })
            .children((!compact).then(|| div().flex_1().min_w_0().truncate().child(label)))
            .children((!compact).then_some(count.filter(|c| *c > 0).map(|c| div().flex_none().text_size(px(th.meta())).text_color(if active { th.accent } else { th.muted2 }).child(c.to_string()))).flatten())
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
    /// Les proportions sont celles de l'icône (packaging/groove-icon.svg),
    /// pour que le signe à l'écran et l'icône du bureau soient le même.
    fn logo_mark(&self, side: f32) -> Div {
        logo_sign(&self.th, side)
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let th = self.th;
        let n = self.items.len();
        let label = |text: &'static str| div().pad4(14.0, 0.0, 12.0, 6.0).text_size(px(th.label())).font_weight(FontWeight::MEDIUM).text_color(th.muted2).child(text);

        // Les playlists de l'utilisateur, avec leur pastille de couleur. Toutes y sont :
        // la liste défile au lieu d'en cacher au-delà de six.
        let dots = [th.accent, th.accent2, th.danger, th.muted];
        let mut lists = div().id("side-lists").flex().flex_col().gap_of(1.0);
        for (i, pl) in self.playlists.iter().enumerate() {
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

        let compact = self.sidebar_compact;
        div()
            .flex()
            .flex_col()
            .w(px(if compact { 74.0 } else { 216.0 }))
            .flex_none()
            .min_h_0()
            .when(compact, |d| d.pad4(16.0, 20.0, 12.0, 14.0))
            .when(!compact, |d| d.pad4(20.0, 20.0, 16.0, 14.0))
            .bg(th.bg)
            .when(compact, |d| {
                // Rail : logo centré, puis le chevron seul dessous, centré lui aussi.
                d.child(div().flex().justify_center().child(self.logo_mark(30.0))).child(
                    div().flex().justify_center().mt_of(6.0).child(
                        div()
                            .id("side-toggle")
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(28.0))
                            .flex_none()
                            .rounded(px(th.soft))
                            .cursor_pointer()
                            .hover(|s| s.bg(th.line))
                            .child(icon("arrow_right", 15.0, th.muted2))
                            .on_click(cx.listener(|this, _e, _w, cx| {
                                this.sidebar_compact = false;
                                this.settings.sidebar_compact = false;
                                echo_core::store::save_settings(&this.dirs.config, &this.settings);
                                cx.notify();
                            })),
                    ),
                )
            })
            .when(!compact, |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_of(9.0)
                        .child(self.logo_mark(30.0))
                        .child(div().flex_1().text_size(px(th.rem(1.42))).font_weight(FontWeight::BOLD).child("groove"))
                        .child(
                            div()
                                .id("side-toggle")
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(px(28.0))
                                .flex_none()
                                .rounded(px(th.soft))
                                .cursor_pointer()
                                .hover(|s| s.bg(th.line))
                                .child(icon("arrow_left", 15.0, th.muted2))
                                .on_click(cx.listener(|this, _e, _w, cx| {
                                    this.sidebar_compact = true;
                                    this.settings.sidebar_compact = true;
                                    echo_core::store::save_settings(&this.dirs.config, &this.settings);
                                    cx.notify();
                                })),
                        ),
                )
            })
            .children((!compact).then(|| div().mt_of(10.0).text_size(px(th.label())).font_weight(FontWeight::MEDIUM).text_color(th.muted2).child("YOUR MUSIC. YOUR SPACE.")))
            // Le milieu de la barre défile : avec un grand texte ou un zoom à 125 %, les
            // playlists ne doivent pas sortir de l'écran ni être coupées en silence.
            .child(
                div()
                    .id("side-scroll")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children((!compact).then(|| label("COLLECTION").mt_of(26.0)))
                    .children(compact.then(|| div().h(px(22.0))))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_of(1.0)
                            .child(self.nav_item(cx, "library", "Your library", View::Library, Some(n)))
                            .child(self.nav_item(cx, "heart", "Favorites", View::Favorites, Some(self.favorite_rows().len())))
                            .child(self.nav_item(cx, "clock", "Recently played", View::Recent, None))
                            .child(self.nav_item(cx, "folder", "Local folders", View::Folders, None)),
                    )
                    .children((!compact).then(|| {
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .mt_of(24.0)
                            .child(div().pad4(0.0, 0.0, 8.0, 6.0).text_size(px(th.label())).font_weight(FontWeight::MEDIUM).text_color(th.muted2).child("PLAYLISTS"))
                            .child(icon_btn(&th, "side-new-pl", "plus", 15.0, false).on_click(cx.listener(|this, _e, _w, cx| {
                                this.ask_new_playlist(Vec::new());
                                cx.notify();
                            })))
                    }))
                    .child(self.nav_item(cx, "playlist", "All playlists", View::Playlists, Some(self.playlists.len())))
                    .children((!compact).then(|| lists)),
            )
            .children((!compact).then(|| {
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .gap_of(6.0)
                    .mt_of(12.0)
                    .p(px(14.0))
                    .rounded(px(th.md))
                    .bg(th.surface)
                    .child(div().text_size(px(th.body())).font_weight(FontWeight::SEMIBOLD).child("Smart playlists"))
                    .child(div().text_size(px(th.rem(0.8))).text_color(th.muted).child("Saved searches that fill themselves."))
                    .child(
                        div()
                            .id("side-smart")
                            .mt_of(2.0)
                            .text_size(px(th.meta()))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(th.accent)
                            .cursor_pointer()
                            .child("New smart playlist +")
                            .on_click(cx.listener(|this, _e, _w, cx| {
                                this.ask_smart_playlist(String::new());
                                cx.notify();
                            })),
                    )
            }))
            .children((!compact).then(|| {
                div()
                    .flex()
                    .items_center()
                    .gap_of(8.0)
                    .mt_of(16.0)
                    .pad4(0.0, 0.0, 0.0, 10.0)
                    .child(div().size(px(7.0)).flex_none().rounded_full().bg(th.accent))
                    .child(div().text_size(px(th.meta())).text_color(th.muted).child("All music on this device"))
            }))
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
        let pos_ms = now.pos();
        // Pendant un glissement, la barre et le temps montrent la cible, pas la lecture.
        let pos_ms = self.seek_target.unwrap_or(pos_ms);
        let ratio = if now.duration_ms > 0 { (pos_ms as f32 / now.duration_ms as f32).clamp(0.0, 1.0) } else { 0.0 };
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
                let b = ctl(&th, "love", if fav { "heart_fill" } else { "heart" }, 17.0, fav).tooltip(hint(&th, if fav { "Remove from favorites" } else { "Add to favorites" })).on_click(cx.listener(|this, _ev, _window, cx| {
                    if let Some(i) = this.current_row() {
                        let id = this.items[i].id.clone();
                        this.toggle_favorite(&id);
                        cx.notify();
                    }
                }));
                if current.is_none() { b.opacity(0.4) } else { b }
            });

        let repeat = ctl(&th, "repeat", "repeat", 17.0, repeat_on)
            .tooltip(hint(&th, "Repeat: off, all, one"))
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
                    .child(ctl(&th, "shuffle", "shuffle", 17.0, self.shuffle).tooltip(hint(&th, "Shuffle")).on_click(cx.listener(|this, _ev, _window, cx| {
                        let on = !this.shuffle;
                        this.set_shuffle(on);
                        cx.notify();
                    })))
                    .child(ctl(&th, "prev", "prev", 19.0, false).tooltip(hint(&th, "Previous")).on_click(cx.listener(|this, _ev, _window, _cx| {
                        if let Some(p) = &this.player {
                            p.step(-1);
                        }
                    })))
                    .child(ctl_play(&th, "play", now.playing).on_click(cx.listener(|this, _ev, _window, cx| {
                        this.toggle_play();
                        cx.notify();
                    })))
                    .child(ctl(&th, "next", "next", 19.0, false).tooltip(hint(&th, "Next")).on_click(cx.listener(|this, _ev, _window, _cx| {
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
                    .child(time_label(&th, mmss(pos_ms)))
                    .child(
                        self.draggable(
                            cx,
                            slider_track(&th, "seek", ratio, &self.seek_spot),
                            &self.seek_spot,
                            |this, r, cx| {
                                this.seek_preview(r);
                                cx.notify();
                            },
                            |this, cx| {
                                this.seek_commit();
                                cx.notify();
                            },
                        ),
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
                ctl(&th, "sound", "gauge", 17.0, self.sound_effect()).tooltip(hint(&th, "Sound: speed, reverb, per-song volume"))
                    .relative()
                    .child(self.sound_spot.marker())
                    .children(self.sound_badge())
                    .on_click(cx.listener(|this, _e, _w, cx| {
                        this.toggle_sound();
                        cx.notify();
                    })),
            )
            .child(ctl(&th, "queue-btn", "queue", 17.0, self.queue_open && self.right_tab == 0).tooltip(hint(&th, "Queue, lyrics and info")).on_click(cx.listener(|this, _ev, _window, cx| {
                // Le bouton annonce la file : si le tiroir est déjà ouvert sur la file, il le
                // referme ; sinon il l'ouvre sur la file, quel que soit l'onglet précédent.
                let on_queue = this.queue_open && this.right_tab == 0;
                this.queue_open = !on_queue;
                this.right_tab = 0;
                this.settings.queue_open = this.queue_open;
                echo_core::store::save_settings(&this.dirs.config, &this.settings);
                cx.notify();
            })))
            .child(ctl(&th, "lyrics-btn", "mic", 17.0, self.lyrics_open).tooltip(hint(&th, "Lyrics (L)")).on_click(cx.listener(|this, _ev, _window, cx| {
                this.lyrics_open = !this.lyrics_open;
                if this.lyrics_open {
                    this.lyrics_for = None;
                    this.refresh_lyrics(cx);
                }
                cx.notify();
            })))
            .child(ctl(&th, "mute", if self.muted { "volume_mute" } else { "volume_high" }, 17.0, false).tooltip(hint(&th, if self.muted { "Unmute" } else { "Mute" })).on_click(cx.listener(|this, _ev, _window, cx| {
                this.muted = !this.muted;
                this.apply_volume();
                cx.notify();
            })))
            .child(
                div().w(px(96.0)).flex().child(
                    self.draggable(
                        cx,
                        slider_track(&th, "volume", if self.muted { 0.0 } else { self.volume }, &self.vol_spot),
                        &self.vol_spot,
                        |this, r, cx| this.set_volume(r, cx),
                        |this, cx| {
                            this.commit_volume();
                            cx.notify();
                        },
                    ),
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

    /// Rend un curseur saisissable : le clic pose la valeur, puis la souris la mène où qu'elle aille
    /// dans la fenêtre (avant, le glissement s'arrêtait dès qu'on sortait de la piste de 18 px).
    pub fn draggable(
        &self,
        cx: &mut Context<Self>,
        el: Stateful<Div>,
        spot: &Spot,
        apply: impl Fn(&mut Echo, f32, &mut Context<Echo>) + 'static,
        commit: impl Fn(&mut Echo, &mut Context<Echo>) + 'static,
    ) -> Stateful<Div> {
        let drag = crate::app::SliderDrag { spot: spot.clone(), apply: std::rc::Rc::new(apply), commit: std::rc::Rc::new(commit) };
        el.on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                let r = drag.spot.ratio(ev.position.x);
                (drag.apply)(this, r, cx);
                this.drag = Some(drag.clone());
                cx.notify();
            }),
        )
    }

    /// Pendant un glissement : des écouteurs de toute la fenêtre, posés au dessin.
    pub fn drag_listeners(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.drag.as_ref()?;
        let me = cx.entity();
        Some(
            canvas(
                |_, _, _| {},
                move |_, _, window, _| {
                    let m = me.clone();
                    window.on_mouse_event(move |ev: &MouseMoveEvent, phase, _w, cx| {
                        if phase != gpui::DispatchPhase::Capture {
                            return;
                        }
                        m.update(cx, |this, cx| {
                            if let Some(d) = this.drag.clone() {
                                (d.apply)(this, d.spot.ratio(ev.position.x), cx);
                            }
                        });
                    });
                    let m = me.clone();
                    window.on_mouse_event(move |ev: &MouseUpEvent, phase, _w, cx| {
                        if phase != gpui::DispatchPhase::Capture || ev.button != MouseButton::Left {
                            return;
                        }
                        m.update(cx, |this, cx| {
                            if let Some(d) = this.drag.take() {
                                (d.commit)(this, cx);
                                cx.notify();
                            }
                        });
                    });
                },
            )
            .absolute()
            .size(px(0.0))
            .into_any_element(),
        )
    }

    /// Pendant un glissement du curseur : on retient la cible, sans rien envoyer au moteur.
    /// (Avant : un SEEK_FLUSH par pixel déplacé, d'où des trous audio et un curseur qui
    /// combattait la souris.)
    pub fn seek_preview(&mut self, ratio: f32) {
        let dur = self.now.lock().unwrap().duration_ms;
        if dur > 0 {
            self.seek_target = Some((ratio.clamp(0.0, 1.0) as f64 * dur as f64) as u64);
        }
    }

    /// Relâchement du curseur : un seul seek, à la position visée.
    pub fn seek_commit(&mut self) {
        if let (Some(p), Some(ms)) = (&self.player, self.seek_target.take()) {
            p.seek(ms);
        }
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
        cx.notify();
    }

    /// Fin d'un glissement du volume : la valeur devient le réglage, une seule fois.
    /// (Avant : settings.json était réécrit avec fsync à chaque pixel de souris.)
    pub fn commit_volume(&mut self) {
        let pct = (self.volume * 100.0).round() as u32;
        if pct != self.settings.volume {
            self.settings.volume = pct;
            echo_core::store::save_settings(&self.dirs.config, &self.settings);
        }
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
                // Une recherche ouverte se referme d'abord : « retour » ramène au filtre
                // s'il était actif, sinon à la page précédente.
                if !this.page_query.is_empty() {
                    this.page_query.clear();
                } else {
                    this.back();
                }
                cx.notify();
            })))
            .when(!can_back, |d| d.opacity(0.35))
            .child(icon("arrow_left", 17.0, if can_back { th.muted } else { th.muted2 }));
        let search_w = (vw * 0.34).clamp(300.0, 440.0);
        div()
            .flex()
            .items_center()
            .gap_of(14.0)
            .h(px(76.0))
            .flex_none()
            .pad4(24.0, 0.0, 24.0, 0.0)
            .child(div().flex().items_center().gap_of(2.0).child(back))
            .child(div().flex_1().min_w_0().flex().child(self.search_box(cx, search_w, Some("Search songs, artists, albums…"))))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_of(16.0)
                    .child(div().text_size(px(th.label())).font_weight(FontWeight::MEDIUM).text_color(th.muted2).child("LOCAL LIBRARY"))
                    .child(primary_btn(&th, "add-folder", Some("plus"), "Add folder").on_click(cx.listener(|this, _e, _w, cx| this.add_folders(cx)))),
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
            .children((!in_sheet && !self.queue_in_drawer()).then(|| div().font_weight(FontWeight::SEMIBOLD).text_size(px(th.rem(1.1))).child("Play queue")))
            .child(div().text_size(px(th.rem(0.82))).text_color(th.muted).child(if count == 0 { String::new() } else if count == 1 { "1 song".to_string() } else { format!("{count} songs") }))
            .child(div().flex_1())
            // Rien à enregistrer ni à vider quand la file est vide : les boutons
            // n'apparaissent qu'avec des morceaux.
            .children((count > 0).then(|| {
                ghost_btn(&th, "queue-save", Some("save"), "Save", true).on_click(cx.listener(|this, _ev, _window, cx| {
                    this.ask_save_queue();
                    cx.notify();
                }))
            }))
            .children((count > 0).then(|| {
                ghost_btn(&th, "queue-clear", Some("trash"), "Clear", true).on_click(cx.listener(|this, _ev, _window, cx| {
                    this.clear_queue();
                    cx.notify();
                }))
            }));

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
            .w_full()
            .min_w_0()
            .mt_of(12.0)
            .p(px(14.0))
            .rounded(px(th2.md))
            .bg(th2.surface)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_size(px(th2.rem(0.92))).font_weight(FontWeight::SEMIBOLD).child("Keep the music going"))
                    .child(div().text_size(px(th2.rem(0.8))).text_color(th2.muted).child("Autoplay similar local tracks")),
            )
            .child(switch(&th2, "keep-going", keep).on_click(cx.listener(|this, _e, _w, cx| {
                this.settings.keep_going = !this.settings.keep_going;
                this.settings_changed(cx);
            })));

        div().flex().flex_col().flex_1().min_h_0().child(queue_head).child(div().flex_1().min_h_0().child(queue_body)).child(card)
    }

    /// Le visualiseur : une barre par bande, dégradé de la palette, haut arrondi.
    /// Le mode « Wave » : les mêmes bandes, reliées en une ligne continue.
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
            // Pas de menu de tri pour les genres : le libellé reste vide et le bouton absent.
            Tab::Genres => "",
        }
    }

    /// Les choix du tri : ils dépendent de l'onglet.
    fn sort_choices(&self) -> Vec<(&'static str, SortPick)> {
        match self.tab {
            Tab::Songs => vec![("Title", SortPick::Song(Sort::Title)), ("Artist", SortPick::Song(Sort::Artist)), ("Album", SortPick::Song(Sort::Album)), ("Duration", SortPick::Song(Sort::Duration))],
            Tab::Albums => vec![("Title", SortPick::Album(AlbumSort::Name)), ("Artist", SortPick::Album(AlbumSort::Artist)), ("Year", SortPick::Album(AlbumSort::Year)), ("Recently added", SortPick::Album(AlbumSort::Added))],
            Tab::Artists => vec![("Name", SortPick::Artist(ArtistSort::Name)), ("Songs", SortPick::Artist(ArtistSort::Count)), ("Plays", SortPick::Artist(ArtistSort::Plays))],
            // Les genres se trient par nombre de morceaux : pas de menu de tri (une seule
            // option n'apprendrait rien).
            Tab::Genres => Vec::new(),
        }
    }

    /// Le champ de recherche de la bibliothèque (et de la disposition minimaliste).
    /// Un champ qui filtre seulement la page courante : il ne touche pas à la recherche
    /// globale et ne fait jamais changer de page.
    pub fn page_search_box(&self, cx: &mut Context<Self>, width: f32, placeholder: &'static str) -> Stateful<Div> {
        let th = self.th;
        div()
            .id("page-search")
            .flex()
            .items_center()
            .gap_of(9.0)
            .min_w_0()
            .w(px(width))
            .pad_xy(12.0, 8.0)
            .rounded(px(th.soft))
            .bg(th.surface2)
            .border_1()
            .border_color(if self.page_focus { alpha(th.accent, 0.6) } else { th.line })
            .text_color(th.muted2)
            .cursor_text()
            .on_mouse_down(MouseButton::Left, cx.listener(|_this, _e: &MouseDownEvent, _w, cx| cx.stop_propagation()))
            .on_click(cx.listener(|this, _e, _w, cx| {
                this.page_focus = true;
                this.search_focus = false;
                cx.notify();
            }))
            .child(icon("search", 15.0, th.muted2))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(th.rem(0.88)))
                    .text_color(th.text)
                    .child(crate::field::render(&th, &crate::field::Field { text: self.page_query.clone(), cur: self.page_cur.min(self.page_query.chars().count()) }, self.page_focus, placeholder)),
            )
            .children((!self.page_query.is_empty()).then(|| {
                div()
                    .id("page-search-clear")
                    .flex_none()
                    .cursor_pointer()
                    .hover(|s| s.text_color(th.text))
                    .child(icon("close", 13.0, th.muted2))
                    .on_click(cx.listener(|this, _e, _w, cx| {
                        this.page_query.clear();
                        this.page_cur = 0;
                        cx.notify();
                    }))
            }))
    }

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
            .on_mouse_down(MouseButton::Left, cx.listener(|_this, _e: &MouseDownEvent, _w, cx| cx.stop_propagation()))
            .on_click(cx.listener(|this, _e, _w, cx| {
                this.search_focus = true;
                this.page_focus = false;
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
                    .size(px(24.0))
                    .flex_none()
                    .rounded_full()
                    .border_1()
                    .border_color(if self.help_open { alpha(th.accent, 0.6) } else { th.line2 })
                    .text_color(if self.help_open { th.accent } else { th.muted2 })
                    .text_size(px(th.rem(0.8)))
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
        // Une page d'album ou d'artiste a son propre en-tête : celui de la bibliothèque
        // (titre, onglets, tri, statistiques) ne la double plus. La flèche de la barre du haut revient.
        if self.lib_open.is_some() {
            return div().flex().flex_col().size_full().pt(px(10.0)).child(self.browse_body(cx, vw)).into_any_element();
        }
        // Les onglets éditoriaux de la maquette : un soulignement lime sous l'actif.
        let tab = |id: &'static str, label: &'static str, which: Tab| {
            let on = self.tab == which;
            div()
                .id(id)
                .flex()
                .flex_none()
                .items_center()
                .pb(px(10.0))
                .mr(px(24.0))
                .cursor_pointer()
                .text_size(px(th.rem(0.94)))
                .font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                .text_color(if on { th.accent } else { th.muted })
                .border_b_2()
                .border_color(if on { th.accent } else { gpui::rgba(0x00000000) })
                .hover(|s| s.text_color(th.text))
                .on_click(cx.listener(move |this, _e, _w, cx| {
                    this.tab = which;
                    this.lib_open = None;
                    cx.notify();
                }))
                .child(SharedString::from(label))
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
            .on_mouse_down(MouseButton::Left, cx.listener(|_this, _e: &MouseDownEvent, _w, cx| cx.stop_propagation()))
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
                .shadow_lg()
                // Le clic dans le menu ne doit pas atteindre le fond de la fenêtre,
                // qui referme les menus ouverts.
                .on_mouse_down(MouseButton::Left, cx.listener(|_this, _e: &MouseDownEvent, _w, cx| cx.stop_propagation()));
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
                            cx.stop_propagation();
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
            .child(div().text_size(px(th.rem(1.05))).font_weight(FontWeight::SEMIBOLD).child(if self.items.len() == 1 { "1 song".to_string() } else { format!("{} songs", thousand(self.items.len() as u64)) }))
            .child(
                div()
                    .text_size(px(th.meta()))
                    .text_color(th.muted)
                    .child(format!(
                        "{} / {} / {}",
                        plural(self.browse.albums.len(), "album", "albums"),
                        plural(self.browse.artists.len(), "artist", "artists"),
                        size_label(self.core.values().map(|t| t.size).sum())
                    )),
            );

        // Le visualiseur de la maquette : les bandes du morceau en cours, en filigrane
        // derrière le titre. Il était calculé sans jamais être dessiné.
        let visual = |w: f32, h: f32, cx: &mut Context<Self>| -> Option<AnyElement> {
            let on = self.settings.visualizer != "off" && self.now.lock().unwrap().playing;
            if !on {
                return None;
            }
            let wave = self.settings.visualizer == "wave";
            let th = self.th;
            self.visual.update(cx, |v, cx| {
                if v.w != w || v.h != h || v.wave != wave {
                    v.w = w;
                    v.h = h;
                    v.wave = wave;
                    cx.notify();
                }
                v.th = th;
            });
            // Vue en cache : tant que le visualiseur ne se notifie pas, la fenêtre ne le refait pas.
            let style = gpui::StyleRefinement::default().w(px(w)).h(px(h));
            Some(div().flex_none().child(gpui::AnyView::from(self.visual.clone()).cached(style)).into_any_element())
        };
        let head = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_of(20.0)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_size(px(th.display())).font_weight(FontWeight::SEMIBOLD).child("Your library"))
                    .child(div().mt_of(4.0).text_size(px(th.meta())).text_color(th.muted).child("A good day starts with your music.")),
            )
            // Le visualiseur a sa colonne : il ne recouvre ni le titre ni la carte.
            .children(visual((vw * 0.22).clamp(140.0, 260.0), 46.0, cx))
            .child(store);

        // La barre d'outils : les onglets et le tri. Sur Genres, pas de tri (une seule
        // option) : le bouton disparaît au lieu de proposer un choix factice.
        let sorted = !self.sort_choices().is_empty();
        let tools = div()
            .flex()
            .items_end()
            .justify_between()
            .gap_of(16.0)
            .mt_of(26.0)
            .child(tabs)
            .children(sorted.then(|| div().relative().pb(px(7.0)).flex().items_center().gap_of(18.0).child(div().child(sort_btn).children(sort_menu))));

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
        let cols = (((self.content_width(vw) + 12.0) / 192.0).floor() as usize).max(2);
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
                        this.query = format!("genre:\"{}\"", name);
                        this.tab = Tab::Songs;
                        this.refilter();
                        cx.notify();
                    }))
                    .child(div().truncate().text_size(px(th.rem(1.1))).font_weight(FontWeight::SEMIBOLD).child(SharedString::from(label)))
                    .child(div().text_size(px(th.meta())).text_color(th.muted).child(if count == 1 { "1 song".to_string() } else { format!("{count} songs") }))
            }))
            .child(div().w(px(0.0)).flex_none().h(px(cols as f32 * 0.0)))
            .into_any_element()
    }

    fn songs_list(&self, cx: &mut Context<Self>, vw: f32) -> AnyElement {
        let th = self.th;
        let on = self.settings.animations;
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
            .child(div().w(px(74.0)).flex_none().whitespace_nowrap().text_right().child("DURATION"));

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
                        // La clé d'animation suit le morceau, pas la ligne visible.
                        let anim_key = it.id.clone();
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
                        let r = r.child(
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
                        .child(div().w(px(74.0)).flex_none().whitespace_nowrap().text_right().text_size(px(th.mono())).text_color(th.muted2).child(it.duration.clone()));
                        // L'animation est indexée sur le morceau (son identifiant), pas sur le
                        // rang visible : sinon chaque cran de molette rejoue l'apparition.
                        crate::motion::stagger_keyed(r, SharedString::from(format!("song-in-{anim_key}")), on)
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
        // Fermeture « la musique continue » : la fenêtre se range, l'app vit.
        if self.ask_minimize {
            self.ask_minimize = false;
            if crate::hypr::hide() {
                self.hidden = true;
            } else {
                window.minimize_window();
            }
            self.raise.store(false, std::sync::atomic::Ordering::SeqCst);
        }
        if self.raise.swap(false, std::sync::atomic::Ordering::SeqCst) {
            // Une fenêtre rangée revient au premier plan (le tray garde l'app en vie).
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
        // Le filtre « Find in this album / playlist » appartient à sa page : en changer le vide.
        if self.page_seen != page_key {
            self.page_seen = page_key.clone();
            if !self.page_query.is_empty() {
                self.page_query.clear();
            }
            self.page_focus = false;
        }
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
            .flex_col()
            .size_full()
            .bg(th.bg)
            .text_color(th.text)
            .font_family(self.font())
            .text_size(px(th.rem))
            .line_height(gpui::relative(1.28))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _window, cx| this.key_down(ev, cx)))
            // Un clic n'importe où referme les menus légers (tri, « … » d'une playlist) et
            // retire le focus des champs. Les panneaux et les boîtes de dialogue ont leur
            // propre fond et interceptent avant d'arriver ici.
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _e: &MouseDownEvent, _w, cx| {
                let had_focus = this.search_focus || this.page_focus || this.sort_open || this.pl_menu_open.is_some();
                this.sort_open = false;
                this.pl_menu_open = None;
                this.search_focus = false;
                this.page_focus = false;
                if had_focus {
                    cx.notify();
                }
            }))
            // La barre de lecture couvre toute la fenêtre, la barre latérale s'arrête
            // au-dessus d'elle : sinon la pochette et le titre passent sous la sidebar.
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .h_full()
                    .child(self.sidebar(cx))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .child(self.top_bar(cx, vw))
                            .child(
                                div()
                                    .relative()
                                    .flex_1()
                                    .min_h_0()
                                    .flex()
                                    .child(div().flex_1().min_w_0().overflow_hidden().pad4(24.0, 0.0, 24.0, 0.0).child(main))
                                    .children(if self.queue_open { Some(self.drawer(cx, &now, vh)) } else { None }),
                            ),
                    ),
            )
            .child(self.player_bar(cx, &now, vw))
            .children(if self.lyrics_open { Some(self.lyrics_view(cx, &now, vh)) } else { None })
            .children(self.scan_pill())
            .children(self.drag_listeners(cx))
            .children(self.sound_layer(cx, vw, vh))
            .children(self.help_layer(cx, vw, vh))
            .children(self.add_songs_layer(cx, vh).map(|el| deferred(el).with_priority(6).into_any_element()))
            .children(self.overlay_layer(cx, vw, vh))
            .into_any_element()
    }
}
