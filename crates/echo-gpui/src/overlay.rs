//! Ce qui se pose par-dessus l'interface : menu d'un morceau (clic droit), boîtes de
//! dialogue (nom d'une playlist, confirmation), messages. Styles : § 13 et § 7 de styles.css.

use crate::app::{Echo, Open, View};
use crate::browse::artist_key;
use crate::field::{self, Edit, Field};
use crate::theme::alpha;
use crate::ui::*;
use gpui::{
    deferred, div, point, prelude::*, px, AnyElement, BoxShadow, Context, FontWeight, KeyDownEvent, MouseButton, MouseDownEvent, Pixels, Point,
    SharedString, Stateful,
};
use std::time::{Duration, Instant};

#[derive(Clone)]
pub enum PromptAct {
    Cancel,
    CreatePlaylist(Vec<String>),
    SaveQueue,
    SmartPlaylist(String),
    EditQuery(String),
    Quit,
    Rename(String),
    Delete(String),
    ResetSettings,
}

pub struct Prompt {
    pub title: String,
    pub text: String,
    /// Un ou deux champs : le nom, puis (playlist intelligente) la règle de recherche.
    pub inputs: Vec<Field>,
    /// Le champ qui reçoit la frappe (Tab et clic en changent).
    pub focus: usize,
    /// Libellé du second champ, s'il y en a un.
    pub second_label: Option<&'static str>,
    /// Boutons de gauche à droite : libellé, principal ou non, effet.
    pub actions: Vec<(&'static str, bool, PromptAct)>,
}

impl Prompt {
    /// Un champ actif par défaut : le dernier (le nom seul, ou la règle à compléter).
    pub fn with_inputs(title: String, text: String, inputs: Vec<Field>, second_label: Option<&'static str>, actions: Vec<(&'static str, bool, PromptAct)>) -> Self {
        let focus = inputs.len().saturating_sub(1);
        Prompt { title, text, inputs, focus, second_label, actions }
    }
}

#[derive(Clone)]
pub enum MenuAct {
    PlayNow,
    PlayNext,
    Enqueue,
    OpenLists,
    Back,
    TogglePl(String),
    NewPl,
    RemoveFromPl,
    Unqueue,
    Love,
    Album,
    Artist(String),
    Edit,
    Cover,
}

pub struct MenuState {
    pub x: f32,
    pub y: f32,
    pub row: usize,
    /// L'identifiant du morceau : le rang peut changer après un scan.
    pub id: Option<String>,
    /// Ouvert depuis une playlist (pour « Retirer de cette playlist »).
    pub playlist: Option<String>,
    /// Ouvert depuis la file : rang du morceau.
    pub queue_at: Option<usize>,
    /// Le sous-menu « Ajouter à une playlist » est affiché.
    pub lists: bool,
}

pub enum Overlay {
    Menu(MenuState),
    Prompt(Prompt),
    Edit(crate::edit::EditState),
    Dups(crate::dups::DupsState),
    Cover(crate::covers_ui::CoverState),
    Photo(crate::photos::PhotoState),
}

fn new_id() -> String {
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let tail = ms.wrapping_mul(2654435761) % 60466176;
    format!("pl-{}-{}", radix(ms as u64), radix(tail as u64))
}

fn radix(mut n: u64) -> String {
    const D: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if n == 0 {
        return "0".into();
    }
    let mut out = Vec::new();
    while n > 0 {
        out.push(D[(n % 36) as usize]);
        n /= 36;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

impl Echo {
    // ----------------------------------------------------------------- messages

    /// Un message court, affiché le temps de le lire.
    pub fn toast(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), Instant::now()));
    }

    pub fn expire_toast(&mut self) -> bool {
        // Ce que le moteur a signalé (fichier disparu, format illisible) arrive par ici.
        let pending = self.services.pending_toast.lock().ok().and_then(|mut slot| slot.take());
        if let Some(msg) = pending {
            self.toast(msg);
            return true;
        }
        if let Some((t, at)) = &self.toast {
            if at.elapsed() > Duration::from_millis((t.chars().count() as u64 * 55).max(3200)) {
                self.toast = None;
                return true;
            }
        }
        false
    }

    // ------------------------------------------------------------------- playlists

    pub fn save_playlists(&self) {
        echo_core::store::save_playlists(&self.dirs.config, &self.playlists);
    }

    pub fn create_playlist(&mut self, name: &str, tracks: Vec<String>, query: Option<String>) -> String {
        let id = new_id();
        self.playlists.push(echo_core::store::Playlist { id: id.clone(), name: name.to_string(), tracks, query });
        self.pl_open = id.clone();
        self.save_playlists();
        id
    }

    /// Ajoute le morceau à la playlist, ou l'en retire s'il y est.
    pub fn toggle_in_playlist(&mut self, pl_id: &str, track_id: &str) {
        let Some(pl) = self.playlists.iter_mut().find(|p| p.id == pl_id) else { return };
        let had = pl.tracks.iter().any(|t| t == track_id);
        if had {
            pl.tracks.retain(|t| t != track_id);
        } else {
            pl.tracks.push(track_id.to_string());
        }
        let name = pl.name.clone();
        self.save_playlists();
        self.toast(if had { format!("Removed from “{name}”.") } else { format!("Added to « {name} ». ") }.trim_end().to_string());
    }

    pub fn ask(&mut self, prompt: Prompt) {
        self.overlay = Some(Overlay::Prompt(prompt));
    }

    pub fn ask_new_playlist(&mut self, tracks: Vec<String>) {
        self.ask(Prompt::with_inputs(
            "New playlist".into(),
            "Give it a name.".into(),
            vec![Field::new(&format!("Playlist {}", self.playlists.len() + 1))],
            None,
            vec![("Cancel", false, PromptAct::Cancel), ("Create", true, PromptAct::CreatePlaylist(tracks))],
        ));
    }

    pub fn ask_save_queue(&mut self) {
        if self.queue.is_empty() {
            self.toast("The queue is empty.");
            return;
        }
        self.ask(Prompt::with_inputs(
            "Save queue".into(),
            "The queue becomes a playlist. Give it a name.".into(),
            vec![Field::new(&format!("Playlist {}", self.playlists.len() + 1))],
            None,
            vec![("Cancel", false, PromptAct::Cancel), ("Save", true, PromptAct::SaveQueue)],
        ));
    }

    pub fn ask_smart_playlist(&mut self, query: String) {
        let q = query.trim().to_string();
        let count = if q.is_empty() { 0 } else { self.search_rows(&q).len() };
        let (name, text) = if q.is_empty() {
            (
                "My selection".to_string(),
                "A saved search: name it, and write the rule that fills it (example: artist:ninho year>2018). It updates itself as your library grows.".to_string(),
            )
        } else {
            (
                if q.chars().count() <= 40 { q.clone() } else { "My selection".to_string() },
                format!(
                    "{} song{} match this search today. Every song that matches later joins it too.",
                    count,
                    if count > 1 { "s" } else { "" }
                ),
            )
        };
        self.ask(Prompt::with_inputs(
            "New smart playlist".into(),
            text,
            vec![Field::new(&name), Field::new(&q)],
            Some("Songs that match (artist:ninho  year>2018  is:favorite…)"),
            vec![("Cancel", false, PromptAct::Cancel), ("Create", true, PromptAct::SmartPlaylist(q))],
        ));
    }

    pub fn ask_query(&mut self, pl_id: &str) {
        let Some(q) = self.playlists.iter().find(|p| p.id == pl_id).and_then(|p| p.query.clone()) else { return };
        self.ask(Prompt::with_inputs(
            "Edit the search".into(),
            "Matching songs fill the playlist (example: artist:ninho year>2018).".into(),
            vec![Field::new(&q)],
            None,
            vec![("Cancel", false, PromptAct::Cancel), ("Save", true, PromptAct::EditQuery(pl_id.to_string()))],
        ));
    }

    /// « Quand je ferme la fenêtre : Demander ».
    pub fn ask_quit(&mut self) {
        self.ask(Prompt::with_inputs(
            "Quit Groove?".into(),
            "Playback will stop.".into(),
            Vec::new(),
            None,
            vec![("Cancel", false, PromptAct::Cancel), ("Quit", true, PromptAct::Quit)],
        ));
    }

    /// Le bouton de fermeture de la fenêtre.
    /// `true` : la fenêtre se ferme (et l'app avec, musique comprise). `false` : elle reste.
    /// Par défaut fermer quitte. Seul le réglage « garder la musique » range la fenêtre, et
    /// seulement pendant une lecture ; un second appui dans les 4 s quitte quand même.
    pub fn close_requested(&mut self, cx: &mut Context<Self>) -> bool {
        if self.quit.load(std::sync::atomic::Ordering::SeqCst) {
            self.persist_progress();
            return true;
        }
        let playing = self.now.lock().map(|n| n.playing).unwrap_or(false);
        if self.settings.keep_on_close && playing {
            let again = self.quit_prompted_once.map(|at| at.elapsed() < std::time::Duration::from_secs(4)).unwrap_or(false);
            if !again {
                self.quit_prompted_once = Some(std::time::Instant::now());
                self.toast("Groove keeps playing in the background. Reopen it from the tray, or quit with Ctrl+Shift+Q.");
                self.ask_minimize = true;
                self.persist_progress();
                cx.notify();
                return false;
            }
        }
        if self.settings.ask_before_quit {
            self.ask_quit();
            cx.notify();
            return false;
        }
        self.persist_progress();
        true
    }

    pub fn ask_rename(&mut self, pl_id: &str) {
        let Some(pl) = self.playlists.iter().find(|p| p.id == pl_id) else { return };
        self.ask(Prompt::with_inputs(
            "Rename the playlist".into(),
            "New name:".into(),
            vec![Field::new(&pl.name)],
            None,
            vec![("Cancel", false, PromptAct::Cancel), ("Rename", true, PromptAct::Rename(pl_id.to_string()))],
        ));
    }

    pub fn ask_delete(&mut self, pl_id: &str) {
        let Some(pl) = self.playlists.iter().find(|p| p.id == pl_id) else { return };
        self.ask(Prompt::with_inputs(
            "Delete the playlist?".into(),
            format!("« {} » will be deleted. The files stay on your disk.", pl.name),
            Vec::new(),
            None,
            vec![("Cancel", false, PromptAct::Cancel), ("Delete", true, PromptAct::Delete(pl_id.to_string()))],
        ));
    }

    /// Une boîte de dialogue validée : `value` est le texte saisi (champ non vide).
    pub fn run_prompt(&mut self, act: PromptAct, value: Option<String>, second: Option<String>) {
        let name = value.map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        match act {
            PromptAct::Cancel => {}
            PromptAct::CreatePlaylist(tracks) => {
                if let Some(name) = name {
                    let had = !tracks.is_empty();
                    self.create_playlist(&name, tracks, None);
                    self.toast(if had { format!("Added to “{name}”.") } else { format!("Playlist “{name}” created.") });
                }
            }
            PromptAct::SaveQueue => {
                if let Some(name) = name {
                    let ids = self.queue_ids();
                    self.create_playlist(&name, ids, None);
                    self.toast(format!("Queue saved to « {name} »."));
                }
            }
            PromptAct::SmartPlaylist(_) => {
                if let Some(name) = name {
                    // La règle vient du second champ ; à défaut, le nom en tient lieu.
                    let rule = second.map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).unwrap_or_else(|| name.clone());
                    self.create_playlist(&name, Vec::new(), Some(rule));
                    self.view = View::Playlists;
                    self.toast(format!("Smart playlist “{name}” created."));
                }
            }
            PromptAct::Quit => {
                self.persist_progress();
                self.quit.store(true, std::sync::atomic::Ordering::SeqCst);
            }
            PromptAct::EditQuery(id) => {
                if let (Some(q), Some(pl)) = (name, self.playlists.iter_mut().find(|p| p.id == id)) {
                    pl.query = Some(q);
                    self.save_playlists();
                }
            }
            PromptAct::Rename(id) => {
                if let (Some(name), Some(pl)) = (name, self.playlists.iter_mut().find(|p| p.id == id)) {
                    pl.name = name;
                    self.save_playlists();
                }
            }
            PromptAct::ResetSettings => {
                let folders = self.settings.folders.clone();
                self.settings = echo_core::store::Settings::default();
                self.settings.folders = folders;
                echo_core::store::save_settings(&self.dirs.config, &self.settings);
                self.restyle();
                self.apply_services();
                if let Some(p) = &self.player {
                    p.configure(&self.settings);
                }
                self.toast("Settings reset.");
            }
            PromptAct::Delete(id) => {
                self.playlists.retain(|p| p.id != id);
                self.save_playlists();
                self.pl_open.clear();
            }
        }
    }

    // ------------------------------------------------------------------- touches

    /// Une touche pendant qu'une boîte de dialogue ou un menu est ouvert. Vrai : traitée.
    pub fn overlay_key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let paste = ev.keystroke.modifiers.control && ev.keystroke.key == "v";
        let clip = if paste { cx.read_from_clipboard().and_then(|c| c.text()) } else { None };
        match &mut self.overlay {
            None => return false,
            Some(Overlay::Edit(_)) => {
                self.edit_key(ev, cx);
                return true;
            }
            Some(Overlay::Menu(_)) => {
                if ev.keystroke.key == "escape" {
                    self.overlay = None;
                }
            }
            Some(Overlay::Photo(_)) => {
                if ev.keystroke.key == "escape" {
                    self.overlay = None;
                }
            }
            Some(Overlay::Cover(_)) => {
                if ev.keystroke.key == "escape" {
                    self.close_cover();
                }
            }
            Some(Overlay::Dups(d)) => {
                if ev.keystroke.key == "escape" {
                    if d.confirm.take().is_none() {
                        self.overlay = None;
                    }
                }
            }
            Some(Overlay::Prompt(p)) => {
                let mut result = Edit::Ignored;
                if !p.inputs.is_empty() {
                    let focus = p.focus.min(p.inputs.len() - 1);
                    let f = &mut p.inputs[focus];
                    // Tab (et Maj+Tab) passe d'un champ à l'autre : sans cela, le nom
                    // d'une playlist intelligente ne pouvait jamais être corrigé.
                    if ev.keystroke.key == "tab" {
                        let n = p.inputs.len();
                        p.focus = if ev.keystroke.modifiers.shift { (focus + n - 1) % n } else { (focus + 1) % n };
                    } else {
                        if let Some(t) = clip {
                            f.insert(t.lines().next().unwrap_or(""));
                        }
                        result = f.key(ev);
                    }
                } else if ev.keystroke.key == "escape" {
                    result = Edit::Escape;
                } else if ev.keystroke.key == "enter" {
                    result = Edit::Enter;
                }
                match result {
                    Edit::Escape => self.overlay = None,
                    Edit::Enter => self.confirm_prompt(),
                    _ => {}
                }
            }
        }
        cx.notify();
        true
    }

    /// Entrée : le bouton principal de la boîte de dialogue.
    fn confirm_prompt(&mut self) {
        let Some(Overlay::Prompt(p)) = self.overlay.take() else { return };
        let value = p.inputs.first().map(|f| f.text.clone());
        let second = p.inputs.get(1).map(|f| f.text.clone());
        if let Some((_, _, act)) = p.actions.into_iter().find(|(_, primary, _)| *primary) {
            self.run_prompt(act, value, second);
        }
    }

    // ---------------------------------------------------------------------- menu

    pub fn open_menu(&mut self, row: usize, pos: Point<Pixels>, playlist: Option<String>, queue_at: Option<usize>) {
        let id = self.items.get(row).map(|it| it.id.to_string());
        self.overlay = Some(Overlay::Menu(MenuState { x: pos.x.into(), y: pos.y.into(), row, id, playlist, queue_at, lists: false }));
    }

    /// Insère le morceau dans la file : juste après celui en cours, ou à la fin.
    pub fn enqueue_one(&mut self, row: usize, next: bool) {
        if self.queue.is_empty() {
            self.queue = vec![row];
            self.play_at(0);
            return;
        }
        let at = if next { self.current_pos().map(|p| p + 1).unwrap_or(self.queue.len()) } else { self.queue.len() };
        self.queue.insert(at.min(self.queue.len()), row);
        self.queue_changed(at);
        self.toast(if next { "Will play right after." } else { "Added to the queue." });
    }

    pub fn run_menu(&mut self, act: MenuAct, cx: &mut Context<Self>) {
        let Some(Overlay::Menu(m)) = &mut self.overlay else { return };
        // Le morceau peut avoir disparu (scan, dossier retiré) : l'action n'a plus d'objet.
        let row = m.id.as_ref().and_then(|id| self.index_of.get(id).copied()).or(Some(m.row).filter(|&r| r < self.items.len()));
        let Some(row) = row else {
            self.overlay = None;
            return;
        };
        let (playlist, queue_at) = (m.playlist.clone(), m.queue_at);
        let track_id = self.items[row].id.clone();
        match act {
            MenuAct::OpenLists => {
                m.lists = true;
                cx.notify();
                return;
            }
            MenuAct::Back => {
                m.lists = false;
                cx.notify();
                return;
            }
            MenuAct::TogglePl(id) => {
                self.toggle_in_playlist(&id, &track_id);
                cx.notify();
                return;
            }
            _ => {}
        }
        self.overlay = None;
        match act {
            MenuAct::PlayNow => self.play_from_list(row),
            MenuAct::PlayNext => self.enqueue_one(row, true),
            MenuAct::Enqueue => self.enqueue_one(row, false),
            MenuAct::NewPl => self.ask_new_playlist(vec![track_id]),
            MenuAct::RemoveFromPl => {
                if let Some(pl) = playlist {
                    self.playlist_remove(&pl, &track_id);
                }
            }
            MenuAct::Unqueue => {
                if let Some(k) = queue_at {
                    self.remove_from_queue(k);
                }
            }
            MenuAct::Love => {
                let on = !self.is_favorite(&track_id);
                self.toggle_favorite(&track_id);
                self.toast(if on { "Added to favorites." } else { "Removed from favorites." });
            }
            MenuAct::Album => {
                if let Some(&a) = self.browse.album_of_row.get(&row) {
                    self.remember();
                    self.lib_open = Some(Open::Album(self.browse.albums[a].key.clone()));
                    self.tab = crate::app::Tab::Albums;
                    self.view = View::Library;
                }
            }
            MenuAct::Artist(key) => {
                self.remember();
                self.lib_open = Some(Open::Artist(key));
                self.tab = crate::app::Tab::Artists;
                self.view = View::Library;
            }
            MenuAct::Edit => self.open_editor(row),
            MenuAct::Cover => {
                self.overlay = None;
                self.open_cover(row, None, cx);
                return;
            }
            _ => {}
        }
        cx.notify();
    }

    fn menu_item(&self, cx: &mut Context<Self>, id: usize, name: &str, label: String, act: MenuAct, sub: bool) -> Stateful<gpui::Div> {
        let th = self.th;
        let accent13 = alpha(th.accent, 0.13);
        let accent = th.accent;
        div()
            .id(("ctx", id))
            .group("ctxi")
            .flex()
            .items_center()
            .gap_of(10.0)
            .w_full()
            .pad_xy(10.0, 8.0)
            .rounded(px(th.soft))
            .cursor_pointer()
            .text_size(px(th.rem(0.86)))
            .text_color(th.text)
            .hover(move |s| s.bg(accent13).text_color(accent))
            .on_click(cx.listener(move |this, _e, _w, cx| this.run_menu(act.clone(), cx)))
            .child(icon_hover(name, 15.0, th.text, th.accent, "ctxi"))
            .child(div().flex_1().min_w_0().truncate().child(SharedString::from(label)))
            .when(sub, |d| d.child(div().text_color(th.muted2).child("›")))
    }

    /// Un menu de la couche : largeur fixe et texte coupé, pour qu'un nom de fichier
    /// ou de featuring très long ne déborde pas de la carte.

    fn menu_layer(&self, cx: &mut Context<Self>, m: &MenuState, vw: f32, vh: f32) -> AnyElement {
        let th = self.th;
        // Le menu garde un rang : un scan a pu trier les morceaux entre-temps. On retrouve
        // l'id stocké ; s'il a disparu, le menu n'a plus rien à montrer.
        let row = m.id.as_ref().and_then(|id| self.index_of.get(id).copied()).or(Some(m.row).filter(|&r| r < self.items.len()));
        let Some(row) = row else {
            return div().into_any_element();
        };
        let it = &self.items[row];
        let core = self.core.get(&it.id);
        let sep = || div().h(px(1.0)).bg(th.line).mar4(6.0, 4.0, 6.0, 4.0);
        let mut menu = div().occlude().flex().flex_col().w(px(300.0)).p(px(6.0)).rounded(px(th.md)).bg(th.surface).border_1().border_color(th.line).shadow(vec![BoxShadow {
            color: gpui::hsla(0.0, 0.0, 0.0, 0.35),
            offset: point(px(0.0), px(18.0)),
            blur_radius: px(44.0),
            spread_radius: px(0.0),
        }]);
        let mut n = 0usize;
        let mut next = || {
            n += 1;
            n
        };
        if m.lists {
            menu = menu.child(self.menu_item(cx, next(), "arrow_left", "Add to a playlist".into(), MenuAct::Back, false).text_color(th.muted)).child(sep());
            for pl in self.playlists.iter().filter(|p| p.query.is_none()) {
                let has = pl.tracks.iter().any(|t| *t == it.id);
                menu = menu.child(self.menu_item(cx, next(), if has { "check" } else { "playlist" }, pl.name.clone(), MenuAct::TogglePl(pl.id.clone()), false));
            }
            menu = menu.child(self.menu_item(cx, next(), "plus", "New playlist…".into(), MenuAct::NewPl, false));
        } else {
            let sub = if it.artist.is_empty() { "—".to_string() } else { it.artist.to_string() };
            menu = menu
                .child(
                    div()
                        .pad4(10.0, 7.0, 10.0, 8.0)
                        .border_b_1()
                        .border_color(th.line)
                        .mb_of(4.0)
                        .child(div().truncate().text_size(px(th.rem(0.86))).font_weight(FontWeight::SEMIBOLD).child(it.title.clone()))
                        .child(div().truncate().text_size(px(th.rem(0.76))).text_color(th.muted).child(SharedString::from(sub))),
                )
                .child(self.menu_item(cx, next(), "play", "Play now".into(), MenuAct::PlayNow, false))
                .child(self.menu_item(cx, next(), "next", "Play next".into(), MenuAct::PlayNext, false))
                .child(self.menu_item(cx, next(), "queue", "Add to the queue".into(), MenuAct::Enqueue, false))
                .child(sep())
                .child(self.menu_item(cx, next(), "playlist", "Add to a playlist".into(), MenuAct::OpenLists, true));
            if m.playlist.is_some() {
                menu = menu.child(self.menu_item(cx, next(), "close", "Remove from this playlist".into(), MenuAct::RemoveFromPl, false));
            }
            if m.queue_at.is_some_and(|k| Some(k) != self.current_pos()) {
                menu = menu.child(self.menu_item(cx, next(), "close", "Remove from queue".into(), MenuAct::Unqueue, false));
            }
            menu = menu.child(sep()).child(self.menu_item(cx, next(), "heart", if self.is_favorite(&it.id) { "Remove from favorites" } else { "Add to favorites" }.into(), MenuAct::Love, false));
            // Artistes du morceau (featurings compris) et album : chacun mène à sa page.
            let mut seen = std::collections::HashSet::new();
            let mut people: Vec<(String, bool)> = Vec::new();
            if let Some(c) = core {
                let mains: Vec<String> = if c.artists.is_empty() && !it.artist.is_empty() { vec![it.artist.to_string()] } else { c.artists.clone() };
                for name in mains {
                    people.push((name, false));
                }
                for name in &c.featured {
                    people.push((name.clone(), true));
                }
            }
            let people: Vec<(String, bool)> = people.into_iter().filter(|(n, _)| {
                let k = artist_key(n);
                !k.is_empty() && seen.insert(k)
            }).collect();
            let album = self.browse.album_of_row.get(&row).is_some();
            if album || !people.is_empty() {
                menu = menu.child(sep());
            }
            if album {
                menu = menu.child(self.menu_item(cx, next(), "album", format!("Album: {}", it.album), MenuAct::Album, false));
            }
            for (name, guest) in people {
                let label = if guest { format!("Featured: {name}") } else { name.clone() };
                menu = menu.child(self.menu_item(cx, next(), "user", label, MenuAct::Artist(artist_key(&name)), false));
            }
            menu = menu.child(sep()).child(self.menu_item(cx, next(), "sliders", "Edit song…".into(), MenuAct::Edit, false)).child(self.menu_item(cx, next(), "search", "Find artwork online…".into(), MenuAct::Cover, false));
        }
        // Le menu reste dans la fenêtre, même ouvert près d'un bord.
        let est_h = 40.0 * n as f32 + 90.0;
        let x = m.x.min(vw - 260.0 - 8.0).max(8.0);
        let y = m.y.min(vh - est_h - 8.0).max(8.0);
        div()
            .id("menu-scrim")
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _e: &MouseDownEvent, _w, cx| {
                this.overlay = None;
                cx.notify();
            }))
            .on_mouse_down(MouseButton::Right, cx.listener(|this, _e: &MouseDownEvent, _w, cx| {
                this.overlay = None;
                cx.notify();
            }))
            .child(
                div()
                    .absolute()
                    .left(px(x))
                    .top(px(y))
                    // Le clic sur une option ne doit pas atteindre le fond du menu, qui le
                    // fermerait avant que l'option soit choisie (le clic tombait derrière).
                    .on_mouse_down(MouseButton::Left, cx.listener(|_this, _e: &MouseDownEvent, _w, cx| cx.stop_propagation()))
                    .on_mouse_down(MouseButton::Right, cx.listener(|_this, _e: &MouseDownEvent, _w, cx| cx.stop_propagation()))
                    .child(if self.settings.animations {
                        crate::motion::pop(menu, "menu-pop", true)
                    } else {
                        menu.into_any_element()
                    }),
            )
            .into_any_element()
    }

    // ------------------------------------------------------------------- dialogue

    fn prompt_layer(&self, cx: &mut Context<Self>, p: &Prompt) -> AnyElement {
        let th = self.th;
        let mut buttons = div().flex().justify_end().gap_of(10.0).mt_of(20.0);
        for (i, (label, primary, act)) in p.actions.iter().enumerate() {
            let act = act.clone();
            let b = if *primary { primary_btn(&th, ("prompt-btn", i), None, label).pad_xy(18.0, 11.0) } else { ghost_btn(&th, ("prompt-btn", i), None, label, false) };
            buttons = buttons.child(b.on_click(cx.listener(move |this, _e, _w, cx| {
                if let Some(Overlay::Prompt(p)) = this.overlay.take() {
                    let value = p.inputs.first().map(|f| f.text.clone());
                    let second = p.inputs.get(1).map(|f| f.text.clone());
                    this.run_prompt(act.clone(), value, second);
                }
                cx.notify();
            })));
        }
        let mut body = div()
            .flex()
            .flex_col()
            .w(px(380.0))
            .max_w_full()
            .p(px(22.0))
            .rounded(px(th.lg))
            .bg(th.surface)
            .border_1()
            .border_color(th.line2)
            .shadow(vec![BoxShadow { color: gpui::hsla(0.0, 0.0, 0.0, 0.4), offset: point(px(0.0), px(14.0)), blur_radius: px(34.0), spread_radius: px(0.0) }])
            // Cliquer dans la boîte ne la referme pas : seul le fond sombre le fait.
            .on_mouse_down(MouseButton::Left, cx.listener(|_this, _e: &MouseDownEvent, _w, cx| cx.stop_propagation()))
            .child(div().text_size(px(th.rem(1.2))).font_weight(FontWeight::SEMIBOLD).child(SharedString::from(p.title.clone())))
            .child(div().mt_of(8.0).text_size(px(th.rem(0.88))).text_color(th.muted).line_height(gpui::relative(1.5)).child(SharedString::from(p.text.clone())));
        for (i, f) in p.inputs.iter().enumerate() {
            if i == 1 {
                if let Some(label) = p.second_label {
                    body = body.child(div().mt_of(14.0).text_size(px(th.rem(0.76))).text_color(th.muted2).child(label));
                }
            }
            let focused = i == p.focus.min(p.inputs.len().saturating_sub(1));
            body = body.child(
                div()
                    .id(("prompt-field", i))
                    .mt_of(if i == 0 { 14.0 } else { 6.0 })
                    .w_full()
                    .pad_xy(12.0, 10.0)
                    .rounded(px(th.soft))
                    .border_2()
                    // Le champ actif se voit : deux champs de même bordure laissaient
                    // croire que la frappe allait aux deux.
                    .border_color(if focused { alpha(th.accent, 0.6) } else { th.line })
                    .bg(th.surface2)
                    .text_size(px(th.rem(0.92)))
                    .cursor_text()
                    .on_click(cx.listener(move |this, _e, _w, cx| {
                        if let Some(Overlay::Prompt(p)) = &mut this.overlay {
                            p.focus = i;
                        }
                        cx.notify();
                    }))
                    .child(field::render(&th, f, focused, if i == 0 { "" } else { "artist:ninho year>2018" })),
            );
        }
        div()
            .id("prompt-scrim")
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .p(px(16.0))
            .bg(alpha(th.bg, 0.7))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _e: &MouseDownEvent, _w, cx| {
                // Un clic sur le fond sombre referme aussi les boîtes de dialogue.
                this.overlay = None;
                cx.notify();
            }))
            .child(if self.settings.animations {
                crate::motion::pop(body.child(buttons), "prompt-pop", true)
            } else {
                body.child(buttons).into_any_element()
            })
            .into_any_element()
    }

    /// Menu, boîte de dialogue et message : la couche qui recouvre tout.
    pub fn overlay_layer(&self, cx: &mut Context<Self>, vw: f32, vh: f32) -> Vec<AnyElement> {
        let th = self.th;
        let mut layers = Vec::new();
        match &self.overlay {
            Some(Overlay::Menu(m)) => layers.push(deferred(self.menu_layer(cx, m, vw, vh)).with_priority(5).into_any_element()),
            Some(Overlay::Prompt(p)) => layers.push(deferred(self.prompt_layer(cx, p)).with_priority(5).into_any_element()),
            Some(Overlay::Edit(e)) => layers.push(deferred(self.edit_layer(cx, e)).with_priority(5).into_any_element()),
            Some(Overlay::Photo(p)) => layers.push(deferred(self.photo_layer(cx, p, vw, vh)).with_priority(5).into_any_element()),
            Some(Overlay::Cover(c)) => layers.push(deferred(self.cover_layer(cx, c, vw, vh)).with_priority(5).into_any_element()),
            Some(Overlay::Dups(d)) => layers.push(deferred(self.dups_layer(cx, d, vw, vh)).with_priority(5).into_any_element()),
            None => {}
        }
        if let Some((text, _)) = &self.toast {
            layers.push(
                deferred(
                    if self.settings.animations {
                        crate::motion::fade(div().absolute().left_0().right_0().bottom(px(150.0)).flex().justify_center().child(
                        div()
                            .max_w(px(560.0))
                            .pad_xy(14.0, 11.0)
                            .rounded(px(th.md))
                            .bg(th.surface)
                            .border_1()
                            .border_color(th.line2)
                            .shadow(vec![BoxShadow { color: gpui::hsla(0.0, 0.0, 0.0, 0.35), offset: point(px(0.0), px(12.0)), blur_radius: px(34.0), spread_radius: px(0.0) }])
                            .text_size(px(th.rem(0.86)))
                            .child(SharedString::from(text.clone())),
                    ), "toast-fade", true)
                    } else {
                        div().absolute().left_0().right_0().bottom(px(150.0)).flex().justify_center().child(
                            div()
                                .max_w(px(560.0))
                                .pad_xy(14.0, 11.0)
                                .rounded(px(th.md))
                                .bg(th.surface)
                                .border_1()
                                .border_color(th.line2)
                                .text_size(px(th.rem(0.86)))
                                .child(SharedString::from(text.clone())),
                        ).into_any_element()
                    },
                )
                .with_priority(9)
                .into_any_element(),
            );
        }
        layers
    }
}
