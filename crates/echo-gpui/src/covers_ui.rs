//! La fenêtre « Pochette en ligne » : les sorties trouvées chez MusicBrainz / Cover Art
//! Archive et Deezer, et le choix de celle qui convient. Porté de `openCoverPicker` (app.js).

use crate::app::Echo;
use crate::edit::EditState;
use crate::overlay::Overlay;
use crate::theme::alpha;
use crate::ui::*;
use echo_core::covers_online::{self, Candidate, Prefer, Scope, Want};
use gpui::{div, img, point, prelude::*, px, AnyElement, BoxShadow, Context, FontWeight, MouseButton, MouseDownEvent, ObjectFit, SharedString, StyledImage};

pub struct CoverState {
    pub row: usize,
    pub id: String,
    pub prefer: Prefer,
    /// Numéro de la recherche en cours : une réponse d'une recherche plus ancienne est ignorée.
    pub seq: u64,
    /// `None` : en cours. Sinon les pochettes trouvées, ou la raison de l'échec.
    pub choices: Option<Result<Vec<Candidate>, String>>,
    /// La pochette qu'on télécharge.
    pub busy: Option<usize>,
    /// Ouverte depuis « Modifier le morceau » : on y retourne.
    pub back: Option<Box<EditState>>,
}

fn kind_label(kind: &str) -> &'static str {
    match kind {
        "album" => "Album",
        "ep" => "EP",
        "single" => "Single",
        _ => "Release",
    }
}

fn runtime() -> Result<tokio::runtime::Runtime, String> {
    tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())
}

impl Echo {
    pub fn open_cover(&mut self, row: usize, back: Option<EditState>, cx: &mut Context<Self>) {
        let Some(it) = self.items.get(row) else { return };
        let prefer = covers_online::resolve(&self.settings.covers_prefer, &it.album, &it.title);
        covers_online::prune_candidates(&self.dirs.my_covers());
        self.overlay = Some(Overlay::Cover(CoverState { row, id: it.id.clone(), prefer, seq: 0, choices: None, busy: None, back: back.map(Box::new) }));
        self.search_covers(cx);
    }

    fn search_covers(&mut self, cx: &mut Context<Self>) {
        let Some(Overlay::Cover(c)) = &mut self.overlay else { return };
        c.seq += 1;
        c.choices = None;
        c.busy = None;
        let (seq, prefer) = (c.seq, c.prefer);
        // L'id est stable : le rang, non (un scan peut trier la bibliothèque).
        let Some(row) = self.index_of.get(&c.id).copied() else { return };
        let it = &self.items[row];
        let video = self.core.get(&it.id).is_some_and(|t| t.video);
        let want = Want { artist: it.artist.to_string(), title: it.title.to_string(), album: covers_online::clean_album(&it.album, &it.title), duration_ms: it.duration_ms, video, prefer, scope: Scope::Full };
        if want.title.trim().is_empty() {
            if let Some(Overlay::Cover(c)) = &mut self.overlay {
                c.choices = Some(Err("This song has no title to search for.".into()));
            }
            return;
        }
        // Essai de mise en page : de fausses sorties, sans rien demander à Internet.
        if std::env::var("ECHO_COVER_FAKE").is_ok() {
            let fake: Vec<Candidate> = (0..5)
                .filter_map(|i| {
                    let kind = ["album", "single", "ep", "album", "other"][i];
                    serde_json::from_value(serde_json::json!({
                        "source": "deezer", "kind": kind, "title": format!("Release title {}", i + 1),
                        "artist": "Artist", "year": format!("{}", 2015 + i), "full": "", "small": "", "thumb": null
                    }))
                    .ok()
                })
                .collect();
            if let Some(Overlay::Cover(c)) = &mut self.overlay {
                c.choices = Some(Ok(fake));
            }
            return;
        }
        let covers = self.dirs.my_covers();
        cx.spawn(async move |this, cx| {
            let work = cx.background_executor().spawn(async move { runtime().and_then(|rt| rt.block_on(covers_online::candidates(&covers, &want))) });
            let res = work.await.map_err(|_| "Could not search: check your connection.".to_string());
            let _ = this.update(cx, |this: &mut Echo, cx| {
                if let Some(Overlay::Cover(c)) = &mut this.overlay {
                    if c.seq == seq {
                        c.choices = Some(res);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Ferme la fenêtre ; si elle venait de l'éditeur, on y retourne.
    pub fn close_cover(&mut self) {
        if let Some(Overlay::Cover(c)) = self.overlay.take() {
            if let Some(e) = c.back {
                self.overlay = Some(Overlay::Edit(*e));
            }
        }
    }

    fn choose_cover(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(Overlay::Cover(c)) = &mut self.overlay else { return };
        if c.busy.is_some() {
            return;
        }
        let Some(Ok(list)) = &c.choices else { return };
        let Some(url) = list.get(i).map(|x| x.full.clone()) else { return };
        c.busy = Some(i);
        let (id, seq) = (c.id.clone(), c.seq);
        let covers = self.dirs.my_covers();
        cx.spawn(async move |this, cx| {
            let work = cx.background_executor().spawn(async move { runtime().and_then(|rt| rt.block_on(covers_online::download(&covers, &url))) });
            let res = work.await;
            let _ = this.update(cx, |this: &mut Echo, cx| {
                let still = matches!(&this.overlay, Some(Overlay::Cover(c)) if c.seq == seq);
                match res {
                    Ok(name) => {
                        let o = this.overrides.entry(id.clone()).or_default();
                        o.cover = Some(name);
                        o.cover_online = None;
                        o.no_online = false;
                        echo_core::store::save_overrides(&this.dirs.config, &this.overrides);
                        this.refresh_item(&id);
                        if still {
                            if let Some(Overlay::Cover(c)) = &mut this.overlay {
                                // L'éditeur retrouve la pochette choisie, sans image du disque en attente.
                                if let Some(e) = &mut c.back {
                                    e.picked = None;
                                    e.clear_cover = false;
                                }
                            }
                            this.close_cover();
                        }
                        this.toast("Artwork updated.");
                    }
                    Err(e) => {
                        if let Some(Overlay::Cover(c)) = &mut this.overlay {
                            c.busy = None;
                        }
                        this.toast(e);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn cover_layer(&self, cx: &mut Context<Self>, c: &CoverState, vw: f32, vh: f32) -> AnyElement {
        let th = self.th;
        // Le rang a pu bouger : on retrouve le morceau par son id.
        let it = self.index_of.get(&c.id).and_then(|&r| self.items.get(r));
        let query = it.map(|i| format!("{} — {}", if i.artist.is_empty() { "Unknown artist" } else { &i.artist }, i.title)).unwrap_or_default();

        let prefer = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_of(10.0)
            .mb_of(14.0)
            .child(
                seg_frame(&th)
                    .child(seg_item(&th, "cover-album", "Album", c.prefer == Prefer::Album).on_click(cx.listener(|this, _e, _w, cx| {
                        this.set_cover_prefer(Prefer::Album, cx);
                    })))
                    .child(seg_item(&th, "cover-single", "Single", c.prefer == Prefer::Single).on_click(cx.listener(|this, _e, _w, cx| {
                        this.set_cover_prefer(Prefer::Single, cx);
                    }))),
            )
            .child(ghost_btn(&th, "cover-file", Some("folder"), "Image from disk…", true).on_click(cx.listener(|this, _e, _w, cx| {
                // L'éditeur s'ouvre (ou se retrouve) et propose de choisir une image du disque.
                if let Some(Overlay::Cover(c)) = this.overlay.take() {
                    this.overlay = Some(Overlay::Edit(match c.back {
                        Some(e) => *e,
                        None => {
                            this.open_editor(this.index_of.get(&c.id).copied().unwrap_or(c.row));
                            match this.overlay.take() {
                                Some(Overlay::Edit(e)) => e,
                                _ => return,
                            }
                        }
                    }));
                    this.pick_edit_cover(cx);
                }
                cx.notify();
            })));

        let wait = |text: String| div().flex().items_center().justify_center().min_h(px(150.0)).pad_xy(12.0, 0.0).text_center().text_size(px(th.rem(0.88))).text_color(th.muted).child(SharedString::from(text));
        let grid: AnyElement = match &c.choices {
            None => wait("Searching for artwork…".into()).into_any_element(),
            Some(Err(e)) => wait(e.clone()).into_any_element(),
            Some(Ok(list)) if list.is_empty() => wait("No artwork found for this song. Check the artist and title (right-click → Edit song).".into()).into_any_element(),
            Some(Ok(list)) => {
                let mut g = div().flex().flex_wrap().content_start().gap_of(12.0).min_h(px(150.0)).p(px(2.0));
                for (i, cand) in list.iter().enumerate() {
                    let label = format!("{}{}", kind_label(&cand.kind), if cand.year.is_empty() { String::new() } else { format!(" · {}", cand.year) });
                    let hover = th.hover;
                    let busy = c.busy == Some(i);
                    let face: AnyElement = match &cand.thumb {
                        Some(p) => img(std::path::PathBuf::from(p)).size_full().object_fit(ObjectFit::Cover).rounded(px(th.soft)).into_any_element(),
                        None => div().size_full().bg(th.cover_bg).into_any_element(),
                    };
                    let cell = div()
                        .id(("cover-choice", i))
                        .flex()
                        .flex_col()
                        .gap_of(7.0)
                        .w(px(132.0))
                        .p(px(6.0))
                        .rounded(px(th.md))
                        .cursor_pointer()
                        .text_color(th.text)
                        .hover(move |s| s.bg(hover))
                        .child(
                            div()
                                .size(px(120.0))
                                .rounded(px(th.soft))
                                .overflow_hidden()
                                .bg(th.cover_bg)
                                .when(busy, |d| d.border_2().border_color(th.accent))
                                .child(face),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_of(2.0)
                                .w(px(120.0))
                                .overflow_hidden()
                                .text_size(px(th.rem(0.8)))
                                .child(div().w(px(120.0)).truncate().font_weight(FontWeight::SEMIBOLD).text_color(th.accent).child(SharedString::from(label)))
                                .child(div().w(px(120.0)).truncate().text_color(th.muted).child(SharedString::from(cand.title.clone()))),
                        )
                        .on_click(cx.listener(move |this, _e, _w, cx| {
                            this.choose_cover(i, cx);
                            cx.notify();
                        }));
                    g = g.child(if c.busy.is_some() && !busy { cell.opacity(0.55) } else { cell });
                }
                div().id("cover-grid").overflow_y_scroll().max_h(px(vh - 260.0)).child(g).into_any_element()
            }
        };

        let boxed = div()
            .occlude()
            .flex()
            .flex_col()
            .w(px(640.0f32.min(vw - 48.0)))
            .max_h(px(vh - 48.0))
            .pad4(20.0, 18.0, 20.0, 16.0)
            .rounded(px(th.lg))
            .bg(th.surface)
            .border_1()
            .border_color(th.line2)
            .shadow(vec![BoxShadow { color: gpui::hsla(0.0, 0.0, 0.0, 0.4), offset: point(px(0.0), px(14.0)), blur_radius: px(34.0), spread_radius: px(0.0) }])
            .on_mouse_down(MouseButton::Left, |_e: &MouseDownEvent, _w, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap_of(12.0)
                    .mb_of(12.0)
                    .child(
                        div()
                            .min_w_0()
                            .child(div().text_size(px(th.rem(1.1))).font_weight(FontWeight::SEMIBOLD).child("Artwork online"))
                            .child(div().mt_of(3.0).text_size(px(th.rem(0.84))).text_color(th.muted).child(SharedString::from(query))),
                    )
                    .child(icon_btn(&th, "cover-close", "close", 16.0, false).on_click(cx.listener(|this, _e, _w, cx| {
                        this.close_cover();
                        cx.notify();
                    }))),
            )
            .child(prefer)
            .child(grid)
            .child(div().mt_of(12.0).text_size(px(th.rem(0.78))).text_color(th.muted2).child("Sources: MusicBrainz and Cover Art Archive (open databases), Deezer. Only artist, title and album are sent."));

        div()
            .id("cover-scrim")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .p(px(24.0))
            .bg(alpha(th.bg, 0.72))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _e: &MouseDownEvent, _w, cx| {
                this.close_cover();
                cx.notify();
            }))
            .child(boxed)
            .into_any_element()
    }

    fn set_cover_prefer(&mut self, p: Prefer, cx: &mut Context<Self>) {
        if let Some(Overlay::Cover(c)) = &mut self.overlay {
            if c.prefer == p {
                return;
            }
            c.prefer = p;
        }
        self.search_covers(cx);
        cx.notify();
    }
}
