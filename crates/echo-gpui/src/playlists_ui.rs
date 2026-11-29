//! La page Playlists : mes playlists, les listes automatiques et celles des artistes.
//! Styles : § 13 et § 20 de styles.css.

use crate::app::Echo;
use crate::browse::count_label;
use crate::browse_ui::{cover_fill, PlMid, RowRemove};
use crate::pages::table_head;
use crate::theme::{alpha, mix, Theme};
use crate::ui::*;
use gpui::{div, linear_color_stop, linear_gradient, prelude::*, px, AnyElement, Context, Div, FontWeight, MouseButton, MouseDownEvent, SharedString, Stateful};
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;

/// Une entrée de la colonne de gauche.
struct Entry {
    id: String,
    icon: &'static str,
    name: String,
    count: usize,
}

fn section(th: &Theme, text: &'static str) -> Div {
    div().mt_of(18.0).mb_of(10.0).text_size(px(th.section())).font_weight(gpui::FontWeight::SEMIBOLD).child(SharedString::from(text.to_string()))
}

fn group_title(th: &Theme, text: &'static str, first: bool) -> Div {
    div().mar4(10.0, if first { 2.0 } else { 14.0 }, 10.0, 6.0).text_size(px(th.rem(0.7))).text_color(th.muted2).child(text)
}

/// Les gestes du bouton « … » d'une playlist.
#[derive(Clone)]
enum PlMenu {
    Rename,
    EditQuery,
    Delete,
}

impl Echo {
    /// Les morceaux d'une playlist (ou d'une liste automatique) : indices dans `items`.
    pub fn list_rows(&self, id: &str) -> Vec<usize> {
        if let Some(a) = self.browse.auto.iter().find(|a| a.id == id) {
            return a.rows.clone();
        }
        let Some(pl) = self.playlists.iter().find(|p| p.id == id) else { return Vec::new() };
        if let Some(q) = &pl.query {
            return self.search_rows(q);
        }
        pl.tracks.iter().filter_map(|t| self.index_of.get(t).copied()).collect()
    }

    /// Déplace un morceau dans une playlist enregistrée (glisser-déposer).
    /// Les morceaux sont retrouvés par leur identifiant : l'ordre affiché peut en cacher.
    pub fn playlist_move(&mut self, pl_id: &str, from_id: &str, to_id: &str) {
        if let Some(pl) = self.playlists.iter_mut().find(|p| p.id == pl_id) {
            let (Some(from), Some(to)) = (pl.tracks.iter().position(|t| t == from_id), pl.tracks.iter().position(|t| t == to_id)) else { return };
            if from != to {
                let track = pl.tracks.remove(from);
                pl.tracks.insert(to, track);
            }
        }
        self.save_playlists();
    }

    pub fn playlist_remove(&mut self, pl_id: &str, track_id: &str) {
        if let Some(pl) = self.playlists.iter_mut().find(|p| p.id == pl_id) {
            pl.tracks.retain(|t| t != track_id);
        }
        echo_core::store::save_playlists(&self.dirs.config, &self.playlists);
    }

    fn entries(&self) -> (Vec<Entry>, Vec<Entry>, Vec<Entry>) {
        let mine = self
            .playlists
            .iter()
            .map(|p| Entry { id: p.id.clone(), icon: if p.query.is_some() { "sparkles" } else { "playlist" }, name: p.name.clone(), count: self.list_rows(&p.id).len() })
            .collect();
        let generated = self.browse.auto.iter().filter(|a| !a.artist).map(|a| Entry { id: a.id.clone(), icon: a.icon, name: a.name.clone(), count: a.rows.len() }).collect();
        let artists = self.browse.auto.iter().filter(|a| a.artist).map(|a| Entry { id: a.id.clone(), icon: a.icon, name: a.name.clone(), count: a.rows.len() }).collect();
        (mine, generated, artists)
    }

    fn pl_item(&self, cx: &mut Context<Self>, i: usize, e: &Entry) -> Stateful<Div> {
        let th = self.th;
        let on = self.pl_open == e.id;
        let id = e.id.clone();
        let (line, text) = (th.line, th.text);
        let mark = div()
            .size(px(32.0))
            .flex_none()
            .rounded(px(th.soft))
            .flex()
            .items_center()
            .justify_center()
            .bg(linear_gradient(140.0, linear_color_stop(mix(th.accent, th.surface, 0.3), 0.0), linear_color_stop(mix(th.accent2, th.surface, 0.3), 1.0)))
            .child(icon(e.icon, 16.0, th.text));
        let b = div()
            .id(("pl-item", i))
            .flex()
            .items_center()
            .gap_of(10.0)
            .pad_xy(10.0, 9.0)
            .rounded(px(th.soft))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _e, _w, cx| {
                this.pl_open = id.clone();
                cx.notify();
            }))
            .child(mark)
            .child(div().flex_1().min_w_0().truncate().text_size(px(th.rem(0.9))).child(SharedString::from(e.name.clone())))
            .child(div().text_size(px(th.rem(0.76))).text_color(th.muted2).child(e.count.to_string()));
        if on {
            b.bg(alpha(th.accent, 0.13)).text_color(th.accent)
        } else {
            b.text_color(th.muted).hover(move |s| s.bg(line).text_color(text))
        }
    }

    pub fn playlists_view(&mut self, cx: &mut Context<Self>, _in_sheet: bool) -> AnyElement {
        let th = self.th;
        let (mine, generated, artists) = self.entries();
        let all_ids: Vec<&str> = mine.iter().chain(generated.iter()).chain(artists.iter()).map(|e| e.id.as_str()).collect();

        // Aucune playlist ouverte (ou elle n'existe plus) : on montre la grille de choix.
        let current = all_ids.contains(&self.pl_open.as_str()).then(|| self.pl_open.clone());
        let grid = current.is_none();

        let head = div()
            .flex()
            .items_start()
            .justify_between()
            .gap_of(20.0)
            .mb_of(22.0)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(div().text_size(px(th.display())).font_weight(FontWeight::SEMIBOLD).child("Playlists"))
                    .child(div().mt_of(4.0).text_size(px(th.meta())).text_color(th.muted).child("Yours, and the ones that fill themselves.")),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_of(10.0)
                    .child(ghost_btn(&th, "import-pl", Some("download"), "Import", false).on_click(cx.listener(|this, _e, _w, cx| this.import_lists(cx))))
                    .child(ghost_btn(&th, "new-smart", Some("sparkles"), "Smart playlist", false).on_click(cx.listener(|this, _e, _w, cx| {
                        this.ask_smart_playlist(String::new());
                        cx.notify();
                    })))
                    .child(primary_btn(&th, "new-pl", Some("plus"), "New playlist").on_click(cx.listener(|this, _e, _w, cx| {
                        this.ask_new_playlist(Vec::new());
                        cx.notify();
                    }))),
            );

        if grid {
            // La bibliothèque de playlists : les siennes puis les listes intelligentes,
            // en cartes avec une mosaïque de pochettes.
            let mut page = div().id("pl-grid-page").overflow_y_scroll().flex().flex_col().size_full().pb(px(28.0)).child(head);
            page = page.child(section(&th, "Your playlists"));
            if mine.is_empty() {
                page = page.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_of(12.0)
                        .p(px(18.0))
                        .rounded(px(th.md))
                        .bg(th.surface)
                        .child(icon("playlist", 20.0, th.muted2))
                        .child(div().text_size(px(th.meta())).text_color(th.muted).child("No playlist yet. Create one, or save a search as a smart playlist.")),
                );
            }
            let mut cards = div().flex().flex_wrap().gap_of(12.0);
            for (i, e) in mine.iter().enumerate() {
                cards = cards.child(self.playlist_card(cx, i, e, false));
            }
            page = page.child(cards);
            page = page.child(section(&th, "Smart lists"));
            if generated.is_empty() {
                page = page.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_of(12.0)
                        .p(px(18.0))
                        .rounded(px(th.md))
                        .bg(th.surface)
                        .child(icon("sparkles", 20.0, th.muted2))
                        .child(div().text_size(px(th.meta())).text_color(th.muted).child("A smart playlist is a saved search that fills itself. Create one with “Smart playlist”.")),
                );
            }
            let mut cards = div().flex().flex_wrap().gap_of(12.0);
            for (i, e) in generated.iter().enumerate() {
                cards = cards.child(self.playlist_card(cx, 1000 + i, e, true));
            }
            page = page.child(cards);
            if !artists.is_empty() {
                // Trente cartes d'artistes noyaient la page : dix d'abord, le reste à la demande.
                const FIRST: usize = 10;
                let all = self.pl_all_artists || artists.len() <= FIRST + 2;
                page = page.child(section(&th, "Artists"));
                let mut cards = div().flex().flex_wrap().gap_of(12.0);
                for (i, e) in artists.iter().enumerate().take(if all { usize::MAX } else { FIRST }) {
                    cards = cards.child(self.playlist_card(cx, 2000 + i, e, true));
                }
                page = page.child(cards);
                if artists.len() > FIRST + 2 {
                    let label = if all { "Show fewer artists".to_string() } else { format!("Show all {} artists", artists.len()) };
                    page = page.child(div().mt_of(12.0).flex().child(ghost_btn(&th, "pl-artists-toggle", None, &label, false).on_click(cx.listener(|this, _e, _w, cx| {
                        this.pl_all_artists = !this.pl_all_artists;
                        cx.notify();
                    }))));
                }
            }
            return page.into_any_element();
        }

        // Une playlist ouverte : le détail pleine largeur, avec un retour vers la grille.
        let back = div()
            .id("pl-back")
            .flex()
            .items_center()
            .gap_of(7.0)
            .mb_of(12.0)
            .text_size(px(th.meta()))
            .text_color(th.muted)
            .cursor_pointer()
            .hover(|s| s.text_color(th.text))
            .child(icon("arrow_left", 15.0, th.muted))
            .child("All playlists")
            .on_click(cx.listener(|this, _e, _w, cx| {
                this.pl_open.clear();
                cx.notify();
            }));
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(head)
            .child(back)
            .child(div().flex_1().min_h_0().child(self.pl_detail(cx)))
            .into_any_element()
    }

    /// Une carte de la grille des playlists : mosaïque de pochettes, nom, nombre de morceaux.
    fn playlist_card(&self, cx: &mut Context<Self>, i: usize, e: &Entry, smart: bool) -> gpui::Stateful<gpui::Div> {
        let th = self.th;
        let id = e.id.clone();
        let name = e.name.clone();
        let rows = self.list_rows(&id);
        let covers: Vec<Option<&PathBuf>> = rows.iter().filter_map(|&r| self.items[r].cover.as_ref()).take(4).map(Some).collect();
        let empty = covers.is_empty();
        let side = 34.0;
        let mut mosaic = div().flex().flex_wrap().gap_of(2.0).w(px(side * 2.0 + 2.0)).h(px(side * 2.0 + 2.0)).rounded(px(th.soft)).overflow_hidden().bg(th.surface2);
        for k in 0..4 {
            let c = covers.get(k).copied().flatten();
            // Chaque tuile est arrondie elle-même : GPUI ne rogne pas toujours les
            // images aux coins du conteneur, la mosaïque sortait carrée.
            mosaic = mosaic.child(div().size(px(side)).bg(th.surface2).children(c.map(|p| fit_img(p, th.soft * 0.6))));
        }
        div()
            .id(("pl-card", i))
            .flex()
            .items_center()
            .gap_of(12.0)
            .w(px(300.0))
            .flex_none()
            .p(px(12.0))
            .rounded(px(th.md))
            .bg(th.surface)
            .cursor_pointer()
            .hover(|s| s.bg(th.surface2))
            .on_click(cx.listener(move |this, _e, _w, cx| {
                this.pl_open = id.clone();
                cx.notify();
            }))
            .child(if empty {
                div().size(px(side * 2.0 + 2.0)).flex_none().rounded(px(th.soft)).bg(th.surface2).flex().items_center().justify_center().child(crate::views::logo_sign(&th, side)).into_any_element()
            } else {
                mosaic.into_any_element()
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().text_size(px(th.body())).font_weight(FontWeight::MEDIUM).child(SharedString::from(name)))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_of(6.0)
                            .child(div().truncate().text_size(px(th.meta())).text_color(th.muted).child(if rows.len() == 1 { "1 song".to_string() } else { format!("{} songs", rows.len()) }))
                            .children(smart.then(|| icon("sparkles", 12.0, th.accent))),
                    ),
            )
    }

    /// La page d'une playlist, à la maquette : en-tête en mosaïque, actions, tableau,
    /// et la colonne « Make it your own ».
    fn pl_detail(&self, cx: &mut Context<Self>) -> AnyElement {
        let th = self.th;
        let id = self.pl_open.clone();
        let auto = self.browse.auto.iter().find(|a| a.id == id);
        let pl = self.playlists.iter().find(|p| p.id == id);
        let (name, desc, is_artist, guests) = match (auto, pl) {
            (Some(a), _) => (a.name.clone(), a.desc.clone(), a.artist, a.guests.clone()),
            (None, Some(p)) => (p.name.clone(), String::new(), false, HashSet::new()),
            _ => return div().into_any_element(),
        };
        let smart = pl.is_some_and(|p| p.query.is_some());
        let manual = auto.is_none();
        let editable = manual && !smart;
        let favorites = id == "auto:favorites";
        let mut rows = self.list_rows(&id);
        let total_rows = rows.len();
        // La recherche interne de la page filtre ses propres morceaux : elle ne touche
        // jamais à la recherche globale et ne quitte jamais la playlist.
        let needle = crate::browse::norm(&self.page_query);
        if !needle.is_empty() {
            rows.retain(|&r| {
                let it = &self.items[r];
                [&it.title, &it.artist, &it.album].iter().any(|f| crate::browse::norm(f).contains(&needle))
            });
        }
        let total: u64 = rows.iter().map(|&r| self.items[r].duration_ms).sum();
        let kicker = if is_artist { "ARTIST" } else if auto.is_some() { "SMART PLAYLIST" } else if smart { "SMART PLAYLIST" } else { "YOUR PLAYLIST" };
        let mut meta: Vec<String> = Vec::new();
        if !manual {
            meta.push(if is_artist { "From your library".into() } else { "Made by you".into() });
        } else {
            meta.push("Made by you".into());
        }
        meta.push(count_label(total_rows));
        if total > 0 && rows.len() == total_rows {
            meta.push(mmss(total));
        }
        if !desc.is_empty() {
            meta.push(desc.clone());
        }

        // La mosaïque de quatre pochettes de la maquette.
        let covers: Vec<Option<&PathBuf>> = rows.iter().filter_map(|&r| self.items[r].cover.as_ref()).take(4).map(Some).collect();
        let empty = covers.is_empty();
        let side = 78.0;
        let mosaic = div()
            .flex()
            .flex_wrap()
            .gap_of(3.0)
            .w(px(side * 2.0 + 3.0))
            .flex_none()
            .children((0..4).map(|i| {
                let c = covers.get(i).copied().flatten();
                div().size(px(side)).rounded(px(th.soft * 0.6)).overflow_hidden().bg(th.surface2).child(cover_fill(&th, c, th.soft * 0.6))
            }));

        let (r1, r2) = (rows.clone(), rows.clone());
        let actions = div()
            .flex()
            .items_center()
            .gap_of(10.0)
            .mt_of(16.0)
            .child(primary_btn(&th, "pl-play", Some("play_fill"), "Play all").on_click(cx.listener(move |this, _e, _w, cx| {
                this.play_rows(&r1, None, false);
                cx.notify();
            })))
            .child(ghost_btn(&th, "pl-shuffle", Some("shuffle"), "Shuffle", false).on_click(cx.listener(move |this, _e, _w, cx| {
                this.play_rows(&r2, None, true);
                cx.notify();
            })))
            .child({
                // Le « … » n'avait aucune action : un petit menu, avec les trois
                // gestes qui existent déjà en boîte de dialogue.
                let for_menu = id.clone();
                let smart = pl.is_some_and(|p| p.query.is_some());
                let open = self.pl_menu_open == Some(for_menu.clone());
                let item = |icon_name: &'static str, label: &'static str, act: PlMenu| {
                    div()
                        .id(SharedString::from(format!("pl-menu-{label}")))
                        .flex()
                        .items_center()
                        .gap_of(10.0)
                        .pad_xy(10.0, 8.0)
                        .rounded(px(th.soft))
                        .cursor_pointer()
                        .text_size(px(th.meta()))
                        .text_color(th.text)
                        .hover(|s| s.bg(th.line))
                        .child(icon(icon_name, 14.0, th.muted))
                        .child(SharedString::from(label.to_string()))
                        .on_click(cx.listener(move |this, _e, _w, cx| {
                            this.pl_menu_open = None;
                            let id = this.pl_open.clone();
                            match act.clone() {
                                PlMenu::Rename => this.ask_rename(&id),
                                PlMenu::EditQuery => this.ask_query(&id),
                                PlMenu::Delete => this.ask_delete(&id),
                            }
                            cx.notify();
                        }))
                };
                let mut menu = div()
                    .id("pl-more-menu")
                    .absolute()
                    .top(px(40.0))
                    .right_0()
                    .min_w(px(190.0))
                    .p(px(6.0))
                    .rounded(px(th.md))
                    .bg(th.surface)
                    .border_1()
                    .border_color(th.line)
                    .occlude()
                    .on_mouse_down(MouseButton::Left, cx.listener(|_this, _e: &MouseDownEvent, _w, cx| cx.stop_propagation()));
                // Un menu vide (liste automatique, artiste) n'a rien à montrer : le « … »
                // n'y ouvre pas de boîte de 190 px sans contenu.
                if manual {
                    menu = menu
                        .child(item("edit", "Rename", PlMenu::Rename))
                        .children(smart.then(|| item("search", "Edit the search", PlMenu::EditQuery)))
                        .child(item("trash", "Delete", PlMenu::Delete));
                }
                div()
                    .relative()
                    .child(
                        icon_btn(&th, "pl-more", "more", 17.0, open)
                            .tooltip(hint(&th, "Rename, edit or delete this playlist"))
                            .on_mouse_down(MouseButton::Left, cx.listener(|_this, _e: &MouseDownEvent, _w, cx| cx.stop_propagation()))
                            .on_click(cx.listener(move |this, _e, _w, cx| {
                                if !manual {
                                    return;
                                }
                                this.pl_menu_open = this.pl_menu_open.take().or(Some(for_menu.clone()));
                                cx.notify();
                            })),
                    )
                    .children((open && manual).then_some(menu))
            });

        let info = div()
            .flex()
            .flex_col()
            .flex_1()
            // Un titre de playlist ne descend pas sous ~240 px : avec l'en-tête en
            // `flex_wrap`, il passe sous la mosaïque au lieu de s'écraser en colonne.
            .min_w(px(240.0))
            .child(div().text_size(px(th.label())).font_weight(FontWeight::MEDIUM).text_color(th.muted).child(kicker))
            .child(div().mt_of(4.0).truncate().text_size(px(th.rem(2.6))).font_weight(FontWeight::BOLD).child(SharedString::from(name.clone())))
            .child(div().mt_of(6.0).text_size(px(th.meta())).text_color(th.muted).child(SharedString::from(meta.join(" · "))))
            .children(pl.and_then(|p| p.query.clone()).map(|q| {
                div()
                    .flex()
                    .items_center()
                    .gap_of(6.0)
                    .mt_of(8.0)
                    .pad_xy(9.0, 3.0)
                    .rounded(px(20.0))
                    .bg(th.surface2)
                    .text_size(px(th.rem(0.76)))
                    .text_color(th.accent)
                    .child(icon("search", 13.0, th.accent))
                    .child(SharedString::from(q))
            }))
            .child(actions);

        let head = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_of(22.0)
            .p(px(20.0))
            .mb_of(18.0)
            .rounded(px(th.md))
            .bg(th.highlight)
            .child(if empty {
                div().size(px(side * 2.0 + 2.0)).flex_none().rounded(px(th.soft)).bg(th.surface2).flex().items_center().justify_center().child(crate::views::logo_sign(&th, side)).into_any_element()
            } else {
                mosaic.into_any_element()
            })
            .child(info);

        // La recherche interne et les actions de la colonne de droite.
        let search = self.page_search_box(cx, 320.0, "Find a song in this playlist");
        let tools = div()
            .flex()
            .items_center()
            .gap_of(14.0)
            .mb_of(6.0)
            .child(div().flex_1())
            .child(search);

        let mut side_col = div()
            .flex()
            .flex_col()
            .gap_of(14.0)
            .w(px(272.0))
            .flex_none()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_of(14.0)
                    .p(px(18.0))
                    .rounded(px(th.md))
                    .bg(th.surface)
                    .child(div().text_size(px(th.rem(1.15))).font_weight(FontWeight::SEMIBOLD).child("Make it your own"))
                    .child(div().text_size(px(th.meta())).text_color(th.muted).child("A little organization goes a long way."))
                    .child({
                        // « Add songs » n'a de sens que sur une playlist qu'on remplit à la
                        // main : les listes automatiques et intelligentes se remplissent seules.
                        if editable {
                            let act = div()
                                .id("pl-add-songs")
                                .flex()
                                .items_center()
                                .gap_of(10.0)
                                .cursor_pointer()
                                .hover(|s| s.text_color(th.accent))
                                .on_click(cx.listener(|this, _e, _w, cx| this.open_add_songs(cx)))
                                .child(icon("plus", 15.0, th.accent))
                                .child(div().text_size(px(th.body())).child("Add songs"));
                            act.into_any_element()
                        } else {
                            div()
                                .flex()
                                .items_center()
                                .gap_of(10.0)
                                .text_size(px(th.body()))
                                .text_color(th.muted)
                                .child(icon("sparkles", 15.0, th.muted))
                                .child(div().child(if smart { "Fills itself from its search" } else { "From your library" }))
                                .into_any_element()
                        }
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_of(10.0)
                            .text_size(px(th.body()))
                            .text_color(th.muted)
                            .child(icon("grip", 15.0, th.muted))
                            .child("Custom order")
                            .child(div().flex_1())
                            .child(div().text_size(px(th.rem(0.72))).text_color(th.muted2).child(if editable { "Drag tracks" } else { "—" })),
                    )
                    .child({
                        let (xname, xrows) = (name.clone(), rows.clone());
                        let export = div()
                            .id("pl-export-side")
                            .flex()
                            .items_center()
                            .gap_of(10.0)
                            .text_size(px(th.body()))
                            .text_color(th.muted)
                            .hover(|s| s.text_color(th.accent))
                            .child(icon("share", 15.0, th.muted))
                            .child("Export playlist")
                            .child(div().flex_1())
                            .child(div().text_size(px(th.rem(0.72))).text_color(th.muted2).child("M3U"));
                        if rows.is_empty() { export.opacity(0.4).into_any_element() } else {
                            export.on_click(cx.listener(move |this, _e, _w, cx| this.export_list(xname.clone(), xrows.clone(), cx))).into_any_element()
                        }
                    }),
            );

        if manual {
            let rid = id.clone();
            let did = id.clone();
            side_col = side_col.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_of(10.0)
                    .p(px(18.0))
                    .rounded(px(th.md))
                    .bg(th.surface)
                    .child(div().text_size(px(th.label())).font_weight(FontWeight::MEDIUM).text_color(th.muted2).child("MANAGE"))
                    .child(
                        div()
                            .id("pl-rename")
                            .flex()
                            .items_center()
                            .gap_of(10.0)
                            .text_size(px(th.body()))
                            .text_color(th.muted)
                            .cursor_pointer()
                            .hover(|s| s.text_color(th.accent))
                            .on_click(cx.listener(move |this, _e, _w, cx| {
                                this.ask_rename(&rid);
                                cx.notify();
                            }))
                            .child(icon("sliders", 15.0, th.muted))
                            .child("Rename"),
                    ),
            );
            if smart {
                let qid = id.clone();
                side_col = side_col.child(
                    div()
                        .id("pl-query")
                        .flex()
                        .items_center()
                        .gap_of(10.0)
                        .text_size(px(th.body()))
                        .text_color(th.muted)
                        .cursor_pointer()
                        .hover(|s| s.text_color(th.accent))
                        .on_click(cx.listener(move |this, _e, _w, cx| {
                            this.ask_query(&qid);
                            cx.notify();
                        }))
                        .child(icon("search", 15.0, th.muted))
                        .child("Edit the search"),
                );
            }
            let _ = did;
        }

        side_col = side_col.child(
            div()
                .flex()
                .flex_col()
                .gap_of(6.0)
                .p(px(18.0))
                .rounded(px(th.md))
                .bg(th.highlight)
                .child(icon("folder", 20.0, th.accent))
                .child(div().mt_of(6.0).text_size(px(th.rem(1.05))).font_weight(FontWeight::SEMIBOLD).child("Always yours."))
                .child(div().text_size(px(th.meta())).text_color(th.muted).child("No connection needed. Every song is already on this device.")),
        );

        let list = Rc::new(rows.clone());
        let mut tracks = div().flex().flex_col().gap_of(1.0);
        if rows.is_empty() {
            let msg = if favorites {
                "No favorites yet: tap the heart next to the song playing."
            } else if smart {
                "No song matches this search yet."
            } else if manual {
                "Empty playlist: right-click a song in your library → « Add to a playlist »."
            } else {
                "Nothing here yet."
            };
            tracks = tracks.child(div().p(px(10.0)).text_size(px(th.meta())).text_color(th.muted2).child(msg));
        }
        let has_album = rows.iter().any(|&r| !self.items[r].album.is_empty());
        for (k, &r) in rows.iter().enumerate() {
            let remove = if editable { Some(RowRemove::Playlist(id.clone())) } else if favorites { Some(RowRemove::Favorite) } else { None };
            let mid = if has_album { PlMid::Album } else { PlMid::None };
            tracks = tracks.child(self.pl_row(cx, ("pl-row", k), r, format!("{:02}", k + 1), guests.contains(&r), mid, list.clone(), remove));
        }

        let mid_head = has_album.then_some("ALBUM");
        let main = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(head)
            .child(tools)
            .child(table_head(&th, "TITLE", mid_head, "TIME"))
            .child(div().id("pl-tracks").flex_1().min_h_0().overflow_y_scroll().child(tracks));

        // La file reste sur la page Album : ici, la colonne de droite est « Make it your own ».
        div()
            .flex()
            .gap_of(24.0)
            .size_full()
            .child(main)
            .child(div().id("pl-side").overflow_y_scroll().child(side_col))
            .into_any_element()
    }
}

impl Echo {
    /// Les morceaux de la bibliothèque tels qu'on les voit (titres et artistes corrigés).
    fn shown_tracks(&self) -> Vec<echo_core::library::Track> {
        self.items
            .iter()
            .filter_map(|it| {
                let mut t = self.core.get(&it.id)?.clone();
                t.title = it.title.to_string();
                t.artist = it.artist.to_string();
                Some(t)
            })
            .collect()
    }

    /// Exporte une playlist en M3U (celui de VLC, foobar2000, des baladeurs…).
    pub fn export_list(&mut self, name: String, rows: Vec<usize>, cx: &mut Context<Self>) {
        let tracks = self.shown_tracks();
        let ids: Vec<&str> = rows.iter().map(|&r| self.items[r].id.as_str()).collect();
        let by_id: std::collections::HashMap<&str, &echo_core::library::Track> = tracks.iter().map(|t| (t.id.as_str(), t)).collect();
        let list: Vec<&echo_core::library::Track> = ids.iter().filter_map(|id| by_id.get(id).copied()).collect();
        let text = echo_core::collection::to_m3u(&name, &list);
        let n = list.len();
        let safe: String = name.chars().map(|c| if "\\/:*?\"<>|".contains(c) { ' ' } else { c }).collect::<String>().trim().to_string();
        let file = format!("{}.m3u8", if safe.is_empty() { "Playlist" } else { &safe });
        let rx = cx.prompt_for_new_path(&std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default()), Some(&file));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(mut path))) = rx.await {
                let _ = this.update(cx, |this: &mut Echo, cx| {
                    if path.extension().is_none() {
                        path.set_extension("m3u8");
                    }
                    match echo_core::store::write_atomic(&path, text.as_bytes()) {
                        Ok(()) => this.toast(format!("Playlist exported ({}).", count_label(n))),
                        Err(e) => this.toast(format!("Could not write that file: {e}")),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Importe des fichiers M3U / M3U8 comme nouvelles playlists.
    pub fn import_lists(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: true, prompt: Some("Import playlists".into()) });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                let _ = this.update(cx, |this: &mut Echo, cx| {
                    this.import_paths(paths);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn import_paths(&mut self, paths: Vec<std::path::PathBuf>) {
        let tracks = self.shown_tracks();
        let mut report: Vec<(String, usize, usize)> = Vec::new();
        for path in paths {
            let bytes = match std::fs::read(&path) {
                Ok(b) => b,
                Err(e) => return self.toast(format!("Could not read that file: {e}")),
            };
            if bytes.len() > 8 * 1024 * 1024 {
                return self.toast("That file is too large for a playlist.");
            }
            // Les vieux .m3u sont souvent en Latin-1 : chaque octet devient son caractère.
            let text = String::from_utf8(bytes.clone()).unwrap_or_else(|_| bytes.iter().map(|&b| b as char).collect());
            let base = path.parent().unwrap_or(std::path::Path::new("/"));
            let (name, entries) = echo_core::collection::parse_m3u(&text, base);
            let (ids, missing) = echo_core::collection::match_entries(&entries, &tracks);
            let name = name.unwrap_or_else(|| path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default());
            report.push((name.clone(), ids.len(), missing));
            if ids.is_empty() {
                continue;
            }
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            self.playlists.push(echo_core::store::Playlist { id: format!("pl-{:x}-{}", echo_core::library::stable_hash(path.to_string_lossy().as_bytes()), now), name, tracks: ids, query: None });
        }
        self.playlists = echo_core::store::sanitize_playlists(std::mem::take(&mut self.playlists));
        self.save_playlists();
        let added: Vec<&(String, usize, usize)> = report.iter().filter(|r| r.1 > 0).collect();
        let missing: usize = report.iter().map(|r| r.2).sum();
        if added.is_empty() {
            self.toast("None of these songs is in your library.");
        } else {
            if let Some(last) = self.playlists.last() {
                self.pl_open = last.id.clone();
            }
            let names = added.iter().map(|r| format!("« {} »", r.0)).collect::<Vec<_>>().join(", ");
            let miss = if missing > 0 { format!(" ({} song{} missing)", missing, if missing > 1 { "s" } else { "" }) } else { String::new() };
            self.toast(format!("{}: {}{}.", if added.len() > 1 { "Playlists imported" } else { "Playlist imported" }, names, miss));
        }
    }
}
