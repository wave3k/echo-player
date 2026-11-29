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

/// La colonne du milieu d'une ligne de morceau : rien, l'album, ou la qualité.
#[derive(Clone, Copy, PartialEq)]
pub enum PlMid {
    None,
    Album,
    Quality,
}

/// Ce qu'on tient en glissant un morceau d'une playlist : sa playlist et sa position.
#[derive(Clone)]
pub struct DraggedPlaylistItem {
    pub playlist: String,
    pub track: String,
    pub label: SharedString,
}

fn shadow(a: f32, dy: f32, blur: f32) -> Vec<BoxShadow> {
    vec![BoxShadow { color: hsla(0.0, 0.0, 0.0, a), offset: gpui::point(px(0.0), px(dy)), blur_radius: px(blur), spread_radius: px(0.0) }]
}

/// Une pochette qui remplit sa case : l'image rognée, ou une note sur fond uni.
/// (Avant : un rectangle gris nu, qui ressemblait à une image cassée.)
pub fn cover_fill(th: &Theme, path: Option<&PathBuf>, radius: f32) -> Div {
    let base = div().size_full().rounded(px(radius)).bg(th.cover_bg).overflow_hidden();
    match path {
        Some(p) => base.child(fit_img(p, radius)),
        None => base.flex().items_center().justify_center().child(icon("note", 26.0, th.muted2)),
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
    pub fn cover_of(&self, row: Option<usize>) -> Option<&PathBuf> {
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
    /// La place réelle du contenu : la fenêtre, moins la barre latérale et le tiroir de
    /// droite, moins les marges de la page. C'est la seule source de largeur : une grille
    /// ne doit jamais deviner « 216 + 24 » en dur, sous peine de déborder.
    pub fn content_width(&self, vw: f32) -> f32 {
        let side = if self.sidebar_compact { 74.0 } else { 216.0 };
        let drawer = if self.queue_open { crate::drawer::WIDTH } else { 0.0 };
        (vw - side - drawer - 48.0).max(160.0)
    }

    fn grid_dims(&self, vw: f32, min: f32, gap: f32) -> (usize, f32) {
        let w = self.content_width(vw).max(min);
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
        let sub = if n > 0 { count_label(n) } else { format!("{} featured", a.guest.len()) };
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
                        let on = this.settings.animations;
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
                        crate::motion::stagger_keyed(line, SharedString::from(format!("{id}-in-{r}")), on)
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

    /// `.pl-row` : numéro, vignette, titre et artiste, colonne du milieu optionnelle
    /// (album ou qualité), durée, bouton « retirer ». Le gabarit est celui de `table_head`.
    pub fn pl_row(&self, cx: &mut Context<Self>, id: (&'static str, usize), row: usize, n: String, guest: bool, mid: PlMid, list: Rc<Vec<usize>>, remove: Option<RowRemove>) -> Stateful<Div> {
        let th = self.th;
        let it = &self.items[row];
        let is_cur = self.current_row() == Some(row);
        let playing = self.now.lock().unwrap().playing;
        let mid_text: Option<String> = match &mid {
            PlMid::None => None,
            // La colonne garde sa place même quand le morceau n'a pas d'album :
            // sinon les lignes d'un même tableau se décalent.
            PlMid::Album => Some(it.album.to_string()),
            PlMid::Quality => self.core.get(&it.id).and_then(quality_badge),
        };
        // Le sous-titre porte l'artiste seul : l'album a sa colonne quand elle existe.
        let sub = if it.artist.is_empty() { "—".to_string() } else { it.artist.to_string() };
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
        // Glisser-déposer dans une playlist modifiable (le « Custom order » de la maquette).
        let drag_pl = match &remove {
            Some(RowRemove::Playlist(pl)) => Some(pl.clone()),
            _ => None,
        };
        let drop_track = track_id.clone();
        let r = if let Some(pl) = drag_pl {
            let drop_pl = pl.clone();
            r.on_drag(
                DraggedPlaylistItem { playlist: pl, track: track_id.clone(), label: SharedString::from(it.title.to_string()) },
                {
                    let label = SharedString::from(it.title.to_string());
                    move |_, _, _, cx| cx.new(|_| crate::views::DragGhost { label: label.clone(), th })
                },
            )
            .on_drop(cx.listener(move |this, d: &DraggedPlaylistItem, _w, cx| {
                if d.playlist == drop_pl {
                    this.playlist_move(&drop_pl, &d.track, &drop_track);
                    cx.notify();
                }
            }))
        } else {
            r
        };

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
                .w(px(crate::pages::ROW_NUM_W))
                .flex_none()
                .text_center()
                .text_size(px(th.rem(0.8)))
                .text_color(if is_cur { th.accent } else { th.muted2 })
                .child(if is_cur && playing { "♪".to_string() } else { n }),
        )
        .child(
            div().w(px(crate::pages::ROW_THUMB_W)).flex_none().child(
                div().size(px(crate::pages::ROW_THUMB_W)).rounded(px(th.soft)).overflow_hidden().bg(th.line).flex().items_center().justify_center().text_color(th.muted2).child(match it.thumb.as_ref() {
                    Some(p) => div().size_full().child(fit_img(p, th.soft)).into_any_element(),
                    None => icon("note", 15.0, th.muted2).into_any_element(),
                }),
            ),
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
        // La colonne du milieu n'existe que si l'en-tête l'a annoncée : sinon elle
        // reste absente, exactement comme dans `table_head`.
        .children(mid_text.map(|q| div().flex_1().min_w_0().truncate().text_size(px(th.rem(0.8))).text_color(th.muted2).child(SharedString::from(q))))
        .child(div().w(px(crate::pages::ROW_TIME_W)).flex_none().text_right().text_size(px(th.rem(0.82))).text_color(th.muted2).child(it.duration.clone()))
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
        // « Find in this album » : le filtre de la page, jamais la recherche globale.
        let needle = norm(&self.page_query);
        let keep = |r: usize| needle.is_empty() || norm(&self.items[r].title).contains(&needle) || norm(&self.items[r].artist).contains(&needle);
        let mut body = div().flex().flex_col().gap_of(1.0);
        let mut k = 0usize;
        for d in &discs {
            let disc: Vec<usize> = rows.iter().copied().filter(|&r| keep(r)).filter(|&r| self.core.get(&self.items[r].id).map(|t| t.disc_no).unwrap_or(0) == *d).collect();
            if disc.is_empty() {
                continue;
            }
            if discs.len() > 1 {
                body = body.child(div().mt_of(14.0).mb_of(6.0).text_size(px(th.label())).text_color(th.muted2).child(format!("DISC {}", if *d == 0 { "?".to_string() } else { d.to_string() })));
            }
            for &r in disc.iter() {
                let n = self.core.get(&self.items[r].id).map(track_no).filter(|n| *n > 0).map(|n| format!("{:02}", n)).unwrap_or_else(|| "—".to_string());
                body = body.child(self.pl_row(cx, ("alb-row", k), r, n, false, PlMid::Quality, list.clone(), None));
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
                    .children(quality.map(|q| div().mt_of(12.0).flex().child(chip_label(&th, &q))))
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
                            .child(icon_btn(&th, "album-queue", "queue", 17.0, false).tooltip(hint(&th, "Add the album to the queue")).on_click(cx.listener(move |this, _e, _w, cx| {
                                this.enqueue_rows(&queue_rows);
                                cx.notify();
                            })))
                            .child(ghost_btn(&th, "album-edit", Some("sliders"), "Edit track 1", false).on_click(cx.listener(move |this, _e, _w, cx| {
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
            .child(self.page_search_box(cx, (vw * 0.26).clamp(180.0, 320.0), "Find in this album"));

        // La page entière défile : un album long ne doit pas être coupé en bas.
        let tracks_col = div()
            .id("album-scroll")
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .child(head)
            .child(tracks_head)
            .child(table_head(&th, "TITLE", Some("QUALITY"), "TIME"))
            .child(body);

        div().flex().size_full().gap_of(22.0).child(tracks_col).into_any_element()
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
        let mut albums: Vec<usize> = (0..self.browse.albums.len()).filter(|&i| self.browse.albums[i].artist_key == a.key).collect();
        albums.sort_by(|&x, &y| {
            let (p, q) = (&self.browse.albums[x], &self.browse.albums[y]);
            q.year.cmp(&p.year).then_with(|| norm(&p.name).cmp(&norm(&q.name)))
        });
        let total = self.browse.plays(a, &self.items, &self.stats);
        let mut meta: Vec<String> = Vec::new();
        if !albums.is_empty() {
            meta.push(format!("{} album{}", albums.len(), if albums.len() > 1 { "s" } else { "" }));
        }
        meta.push(count_label(main.len() + guest.len()));
        if total > 0 {
            meta.push(format!("{} play{}", total, if total > 1 { "s" } else { "" }));
        }
        // Les genres de ses morceaux : ceux qui reviennent le plus.
        let mut genres: Vec<String> = main.iter().chain(guest.iter()).filter_map(|&r| self.core.get(&self.items[r].id)).flat_map(|t| crate::browse::split_genres(&t.genre)).fold(Vec::new(), |mut acc, g| {
            if !acc.iter().any(|x: &String| norm(x) == norm(&g)) {
                acc.push(g);
            }
            acc
        });
        genres.truncate(3);
        if !genres.is_empty() {
            meta.insert(0, genres.join(" / "));
        }
        let all: Vec<usize> = main.iter().chain(guest.iter()).copied().collect();
        let (r1, r2) = (all.clone(), all.clone());
        let photo = self.photos.get(&a.key).or(if self.settings.show_covers { self.cover_of(a.cover_row) } else { None });

        let head = div()
            .flex()
            .items_center()
            .gap_of(24.0)
            .p(px(22.0))
            .mb_of(22.0)
            .rounded(px(th.md))
            .bg(th.highlight)
            .child(artist_photo(&th, a, photo, 148.0, th.rem(2.6)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_size(px(th.label())).font_weight(FontWeight::MEDIUM).text_color(th.muted).child("ARTIST IN YOUR LIBRARY"))
                    .child(div().mt_of(4.0).truncate().text_size(px(th.rem(2.9))).font_weight(FontWeight::BOLD).child(SharedString::from(a.name.clone())))
                    .child(div().mt_of(6.0).text_size(px(th.meta())).text_color(th.muted).child(SharedString::from(meta.join(" · "))))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_of(10.0)
                            .mt_of(16.0)
                            .child(primary_btn(&th, "art-play", Some("play_fill"), "Play artist").on_click(cx.listener(move |this, _e, _w, cx| {
                                this.play_rows(&r1, None, false);
                                cx.notify();
                            })))
                            .child(ghost_btn(&th, "art-shuffle", Some("shuffle"), "Shuffle", false).on_click(cx.listener(move |this, _e, _w, cx| {
                                this.play_rows(&r2, None, true);
                                cx.notify();
                            })))
                            .child(ghost_btn(&th, "page-photo", Some("user"), "Change photo", false).on_click(cx.listener(move |this, _e, _w, cx| {
                                this.open_photo(ai, cx);
                                cx.notify();
                            }))),
                    ),
            );

        // Onglet courant : Songs par défaut.
        let tab = |id: &'static str, label: &'static str, on: bool| {
            div()
                .id(id)
                .relative()
                .flex()
                .flex_col()
                .gap_of(6.0)
                .pb(px(7.0))
                .mr(px(24.0))
                .cursor_pointer()
                .text_size(px(th.body()))
                .font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                .text_color(if on { th.accent } else { th.muted })
                .child(label)
                .children(on.then(|| div().absolute().left_0().right_0().bottom_0().h(px(2.0)).rounded_full().bg(th.accent)))
        };
        let tabs = div()
            .flex()
            .items_end()
            .border_b_1()
            .border_color(th.line)
            .mb_of(10.0)
            .child(tab("art-tab-songs", "Songs", true));

        let first_row = main.first().or(guest.first()).copied();

        // Colonne de droite : ses albums et ses genres.
        let mut side = div().flex().flex_col().gap_of(14.0).w(px(268.0)).flex_none();
        if !albums.is_empty() {
            let mut card = div()
                .flex()
                .flex_col()
                .gap_of(10.0)
                .p(px(16.0))
                .rounded(px(th.md))
                .bg(th.surface)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .child(div().flex_1().text_size(px(th.rem(1.05))).font_weight(FontWeight::SEMIBOLD).child("In your library"))
                        .child(div().text_size(px(th.meta())).text_color(th.muted2).child(format!("{} album{}", albums.len(), if albums.len() > 1 { "s" } else { "" }))),
                );
            for (k, &idx) in albums.iter().take(4).enumerate() {
                let alb = &self.browse.albums[idx];
                let key = alb.key.clone();
                let cover = self.cover_of(alb.cover_row);
                let sub = [alb.year.to_string(), count_label(alb.rows.len())].into_iter().filter(|s| s != "0" && !s.is_empty()).collect::<Vec<_>>().join(" · ");
                card = card.child(
                    div()
                        .id(("art-album", k))
                        .flex()
                        .items_center()
                        .gap_of(10.0)
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _e, _w, cx| {
                            this.remember();
                            this.lib_open = Some(Open::Album(key.clone()));
                            cx.notify();
                        }))
                        .child(div().size(px(44.0)).flex_none().rounded(px(th.soft * 0.7)).overflow_hidden().child(cover_fill(&th, cover, th.soft * 0.7)))
                        .child(
                            div()
                                .min_w_0()
                                .child(div().truncate().text_size(px(th.body())).font_weight(FontWeight::MEDIUM).child(SharedString::from(alb.name.clone())))
                                .child(div().truncate().text_size(px(th.meta())).text_color(th.muted).child(SharedString::from(sub))),
                        ),
                );
            }
            side = side.child(card);
        }
        side = side.child(
            div()
                .flex()
                .flex_col()
                .gap_of(8.0)
                .p(px(16.0))
                .rounded(px(th.md))
                .bg(th.surface)
                .child(div().text_size(px(th.rem(1.05))).font_weight(FontWeight::SEMIBOLD).child("Artist details"))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .child(div().w(px(90.0)).text_size(px(th.meta())).text_color(th.muted2).child("Genre"))
                        .child(div().flex_1().truncate().text_size(px(th.meta())).child(if genres.is_empty() { "—".to_string() } else { genres.join(", ") })),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .child(div().w(px(90.0)).text_size(px(th.meta())).text_color(th.muted2).child("Source"))
                        .child(div().flex_1().truncate().text_size(px(th.meta())).child("Local files")),
                )
                .child(
                    div()
                        .id("art-edit-tags")
                        .mt_of(6.0)
                        .text_size(px(th.meta()))
                        .text_color(th.accent)
                        .cursor_pointer()
                        .child("Edit artist tags →")
                        .on_click(cx.listener(move |this, _e, _w, cx| {
                            if let Some(first) = first_row {
                                this.open_editor(first);
                            }
                            cx.notify();
                        })),
                ),
        );

        let list = Rc::new(all.clone());
        let mut tracks = div().flex().flex_col().gap_of(1.0);
        for (k, &r) in all.iter().enumerate() {
            let guest_row = guest.contains(&r);
            tracks = tracks.child(self.pl_row(cx, ("art-row", k), r, format!("{:02}", k + 1), guest_row, PlMid::Quality, list.clone(), None));
        }

        let main_col = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(tabs)
            .child(table_head(&th, "TITLE", Some("QUALITY"), "TIME"))
            .child(div().id("art-tracks").flex_1().min_h_0().overflow_y_scroll().child(tracks));

        let _ = vw;
        div()
            .flex()
            .gap_of(24.0)
            .size_full()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .id("artist-page")
                    .overflow_y_scroll()
                    .child(head)
                    .child(div().flex().flex_1().min_h_0().gap_of(24.0).child(main_col).child(side)),
            )
            .into_any_element()
    }
}
