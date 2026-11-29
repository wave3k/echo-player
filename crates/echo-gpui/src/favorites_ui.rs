//! La page Favorites, à la maquette : un bandeau éditorial (cœur, titre, ce qu'elle
//! contient, « Play favorites »), les albums qu'on aime, puis les morceaux — avec
//! onglets Songs / Albums / Artists, filtre par genre et tri par date d'ajout.

use crate::app::Echo;
use crate::pages::when_label;
use crate::theme::{alpha, Theme};
use crate::ui::*;
use crate::views::cover_box;
use gpui::{div, prelude::*, px, uniform_list, AnyElement, Context, FontWeight, MouseButton, SharedString, Stateful};

/// Une section de la page : un titre, et l'action à sa droite.
fn section(th: &Theme, text: &str, right: Option<AnyElement>) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .mb_of(12.0)
        .child(div().text_size(px(th.section())).font_weight(FontWeight::SEMIBOLD).child(SharedString::from(text.to_string())))
        .children(right)
}

/// Une puce de filtre (genre, qualité) : arrondie, lime quand elle est active.
fn chip(th: &Theme, id: (&'static str, usize), label: &str, on: bool) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap_of(6.0)
        .pad_xy(13.0, 7.0)
        .rounded(px(th.soft))
        .cursor_pointer()
        .text_size(px(th.meta()))
        .font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
        .text_color(if on { th.accent_ink } else { th.muted })
        .bg(if on { th.accent } else { th.surface })
        .hover(|s| s.bg(if on { th.accent } else { th.surface2 }))
        .child(SharedString::from(label.to_string()))
}

impl Echo {
    pub fn favorites_view(&self, cx: &mut Context<Self>, _vw: f32) -> AnyElement {
        let th = self.th;
        let rows = self.favorite_rows();

        // Le bandeau éditorial de la maquette : le cœur, le titre, ce qu'il y a dedans.
        let (albums, artists) = {
            let mut a: Vec<String> = Vec::new();
            let mut s: Vec<String> = Vec::new();
            for &r in &rows {
                let it = &self.items[r];
                if !it.album.is_empty() && !a.contains(&it.album.to_string()) {
                    a.push(it.album.to_string());
                }
                if !it.artist.is_empty() && !s.contains(&it.artist.to_string()) {
                    s.push(it.artist.to_string());
                }
            }
            (a.len(), s.len())
        };
        let play_rows = rows.clone();
        let banner = div()
            .flex()
            .items_center()
            .gap_of(22.0)
            .p(px(22.0))
            .rounded(px(th.lg))
            .bg(th.highlight)
            .mb_of(26.0)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(92.0))
                    .flex_none()
                    .rounded(px(th.md))
                    .bg(alpha(th.accent, 0.12))
                    .child(icon("heart", 40.0, th.accent)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_size(px(th.display())).font_weight(FontWeight::SEMIBOLD).child("Favorites"))
                    .child(div().mt_of(4.0).text_size(px(th.meta())).text_color(th.muted).child("The songs you always come back to."))
                    .children((!rows.is_empty()).then(|| {
                        div()
                            .mt_of(10.0)
                            .text_size(px(th.meta()))
                            .text_color(th.muted2)
                            .child(if rows.len() == 1 { "1 song".to_string() } else { format!("{} songs · {} albums · {} artists", rows.len(), albums, artists) })
                    })),
            )
            .children((!rows.is_empty()).then(|| {
                primary_btn(&th, "fav-play", Some("play_fill"), "Play favorites").on_click(cx.listener(move |this, _e, _w, cx| {
                    this.play_rows(&play_rows, None, false);
                    cx.notify();
                }))
            }));

        if rows.is_empty() {
            return div()
                .flex()
                .flex_col()
                .size_full()
                .child(banner)
                .child(div().text_size(px(th.meta())).text_color(th.muted2).child("No favorites yet. Tap the heart next to a song."))
                .into_any_element();
        }

        // Les albums qu'on aime : une carte par album, avec sa pochette et son artiste.
        // On passe par l'index d'album pour retrouver sa clé : naviguer sur le nom brut
        // échouait (`album_by_key` est indexé sur `nom::artiste`).
        let mut loved: Vec<(usize, usize)> = Vec::new();
        for &r in &rows {
            if let Some(&ai) = self.browse.album_of_row.get(&r) {
                match loved.iter_mut().find(|(k, _)| *k == ai) {
                    Some((_, n)) => *n += 1,
                    None => loved.push((ai, 1)),
                }
            }
        }
        loved.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| crate::browse::norm(&self.browse.albums[a.0].name).cmp(&crate::browse::norm(&self.browse.albums[b.0].name))));
        loved.truncate(8);
        let mut loved_cards = div().flex().flex_wrap().gap_of(12.0).mb_of(26.0);
        for (k, &(ai, n)) in loved.iter().enumerate() {
            let alb = &self.browse.albums[ai];
            let cover = self.cover_of(alb.cover_row).cloned();
            let artist = alb.artist.clone();
            let album = alb.key.clone();
            loved_cards = loved_cards.child(
                div()
                    .id(("fav-album", k))
                    .flex()
                    .items_center()
                    .gap_of(14.0)
                    .w(px(300.0))
                    .flex_none()
                    .min_w_0()
                    .p(px(14.0))
                    .rounded(px(th.md))
                    .bg(th.surface)
                    .cursor_pointer()
                    .hover(|s| s.bg(th.surface2))
                    .on_click(cx.listener(move |this, _e, _w, cx| {
                        this.remember();
                        this.tab = crate::app::Tab::Albums;
                        this.lib_open = Some(crate::app::Open::Album(album.clone()));
                        this.view = crate::app::View::Library;
                        cx.notify();
                    }))
                    .child(cover_box(&th, cover.as_ref(), 48.0, th.soft))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(div().truncate().text_size(px(th.body())).font_weight(FontWeight::MEDIUM).child(SharedString::from(alb.name.clone())))
                            .child(div().truncate().text_size(px(th.meta())).text_color(th.muted).child(SharedString::from(if artist.is_empty() { "—".to_string() } else { artist }))),
                    )
                    .child(div().size(px(26.0)).flex_none().child(icon("heart_fill", 20.0, th.accent)))
                    .child(div().text_size(px(th.meta())).text_color(th.muted2).child(if n == 1 { "1 song".to_string() } else { format!("{n} songs") })),
            );
        }

        // Les onglets, comme la maquette : Songs / Albums / Artists.
        let tab_btn = |id: &'static str, label: &'static str, which: usize| {
            let on = self.fav_tab == which;
            div()
                .id(id)
                .relative()
                .flex()
                .flex_col()
                .justify_end()
                .gap_of(6.0)
                .pb(px(9.0))
                .mr(px(28.0))
                .h(px(34.0))
                .cursor_pointer()
                .text_size(px(th.rem(1.0)))
                .font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                .text_color(if on { th.accent } else { th.muted })
                .hover(|s| s.text_color(th.text))
                .on_click(cx.listener(move |this, _e, _w, cx| {
                    this.fav_tab = which;
                    cx.notify();
                }))
                .child(label)
                .children(on.then(|| div().absolute().left_0().right_0().bottom_0().h(px(2.0)).rounded_full().bg(th.accent)))
        };
        let tabs = div()
            .flex()
            .items_end()
            .border_b_1()
            .border_color(th.line)
            .mb_of(14.0)
            .child(tab_btn("fav-tab-songs", "Songs", 0))
            .child(tab_btn("fav-tab-albums", "Albums", 1))
            .child(tab_btn("fav-tab-artists", "Artists", 2));

        // Le corps dépend de l'onglet. La rangée « Albums you love » ne s'affiche que sur
        // l'onglet Songs : sur Albums et Artists, elle doublerait la liste juste en dessous.
        let body: AnyElement = match self.fav_tab {
            1 => self.fav_albums(cx, &rows),
            2 => self.fav_artists(cx, &rows),
            _ => self.fav_songs(cx, &rows),
        };
        let loved_block: Option<AnyElement> = (self.fav_tab == 0 && !loved.is_empty()).then(|| {
            div()
                .flex()
                .flex_col()
                .child(section(&th, "Albums you love", Some(ghost_btn(&th, "fav-all-albums", Some("arrow_right"), "See all", false).on_click(cx.listener(|this, _e, _w, cx| {
                    this.fav_tab = 1;
                    cx.notify();
                })).into_any_element())))
                .child(loved_cards)
                .into_any_element()
        });

        div()
            .flex()
            .flex_col()
            .size_full()
            .child(div().flex().flex_col().flex_1().min_h_0().overflow_hidden().child(banner).children(loved_block).child(tabs).child(body))
            .into_any_element()
    }

    /// L'onglet Songs : les filtres de la maquette, puis la liste.
    fn fav_songs(&self, cx: &mut Context<Self>, rows: &[usize]) -> AnyElement {
        let th = self.th;
        let rows = rows.to_vec();
        // Le filtre par genre : « All genres », puis chaque genre présent dans les favoris.
        let mut genres: Vec<String> = Vec::new();
        for &r in &rows {
            if let Some(t) = self.core.get(&self.items[r].id) {
                for g in crate::browse::split_genres(&t.genre) {
                    if !genres.iter().any(|x| echo_core::lyrics::fold(x) == echo_core::lyrics::fold(&g)) {
                        genres.push(g);
                    }
                }
            }
        }
        genres.sort();
        let mut chips = div().flex().flex_wrap().items_center().gap_of(8.0).mb_of(14.0);
        chips = chips.child(chip(&th, ("fav-genre", 0), "All genres", self.fav_genre.is_empty()).on_click(cx.listener(|this, _e, _w, cx| {
            this.fav_genre.clear();
            cx.notify();
        })));
        for (i, g) in genres.iter().enumerate() {
            let name = g.clone();
            let on = echo_core::lyrics::fold(&self.fav_genre) == echo_core::lyrics::fold(g);
            chips = chips.child(chip(&th, ("fav-genre", i + 1), g, on).on_click(cx.listener(move |this, _e, _w, cx| {
                this.fav_genre = name.clone();
                cx.notify();
            })));
        }
        let shown: Vec<usize> = rows
            .iter()
            .copied()
            .filter(|&r| {
                self.fav_genre.is_empty()
                    || self
                        .core
                        .get(&self.items[r].id)
                        .is_some_and(|t| crate::browse::split_genres(&t.genre).iter().any(|g| echo_core::lyrics::fold(g) == echo_core::lyrics::fold(&self.fav_genre)))
            })
            .collect();

        let head = div()
            .flex()
            .items_center()
            .gap_of(14.0)
            .h(px(30.0))
            .border_b_1()
            .border_color(th.line)
            .child(div().w(px(34.0)).flex_none().text_center().text_size(px(th.label())).text_color(th.muted2).child("#"))
            .child(div().flex_1().min_w_0().text_size(px(th.label())).text_color(th.muted2).child("TITLE"))
            .child(div().flex_1().min_w_0().text_size(px(th.label())).text_color(th.muted2).child("ALBUM"))
            .child(div().w(px(118.0)).flex_none().text_size(px(th.label())).text_color(th.muted2).child("DATE ADDED"))
            .child(div().w(px(70.0)).flex_none().text_right().text_size(px(th.label())).text_color(th.muted2).child("TIME"))
            .child(div().w(px(36.0)).flex_none());

        if shown.is_empty() {
            return div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .child(chips)
                .child(head)
                .child(div().mt_of(26.0).text_size(px(th.meta())).text_color(th.muted2).child("No favorite in that genre."))
                .into_any_element();
        }

        let all = std::rc::Rc::new(shown.clone());
        let list = uniform_list(
            "fav-songs",
            shown.len(),
            cx.processor(move |this, range: std::ops::Range<usize>, _w, cx| {
                let th = this.th;
                let cur = this.current_row();
                range
                    .map(|k| {
                        let row = shown[k];
                        let it = &this.items[row];
                        let is_cur = cur == Some(row);
                        let hover = th.hover;
                        let list = all.clone();
                        let id = it.id.clone();
                        let at = this.stats.favorites_at.get(it.id.as_str()).copied().unwrap_or(0);
                        let rowd = div()
                            .id(("fav-row", k))
                            .flex()
                            .items_center()
                            .gap_of(14.0)
                            .w_full()
                            .h(px(52.0))
                            .pad_xy(10.0, 0.0)
                            .rounded(px(th.soft))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _e, _w, cx| {
                                this.play_rows(&list, Some(row), false);
                                cx.notify();
                            }))
                            .on_mouse_down(MouseButton::Right, cx.listener(move |this, ev: &gpui::MouseDownEvent, _w, cx| {
                                this.open_menu(row, ev.position, None, None);
                                cx.notify();
                            }))
                            .child(div().w(px(34.0)).flex_none().text_center().text_size(px(th.mono())).text_color(if is_cur { th.accent } else { th.muted2 }).child(format!("{:02}", k + 1)))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .items_center()
                                    .gap_of(12.0)
                                    .child(div().size(px(36.0)).flex_none().rounded(px(th.soft)).overflow_hidden().bg(th.line).flex().items_center().justify_center().children(it.thumb.as_ref().map(|p| div().size_full().child(fit_img(p, th.soft)))))
                                    .child(
                                        div()
                                            .min_w_0()
                                            .child(div().truncate().text_size(px(th.body())).text_color(if is_cur { th.accent } else { th.text }).child(it.title.clone()))
                                            .child(div().truncate().text_size(px(th.meta())).text_color(th.muted).child(it.artist.clone())),
                                    ),
                            )
                            .child(div().flex_1().min_w_0().truncate().text_size(px(th.meta())).text_color(th.muted2).child(it.album.clone()))
                            .child(div().w(px(118.0)).flex_none().truncate().text_size(px(th.meta())).text_color(th.muted2).child(if at == 0 { "—".to_string() } else { when_label(at) }))
                            .child(div().w(px(70.0)).flex_none().text_right().text_size(px(th.mono())).text_color(th.muted2).child(it.duration.clone()))
                            .child(
                                ctl(&th, ("fav-heart", k), "heart_fill", 16.0, true).on_click(cx.listener(move |this, _e, _w, cx| {
                                    cx.stop_propagation();
                                    this.toggle_favorite(&id);
                                    cx.notify();
                                })),
                            );
                        if is_cur { rowd.bg(th.highlight) } else { rowd.hover(move |s| s.bg(hover)) }
                    })
                    .collect()
            }),
        )
        .flex_1()
        .min_h_0();

        div().flex().flex_col().flex_1().min_h_0().child(chips).child(head).child(list).into_any_element()
    }

    /// L'onglet Albums : les albums des favoris, en grille.
    fn fav_albums(&self, cx: &mut Context<Self>, rows: &[usize]) -> AnyElement {
        let th = self.th;
        let mut keys: Vec<usize> = Vec::new();
        for &r in rows {
            if let Some(&k) = self.browse.album_of_row.get(&r) {
                if !keys.contains(&k) {
                    keys.push(k);
                }
            }
        }
        let mut grid = div().flex().flex_wrap().gap_of(14.0);
        for (i, &k) in keys.iter().enumerate() {
            let alb = &self.browse.albums[k];
            let count = alb.rows.iter().filter(|r| rows.contains(r)).count();
            let cover: Option<std::path::PathBuf> = alb.cover_row.and_then(|r| self.items[r].cover.clone());
            let key = alb.key.clone();
            grid = grid.child(
                div()
                    .id(("fav-alb-card", i))
                    .flex()
                    .flex_col()
                    .gap_of(10.0)
                    .w(px(172.0))
                    .flex_none()
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _e, _w, cx| {
                        this.remember();
                        this.tab = crate::app::Tab::Albums;
                        this.lib_open = Some(crate::app::Open::Album(key.clone()));
                        this.view = crate::app::View::Library;
                        cx.notify();
                    }))
                    .child(cover_box(&th, cover.as_ref(), 172.0, th.md))
                    .child(div().truncate().text_size(px(th.body())).font_weight(FontWeight::MEDIUM).child(SharedString::from(alb.name.clone())))
                    .child(div().truncate().text_size(px(th.meta())).text_color(th.muted).child(SharedString::from(if alb.artist.is_empty() { "—".to_string() } else { alb.artist.clone() })))
                    .child(div().text_size(px(th.meta())).text_color(th.muted2).child(if count == 1 { "1 favorite".to_string() } else { format!("{count} favorites") })),
            );
        }
        if keys.is_empty() {
            return div().flex_1().min_h_0().child(div().text_size(px(th.meta())).text_color(th.muted2).child("No favorite album yet.")).into_any_element();
        }
        div().flex_1().min_h_0().id("fav-albums").overflow_y_scroll().child(grid).into_any_element()
    }

    /// L'onglet Artists : les artistes des favoris, en liste.
    fn fav_artists(&self, cx: &mut Context<Self>, rows: &[usize]) -> AnyElement {
        let th = self.th;
        let mut names: Vec<(String, usize)> = Vec::new();
        for &r in rows {
            let a = self.items[r].artist.to_string();
            if a.is_empty() {
                continue;
            }
            match names.iter_mut().find(|(n, _)| n == &a) {
                Some((_, n)) => *n += 1,
                None => names.push((a, 1)),
            }
        }
        names.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| echo_core::lyrics::fold(&a.0).cmp(&echo_core::lyrics::fold(&b.0))));
        if names.is_empty() {
            return div().flex_1().min_h_0().child(div().text_size(px(th.meta())).text_color(th.muted2).child("No favorite artist yet.")).into_any_element();
        }
        let mut list = div().flex().flex_col().gap_of(2.0);
        for (i, (name, n)) in names.iter().enumerate() {
            // La photo de l'artiste, si on la connaît.
            let key = self.browse.artists.iter().find(|a| a.name == *name).map(|a| a.key.clone());
            let cover: Option<std::path::PathBuf> = key.as_ref().and_then(|k| self.browse.artist_by_key.get(k)).and_then(|&k| self.browse.artists[k].cover_row).and_then(|r| self.items[r].cover.clone());
            list = list.child(
                div()
                    .id(("fav-artist", i))
                    .flex()
                    .items_center()
                    .gap_of(14.0)
                    .h(px(60.0))
                    .px(px(10.0))
                    .rounded(px(th.soft))
                    .cursor_pointer()
                    .hover(|s| s.bg(th.hover))
                    .on_click(cx.listener(move |this, _e, _w, cx| {
                        if let Some(k) = key.clone() {
                            this.remember();
                            this.view = crate::app::View::Library;
                            this.tab = crate::app::Tab::Artists;
                            this.lib_open = Some(crate::app::Open::Artist(k));
                        }
                        cx.notify();
                    }))
                    .child(div().size(px(42.0)).flex_none().rounded_full().overflow_hidden().bg(th.line).children(cover.as_ref().map(|p| div().size_full().child(fit_img(p, 30.0)))))
                    .child(
                        div()
                            .min_w_0()
                            .child(div().truncate().text_size(px(th.body())).font_weight(FontWeight::MEDIUM).child(SharedString::from(name.clone())))
                            .child(div().text_size(px(th.meta())).text_color(th.muted).child(if *n == 1 { "1 favorite song".to_string() } else { format!("{n} favorite songs") })),
                    )
                    .child(div().flex_1())
                    .child(icon("arrow_right", 16.0, th.muted2)),
            );
        }
        div().flex_1().min_h_0().id("fav-artists").overflow_y_scroll().child(list).into_any_element()
    }
}
