//! « Find songs to add » : la feuille de sélection d'une playlist. Une liste de la
//! bibliothèque, avec une case par morceau, et les morceaux déjà dans la playlist
//! cochés. C'est le geste que le bouton promettait sans le faire.

use crate::app::Echo;
use crate::theme::alpha;
use crate::ui::*;
use echo_core::lyrics::fold;
use gpui::{div, prelude::*, px, uniform_list, AnyElement, Context, FontWeight, MouseButton, MouseDownEvent, SharedString};

impl Echo {
    /// Ouvre la feuille de sélection pour la playlist courante.
    pub fn open_add_songs(&mut self, cx: &mut Context<Self>) {
        let Some(pl) = self.playlists.iter().find(|p| p.id == self.pl_open) else {
            self.toast("Smart playlists fill themselves: they have no songs to add.");
            return;
        };
        if pl.query.is_some() {
            self.toast("A smart playlist fills itself: edit its search instead.");
            return;
        }
        self.add_songs_open = true;
        self.add_songs_query.clear();
        self.add_songs_cur = 0;
        self.add_songs_focus = true;
        self.search_focus = false;
        self.page_focus = false;
        cx.notify();
    }

    /// Les morceaux proposés : la bibliothèque filtrée par la recherche de la feuille.
    fn add_songs_rows(&self) -> Vec<usize> {
        let needle = fold(&self.add_songs_query);
        let mut rows: Vec<usize> = (0..self.items.len())
            .filter(|&r| {
                needle.is_empty()
                    || fold(&self.items[r].title).contains(&needle)
                    || fold(&self.items[r].artist).contains(&needle)
                    || fold(&self.items[r].album).contains(&needle)
            })
            .collect();
        rows.sort_by_cached_key(|&r| (fold(&self.items[r].artist), fold(&self.items[r].title)));
        rows
    }

    /// La feuille, posée par-dessus la page comme les boîtes de dialogue.
    pub fn add_songs_layer(&self, cx: &mut Context<Self>, vh: f32) -> Option<AnyElement> {        if !self.add_songs_open {
            return None;
        }
        let th = self.th;
        let Some(pl) = self.playlists.iter().find(|p| p.id == self.pl_open) else {
            return None;
        };
        let id = pl.id.clone();
        let name = pl.name.clone();
        let in_list: Vec<String> = pl.tracks.clone();
        let rows = self.add_songs_rows();
        let count = rows.len();

        let head = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_of(16.0)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(div().text_size(px(th.rem(1.15))).font_weight(FontWeight::SEMIBOLD).child(SharedString::from(format!("Add songs to “{name}”"))))
                    .child(div().text_size(px(th.meta())).text_color(th.muted).child(if count == 1 { "1 song".to_string() } else { format!("{count} songs") })),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_of(10.0)
                    .child(ghost_btn(&th, "add-songs-close", None, "Done", true).on_click(cx.listener(|this, _e, _w, cx| {
                        this.add_songs_open = false;
                        this.add_songs_focus = false;
                        cx.notify();
                    }))),
            );

        let search = div()
            .flex()
            .items_center()
            .gap_of(9.0)
            .mt_of(14.0)
            .mb_of(10.0)
            .w_full()
            .pad_xy(12.0, 8.0)
            .rounded(px(th.soft))
            .bg(th.surface2)
            .border_1()
            .border_color(alpha(th.accent, 0.6))
            .text_color(th.muted2)
            .cursor_text()
            .child(icon("search", 15.0, th.muted2))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(th.rem(0.88)))
                    .text_color(th.text)
                    .child(crate::field::render(
                        &th,
                        &crate::field::Field { text: self.add_songs_query.clone(), cur: self.add_songs_cur.min(self.add_songs_query.chars().count()) },
                        self.add_songs_focus,
                        "Search songs, artists, albums…",
                    )),
            )
            .children((!self.add_songs_query.is_empty()).then(|| {
                div()
                    .id("add-songs-clear")
                    .flex_none()
                    .cursor_pointer()
                    .hover(|s| s.text_color(th.text))
                    .child(icon("close", 13.0, th.muted2))
                    .on_click(cx.listener(|this, _e, _w, cx| {
                        this.add_songs_query.clear();
                        this.add_songs_cur = 0;
                        cx.notify();
                    }))
            }));

        let list_id = id.clone();
        let list = uniform_list(
            "add-songs-list",
            rows.len(),
            cx.processor(move |this, range: std::ops::Range<usize>, _w, cx| {
                let th = this.th;
                let id = list_id.clone();
                range
                    .map(|k| {
                        let row = rows[k];
                        let it = &this.items[row];
                        let track = it.id.clone();
                        let id = id.clone();
                        let on = in_list.iter().any(|t| t == &track);
                        div()
                            .id(("add-song", k))
                            .flex()
                            .items_center()
                            .gap_of(12.0)
                            .w_full()
                            .h(px(48.0))
                            .px(px(10.0))
                            .rounded(px(th.soft))
                            .cursor_pointer()
                            .hover(|s| s.bg(th.hover))
                            .on_click(cx.listener(move |this, _e, _w, cx| {
                                this.toggle_in_playlist(&id, &track);
                                cx.notify();
                            }))
                            .child(
                                // La case : cochée quand le morceau est déjà dans la playlist.
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .size(px(20.0))
                                    .flex_none()
                                    .rounded(px(6.0))
                                    .border_1()
                                    .border_color(if on { th.accent } else { th.line2 })
                                    .bg(if on { th.accent } else { gpui::rgba(0x00000000) })
                                    .children(on.then(|| icon("check", 12.0, th.accent_ink))),
                            )
                            .child(div().size(px(32.0)).flex_none().rounded(px(th.soft)).overflow_hidden().bg(th.line).children(it.thumb.as_ref().map(|p| div().size_full().child(fit_img(p, th.soft)))))
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .child(div().truncate().text_size(px(th.body())).child(it.title.clone()))
                                    .child(div().truncate().text_size(px(th.meta())).text_color(th.muted).child(it.artist.clone())),
                            )
                            .child(div().w(px(64.0)).flex_none().text_right().text_size(px(th.mono())).text_color(th.muted2).child(it.duration.clone()))
                    })
                    .collect()
            }),
        )
        .flex_1()
        .min_h_0();

        let panel = div()
            .id("add-songs")
            .relative()
            .size_full()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .p(px(16.0))
            .bg(alpha(th.bg, 0.7))
            // Cliquer sur le fond sombre ferme la feuille ; la boîte, elle, garde le clic.
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _e: &MouseDownEvent, _w, cx| {
                this.add_songs_open = false;
                this.add_songs_focus = false;
                cx.notify();
            }))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w(px(560.0))
                    .h(px((vh - 120.0).max(320.0)))
                    .p(px(18.0))
                    .rounded(px(th.lg))
                    .bg(th.surface)
                    .border_1()
                    .border_color(th.line)
                    .on_mouse_down(MouseButton::Left, cx.listener(|_t, _e: &MouseDownEvent, _w, cx| cx.stop_propagation()))
                    .child(head)
                    .child(search)
                    .child(list),
            );
        Some(panel.into_any_element())
    }
}
