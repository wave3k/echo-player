//! La page Playlists : mes playlists, les listes automatiques et celles des artistes.
//! Styles : § 13 et § 20 de styles.css.

use crate::app::Echo;
use crate::browse::{count_label, norm};
use crate::browse_ui::{cover_fill, RowRemove};
use crate::theme::{alpha, mix, Theme};
use crate::ui::*;
use gpui::{div, linear_color_stop, linear_gradient, prelude::*, px, AnyElement, BoxShadow, Context, Div, FontWeight, SharedString, Stateful};
use std::collections::HashSet;
use std::rc::Rc;

/// Une entrée de la colonne de gauche.
struct Entry {
    id: String,
    icon: &'static str,
    name: String,
    count: usize,
}

fn group_title(th: &Theme, text: &'static str, first: bool) -> Div {
    div().mar4(10.0, if first { 2.0 } else { 14.0 }, 10.0, 6.0).text_size(px(th.rem(0.7))).text_color(th.muted2).child(text)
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
            .bg(linear_gradient(140.0, linear_color_stop(mix(th.accent, th.panel, 0.3), 0.0), linear_color_stop(mix(th.accent2, th.panel, 0.3), 1.0)))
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

    pub fn playlists_view(&mut self, cx: &mut Context<Self>, in_sheet: bool) -> AnyElement {
        let th = self.th;
        let (mine, generated, artists) = self.entries();
        let all_ids: Vec<&str> = mine.iter().chain(generated.iter()).chain(artists.iter()).map(|e| e.id.as_str()).collect();
        if !all_ids.contains(&self.pl_open.as_str()) {
            self.pl_open = mine.first().or(generated.first()).map(|e| e.id.clone()).unwrap_or_default();
        }

        let head = div()
            .flex()
            .items_center()
            .when(in_sheet, |d| d.justify_end())
            .when(!in_sheet, |d| d.justify_between())
            .gap_of(16.0)
            .mb_of(10.0)
            .children((!in_sheet).then(|| view_title(&th, "Playlists")))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_of(10.0)
                    .child(ghost_btn(&th, "import-pl", Some("download"), "Importer", false).on_click(cx.listener(|this, _e, _w, cx| this.import_lists(cx))))
                    .child(primary_btn(&th, "new-pl", Some("plus"), "Nouvelle playlist").on_click(cx.listener(|this, _e, _w, cx| {
                        this.ask_new_playlist(Vec::new());
                        cx.notify();
                    }))),
            );

        let mut list = div().id("pl-list").overflow_y_scroll().flex().flex_col().gap_of(3.0).w(px(230.0)).flex_none().h_full();
        list = list.child(group_title(&th, "MES PLAYLISTS", true));
        if mine.is_empty() {
            list = list.child(div().p(px(10.0)).text_size(px(th.rem(0.78))).text_color(th.muted2).child("Aucune playlist pour l'instant."));
        }
        for (i, e) in mine.iter().enumerate() {
            list = list.child(self.pl_item(cx, i, e));
        }
        list = list.child(group_title(&th, "AUTOMATIQUES", false));
        for (i, e) in generated.iter().enumerate() {
            list = list.child(self.pl_item(cx, 1000 + i, e));
        }
        if !artists.is_empty() {
            list = list.child(group_title(&th, "ARTISTES", false));
            for (i, e) in artists.iter().enumerate() {
                list = list.child(self.pl_item(cx, 2000 + i, e));
            }
        }

        let detail = self.pl_detail(cx);
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(head)
            .child(div().flex().gap_of(18.0).flex_1().min_h_0().pb(px(18.0)).child(list).child(div().flex_1().min_w_0().h_full().child(detail)))
            .into_any_element()
    }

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
        let rows = self.list_rows(&id);
        let total: u64 = rows.iter().map(|&r| self.items[r].duration_ms).sum();
        let kicker = if is_artist { "ARTISTE" } else if auto.is_some() { "PLAYLIST AUTOMATIQUE" } else if smart { "PLAYLIST INTELLIGENTE" } else { "PLAYLIST" };
        let mut meta = count_label(rows.len());
        if total > 0 {
            meta.push_str(&format!(" · {}", mmss(total)));
        }
        if !desc.is_empty() {
            meta.push_str(&format!(" · {desc}"));
        }
        let cover_row = rows.iter().copied().find(|&r| self.items[r].cover.is_some()).or_else(|| rows.first().copied());
        let cover = div().size(px(132.0)).flex_none().rounded(px(th.md)).overflow_hidden().bg(th.panel2).shadow(vec![BoxShadow { color: gpui::hsla(0.0, 0.0, 0.0, 0.45), offset: gpui::point(px(0.0), px(12.0)), blur_radius: px(34.0), spread_radius: px(0.0) }]).child(cover_fill(&th, cover_row.and_then(|r| self.items[r].cover.as_ref()), th.md));

        let (r1, r2) = (rows.clone(), rows.clone());
        let mut actions = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_of(12.0)
            .mt_of(18.0)
            .child(
                div()
                    .id("pl-play")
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
            .child(ghost_btn(&th, "pl-shuffle", Some("shuffle"), "Aléatoire", false).on_click(cx.listener(move |this, _e, _w, cx| {
                this.play_rows(&r2, None, true);
                cx.notify();
            })));
        if manual {
            let rid = id.clone();
            actions = actions.child(ghost_btn(&th, "pl-rename", Some("sliders"), "Renommer", false).on_click(cx.listener(move |this, _e, _w, cx| {
                this.ask_rename(&rid);
                cx.notify();
            })));
        }
        if smart {
            let qid = id.clone();
            actions = actions.child(ghost_btn(&th, "pl-query", Some("search"), "Modifier la recherche", false).on_click(cx.listener(move |this, _e, _w, cx| {
                this.ask_query(&qid);
                cx.notify();
            })));
        }
        let export = ghost_btn(&th, "pl-export", Some("share"), "Exporter", false);
        let (xname, xrows) = (name.clone(), rows.clone());
        actions = actions.child(if rows.is_empty() {
            export.opacity(0.4).into_any_element()
        } else {
            export.on_click(cx.listener(move |this, _e, _w, cx| this.export_list(xname.clone(), xrows.clone(), cx))).into_any_element()
        });
        if manual {
            let did = id.clone();
            actions = actions.child(ghost_btn(&th, "pl-delete", Some("close"), "Supprimer", false).text_color(th.danger).border_color(alpha(th.danger, 0.35)).on_click(cx.listener(move |this, _e, _w, cx| {
                this.ask_delete(&did);
                cx.notify();
            })));
        }

        let mut info = div().flex_1().min_w_0().child(div().text_size(px(th.rem(0.72))).text_color(th.muted2).child(kicker)).child(div().mar4(0.0, 4.0, 0.0, 2.0).truncate().text_size(px(th.rem(1.6))).font_weight(FontWeight::SEMIBOLD).child(SharedString::from(name))).child(div().mt_of(6.0).text_size(px(th.rem(0.88))).text_color(th.muted).child(SharedString::from(meta)));
        if let Some(q) = pl.and_then(|p| p.query.clone()) {
            info = info.child(
                div()
                    .flex()
                    .items_center()
                    .gap_of(6.0)
                    .mt_of(6.0)
                    .pad_xy(9.0, 3.0)
                    .rounded(px(20.0))
                    .bg(th.panel2)
                    .border_1()
                    .border_color(th.line)
                    .text_color(th.muted)
                    .child(icon("search", 13.0, th.muted))
                    .child(div().truncate().text_size(px(th.rem(0.76))).text_color(th.accent).child(SharedString::from(q))),
            );
        }
        let head = div().flex().items_center().gap_of(20.0).pad4(0.0, 4.0, 0.0, 18.0).child(cover).child(info.child(actions));

        let list = Rc::new(rows.clone());
        let mut tracks = div().flex().flex_col().gap_of(2.0);
        if rows.is_empty() {
            let msg = if favorites {
                "Aucun favori pour l'instant : touche le cœur à côté du morceau en cours."
            } else if smart {
                "Aucun morceau ne répond à cette recherche pour l'instant."
            } else if manual {
                "Playlist vide : clic droit sur un morceau de la bibliothèque → « Ajouter à une playlist »."
            } else {
                "Rien ici pour l'instant."
            };
            tracks = tracks.child(div().p(px(10.0)).text_size(px(th.rem(0.78))).text_color(th.muted2).child(msg));
        }
        for (k, &r) in rows.iter().enumerate() {
            let remove = if editable { Some(RowRemove::Playlist(id.clone())) } else if favorites { Some(RowRemove::Favorite) } else { None };
            tracks = tracks.child(self.pl_row(cx, ("pl-row", k), r, (k + 1).to_string(), guests.contains(&r), false, list.clone(), remove));
        }
        div().id("pl-detail").overflow_y_scroll().flex().flex_col().size_full().child(head).child(tracks).into_any_element()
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
                        Ok(()) => this.toast(format!("Playlist exportée ({}).", count_label(n))),
                        Err(e) => this.toast(format!("Impossible d'écrire ce fichier : {e}")),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Importe des fichiers M3U / M3U8 comme nouvelles playlists.
    pub fn import_lists(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: true, prompt: Some("Importer des playlists".into()) });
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
                Err(e) => return self.toast(format!("Fichier illisible : {e}")),
            };
            if bytes.len() > 8 * 1024 * 1024 {
                return self.toast("Ce fichier est trop gros pour une playlist.");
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
            self.toast("Aucun de ces morceaux n'est dans ta bibliothèque.");
        } else {
            if let Some(last) = self.playlists.last() {
                self.pl_open = last.id.clone();
            }
            let names = added.iter().map(|r| format!("« {} »", r.0)).collect::<Vec<_>>().join(", ");
            let miss = if missing > 0 { format!(" ({} morceau{} introuvable{})", missing, if missing > 1 { "x" } else { "" }, if missing > 1 { "s" } else { "" }) } else { String::new() };
            self.toast(format!("{} : {}{}.", if added.len() > 1 { "Playlists importées" } else { "Playlist importée" }, names, miss));
        }
    }
}
