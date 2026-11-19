//! Albums, artistes et leurs pages (onglets de la Bibliothèque), et les lignes de morceaux
//! numérotées qu'elles partagent avec les playlists. Styles : § 25 de styles.css.

use crate::app::{AlbumSort, ArtistSort, Echo, Open, Tab};
use crate::browse::{count_label, hue_for, initials, norm, track_no, Album, Artist};
use crate::theme::{alpha, Theme};
use crate::pages::{chip_label, quality_badge, table_head};
use crate::ui::*;
use gpui::{
    div, hsla, linear_color_stop, linear_gradient, prelude::*, px, uniform_list, AnyElement, BoxShadow, Context, Div, FontWeight,
    SharedString, Stateful,
};
use std::path::PathBuf;
use std::rc::Rc;

/// Ce que le bouton « retirer » d'une ligne de playlist fait.
#[derive(Clone)]
pub enum RowRemove {
    Playlist(String),
    Favorite,
}

fn shadow(a: f32, dy: f32, blur: f32) -> Vec<BoxShadow> {
    vec![BoxShadow { color: hsla(0.0, 0.0, 0.0, a), offset: gpui::point(px(0.0), px(dy)), blur_radius: px(blur), spread_radius: px(0.0) }]
}

/// Une pochette qui remplit sa case : l'image rognée, ou `fallback`.
pub fn cover_fill(th: &Theme, path: Option<&PathBuf>, radius: f32) -> Div {
    let base = div().size_full().bg(th.cover_bg).overflow_hidden();
    match path {
        Some(p) => base.child(fit_img(p, radius)),
        None => base,
    }
}

/// La photo ronde d'un artiste : sa pochette, sinon ses initiales sur un dégradé.
pub fn artist_photo(th: &Theme, a: &Artist, cover: Option<&PathBuf>, side: f32, font: f32) -> Div {
    let base = div().size(px(side)).flex_none().rounded_full().overflow_hidden().shadow(shadow(0.10, 4.0, 14.0));
    match cover {
        Some(p) => base.bg(th.cover_bg).child(fit_img(p, side / 2.0)),
        None => {
            let h = hue_for(&a.key);
            base.flex().items_center().justify_center().text_color(gpui::white()).text_size(px(font)).font_weight(FontWeight::SEMIBOLD).bg(linear_gradient(
                140.0,
                linear_color_stop(hsla(h / 360.0, 0.45, 0.34, 1.0), 0.0),
                linear_color_stop(hsla(((h + 45.0) % 360.0) / 360.0, 0.45, 0.20, 1.0), 1.0),
            )).child(SharedString::from(initials(&a.name)))
        }
    }
}

impl Echo {
    fn cover_of(&self, row: Option<usize>) -> Option<&PathBuf> {
        row.and_then(|r| self.items.get(r)).and_then(|it| it.cover.as_ref())
    }

    // ------------------------------------------------------------- tris

    pub fn sorted_albums(&self) -> Vec<usize> {
        let words: Vec<String> = norm(&self.query).split_whitespace().map(str::to_string).collect();
        let mut v: Vec<usize> = (0..self.browse.albums.len())
            .filter(|&i| {
                let a = &self.browse.albums[i];
                let hay = norm(&format!("{} {}", a.name, a.artist));
                words.iter().all(|w| hay.contains(w))
            })
            .collect();
        let al = &self.browse.albums;
        v.sort_by(|&x, &y| {
            let (a, b) = (&al[x], &al[y]);
            let name = || norm(&a.name).cmp(&norm(&b.name));
            match self.album_sort {
                AlbumSort::Artist => norm(&a.artist).cmp(&norm(&b.artist)).then((if a.year == 0 { 9999 } else { a.year }).cmp(&(if b.year == 0 { 9999 } else { b.year }))).then_with(name),
                AlbumSort::Year => b.year.cmp(&a.year).then_with(name),
                AlbumSort::Added => b.added.cmp(&a.added).then_with(name),
                AlbumSort::Name => name(),
            }
        });
        v
    }

    pub fn sorted_artists(&self) -> Vec<usize> {
        let words: Vec<String> = norm(&self.query).split_whitespace().map(str::to_string).collect();
        let mut v: Vec<usize> = (0..self.browse.artists.len())
            .filter(|&i| {
                let hay = norm(&self.browse.artists[i].name);
                words.iter().all(|w| hay.contains(w))
            })
            .collect();
        let ar = &self.browse.artists;
        let plays: Vec<u32> = ar.iter().map(|a| self.browse.plays(a, &self.items, &self.stats)).collect();
        v.sort_by(|&x, &y| {
            let name = || norm(&ar[x].name).cmp(&norm(&ar[y].name));
            match self.artist_sort {
                ArtistSort::Plays => plays[y].cmp(&plays[x]).then_with(name),
                ArtistSort::Count => (ar[y].main.len() + ar[y].guest.len()).cmp(&(ar[x].main.len() + ar[x].guest.len())).then_with(name),
                ArtistSort::Name => name(),
            }
        });
        v
    }

    // ------------------------------------------------------------ grilles

    /// Colonnes d'une grille `repeat(auto-fill, minmax(min, 1fr))` : nombre et largeur.
    fn grid_dims(&self, vw: f32, min: f32, gap: f32) -> (usize, f32) {
        let w = (vw - 232.0 - 48.0 - 10.0).max(min);
        let cols = (((w + gap) / (min + gap)).floor() as usize).max(1);
        (cols, (w - gap * (cols as f32 - 1.0)) / cols as f32)
    }

    fn album_card(&self, cx: &mut Context<Self>, i: usize, album: &Album, colw: f32, id: &'static str) -> Stateful<Div> {
        let th = self.th;
        let key = album.key.clone();
        let play_rows = album.rows.clone();
        let side = colw - 16.0;
        let sub = [album.artist.clone(), if album.year > 0 { album.year.to_string() } else { String::new() }].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
        let hover = th.hover;
        div()
            .id((id, i))
            .group("card")
            .flex()
            .flex_col()
            .gap_of(3.0)
            .w(px(colw))
            .flex_none()
            .p(px(8.0))
            .rounded(px(th.md))
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .on_click(cx.listener(move |this, _e, _w, cx| {
                this.remember();
                this.lib_open = Some(Open::Album(key.clone()));
                cx.notify();
            }))
            .child(
                div()
                    .relative()
                    .mb_of(6.0)
                    .size(px(side))
                    .child(div().size(px(side)).rounded(px(th.soft)).overflow_hidden().shadow(shadow(0.10, 4.0, 14.0)).child(cover_fill(&th, self.cover_of(album.cover_row), th.soft)))
                    .child(
                        div()
                            .id(("alb-play", i))
                            .absolute()
                            .right(px(8.0))
                            .bottom(px(8.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(38.0))
                            .rounded_full()
                            .bg(th.accent)
                            .shadow(shadow(0.3, 6.0, 16.0))
                            .opacity(0.0)
                            .group_hover("card", |s| s.opacity(1.0))
                            .on_click(cx.listener(move |this, _e, _w, cx| {
                                cx.stop_propagation();
                                this.play_rows(&play_rows, None, false);
                                cx.notify();
                            }))
                            .child(icon("play_fill", 18.0, th.accent_ink)),
                    ),
            )
            .child(div().truncate().text_size(px(th.body())).font_weight(FontWeight::MEDIUM).child(SharedString::from(album.name.clone())))
            .child(div().truncate().text_size(px(th.meta())).text_color(th.muted).child(SharedString::from(sub)))
    }

    fn artist_card(&self, cx: &mut Context<Self>, i: usize, a: &Artist, colw: f32) -> Stateful<Div> {
        let th = self.th;
        let key = a.key.clone();
        let n = a.main.len();
        let sub = if n > 0 { count_label(n) } else { format!("{} en featuring", a.guest.len()) };
        let hover = th.hover;
        div()
            .id(("art", i))
            .flex()
            .flex_col()
            .items_center()
            .gap_of(3.0)
            .w(px(colw))
            .flex_none()
            .p(px(8.0))
            .rounded(px(th.md))
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .on_click(cx.listener(move |this, _e, _w, cx| {
                this.remember();
                this.lib_open = Some(Open::Artist(key.clone()));
                cx.notify();
            }))
            .child(div().mb_of(6.0).child(artist_photo(&th, a, self.photos.get(&a.key).or(if self.settings.show_covers { self.cover_of(a.cover_row) } else { None }), colw - 16.0, th.rem(1.6))))
            .child(div().max_w_full().truncate().text_size(px(th.body())).font_weight(FontWeight::MEDIUM).child(SharedString::from(a.name.clone())))
            .child(div().max_w_full().truncate().text_size(px(th.meta())).text_color(th.muted).child(SharedString::from(sub)))
    }

    /// Une rangée de la grille : `cols` cartes côte à côte.
    fn grid_list(&self, cx: &mut Context<Self>, id: &'static str, count: usize, cols: usize, colw: f32, albums: bool) -> AnyElement {
        let rows = count.div_ceil(cols);
        let order = if albums { self.sorted_albums() } else { self.sorted_artists() };
        let _ = (colw,);
        uniform_list(
            id,
            rows,
            cx.processor(move |this, range: std::ops::Range<usize>, _w, cx| {
                range
                    .map(|r| {
                        let mut line = div().id(("grid-row", r)).flex().gap_of(16.0).pad4(0.0, 0.0, 0.0, 18.0);
                        for k in r * cols..((r + 1) * cols).min(order.len()) {
                            let idx = order[k];
                            line = if albums {
                                let a = &this.browse.albums[idx];
                                line.child(this.album_card(cx, k, a, colw, "alb"))
                            } else {
                                let a = &this.browse.artists[idx];
                                line.child(this.artist_card(cx, k, a, colw))
                            };
                        }
                        line
                    })
                    .collect()
            }),
        )
        .h_full()
        .into_any_element()
    }

    pub fn browse_body(&self, cx: &mut Context<Self>, vw: f32) -> AnyElement {
        let th = self.th;
        match &self.lib_open {
            Some(Open::Album(key)) => {
                if let Some(&i) = self.browse.album_by_key.get(key) {
                    return self.album_page(cx, i, vw);
                }
            }
            Some(Open::Artist(key)) => {
                if let Some(&i) = self.browse.artist_by_key.get(key) {
                    return self.artist_page(cx, i, vw);
                }
            }
            None => {}
        }
        let searching = !self.query.trim().is_empty();
        if self.tab == Tab::Albums {
            let n = self.sorted_albums().len();
            if n == 0 {
                let msg = if searching { format!("No album for \"{}\".", self.query) } else { "No albums yet: the files have no album in their tags.".to_string() };
                return div().pad_xy(10.0, 40.0).text_center().text_size(px(th.meta())).text_color(th.muted2).child(msg).into_any_element();
            }
            let (cols, colw) = self.grid_dims(vw, 170.0, 16.0);
            let note = (self.browse.loose > 0 && !searching).then(|| {
                let l = self.browse.loose;
                div().mar4(4.0, 14.0, 4.0, 0.0).text_size(px(th.meta())).text_color(th.muted2).child(format!("{} without an album in their tags.", count_label(l)))
            });
            return div().flex().flex_col().size_full().child(div().flex_1().min_h_0().child(self.grid_list(cx, "album-grid", n, cols, colw, true))).children(note).into_any_element();
        }
        let n = self.sorted_artists().len();
        if n == 0 {
            let msg = if searching { format!("No artist for \"{}\".", self.query) } else { "No artists yet.".to_string() };
            return div().pad_xy(10.0, 40.0).text_center().text_size(px(th.meta())).text_color(th.muted2).child(msg).into_any_element();
        }
        let (cols, colw) = self.grid_dims(vw, 170.0, 16.0);
        self.grid_list(cx, "artist-grid", n, cols, colw, false)
    }

    // ---------------------------------------------------------- en-tête de page

    fn back_button(&self, cx: &mut Context<Self>, label: &'static str) -> Div {
        div().flex().mb_of(12.0).child(ghost_btn(&self.th, "browse-back", Some("arrow_left"), label, true).on_click(cx.listener(|this, _e, _w, cx| {
            this.back();
            cx.notify();
        })))
    }

    /// Les trois actions d'une page : lire, aléatoire, et une troisième.
    fn page_actions(&self, cx: &mut Context<Self>, rows: Vec<usize>, extra: Option<AnyElement>) -> Div {
        let th = self.th;
        let (r1, r2) = (rows.clone(), rows);
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_of(12.0)
            .mt_of(18.0)
            .child(
                div()
                    .id("page-play")
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(56.0))
                    .flex_none()
                    .rounded_full()
                    .cursor_pointer()
                    .bg(th.accent)
                    .shadow(vec![BoxShadow { color: alpha(th.accent, 0.35).into(), offset: gpui::point(px(0.0), px(10.0)), blur_radius: px(26.0), spread_radius: px(0.0) }])
                    .on_click(cx.listener(move |this, _e, _w, cx| {
                        this.play_rows(&r1, None, false);
                        cx.notify();
                    }))
                    .child(icon("play_fill", 20.0, th.accent_ink)),
            )
            .child(ghost_btn(&th, "page-shuffle", Some("shuffle"), "Shuffle", false).on_click(cx.listener(move |this, _e, _w, cx| {
                this.play_rows(&r2, None, true);
                cx.notify();
            })))
            .children(extra)
    }

    // ------------------------------------------------------------------ lignes

    /// `.pl-row` : numéro, vignette, titre et artiste, durée, bouton « retirer ».
    pub fn pl_row(&self, cx: &mut Context<Self>, id: (&'static str, usize), row: usize, n: String, guest: bool, with_album: bool, list: Rc<Vec<usize>>, remove: Option<RowRemove>) -> Stateful<Div> {
        let th = self.th;
        let it = &self.items[row];
        let is_cur = self.current_row() == Some(row);
        let playing = self.now.lock().unwrap().playing;
        let sub = if with_album && !it.album.is_empty() { format!("{} · {}", if it.artist.is_empty() { "—" } else { &it.artist }, it.album) } else if it.artist.is_empty() { "—".to_string() } else { it.artist.to_string() };
        let (line, text) = (th.line, th.text);
        let track_id = it.id.clone();
        let r = div()
            .id(id)
            .group("plrow")
            .flex()
            .items_center()
            .gap_of(12.0)
            .w_full()
            .pad_xy(8.0, 7.0)
            .rounded(px(th.soft))
            .cursor_pointer()
            .hover(move |s| s.bg(line))
            .on_click(cx.listener(move |this, _e, _w, cx| {
                this.play_rows(&list, Some(row), false);
                cx.notify();
            }))
            .on_mouse_down(gpui::MouseButton::Right, cx.listener({
                let pl = match &remove { Some(RowRemove::Playlist(id)) => Some(id.clone()), _ => None };
                move |this, ev: &gpui::MouseDownEvent, _w, cx| {
                    this.open_menu(row, ev.position, pl.clone(), None);
                    cx.notify();
                }
            }));
        let remove_btn: AnyElement = match remove {
            Some(rem) => div()
                .id((id.0, id.1 + 1_000_000))
                .group("rm")
                .flex()
                .items_center()
                .justify_center()
                .size(px(30.0))
                .flex_none()
                .rounded(px(th.soft))
                .opacity(0.0)
                .group_hover("plrow", |s| s.opacity(1.0))
                .hover(move |s| s.bg(line))
                .on_click(cx.listener(move |this, _e, _w, cx| {
                    cx.stop_propagation();
                    match &rem {
                        RowRemove::Playlist(pl) => this.playlist_remove(pl, &track_id),
                        RowRemove::Favorite => this.toggle_favorite(&track_id),
                    }
                    cx.notify();
                }))
                .child(icon_hover("close", 14.0, th.muted, text, "rm"))
                .into_any_element(),
            None => div().w(px(30.0)).flex_none().into_any_element(),
        };
        r.child(
            div()
                .w(px(30.0))
                .flex_none()
                .text_center()
                .text_size(px(th.rem(0.8)))
                .text_color(if is_cur { th.accent } else { th.muted2 })
                .child(if is_cur && playing { "♪".to_string() } else { n }),
        )
        .child(
            div().size(px(38.0)).flex_none().rounded(px(th.soft)).overflow_hidden().bg(th.line).flex().items_center().justify_center().text_color(th.muted2).child(match it.thumb.as_ref() {
                Some(p) => div().size_full().child(fit_img(p, th.soft)).into_any_element(),
                None => icon("note", 15.0, th.muted2).into_any_element(),
            }),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(div().truncate().text_size(px(th.rem(0.92))).text_color(if is_cur { th.accent } else { th.text }).child(it.title.clone()))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .min_w_0()
                        .text_size(px(th.rem(0.82)))
                        .text_color(th.muted)
                        .when(guest, |d| d.child(div().mr(px(6.0)).px(px(6.0)).rounded_full().border_1().border_color(alpha(th.accent, 0.45)).text_size(px(th.rem(0.68))).text_color(th.accent).child("feat.")))
                        .child(div().truncate().child(SharedString::from(sub))),
                ),
        )
        .child(div().flex_none().text_size(px(th.rem(0.82))).text_color(th.muted2).child(it.duration.clone()))
        .child(remove_btn)
    }

    // ------------------------------------------------------------ page d'album

    fn album_page(&self, cx: &mut Context<Self>, ai: usize, vw: f32) -> AnyElement {
        let th = self.th;
        let a = &self.browse.albums[ai];
        let rows = a.rows.clone();
        let list = Rc::new(rows.clone());
        let mut meta: Vec<String> = vec![];
        if a.year > 0 {
            meta.push(a.year.to_string());
        }
        meta.push(count_label(rows.len()));
        if a.duration > 0 {
            meta.push(mmss(a.duration));
        }
        // Le badge de qualité : celui du premier morceau qui en a un.
        let quality = rows.iter().find_map(|&r| self.core.get(&self.items[r].id).and_then(quality_badge));
        let discs: std::collections::BTreeSet<u32> = rows.iter().map(|&r| self.core.get(&self.items[r].id).map(|t| t.disc_no).unwrap_or(0)).collect();
        let mut body = div().flex().flex_col().gap_of(1.0);
        let mut k = 0usize;
        for d in &discs {
            if discs.len() > 1 {
                body = body.child(div().mt_of(14.0).mb_of(6.0).text_size(px(th.label())).text_color(th.muted2).child(format!("DISC {}", if *d == 0 { "?".to_string() } else { d.to_string() })));
            }
            for &r in rows.iter().filter(|&&r| self.core.get(&self.items[r].id).map(|t| t.disc_no).unwrap_or(0) == *d) {
                let n = self.core.get(&self.items[r].id).map(track_no).filter(|n| *n > 0).map(|n| format!("{:02}", n)).unwrap_or_else(|| "—".to_string());
                body = body.child(self.pl_row(cx, ("alb-row", k), r, n, false, false, list.clone(), None));
                k += 1;
            }
        }
        let queue_rows = rows.clone();
        let play_rows = rows.clone();
        let cover = self.cover_of(a.cover_row);

        // La grande carte d'en-tête, mise en avant.
        let head = div()
            .flex()
            .items_center()
            .gap_of(26.0)
            .p(px(22.0))
            .mb_of(22.0)
            .rounded(px(th.md))
            .bg(th.highlight)
            .child(div().size(px(190.0)).flex_none().rounded(px(th.soft)).overflow_hidden().shadow(shadow(0.28, 8.0, 22.0)).child(cover_fill(&th, cover, th.soft)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_size(px(th.label())).font_weight(FontWeight::MEDIUM).text_color(th.muted).child("ALBUM"))
                    .child(div().mt_of(6.0).truncate().text_size(px(th.rem(2.9))).font_weight(FontWeight::BOLD).child(SharedString::from(a.name.clone())))
                    .child(div().mt_of(2.0).truncate().text_size(px(th.rem(1.1))).text_color(th.muted).child(SharedString::from(a.artist.clone())))
                    .child(div().mt_of(8.0).text_size(px(th.meta())).text_color(th.muted2).child(SharedString::from(meta.join(" · "))))
                    .children(quality.map(|q| div().mt_of(12.0).child(chip_label(&th, &q))))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_of(10.0)
                            .mt_of(18.0)
                            .child(primary_btn(&th, "album-play", Some("play_fill"), "Play album").on_click(cx.listener(move |this, _e, _w, cx| {
                                this.play_rows(&play_rows, None, false);
                                cx.notify();
                            })))
                            .child(icon_btn(&th, "album-queue", "queue", 17.0, false).on_click(cx.listener(move |this, _e, _w, cx| {
                                this.enqueue_rows(&queue_rows);
                                cx.notify();
                            })))
                            .child(ghost_btn(&th, "album-edit", Some("sliders"), "Edit tags", false).on_click(cx.listener(move |this, _e, _w, cx| {
                                if let Some(&first) = rows.first() {
                                    this.open_editor(first);
                                }
                                cx.notify();
                            }))),
                    ),
            );

        let tracks_head = div()
            .flex()
            .items_center()
            .gap_of(14.0)
            .mt_of(6.0)
            .mb_of(4.0)
            .child(div().flex_1().text_size(px(th.section())).font_weight(FontWeight::SEMIBOLD).child("All tracks"))
            .child(self.search_box(cx, (vw * 0.26).clamp(180.0, 320.0), Some("Find in this album")));

        div()
            .id("album-page")
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .size_full()
            .pb(px(22.0))
            .child(head)
            .child(tracks_head)
            .child(table_head(&th, "TITLE", "QUALITY", "TIME"))
            .child(body)
            .into_any_element()
    }

    // ----------------------------------------------------------- page d'artiste

    fn artist_page(&self, cx: &mut Context<Self>, ai: usize, vw: f32) -> AnyElement {
        let th = self.th;
        let a = &self.browse.artists[ai];
        let by_title = |x: &usize, y: &usize| norm(&self.items[*x].title).cmp(&norm(&self.items[*y].title));
        let mut main = a.main.clone();
        main.sort_by(by_title);
        let mut guest = a.guest.clone();
        guest.sort_by(by_title);
        let plays = |r: usize| self.stats.plays.get(&self.items[r].id).map(|p| p.count).unwrap_or(0);
        let mut top: Vec<usize> = main.iter().chain(guest.iter()).copied().filter(|&r| plays(r) > 0).collect();
        top.sort_by(|&x, &y| plays(y).cmp(&plays(x)));
        top.truncate(5);
        let mut albums: Vec<usize> = (0..self.browse.albums.len()).filter(|&i| self.browse.albums[i].artist_key == a.key).collect();
        albums.sort_by(|&x, &y| {
            let (p, q) = (&self.browse.albums[x], &self.browse.albums[y]);
            q.year.cmp(&p.year).then_with(|| norm(&p.name).cmp(&norm(&q.name)))
        });
        let total = self.browse.plays(a, &self.items, &self.stats);
        let mut meta: Vec<String> = vec![];
        if !main.is_empty() {
            meta.push(count_label(main.len()));
        }
        if !guest.is_empty() {
            meta.push(format!("{} en featuring", guest.len()));
        }
        if !albums.is_empty() {
            meta.push(format!("{} album{}", albums.len(), if albums.len() > 1 { "s" } else { "" }));
        }
        if total > 0 {
            meta.push(format!("{} play{}", total, if total > 1 { "s" } else { "" }));
        }
        let all: Vec<usize> = main.iter().chain(guest.iter()).copied().collect();
        let photo = ghost_btn(&th, "page-photo", Some("user"), "Changer la photo", false).on_click(cx.listener(move |this, _e, _w, cx| {
            this.open_photo(ai, cx);
            cx.notify();
        })).into_any_element();
        let head = div()
            .flex()
            .items_center()
            .gap_of(20.0)
            .pad4(0.0, 4.0, 0.0, 18.0)
            .child(artist_photo(&th, a, self.photos.get(&a.key).or(if self.settings.show_covers { self.cover_of(a.cover_row) } else { None }), 132.0, th.rem(2.4)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_size(px(th.rem(0.72))).text_color(th.muted2).child("ARTISTE"))
                    .child(div().mar4(0.0, 4.0, 0.0, 2.0).truncate().text_size(px(th.rem(1.6))).font_weight(FontWeight::SEMIBOLD).child(SharedString::from(a.name.clone())))
                    .child(div().mt_of(6.0).text_size(px(th.rem(0.88))).text_color(th.muted).child(SharedString::from(meta.join(" · "))))
                    .child(self.page_actions(cx, all, Some(photo))),
            );
        let heading = |t: &'static str| div().mar4(0.0, 22.0, 0.0, 10.0).text_size(px(th.rem(1.0))).font_weight(FontWeight::SEMIBOLD).child(t);
        let mut page = div().id("artist-page").overflow_y_scroll().flex().flex_col().size_full().pb(px(22.0)).child(self.back_button(cx, "Artistes")).child(head);

        if !top.is_empty() {
            let list = Rc::new(top.clone());
            let mut col = div().flex().flex_col().gap_of(2.0);
            for (k, &r) in top.iter().enumerate() {
                col = col.child(self.pl_row(cx, ("top-row", k), r, format!("{}×", plays(r)), false, true, list.clone(), None));
            }
            page = page.child(heading("Most played")).child(col);
        }
        if !albums.is_empty() {
            let (cols, colw) = self.grid_dims(vw, 128.0, 16.0);
            let mut grid = div().flex().flex_wrap().gap_of(16.0);
            let _ = cols;
            for (k, &ai) in albums.iter().enumerate() {
                grid = grid.child(self.album_card(cx, k, &self.browse.albums[ai], colw, "art-alb"));
            }
            page = page.child(heading("Albums")).child(grid);
        }
        if !main.is_empty() {
            let list = Rc::new(main.clone());
            let mut col = div().flex().flex_col().gap_of(2.0);
            for (k, &r) in main.iter().enumerate() {
                col = col.child(self.pl_row(cx, ("main-row", k), r, (k + 1).to_string(), false, true, list.clone(), None));
            }
            page = page.child(heading("Morceaux")).child(col);
        }
        if !guest.is_empty() {
            let list = Rc::new(guest.clone());
            let mut col = div().flex().flex_col().gap_of(2.0);
            for (k, &r) in guest.iter().enumerate() {
                col = col.child(self.pl_row(cx, ("guest-row", k), r, (k + 1).to_string(), true, true, list.clone(), None));
            }
            page = page.child(heading("En featuring")).child(col);
        }
        page.into_any_element()
    }
}
