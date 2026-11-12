//! Les photos des artistes : celles déjà sur le disque, la recherche automatique (si le réglage
//! est actif) et la fenêtre « Changer la photo ». Porté de `pumpPhotos` et `openPhotoPicker` (app.js).

use crate::app::{Echo, View};
use crate::overlay::Overlay;
use crate::theme::alpha;
use crate::ui::*;
use echo_core::covers_online::{self, ArtistChoice};
use gpui::{div, img, point, prelude::*, px, AnyElement, BoxShadow, Context, FontWeight, MouseButton, MouseDownEvent, ObjectFit, SharedString, StyledImage};
use std::path::PathBuf;

pub struct PhotoState {
    pub key: String,
    pub name: String,
    pub seq: u64,
    pub choices: Option<Result<Vec<ArtistChoice>, String>>,
    pub busy: Option<usize>,
}

fn runtime() -> Result<tokio::runtime::Runtime, String> {
    tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())
}

/// 12 345 → « 12 345 » (espace insécable fine).
fn spaced(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('\u{202f}');
        }
        out.push(c);
    }
    out
}

impl Echo {
    fn photos_dir(&self) -> PathBuf {
        covers_online::artists_dir(&self.dirs.my_covers())
    }

    /// Les photos déjà là (trouvées avant, ou choisies à la main), cette version d'abord puis celles d'Écho.
    pub fn load_photos(&mut self) {
        let mine = self.photos_dir();
        let real = self.dirs.covers().join("artists");
        self.photos.clear();
        for a in &self.browse.artists {
            if let Some(p) = covers_online::artist_photo_on_disk(&mine, &a.name).or_else(|| covers_online::artist_photo_on_disk(&real, &a.name)) {
                self.photos.insert(a.key.clone(), p);
            }
        }
    }

    /// Une photo à la fois, pour les artistes qu'on regarde, sans presser Deezer.
    pub fn pump_photos(&mut self, cx: &mut Context<Self>) {
        if self.photo_busy || !self.settings.artist_photos || self.view != View::Library || self.tab != crate::app::Tab::Artists {
            return;
        }
        let order = self.sorted_artists();
        let Some(&ai) = order.iter().take(80).find(|&&i| !self.photos.contains_key(&self.browse.artists[i].key) && !self.photo_tried.contains(&self.browse.artists[i].key)) else { return };
        let a = &self.browse.artists[ai];
        let (key, name) = (a.key.clone(), a.name.clone());
        let titles: Vec<String> = a.main.iter().take(50).map(|&r| self.items[r].title.to_string()).collect();
        self.photo_tried.insert(key.clone());
        self.photo_busy = true;
        let dir = self.photos_dir();
        cx.spawn(async move |this, cx| {
            let work = cx.background_executor().spawn(async move { runtime().and_then(|rt| rt.block_on(covers_online::artist_photo(&dir, &name, &titles))) });
            let found = work.await.ok().flatten();
            let _ = this.update(cx, |this: &mut Echo, cx| {
                this.photo_busy = false;
                if let Some(p) = found {
                    this.photos.insert(key, p);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn open_photo(&mut self, ai: usize, cx: &mut Context<Self>) {
        let a = &self.browse.artists[ai];
        self.overlay = Some(Overlay::Photo(PhotoState { key: a.key.clone(), name: a.name.clone(), seq: 1, choices: None, busy: None }));
        let (name, covers) = (a.name.clone(), self.dirs.my_covers());
        cx.spawn(async move |this, cx| {
            let work = cx.background_executor().spawn(async move { runtime().and_then(|rt| rt.block_on(covers_online::artist_choices_with_thumbs(&covers, &name))) });
            let res = work.await.map_err(|_| "Pas de connexion à Deezer. Choisis une image du disque.".to_string());
            let _ = this.update(cx, |this: &mut Echo, cx| {
                if let Some(Overlay::Photo(p)) = &mut this.overlay {
                    p.choices = Some(res);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn set_photo(&mut self, url: Option<String>, file: Option<PathBuf>, cx: &mut Context<Self>) {
        let Some(Overlay::Photo(p)) = &mut self.overlay else { return };
        let (key, name) = (p.key.clone(), p.name.clone());
        let dir = self.photos_dir();
        cx.spawn(async move |this, cx| {
            let work = cx.background_executor().spawn(async move { runtime().and_then(|rt| rt.block_on(covers_online::set_artist_photo(&dir, &name, url.as_deref(), file.as_deref()))) });
            let res = work.await;
            let _ = this.update(cx, |this: &mut Echo, cx| {
                match res {
                    Ok(path) => {
                        this.photos.insert(key, path);
                        this.overlay = None;
                        this.toast("Photo mise à jour.");
                    }
                    Err(e) => {
                        if let Some(Overlay::Photo(p)) = &mut this.overlay {
                            p.busy = None;
                        }
                        this.toast(e);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn pick_photo_file(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Choisir une photo".into()) });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                if let Some(path) = paths.into_iter().next() {
                    let _ = this.update(cx, |this: &mut Echo, cx| this.set_photo(None, Some(path), cx));
                }
            }
        })
        .detach();
    }

    pub fn photo_layer(&self, cx: &mut Context<Self>, p: &PhotoState, vw: f32, vh: f32) -> AnyElement {
        let th = self.th;
        let wait = |text: String| div().flex().items_center().justify_center().min_h(px(150.0)).pad_xy(12.0, 0.0).text_center().text_size(px(th.rem(0.88))).text_color(th.muted).child(SharedString::from(text));
        let grid: AnyElement = match &p.choices {
            None => wait("Recherche des photos…".into()).into_any_element(),
            Some(Err(e)) => wait(e.clone()).into_any_element(),
            Some(Ok(list)) if list.is_empty() => wait("Aucune photo trouvée sur Deezer. Choisis une image du disque.".into()).into_any_element(),
            Some(Ok(list)) => {
                let mut g = div().flex().flex_wrap().content_start().gap_of(12.0).min_h(px(150.0)).p(px(2.0));
                for (i, c) in list.iter().enumerate() {
                    let hover = th.hover;
                    let url = c.full.clone();
                    let face: AnyElement = match &c.thumb {
                        Some(t) => img(PathBuf::from(t)).size_full().object_fit(ObjectFit::Cover).rounded_full().into_any_element(),
                        None => div().size_full().bg(th.cover_bg).into_any_element(),
                    };
                    g = g.child(
                        div()
                            .id(("photo-choice", i))
                            .flex()
                            .flex_col()
                            .gap_of(7.0)
                            .w(px(132.0))
                            .p(px(6.0))
                            .rounded(px(th.md))
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover))
                            .child(div().size(px(120.0)).rounded_full().overflow_hidden().bg(th.cover_bg).child(face))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_of(2.0)
                                    .w(px(120.0))
                                    .overflow_hidden()
                                    .text_size(px(th.rem(0.8)))
                                    .child(div().w(px(120.0)).truncate().font_weight(FontWeight::SEMIBOLD).text_color(th.accent).child(SharedString::from(c.name.clone())))
                                    .child(div().w(px(120.0)).truncate().text_color(th.muted).child(format!("{} fans", spaced(c.fans)))),
                            )
                            .on_click(cx.listener(move |this, _e, _w, cx| {
                                if let Some(Overlay::Photo(p)) = &mut this.overlay {
                                    p.busy = Some(i);
                                }
                                this.set_photo(Some(url.clone()), None, cx);
                                cx.notify();
                            })),
                    );
                }
                div().id("photo-grid").overflow_y_scroll().max_h(px(vh - 240.0)).child(g).into_any_element()
            }
        };
        let boxed = div()
            .flex()
            .flex_col()
            .w(px(640.0f32.min(vw - 48.0)))
            .max_h(px(vh - 48.0))
            .pad4(20.0, 18.0, 20.0, 16.0)
            .rounded(px(th.lg))
            .bg(th.panel)
            .border_1()
            .border_color(th.line2)
            .shadow(vec![BoxShadow { color: gpui::hsla(0.0, 0.0, 0.0, 0.4), offset: point(px(0.0), px(14.0)), blur_radius: px(34.0), spread_radius: px(0.0) }])
            .on_mouse_down(MouseButton::Left, |_e: &MouseDownEvent, _w, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .mb_of(12.0)
                    .child(
                        div()
                            .min_w_0()
                            .child(div().text_size(px(th.rem(1.1))).font_weight(FontWeight::SEMIBOLD).child("Changer la photo"))
                            .child(div().mt_of(3.0).text_size(px(th.rem(0.84))).text_color(th.muted).child(SharedString::from(p.name.clone()))),
                    )
                    .child(icon_btn(&th, "photo-close", "close", 16.0, false).on_click(cx.listener(|this, _e, _w, cx| {
                        this.overlay = None;
                        cx.notify();
                    }))),
            )
            .child(div().flex().mb_of(14.0).child(ghost_btn(&th, "photo-file", Some("folder"), "Image du disque…", true).on_click(cx.listener(|this, _e, _w, cx| this.pick_photo_file(cx)))))
            .child(grid)
            .child(div().mt_of(12.0).text_size(px(th.rem(0.78))).text_color(th.muted2).child("Source : Deezer. Seul le nom de l'artiste est envoyé."));
        div()
            .id("photo-scrim")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .p(px(24.0))
            .bg(alpha(th.bg, 0.72))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _e: &MouseDownEvent, _w, cx| {
                this.overlay = None;
                cx.notify();
            }))
            .child(boxed)
            .into_any_element()
    }
}
