//! La fenêtre « Modifier le morceau » : titre, artiste, album et pochette. Seul l'affichage
//! change, le fichier audio reste intact. Styles : § 11 de styles.css.

use crate::app::Echo;
use crate::field::{self, Edit, Field};
use crate::overlay::Overlay;
use crate::theme::alpha;
use crate::ui::*;
use gpui::{div, point, prelude::*, px, AnyElement, BoxShadow, Context, FontWeight, KeyDownEvent, MouseButton, MouseDownEvent, SharedString};
use std::path::PathBuf;

pub struct EditState {
    pub row: usize,
    pub id: String,
    /// Titre, artiste, album.
    pub fields: [Field; 3],
    pub focus: usize,
    /// Image choisie sur le disque, pas encore enregistrée.
    pub picked: Option<PathBuf>,
    /// « Rétablir l'original » : la pochette corrigée est retirée.
    pub clear_cover: bool,
}

impl Echo {
    pub fn open_editor(&mut self, row: usize) {
        let it = &self.items[row];
        self.overlay = Some(Overlay::Edit(EditState {
            row,
            id: it.id.clone(),
            fields: [Field::new(&it.title), Field::new(&it.artist), Field::new(&it.album)],
            focus: 0,
            picked: None,
            clear_cover: false,
        }));
    }

    /// Une touche dans la fenêtre : Tab change de champ, Entrée enregistre, Échap ferme.
    pub fn edit_key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let paste = ev.keystroke.modifiers.control && ev.keystroke.key == "v";
        let clip = if paste { cx.read_from_clipboard().and_then(|c| c.text()) } else { None };
        let Some(Overlay::Edit(e)) = &mut self.overlay else { return };
        match ev.keystroke.key.as_str() {
            "tab" => {
                e.focus = if ev.keystroke.modifiers.shift { (e.focus + 2) % 3 } else { (e.focus + 1) % 3 };
            }
            _ => {
                if let Some(t) = clip {
                    e.fields[e.focus].insert(t.lines().next().unwrap_or(""));
                }
                match e.fields[e.focus].key(ev) {
                    Edit::Escape => self.overlay = None,
                    Edit::Enter => self.save_edit(),
                    _ => {}
                }
            }
        }
        cx.notify();
    }

    /// Choisit une image de pochette sur le disque.
    pub fn pick_edit_cover(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Choose cover art".into()) });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                if let Some(path) = paths.into_iter().next() {
                    let _ = this.update(cx, |this: &mut Echo, cx| {
                        if let Some(Overlay::Edit(e)) = &mut this.overlay {
                            e.picked = Some(path);
                            e.clear_cover = false;
                        }
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    fn reset_edit(&mut self) {
        let Some(Overlay::Edit(e)) = &mut self.overlay else { return };
        if let Some(t) = self.core.get(&e.id) {
            e.fields = [Field::new(&t.title), Field::new(&t.artist), Field::new(&t.album)];
        }
        e.picked = None;
        e.clear_cover = true;
    }

    /// Enregistre les corrections (`overrides.json`) et met l'affichage à jour.
    pub fn save_edit(&mut self) {
        let Some(Overlay::Edit(e)) = self.overlay.take() else { return };
        let title = e.fields[0].text.trim().to_string();
        if title.is_empty() {
            self.overlay = Some(Overlay::Edit(e));
            self.toast("The title cannot be empty.");
            return;
        }
        let (artist, album) = (e.fields[1].text.trim().to_string(), e.fields[2].text.trim().to_string());
        let Some(orig) = self.core.get(&e.id).cloned() else { return };
        let o = self.overrides.entry(e.id.clone()).or_default();
        let diff = |new: &str, old: &str| (new != old).then(|| new.to_string());
        o.title = diff(&title, &orig.title);
        o.artist = diff(&artist, &orig.artist);
        o.album = diff(&album, &orig.album);
        if e.clear_cover {
            o.cover = None;
            o.cover_online = None;
        }
        if let Some(path) = &e.picked {
            match self.import_cover(path) {
                Some(name) => {
                    let o = self.overrides.entry(e.id.clone()).or_default();
                    o.cover = Some(name);
                    o.cover_online = None;
                }
                None => self.toast("Could not read that image."),
            }
        }
        if self.overrides.get(&e.id).is_some_and(|o| o.is_empty()) {
            self.overrides.remove(&e.id);
        }
        echo_core::store::save_overrides(&self.dirs.config, &self.overrides);
        self.refresh_item(&e.id);
        self.toast("Song updated.");
    }

    /// Range une image choisie dans le dossier de pochettes de cette version (réduite).
    fn import_cover(&self, path: &std::path::Path) -> Option<String> {
        let bytes = std::fs::read(path).ok()?;
        let (bytes, ext) = match echo_core::store::shrink_image(&bytes, echo_core::store::COVER_MAX) {
            Some((small, e)) => (small, e.to_string()),
            None => {
                image::guess_format(&bytes).ok()?;
                (bytes, path.extension().and_then(|e| e.to_str()).unwrap_or("jpg").to_ascii_lowercase())
            }
        };
        let name = format!("{:016x}.{ext}", echo_core::library::stable_hash(&bytes));
        let dir = self.dirs.my_covers();
        echo_core::store::write_atomic(&dir.join(&name), &bytes).ok()?;
        Some(name)
    }

    pub fn edit_layer(&self, cx: &mut Context<Self>, e: &EditState) -> AnyElement {
        let th = self.th;
        // Le rang a pu bouger depuis l'ouverture (scan, dossier retiré) : l'id est la clé.
        let Some(row) = self.index_of.get(&e.id).copied() else {
            return div().into_any_element();
        };
        let it = &self.items[row];
        let cover = match (&e.picked, e.clear_cover) {
            (Some(p), _) => Some(p.clone()),
            (None, true) => self.core.get(&e.id).and_then(|t| t.cover.clone()).map(|n| self.dirs.cover_file(&n)).filter(|p| p.is_file()),
            (None, false) => it.cover.clone(),
        };
        let accent = th.accent;
        let labels = ["Title", "Artist", "Album"];
        let mut fields = div().flex().flex_col().flex_1().min_w_0().gap_of(12.0);
        for (i, label) in labels.iter().enumerate() {
            let focused = e.focus == i;
            fields = fields.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_of(6.0)
                    .text_size(px(th.rem(0.8)))
                    .text_color(th.muted)
                    .child(*label)
                    .child(
                        div()
                            .id(("edit-field", i))
                            .pad_xy(11.0, 9.0)
                            .rounded(px(th.soft))
                            .bg(th.surface2)
                            .border_1()
                            .border_color(if focused { accent } else { th.line })
                            .text_size(px(th.rem(0.92)))
                            .text_color(th.text)
                            .cursor_text()
                            .on_click(cx.listener(move |this, _e, _w, cx| {
                                if let Some(Overlay::Edit(e)) = &mut this.overlay {
                                    e.focus = i;
                                }
                                cx.notify();
                            }))
                            .child(field::render(&th, &e.fields[i], focused, "")),
                    ),
            );
        }
        fields = fields.child(div().text_size(px(th.rem(0.78))).text_color(th.muted2).child("Display only: the audio file is untouched."));

        let cover_btn = div()
            .id("edit-cover")
            .group("ecover")
            .relative()
            .size(px(170.0))
            .flex_none()
            .rounded(px(th.md))
            .overflow_hidden()
            .bg(th.surface2)
            .cursor_pointer()
            .shadow(vec![BoxShadow { color: gpui::hsla(0.0, 0.0, 0.0, 0.4), offset: point(px(0.0), px(12.0)), blur_radius: px(30.0), spread_radius: px(0.0) }])
            .on_click(cx.listener(|this, _e, _w, cx| this.pick_edit_cover(cx)))
            .child(crate::browse_ui::cover_fill(&th, cover.as_ref(), th.md))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(gpui::hsla(0.0, 0.0, 0.0, 0.5))
                    .text_color(gpui::white())
                    .text_size(px(th.rem(0.85)))
                    .opacity(0.0)
                    .group_hover("ecover", |s| s.opacity(1.0))
                    .child("Change artwork"),
            );

        let actions = div()
            .flex()
            .items_center()
            .gap_of(10.0)
            .mt_of(18.0)
            .child(ghost_btn(&th, "edit-online", None, "Artwork online…", false).on_click(cx.listener(|this, _e, _w, cx| {
                if let Some(Overlay::Edit(e)) = this.overlay.take() {
                    let row = this.index_of.get(&e.id).copied().unwrap_or(e.row);
                    this.open_cover(row, Some(e), cx);
                }
                cx.notify();
            })))
            .child(ghost_btn(&th, "edit-reset", None, "Restore the original", false).on_click(cx.listener(|this, _e, _w, cx| {
                this.reset_edit();
                cx.notify();
            })))
            .child(div().flex_1())
            .child(ghost_btn(&th, "edit-cancel", None, "Cancel", false).on_click(cx.listener(|this, _e, _w, cx| {
                this.overlay = None;
                cx.notify();
            })))
            .child(primary_btn(&th, "edit-save", None, "Save").on_click(cx.listener(|this, _e, _w, cx| {
                this.save_edit();
                cx.notify();
            })));

        let boxed = div()
            .occlude()
            .flex()
            .flex_col()
            .w(px(560.0))
            .max_w_full()
            .pad4(20.0, 18.0, 20.0, 16.0)
            .rounded(px(th.lg))
            .bg(th.surface)
            .border_1()
            .border_color(th.line2)
            .shadow(vec![BoxShadow { color: gpui::hsla(0.0, 0.0, 0.0, 0.4), offset: point(px(0.0), px(14.0)), blur_radius: px(34.0), spread_radius: px(0.0) }])
            // Cliquer dans la boîte ne doit pas la refermer.
            .on_mouse_down(MouseButton::Left, cx.listener(|_this, _e: &MouseDownEvent, _w, cx| cx.stop_propagation()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .mb_of(14.0)
                    .child(div().text_size(px(th.rem(1.1))).font_weight(FontWeight::SEMIBOLD).child(SharedString::from("Edit song")))
                    .child(icon_btn(&th, "edit-close", "close", 16.0, false).on_click(cx.listener(|this, _e, _w, cx| {
                        this.overlay = None;
                        cx.notify();
                    }))),
            )
            .child(div().flex().items_start().gap_of(20.0).child(cover_btn).child(fields))
            .child(actions);

        div()
            .id("edit-scrim")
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
