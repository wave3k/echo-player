//! La page de résultats de recherche : la barre du haut y mène dès qu'on tape quelque chose.
//! Les résultats sont groupés comme la maquette : Albums, Songs, Artists, Playlists.

use crate::app::{Echo, Tab, View};
use crate::browse::norm;
use crate::browse_ui::cover_fill;
use crate::pages::page_head;
use crate::theme::alpha;
use crate::ui::*;
use gpui::{div, prelude::*, px, uniform_list, AnyElement, Context, FontWeight, MouseButton, SharedString};

impl Echo {
    pub fn search_view(&self, cx: &mut Context<Self>, _vw: f32) -> AnyElement {
        let th = self.th;
        let query = self.query.trim().to_string();
        if query.is_empty() {
            return div()
                .flex()
                .flex_col()
                .size_full()
                .child(page_head(&th, "Search", "Find a song, an album, an artist or a playlist.", None))
                .child(
                    div()
                        .mt_of(24.0)
                        .flex()
                        .flex_col()
                        .gap_of(8.0)
                        .text_size(px(th.meta()))
                        .text_color(th.muted2)
                        .child("Try a title, an artist, or the advanced filters:")
                        .child(div().text_color(th.muted).child("artist:ninho  ·  year>2018  ·  duration<3:00  ·  is:favorite"))
                        .child(
                            div()
                                .id("search-help-link")
                                .mt_of(6.0)
                                .text_size(px(th.meta()))
                                .text_color(th.accent)
                                .cursor_pointer()
                                .child("Search tips →")
                                .on_click(cx.listener(|this, _e, _w, cx| {
                                    this.help_open = true;
                                    cx.notify();
                                })),
                        ),
                )
                .into_any_element();
        }

        let rows = self.search_rows(&query);
        if rows.is_empty() {
            return div()
                .flex()
                .flex_col()
                .size_full()
                .child(page_head(&th, "Search", &format!("Nothing matches “{query}”."), None))
                .child(div().mt_of(30.0).text_size(px(th.meta())).text_color(th.muted2).child("Check the spelling, or try fewer words."))
                .into_any_element();
        }

        // Albums et artistes touchés : ceux dont un morceau est dans les résultats.
        let mut albums: Vec<usize> = Vec::new();
        let mut artists: Vec<usize> = Vec::new();
        for &r in &rows {
            if let Some(&ai) = self.browse.album_of_row.get(&r) {
                if !albums.contains(&ai) {
                    albums.push(ai);
                }
            }
            if let Some(t) = self.core.get(&self.items[r].id) {
                let key = crate::browse::artist_key(&self.items[r].artist);
                if let Some(&ar) = self.browse.artist_by_key.get(&key) {
                    if !artists.contains(&ar) {
                        artists.push(ar);
                    }
                }
                let _ = t;
            }
        }
        albums.truncate(8);
        artists.truncate(8);

        // Les playlists dont le nom contient la recherche.
        let words: Vec<String> = norm(&query).split_whitespace().map(str::to_string).collect();
        let lists: Vec<usize> = self
            .playlists
            .iter()
            .enumerate()
            .filter(|(_, p)| words.iter().all(|w| norm(&p.name).contains(w)))
            .map(|(i, _)| i)
            .take(6)
            .collect();

        let mut page = div()
            .id("search-page")
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .size_full()
            .pb(px(24.0))
            .child(page_head(
                &th,
                "Search",
                &format!("{} result{} for “{query}”", rows.len(), if rows.len() > 1 { "s" } else { "" }),
                Some(
                    div()
                        .flex()
                        .items_center()
                        .gap_of(10.0)
                        .child(ghost_btn(&th, "search-tips", Some("search"), "Search tips", false).on_click(cx.listener(|this, _e, _w, cx| {
                            this.help_open = true;
                            cx.notify();
                        })))
                        .into_any_element(),
                ),
            ));

        if !albums.is_empty() {
            let mut grid = div().flex().flex_wrap().gap_of(12.0).mb_of(26.0);
            for (k, &ai) in albums.iter().enumerate() {
                let a = &self.browse.albums[ai];
                let key = a.key.clone();
                let cover = self.cover_of(a.cover_row);
                let sub = [a.artist.clone(), a.year.to_string()].into_iter().filter(|s| !s.is_empty() && s != "0").collect::<Vec<_>>().join(" · ");
                grid = grid.child(
                    div()
                        .id(("search-album", k))
                        .flex()
                        .items_center()
                        .gap_of(12.0)
                        .w(px(250.0))
                        .flex_none()
                        .p(px(10.0))
                        .rounded(px(th.md))
                        .bg(th.surface)
                        .cursor_pointer()
                        .hover(|s| s.bg(th.surface2))
                        .on_click(cx.listener(move |this, _e, _w, cx| {
                            this.remember();
                            this.view = View::Library;
                            this.tab = Tab::Albums;
                            this.lib_open = Some(crate::app::Open::Album(key.clone()));
                            cx.notify();
                        }))
                        .child(div().size(px(56.0)).flex_none().rounded(px(th.soft)).overflow_hidden().child(cover_fill(&th, cover, th.soft)))
                        .child(
                            div()
                                .min_w_0()
                                .child(div().truncate().text_size(px(th.body())).font_weight(FontWeight::MEDIUM).child(SharedString::from(a.name.clone())))
                                .child(div().truncate().text_size(px(th.meta())).text_color(th.muted).child(SharedString::from(sub))),
                        ),
                );
            }
            page = page.child(section_title(&th, "Albums")).child(grid);
        }

        if !artists.is_empty() {
            let mut row = div().flex().flex_wrap().gap_of(10.0).mb_of(26.0);
            for (k, &ai) in artists.iter().enumerate() {
                let a = &self.browse.artists[ai];
                let key = a.key.clone();
                let pill = artist_pill(&th, k, cx, &a.name, a.main.len() + a.guest.len(), key);
                row = row.child(pill);
            }
            page = page.child(section_title(&th, "Artists")).child(row);
        }

        if !lists.is_empty() {
            let mut row = div().flex().flex_wrap().gap_of(10.0).mb_of(26.0);
            for (k, &i) in lists.iter().enumerate() {
                let pl = &self.playlists[i];
                let id = pl.id.clone();
                let name = pl.name.clone();
                let count = self.list_rows(&id).len();
                row = row.child(
                    div()
                        .id(("search-list", k))
                        .flex()
                        .items_center()
                        .gap_of(10.0)
                        .p(px(12.0))
                        .rounded(px(th.md))
                        .bg(th.surface)
                        .cursor_pointer()
                        .hover(|s| s.bg(th.surface2))
                        .on_click(cx.listener(move |this, _e, _w, cx| {
                            this.pl_open = id.clone();
                            this.go(View::Playlists);
                            cx.notify();
                        }))
                        .child(icon("playlist", 17.0, th.accent))
                        .child(
                            div()
                                .child(div().text_size(px(th.body())).child(SharedString::from(name)))
                                .child(div().text_size(px(th.meta())).text_color(th.muted).child(if count == 1 { "1 song".to_string() } else { format!("{count} songs") })),
                        ),
                );
            }
            page = page.child(section_title(&th, "Playlists")).child(row);
        }

        // Les morceaux : le tableau de la bibliothèque, filtré.
        let total: u64 = rows.iter().map(|&r| self.items[r].duration_ms).sum();
        page = page
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .mb_of(4.0)
                    .child(section_title(&th, "Songs"))
                    .child(div().text_size(px(th.meta())).text_color(th.muted2).child(format!("{} songs · {}", rows.len(), mmss(total)))),
            );
        // L'en-tête reprend les largeurs exactes des lignes ci-dessous (numéro, vignette,
        // titre, album, durée).
        let head = div()
            .flex()
            .items_center()
            .gap_of(14.0)
            .pad4(10.0, 0.0, 10.0, 10.0)
            .border_b_1()
            .border_color(th.line)
            .text_size(px(th.label()))
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_color(th.muted2)
            .child(div().w(px(30.0)).flex_none().text_center().child("#"))
            .child(div().flex_1().min_w_0().child("TITLE"))
            .child(div().flex_1().min_w_0().child("ALBUM"))
            .child(div().w(px(90.0)).flex_none().text_right().child("TIME"));
        page = page.child(head);

        let all = std::rc::Rc::new(rows.clone());
        let row_count = rows.len();
        let list = uniform_list(
            "search-songs",
            row_count,
            cx.processor(move |this, range: std::ops::Range<usize>, _w, cx| {
                let th = this.th;
                let cur = this.current_row();
                range
                    .map(|k| {
                        let row = rows[k];
                        let it = &this.items[row];
                        let is_cur = cur == Some(row);
                        let hover = th.hover;
                        let list = all.clone();
                        let line = div()
                            .id(("search-row", k))
                            .flex()
                            .items_center()
                            .gap_of(14.0)
                            .w_full()
                            .h(px(54.0))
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
                            .child(div().w(px(30.0)).flex_none().text_center().text_size(px(th.mono())).text_color(if is_cur { th.accent } else { th.muted2 }).child(format!("{:02}", k + 1)))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .items_center()
                                    .gap_of(12.0)
                                    .child(div().size(px(36.0)).flex_none().rounded(px(th.soft)).overflow_hidden().bg(th.line).children(it.thumb.as_ref().map(|p| div().size_full().child(fit_img(p, th.soft)))))
                                    .child(
                                        div()
                                            .min_w_0()
                                            .child(div().truncate().text_size(px(th.body())).text_color(if is_cur { th.accent } else { th.text }).child(it.title.clone()))
                                            .child(div().truncate().text_size(px(th.meta())).text_color(th.muted).child(it.artist.clone())),
                                    ),
                            )
                            .child(div().flex_1().min_w_0().truncate().text_size(px(th.meta())).text_color(th.muted2).child(it.album.clone()))
                            .child(div().w(px(90.0)).flex_none().text_right().text_size(px(th.mono())).text_color(th.muted2).child(it.duration.clone()));
                        if is_cur { line.bg(th.highlight) } else { line.hover(move |s| s.bg(hover)) }
                    })
                    .collect()
            }),
        )
        .h(px((row_count.min(40) as f32) * 54.0));

        page.child(list).into_any_element()
    }
}

fn section_title(th: &crate::theme::Theme, text: &str) -> gpui::Div {
    div().mb_of(10.0).text_size(px(th.section())).font_weight(FontWeight::SEMIBOLD).child(SharedString::from(text.to_string()))
}

/// Une pastille d'artiste dans les résultats : photo ronde, nom, nombre de morceaux.
fn artist_pill(th: &crate::theme::Theme, k: usize, cx: &mut Context<Echo>, name: &str, count: usize, key: String) -> gpui::Stateful<gpui::Div> {
    let initial = name.chars().next().map(|c| c.to_string()).unwrap_or_default();
    let _ = th;
    let th = *th;
    div()
            .id(("search-artist", k))
            .flex()
            .items_center()
            .gap_of(10.0)
            .p(px(10.0))
            .pr(px(16.0))
            .rounded_full()
            .bg(th.surface)
            .cursor_pointer()
            .hover(|s| s.bg(th.surface2))
            .on_click(cx.listener(move |this, _e, _w, cx| {
                this.remember();
                this.view = View::Library;
                this.tab = Tab::Artists;
                this.lib_open = Some(crate::app::Open::Artist(key.clone()));
                cx.notify();
            }))
            .child(
                div()
                    .size(px(32.0))
                    .flex_none()
                    .rounded_full()
                    .bg(alpha(th.accent, 0.18))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(th.body()))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(th.accent)
                    .child(initial),
            )
            .child(
                div()
                    .child(div().text_size(px(th.body())).child(SharedString::from(name.to_string())))
                    .child(div().text_size(px(th.meta())).text_color(th.muted).child(format!("{count} songs"))),
            )
}
