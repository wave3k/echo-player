//! Prototype GPUI d'Écho : l'interface GPUI branchée sur le vrai moteur (echo-core) :
//! la bibliothèque d'Écho, et son lecteur audio GStreamer (lecture, pause, suivant, précédent).
//! `PROTO_N=50000` simule une grosse bibliothèque, sans son, pour mesurer la mémoire.

use echo_core::library::Track as CoreTrack;
use echo_core::lyrics::{Line, Lyrics, Query};
use echo_core::player::{Host, Player};
use echo_core::store::Settings;
use gpui::{
    div, img, prelude::*, px, rgb, size, uniform_list, AnyElement, App, Application, Bounds, Context,
    FocusHandle, KeyDownEvent, ObjectFit, SharedString, StyledImage, Window, WindowBounds, WindowOptions,
};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;


/// Les couleurs de l'interface, sombre ou claire.
struct Palette {
    bg: u32,
    panel: u32,
    line: u32,
    text: u32,
    muted: u32,
    accent: u32,
    sel: u32,
    btn_bg: u32,
    btn_fg: u32,
    near1: u32,
    near2: u32,
    far: u32,
}

static DARK: Palette = Palette {
    bg: 0x0c0d12, panel: 0x10111a, line: 0x1c1d28, text: 0xe8e9ee, muted: 0x8b8d99, accent: 0x38bdf8,
    sel: 0x10202c, btn_bg: 0xf3f4f8, btn_fg: 0x0c0d12, near1: 0xb4b6c2, near2: 0x8b8d99, far: 0x5c5e6b,
};
static LIGHT: Palette = Palette {
    bg: 0xf6f7fb, panel: 0xffffff, line: 0xe2e5ee, text: 0x161821, muted: 0x6a6e7e, accent: 0x0284c7,
    sel: 0xe0f2fe, btn_bg: 0x161821, btn_fg: 0xffffff, near1: 0x4b5563, near2: 0x6b7280, far: 0x9ca3af,
};
static LIGHT_ON: AtomicBool = AtomicBool::new(false);

fn pal() -> &'static Palette {
    if LIGHT_ON.load(Ordering::Relaxed) {
        &LIGHT
    } else {
        &DARK
    }
}

struct Row {
    title: SharedString,
    artist: SharedString,
    album: SharedString,
    duration: SharedString,
}

/// Ce que le lecteur dit de lui-même (événement « player »).
#[derive(Default, Clone)]
struct Now {
    id: Option<String>,
    position_ms: u64,
    duration_ms: u64,
    playing: bool,
    /// Spectre du son (visualiseur), de 0 à 255 par bande.
    bands: Vec<u8>,
    /// Vitesse à laquelle la position avance (1 : normale).
    rate: f64,
}

/// L'application vue par le lecteur d'echo-core.
struct ProtoHost {
    tracks: Arc<HashMap<String, CoreTrack>>,
    now: Arc<Mutex<Now>>,
    dir: PathBuf,
    settings: Settings,
}

impl Host for ProtoHost {
    fn emit(&self, event: &str, payload: serde_json::Value) {
        if event == "player" {
            let mut now = self.now.lock().unwrap();
            now.id = payload["id"].as_str().map(str::to_string);
            now.position_ms = payload["position_ms"].as_u64().unwrap_or(0);
            now.duration_ms = payload["duration_ms"].as_u64().unwrap_or(0);
            now.playing = payload["playing"].as_bool().unwrap_or(false);
            now.rate = payload["rate"].as_f64().unwrap_or(1.0);
        } else if event == "spectrum" {
            if let Some(list) = payload.as_array() {
                self.now.lock().unwrap().bands = list.iter().filter_map(|v| v.as_u64().map(|n| n.min(255) as u8)).collect();
            }
        } else if event == "player-error" {
            eprintln!("lecteur : {payload}");
        }
    }
    fn track(&self, id: &str) -> Option<CoreTrack> {
        self.tracks.get(id).cloned()
    }
    fn settings(&self) -> Settings {
        self.settings.clone()
    }
    fn config_dir(&self) -> PathBuf {
        self.dir.clone()
    }
    fn track_started(&self, _track: &CoreTrack) {}
    fn playback_changed(&self, _playing: bool, _position_ms: u64) {}
    fn save_progress(&self, _id: String, _position_ms: u64, _playing: bool, _force: bool) {}
}

#[derive(Clone, Copy, PartialEq)]
enum View {
    Listen,
    Library,
    Lyrics,
    Settings,
}

struct Echo {
    view: View,
    /// Vignettes (listes) et pochettes (grande vue) de chaque morceau, si elles existent.
    thumbs: Vec<Option<PathBuf>>,
    covers: Vec<Option<PathBuf>>,
    rows: Vec<Row>,
    ids: Vec<String>,
    index_of: HashMap<String, usize>,
    player: Option<Arc<Player>>,
    now: Arc<Mutex<Now>>,
    /// File d'attente : indices dans `rows`, dans l'ordre de lecture.
    queue: Vec<usize>,
    shuffle: bool,
    /// Recherche : texte saisi, et indices des morceaux qui correspondent.
    query: String,
    visible: Vec<usize>,
    focus: FocusHandle,
    settings: Settings,
    settings_dir: PathBuf,
    core: Arc<HashMap<String, CoreTrack>>,
    /// Paroles du morceau qui joue (fichier .lrc, tags ou cache de recherche d'Écho).
    lyrics_for: Option<String>,
    lyrics: Option<Lyrics>,
}

fn mmss(ms: u64) -> String {
    let s = ms / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

fn home() -> String {
    std::env::var("HOME").unwrap_or_default()
}

/// La bibliothèque d'Écho : lignes à afficher, morceaux du moteur.
fn load_library() -> (Vec<Row>, Vec<CoreTrack>) {
    if let Some(n) = std::env::var("PROTO_N").ok().and_then(|v| v.parse::<usize>().ok()) {
        let rows = (0..n)
            .map(|i| Row {
                title: format!("Titre {i:05}").into(),
                artist: format!("Artiste {:03}", i % 400).into(),
                album: format!("Album {:04}", i % 1500).into(),
                duration: mmss(120_000 + (i as u64 * 977) % 200_000).into(),
            })
            .collect();
        return (rows, Vec::new());
    }
    let dir = PathBuf::from(home()).join(".config/com.echo.player");
    let tracks = echo_core::store::load_cache(&dir).map(|c| c.tracks).unwrap_or_default();
    let rows = tracks
        .iter()
        .map(|t| Row {
            title: t.title.clone().into(),
            artist: t.artist.clone().into(),
            album: t.album.clone().into(),
            duration: mmss(t.duration_ms).into(),
        })
        .collect();
    (rows, tracks)
}

/// Une pochette carrée, ou un aplat de couleur quand il n'y en a pas.
fn cover(path: &Option<PathBuf>, side: f32) -> AnyElement {
    match path {
        // L'image « cover » dépasse de son cadre : le cadre la rogne.
        Some(p) => div()
            .size(px(side))
            .flex_none()
            .rounded_md()
            .overflow_hidden()
            .child(img(p.clone()).size_full().object_fit(ObjectFit::Cover))
            .into_any_element(),
        None => div().size(px(side)).flex_none().rounded_md().bg(rgb(0x4a67d8)).into_any_element(),
    }
}

fn round_button(label: &'static str, big: bool) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_center()
        .size(px(if big { 44.0 } else { 32.0 }))
        .rounded_full()
        .bg(rgb(if big { pal().btn_bg } else { pal().panel }))
        .text_color(rgb(if big { pal().btn_fg } else { pal().text }))
        .child(label)
}

impl Echo {
    /// Charge les paroles quand le morceau change (fichier .lrc, tags, ou cache d'Écho).
    fn refresh_lyrics(&mut self) {
        let id = self.now.lock().unwrap().id.clone();
        if id == self.lyrics_for {
            return;
        }
        self.lyrics = id.as_ref().and_then(|id| self.core.get(id)).and_then(find_lyrics);
        self.lyrics_for = id;
    }

    fn lyrics_view(&self, cx: &mut Context<Self>, current: Option<usize>, now: &Now) -> AnyElement {
        let title = current.map(|i| format!("{} · {}", self.rows[i].title, self.rows[i].artist)).unwrap_or_default();
        let head = div().px_6().pt_5().child(div().text_xl().child("Paroles")).child(div().text_xs().text_color(rgb(pal().muted)).child(title));
        let body: AnyElement = match &self.lyrics {
            Some(Lyrics { synced: Some(lines), .. }) => {
                // La ligne chantée, et quelques-unes autour : elle reste au milieu.
                let cur = lines.iter().rposition(|l| l.ms <= now.position_ms).unwrap_or(0);
                let from = cur.saturating_sub(4);
                let to = (cur + 7).min(lines.len());
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_3()
                    .pt_6()
                    .children((from..to).map(|i| {
                        let Line { ms, text } = lines[i].clone();
                        let dist = i.abs_diff(cur);
                        let color = match dist {
                            0 => pal().accent,
                            1 => pal().near1,
                            2 => pal().near2,
                            _ => pal().far,
                        };
                        div()
                            .id(("ly", i))
                            .cursor_pointer()
                            .text_color(rgb(color))
                            .when(dist == 0, |d| d.text_2xl())
                            .when(dist != 0, |d| d.text_xl())
                            .on_click(cx.listener(move |this, _ev, _window, _cx| {
                                if let Some(p) = &this.player {
                                    p.seek(ms);
                                }
                            }))
                            .child(if text.trim().is_empty() { "♪".to_string() } else { text })
                    }))
                    .into_any_element()
            }
            Some(Lyrics { plain: Some(text), .. }) => div()
                .id("plain")
                .overflow_y_scroll()
                .flex_1()
                .px_6()
                .pt_4()
                .text_color(rgb(pal().text))
                .child(text.clone())
                .into_any_element(),
            Some(Lyrics { instrumental: true, .. }) => div().px_6().pt_6().text_color(rgb(pal().muted)).child("Morceau instrumental").into_any_element(),
            _ => div()
                .px_6()
                .pt_6()
                .text_color(rgb(pal().muted))
                .child("Pas de paroles pour ce morceau (fichier .lrc, tags ou recherche déjà faite dans Écho).")
                .into_any_element(),
        };
        div().flex().flex_col().flex_1().min_w_0().min_h_0().child(head).child(body).into_any_element()
    }

    /// Un réglage a changé : enregistré, appliqué au lecteur, thème mis à jour.
    fn settings_changed(&mut self, cx: &mut Context<Self>) {
        echo_core::store::save_settings(&self.settings_dir, &self.settings);
        LIGHT_ON.store(self.settings.theme == "light", Ordering::Relaxed);
        if let Some(p) = &self.player {
            p.configure(&self.settings);
        }
        cx.notify();
    }

    /// Une rangée de choix (un seul actif).
    fn segments(&self, cx: &mut Context<Self>, group: &'static str, options: &'static [(&'static str, &'static str)], current: String, apply: fn(&mut Settings, &str)) -> impl IntoElement {
        div().flex().gap_1().children(options.iter().enumerate().map(move |(i, (value, label))| {
            let on = *value == current;
            let value = *value;
            div()
                .id((group, i))
                .px_3()
                .py_1()
                .rounded_md()
                .cursor_pointer()
                .border_1()
                .border_color(rgb(if on { pal().accent } else { pal().line }))
                .text_color(rgb(if on { pal().accent } else { pal().muted }))
                .when(on, |d| d.bg(rgb(pal().sel)))
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    apply(&mut this.settings, value);
                    this.settings_changed(cx);
                }))
                .child(*label)
        }))
    }

    /// Un interrupteur.
    fn toggle(&self, cx: &mut Context<Self>, id: &'static str, on: bool, apply: fn(&mut Settings, bool)) -> impl IntoElement {
        div()
            .id(id)
            .cursor_pointer()
            .w(px(40.0))
            .h(px(22.0))
            .rounded_full()
            .p(px(2.0))
            .flex()
            .when(on, |d| d.justify_end())
            .bg(rgb(if on { pal().accent } else { pal().line }))
            .on_click(cx.listener(move |this, _ev, _window, cx| {
                apply(&mut this.settings, !on);
                this.settings_changed(cx);
            }))
            .child(div().size(px(18.0)).rounded_full().bg(rgb(0xffffff)))
    }

    fn setting_row(&self, label: &'static str, hint: &'static str, control: impl IntoElement) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap_4()
            .py_3()
            .border_b_1()
            .border_color(rgb(pal().line))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .child(div().child(label))
                    .child(div().text_xs().text_color(rgb(pal().muted)).child(hint)),
            )
            .child(control)
    }

    fn settings_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let s = &self.settings;
        let heading = |text: &'static str| div().pt_6().pb_1().text_xs().text_color(rgb(pal().muted)).child(text);
        let card = |inner: Vec<AnyElement>| {
            div().flex().flex_col().px_5().rounded_xl().bg(rgb(pal().panel)).border_1().border_color(rgb(pal().line)).children(inner)
        };
        let eq = self.segments(cx, "eq", &[("flat", "Neutre"), ("bass", "Basses"), ("rap", "Rap"), ("vocal", "Voix"), ("treble", "Aigus"), ("acoustic", "Acoustique")], s.eq.clone(), |s, v| s.eq = v.into());
        let crossfade = self.segments(cx, "xfade", &[("0", "Aucun"), ("3", "3 s"), ("6", "6 s"), ("10", "10 s")], s.crossfade.to_string(), |s, v| s.crossfade = v.parse().unwrap_or(0));
        let speed = self.segments(cx, "speed", &[("0.5", "0,5×"), ("0.75", "0,75×"), ("1", "1×"), ("1.25", "1,25×"), ("1.5", "1,5×"), ("2", "2×")], format!("{}", s.speed), |s, v| s.speed = v.parse().unwrap_or(1.0));
        let reverb = self.segments(cx, "reverb", &[("0", "Aucune"), ("20", "20 %"), ("40", "40 %"), ("60", "60 %"), ("80", "80 %")], s.reverb.to_string(), |s, v| s.reverb = v.parse().unwrap_or(0));
        let skip = self.segments(cx, "skip", &[("5", "5 s"), ("10", "10 s"), ("15", "15 s"), ("30", "30 s")], s.skip_seconds.to_string(), |s, v| s.skip_seconds = v.parse().unwrap_or(10));
        let theme = self.segments(cx, "theme", &[("dark", "Sombre"), ("light", "Clair")], if s.theme == "light" { "light".into() } else { "dark".into() }, |s, v| s.theme = v.into());
        let loudness = self.toggle(cx, "loudness", s.loudness, |s, v| s.loudness = v);
        let linked = self.toggle(cx, "linked", s.pitch_linked, |s, v| s.pitch_linked = v);
        let on_error = self.toggle(cx, "onerror", s.next_on_error, |s, v| s.next_on_error = v);

        div()
            .id("settings")
            .overflow_y_scroll()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .px_6()
            .pb_6()
            .child(div().pt_5().text_xl().child("Réglages"))
            .child(heading("APPARENCE"))
            .child(card(vec![self.setting_row("Thème", "Sombre ou clair", theme).into_any_element()]))
            .child(heading("SON"))
            .child(card(vec![
                self.setting_row("Égaliseur", "Cinq bandes, de 60 Hz à 12 kHz", eq).into_any_element(),
                self.setting_row("Volume égal", "Mêmes niveaux d'un morceau à l'autre, sans saturer", loudness).into_any_element(),
                self.setting_row("Fondu enchaîné", "Durée du fondu entre deux morceaux", crossfade).into_any_element(),
                self.setting_row("Vitesse", "De 0,5× à 2×", speed).into_any_element(),
                self.setting_row("Tonalité liée", "La voix suit la vitesse, comme un disque", linked).into_any_element(),
                self.setting_row("Réverbération", "Mélange plafonné pour ne pas noyer la voix", reverb).into_any_element(),
            ]))
            .child(heading("LECTURE"))
            .child(card(vec![
                self.setting_row("Saut des flèches", "Avancer ou reculer de quelques secondes", skip).into_any_element(),
                self.setting_row("Suivant en cas d'erreur", "Un fichier illisible est passé", on_error).into_any_element(),
            ]))
            .into_any_element()
    }

    fn nav_item(&self, cx: &mut Context<Self>, label: &'static str, view: Option<View>) -> impl IntoElement {
        let active = view.is_some() && view == Some(self.view);
        div()
            .id(label)
            .px_3()
            .py_2()
            .rounded_md()
            .cursor_pointer()
            .text_color(rgb(if active { pal().accent } else { pal().muted }))
            .when(active, |d| d.bg(rgb(pal().sel)))
            .on_click(cx.listener(move |this, _ev, _window, _cx| {
                if let Some(v) = view {
                    this.view = v;
                    // Le spectre n'est calculé que si le visualiseur est à l'écran.
                    if let Some(p) = &this.player {
                        p.visual(v == View::Listen);
                    }
                }
            }))
            .child(label)
    }

    fn queue_ids(&self) -> Vec<String> {
        self.queue.iter().filter_map(|&i| self.ids.get(i).cloned()).collect()
    }

    /// Rang dans la file du morceau qui joue.
    fn current_pos(&self) -> Option<usize> {
        let id = self.now.lock().unwrap().id.clone()?;
        let row = *self.index_of.get(&id)?;
        self.queue.iter().position(|&r| r == row)
    }

    /// Clic dans la bibliothèque : la liste affichée devient la file, et le morceau joue.
    fn play_from_list(&mut self, row: usize) {
        if self.ids.is_empty() {
            return;
        }
        self.queue = self.visible.clone();
        let pos = self.queue.iter().position(|&r| r == row).unwrap_or(0);
        self.play_at(pos);
    }

    /// Clic dans la file : joue ce rang.
    fn play_at(&self, pos: usize) {
        if let Some(player) = &self.player {
            player.play(self.queue_ids(), pos, true, None, self.shuffle, "off".into());
        }
    }

    /// Aléatoire : la liste affichée devient la file, mélangée, et un morceau part au hasard.
    fn play_shuffled(&mut self) {
        if self.ids.is_empty() || self.visible.is_empty() {
            return;
        }
        self.shuffle = true;
        self.queue = self.visible.clone();
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos() as usize)
            .unwrap_or(0);
        self.play_at(seed % self.queue.len());
    }

    /// La file a changé : le lecteur la reprend, le morceau qui joue garde sa place.
    fn queue_changed(&self, hint: usize) {
        let Some(player) = &self.player else { return };
        let ids = self.queue_ids();
        match self.current_pos() {
            Some(cur) => player.queue(ids, cur, self.shuffle, "off".into()),
            None if !ids.is_empty() => player.play(ids.clone(), hint.min(ids.len() - 1), true, None, self.shuffle, "off".into()),
            None => player.set_playing(false),
        }
    }

    fn remove_from_queue(&mut self, pos: usize) {
        if pos < self.queue.len() {
            self.queue.remove(pos);
            self.queue_changed(pos);
        }
    }

    fn move_in_queue(&mut self, pos: usize, delta: isize) {
        let to = pos as isize + delta;
        if to >= 0 && (to as usize) < self.queue.len() {
            self.queue.swap(pos, to as usize);
            self.queue_changed(to as usize);
        }
    }

    /// « Vider » garde seulement le morceau qui joue.
    fn clear_queue(&mut self) {
        let keep = self.current_pos().map(|p| self.queue[p]);
        self.queue.clear();
        if let Some(row) = keep {
            self.queue.push(row);
            self.queue_changed(0);
        }
    }

    /// Scénario automatique (PROTO_SELFTEST=1) : joue des opérations sur la file et la
    /// recherche, et affiche ce que le lecteur en fait. Une étape toutes les 2 secondes.
    fn selftest(&mut self, tick: u32, cx: &mut Context<Self>) {
        let title = |this: &Echo| {
            let id = this.now.lock().unwrap().id.clone();
            id.and_then(|id| this.index_of.get(&id).map(|&r| this.rows[r].title.to_string())).unwrap_or_default()
        };
        match tick {
            1 => {
                if let Some(p) = &self.player {
                    p.volume(0.0, true);
                }
                self.play_from_list(10);
            }
            8 => eprintln!("SELFTEST 1 clic ligne 10 : joue « {} », rang {:?}, file {}", title(self), self.current_pos(), self.queue.len()),
            9 => self.remove_from_queue(0),
            16 => eprintln!("SELFTEST 2 retrait du rang 0 : joue « {} », rang {:?}, file {}", title(self), self.current_pos(), self.queue.len()),
            17 => {
                if let Some(p) = self.current_pos() {
                    self.move_in_queue(p, 1);
                }
            }
            24 => eprintln!("SELFTEST 3 descendre : joue « {} », rang {:?}", title(self), self.current_pos()),
            25 => {
                if let Some(p) = self.current_pos() {
                    self.remove_from_queue(p);
                }
            }
            32 => eprintln!("SELFTEST 4 retrait du morceau qui joue : joue « {} », rang {:?}, file {}", title(self), self.current_pos(), self.queue.len()),
            33 => {
                self.query = "drake".into();
                self.refilter();
            }
            34 => eprintln!("SELFTEST 5 recherche « drake » : {} résultat(s)", self.visible.len()),
            35 => {
                self.query = "KENDRICK lamar".into();
                self.refilter();
            }
            36 => eprintln!("SELFTEST 6 recherche « KENDRICK lamar » : {} résultat(s)", self.visible.len()),
            37 => {
                self.query.clear();
                self.refilter();
                self.clear_queue();
            }
            45 => {
                let (mut synced, mut plain) = (0, 0);
                for t in self.core.values() {
                    match find_lyrics(t) {
                        Some(Lyrics { synced: Some(_), .. }) => synced += 1,
                        Some(Lyrics { plain: Some(_), .. }) => plain += 1,
                        _ => {}
                    }
                }
                eprintln!("SELFTEST 8 paroles trouvées : {synced} synchronisées, {plain} en texte, sur {} morceaux", self.core.len());
            }
            46 => {
                self.settings.speed = 1.5;
                self.settings.eq = "bass".into();
                self.settings.loudness = true;
                self.settings.theme = "light".into();
                self.settings_changed(cx);
            }
            52 => {
                let saved = echo_core::store::load_settings(&self.settings_dir);
                let rate = self.now.lock().unwrap().rate;
                eprintln!(
                    "SELFTEST 9 réglages : vitesse lue par le lecteur {rate}, enregistré eq={} vitesse={} volume égal={} thème={}",
                    saved.eq, saved.speed, saved.loudness, saved.theme
                );
                // On remet les réglages comme avant l'essai.
                self.settings.speed = 1.0;
                self.settings.eq = "flat".into();
                self.settings.loudness = false;
                self.settings.theme = "dark".into();
                self.settings_changed(cx);
            }
            53 => {
                eprintln!("SELFTEST 7 vider : file {}, joue « {} »", self.queue.len(), title(self));
                std::process::exit(0);
            }
            _ => {}
        }
    }

    /// Recalcule les morceaux qui correspondent au texte cherché (sans accents ni majuscules).
    fn refilter(&mut self) {
        if self.query.is_empty() {
            self.visible = (0..self.rows.len()).collect();
            return;
        }
        let needle = echo_core::lyrics::fold(&self.query);
        self.visible = (0..self.rows.len())
            .filter(|&i| {
                let r = &self.rows[i];
                echo_core::lyrics::fold(&format!("{} {} {}", r.title, r.artist, r.album)).contains(&needle)
            })
            .collect();
    }

    /// La bibliothèque (ou le résultat de la recherche), virtualisée.
    fn track_list(&self, cx: &mut Context<Self>, id: &'static str, current: Option<usize>) -> impl IntoElement {
        uniform_list(
            id,
            self.visible.len(),
            cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
                range
                    .map(|k| {
                        let row = this.visible[k];
                        let t = &this.rows[row];
                        let selected = current == Some(row);
                        div()
                            .id(("row", k))
                            .flex()
                            .items_center()
                            .gap_3()
                            .w_full()
                            .px_6()
                            .h(px(52.0))
                            .cursor_pointer()
                            .when(selected, |d| d.bg(rgb(pal().sel)))
                            .hover(|d| d.bg(rgb(pal().panel)))
                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                this.play_from_list(row);
                                cx.notify();
                            }))
                            .child(div().w(px(32.0)).text_color(rgb(pal().muted)).child(format!("{}", row + 1)))
                            .child(cover(this.thumbs.get(row).unwrap_or(&None), 36.0))
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .flex_col()
                                    .child(div().text_color(rgb(if selected { pal().accent } else { pal().text })).child(t.title.clone()))
                                    .child(div().text_xs().text_color(rgb(pal().muted)).child(t.artist.clone())),
                            )
                            .child(div().flex_1().text_color(rgb(pal().muted)).child(t.album.clone()))
                            .child(div().w(px(60.0)).text_color(rgb(pal().muted)).child(t.duration.clone()))
                    })
                    .collect()
            }),
        )
        .h_full()
    }

    /// La file d'attente : ses morceaux dans l'ordre, avec monter, descendre et retirer.
    fn queue_list(&self, cx: &mut Context<Self>, current: Option<usize>) -> impl IntoElement {
        uniform_list(
            "queue",
            self.queue.len(),
            cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
                range
                    .map(|k| {
                        let row = this.queue[k];
                        let t = &this.rows[row];
                        let selected = current == Some(row);
                        let small = |id: &'static str, label: &'static str, k: usize| {
                            div()
                                .id((id, k))
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(px(28.0))
                                .rounded_md()
                                .cursor_pointer()
                                .text_color(rgb(pal().muted))
                                .hover(|d| d.bg(rgb(pal().line)).text_color(rgb(pal().text)))
                                .child(label)
                        };
                        div()
                            .id(("q", k))
                            .flex()
                            .items_center()
                            .gap_3()
                            .w_full()
                            .px_6()
                            .h(px(52.0))
                            .cursor_pointer()
                            .when(selected, |d| d.bg(rgb(pal().sel)))
                            .hover(|d| d.bg(rgb(pal().panel)))
                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                this.play_at(k);
                                cx.notify();
                            }))
                            .child(div().w(px(32.0)).text_color(rgb(pal().muted)).child(format!("{}", k + 1)))
                            .child(cover(this.thumbs.get(row).unwrap_or(&None), 36.0))
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .flex_col()
                                    .child(div().text_color(rgb(if selected { pal().accent } else { pal().text })).child(t.title.clone()))
                                    .child(div().text_xs().text_color(rgb(pal().muted)).child(t.artist.clone())),
                            )
                            .child(div().w(px(60.0)).text_color(rgb(pal().muted)).child(t.duration.clone()))
                            .child(small("up", "▲", k).on_click(cx.listener(move |this, _ev, _window, cx| {
                                cx.stop_propagation();
                                this.move_in_queue(k, -1);
                                cx.notify();
                            })))
                            .child(small("down", "▼", k).on_click(cx.listener(move |this, _ev, _window, cx| {
                                cx.stop_propagation();
                                this.move_in_queue(k, 1);
                                cx.notify();
                            })))
                            .child(small("del", "✕", k).on_click(cx.listener(move |this, _ev, _window, cx| {
                                cx.stop_propagation();
                                this.remove_from_queue(k);
                                cx.notify();
                            })))
                    })
                    .collect()
            }),
        )
        .h_full()
    }

    fn library_view(&self, cx: &mut Context<Self>, current: Option<usize>) -> AnyElement {
        let header = div()
            .flex()
            .px_6()
            .py_3()
            .gap_3()
            .text_color(rgb(pal().muted))
            .text_xs()
            .child(div().w(px(32.0)).child("#"))
            .child(div().w(px(36.0)))
            .child(div().flex_1().child("TITRE"))
            .child(div().flex_1().child("ALBUM"))
            .child(div().w(px(60.0)).child("DURÉE"));
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .px_6()
                    .pt_5()
                    .pb_2()
                    .child(div().text_xl().child("Bibliothèque"))
                    .child(div().flex_1())
                    .child(
                        div()
                            .w(px(340.0))
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .border_1()
                            .border_color(rgb(if self.query.is_empty() { pal().line } else { pal().accent }))
                            .text_color(rgb(if self.query.is_empty() { pal().muted } else { pal().text }))
                            .child(if self.query.is_empty() {
                                "🔍 Tape pour chercher (Échap efface)".to_string()
                            } else {
                                format!("🔍 {}", self.query)
                            }),
                    ),
            )
            .child(header)
            .child(div().flex_1().min_h_0().child(self.track_list(cx, "tracks", current)))
            .into_any_element()
    }

    fn listen_view(&self, cx: &mut Context<Self>, current: Option<usize>, now: &Now) -> AnyElement {
        let (title, artist, album) = current
            .map(|i| (self.rows[i].title.clone(), self.rows[i].artist.clone(), self.rows[i].album.clone()))
            .unwrap_or(("Rien en cours".into(), "Choisis un morceau dans ta bibliothèque".into(), "".into()));
        let big = current.and_then(|i| self.covers.get(i)).cloned().unwrap_or(None);

        let pill = |label: &'static str| {
            div().px_3().py_2().rounded_md().border_1().border_color(rgb(pal().line)).text_color(rgb(pal().muted)).child(label)
        };
        let card = div()
            .flex()
            .gap_5()
            .p_5()
            .mx_6()
            .rounded_xl()
            .bg(rgb(pal().panel))
            .border_1()
            .border_color(rgb(pal().line))
            .child(cover(&big, 150.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .justify_center()
                    .child(div().text_xs().text_color(rgb(pal().muted)).child("EN COURS DE LECTURE"))
                    .child(div().text_2xl().child(title))
                    .child(div().text_color(rgb(pal().muted)).child(artist))
                    .child(div().text_xs().text_color(rgb(pal().muted)).child(album))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .mt_3()
                            .child(
                                div()
                                    .id("listen-play")
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _ev, _window, _cx| {
                                        let playing = this.now.lock().unwrap().playing;
                                        if let Some(p) = &this.player {
                                            p.set_playing(!playing);
                                        }
                                    }))
                                    .child(round_button(if now.playing { "⏸" } else { "▶" }, true)),
                            )
                            .child(
                                div()
                                    .id("listen-shuffle")
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _ev, _window, cx| {
                                        this.play_shuffled();
                                        cx.notify();
                                    }))
                                    .child(pill("⤮ Aléatoire")),
                            ),
                    ),
            );

        // Visualiseur : une barre par bande, de 3 à 44 px.
        let bars = div().flex().items_end().gap_1().px_6().h(px(48.0)).children((0..32).map(|i| {
            let v = now.bands.get(i).copied().unwrap_or(0) as f32 / 255.0;
            div().flex_1().h(px(3.0 + 41.0 * v)).rounded_sm().bg(rgb(if i < 16 { pal().accent } else { 0x6d5bd0 }))
        }));

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap_4()
            .child(div().px_6().pt_5().text_xl().child("Écouter"))
            .child(card)
            .child(bars)
            .child(
                div()
                    .flex()
                    .items_center()
                    .px_6()
                    .child(div().text_color(rgb(pal().text)).child(format!("File d'attente · {} morceaux", self.queue.len())))
                    .child(div().flex_1())
                    .child(
                        div()
                            .id("clear-queue")
                            .px_3()
                            .py_1()
                            .rounded_md()
                            .cursor_pointer()
                            .text_xs()
                            .text_color(rgb(pal().muted))
                            .border_1()
                            .border_color(rgb(pal().line))
                            .hover(|d| d.text_color(rgb(pal().text)))
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                this.clear_queue();
                                cx.notify();
                            }))
                            .child("Vider"),
                    ),
            )
            .child(div().flex_1().min_h_0().child(self.queue_list(cx, current)))
            .into_any_element()
    }
}

impl Render for Echo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = self.now.lock().unwrap().clone();
        let current = now.id.as_ref().and_then(|id| self.index_of.get(id)).copied();
        let count = self.rows.len();

        let sidebar = div()
            .flex()
            .flex_col()
            .gap_1()
            .w(px(232.0))
            .p_3()
            .bg(rgb(pal().bg))
            .border_r_1()
            .border_color(rgb(pal().line))
            .child(div().px_3().py_2().text_lg().child("Écho"))
            .child(self.nav_item(cx, "Écouter", Some(View::Listen)))
            .child(self.nav_item(cx, "Bibliothèque", Some(View::Library)))
            .child(self.nav_item(cx, "Paroles", Some(View::Lyrics)))
            .child(self.nav_item(cx, "Playlists", None))
            .child(self.nav_item(cx, "Réglages", Some(View::Settings)))
            .child(div().flex_1())
            .child(div().px_3().text_xs().text_color(rgb(pal().muted)).child(if self.visible.len() == count {
                format!("{count} morceaux")
            } else {
                format!("{} / {count} morceaux", self.visible.len())
            }));

        let main = match self.view {
            View::Library => self.library_view(cx, current),
            View::Listen => self.listen_view(cx, current, &now),
            View::Lyrics => self.lyrics_view(cx, current, &now),
            View::Settings => self.settings_view(cx),
        };

        let (title, artist) = current
            .map(|i| (self.rows[i].title.clone(), self.rows[i].artist.clone()))
            .unwrap_or(("Aucun morceau".into(), "".into()));
        let mini = current.and_then(|i| self.thumbs.get(i)).cloned().unwrap_or(None);
        let fraction = if now.duration_ms > 0 { (now.position_ms as f32 / now.duration_ms as f32).clamp(0.0, 1.0) } else { 0.0 };
        let time = format!("{} / {}", mmss(now.position_ms), mmss(now.duration_ms));

        let player = div()
            .flex()
            .items_center()
            .gap_4()
            .h(px(78.0))
            .px_4()
            .bg(rgb(pal().panel))
            .border_t_1()
            .border_color(rgb(pal().line))
            .child(cover(&mini, 42.0))
            .child(
                div()
                    .w(px(220.0))
                    .flex()
                    .flex_col()
                    .child(div().child(title))
                    .child(div().text_xs().text_color(rgb(pal().muted)).child(artist)),
            )
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .child(
                        div()
                            .id("prev")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _ev, _window, _cx| {
                                if let Some(p) = &this.player {
                                    p.step(-1);
                                }
                            }))
                            .child(round_button("⏮", false)),
                    )
                    .child(
                        div()
                            .id("play")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _ev, _window, _cx| {
                                let playing = this.now.lock().unwrap().playing;
                                if let Some(p) = &this.player {
                                    p.set_playing(!playing);
                                }
                            }))
                            .child(round_button(if now.playing { "⏸" } else { "▶" }, true)),
                    )
                    .child(
                        div()
                            .id("next")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _ev, _window, _cx| {
                                if let Some(p) = &this.player {
                                    p.step(1);
                                }
                            }))
                            .child(round_button("⏭", false)),
                    ),
            )
            .child(div().text_xs().text_color(rgb(pal().muted)).child(time))
            .child(
                div()
                    .w(px(220.0))
                    .h(px(4.0))
                    .rounded_full()
                    .bg(rgb(pal().line))
                    .child(div().w(px(220.0 * fraction)).h_full().rounded_full().bg(rgb(pal().accent))),
            );

        if !self.focus.is_focused(window) {
            window.focus(&self.focus);
        }
        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(pal().bg))
            .text_color(rgb(pal().text))
            .text_sm()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _window, cx| {
                let k = &ev.keystroke;
                if k.modifiers.control || k.modifiers.platform || k.modifiers.alt {
                    return;
                }
                let before = this.query.clone();
                match k.key.as_str() {
                    "backspace" => {
                        this.query.pop();
                    }
                    "escape" => this.query.clear(),
                    _ => {
                        if let Some(c) = k.key_char.as_ref().filter(|c| !c.chars().any(char::is_control)) {
                            this.query.push_str(c);
                            this.view = View::Library;
                        }
                    }
                }
                if this.query != before {
                    this.refilter();
                    cx.notify();
                }
            }))
            .child(div().flex().flex_1().min_h_0().child(sidebar).child(main))
            .child(player)
    }
}

/// Paroles d'un morceau : fichier .lrc ou tags, puis le cache des recherches d'Écho.
fn find_lyrics(t: &CoreTrack) -> Option<Lyrics> {
    let found = |l: &Lyrics| l.synced.is_some() || l.plain.is_some() || l.instrumental;
    if let Some(l) = echo_core::lyrics::local(std::path::Path::new(&t.path)).filter(found) {
        return Some(l);
    }
    let cache = PathBuf::from(home()).join(".cache/com.echo.player");
    let q = Query { artist: t.artist.clone(), title: t.title.clone(), album: t.album.clone(), duration_ms: t.duration_ms, video: t.video };
    echo_core::lyrics::cached(&cache, &q).filter(found)
}

/// Vignette et pochette de chaque morceau, lues dans le cache d'Écho (rien n'est créé).
fn cover_paths(tracks: &[CoreTrack]) -> (Vec<Option<PathBuf>>, Vec<Option<PathBuf>>) {
    let dir = PathBuf::from(home()).join(".cache/com.echo.player/covers");
    let mut thumbs = Vec::with_capacity(tracks.len());
    let mut covers = Vec::with_capacity(tracks.len());
    for t in tracks {
        let full = t.cover.as_ref().map(|name| dir.join(name)).filter(|p| p.is_file());
        thumbs.push(full.as_ref().map(|f| echo_core::thumbs::existing(f).unwrap_or_else(|| f.clone())));
        covers.push(full);
    }
    (thumbs, covers)
}

fn main() {
    let (rows, tracks) = load_library();
    let (thumbs, covers) = cover_paths(&tracks);
    let ids: Vec<String> = tracks.iter().map(|t| t.id.clone()).collect();
    let index_of: HashMap<String, usize> = ids.iter().cloned().enumerate().map(|(i, id)| (id, i)).collect();
    let now = Arc::new(Mutex::new(Now::default()));

    // Le lecteur d'Écho, avec cette interface comme hôte (réglages propres au prototype).
    let settings_dir = PathBuf::from(home()).join(".config/com.echo.player-gpui-proto");
    let settings = echo_core::store::load_settings(&settings_dir);
    LIGHT_ON.store(settings.theme == "light", Ordering::Relaxed);
    let core: Arc<HashMap<String, CoreTrack>> = Arc::new(tracks.into_iter().map(|t| (t.id.clone(), t)).collect());
    let player = if core.is_empty() {
        None
    } else {
        let host = ProtoHost {
            tracks: core.clone(),
            now: now.clone(),
            dir: settings_dir.clone(),
            settings: settings.clone(),
        };
        let player = Arc::new(Player::new(Arc::new(host)));
        player.start();
        // PROTO_AUTOPLAY=<numéro> : lance ce morceau, sans son, pour mesurer sans déranger.
        if let Some(n) = std::env::var("PROTO_AUTOPLAY").ok().and_then(|v| v.parse::<usize>().ok()) {
            player.volume(0.0, true);
            player.play(ids.clone(), n, true, None, false, "off".into());
        }
        Some(player)
    };

    Application::new().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1280.0), px(800.0)), cx);
        cx.open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
            move |_, cx| {
                cx.new(|cx| {
                    // L'état du lecteur vient d'un autre fil : on redessine quatre fois par seconde.
                    let selftest = std::env::var_os("PROTO_SELFTEST").is_some();
                    cx.spawn(async move |this, cx| {
                        let mut tick = 0u32;
                        loop {
                            cx.background_executor().timer(Duration::from_millis(250)).await;
                            tick += 1;
                            if this.update(cx, |this: &mut Echo, cx| {
                                this.refresh_lyrics();
                                if selftest {
                                    this.selftest(tick, cx);
                                }
                                cx.notify()
                            }).is_err() {
                                break;
                            }
                        }
                    })
                    .detach();
                    Echo { view: if std::env::var_os("PROTO_LISTEN").is_some() { View::Listen } else { View::Library }, queue: Vec::new(), shuffle: false, query: String::new(), visible: (0..rows.len()).collect(), focus: cx.focus_handle(), settings, settings_dir, core, lyrics_for: None, lyrics: None, thumbs, covers, rows, ids, index_of, player, now }
                })
            },
        )
        .unwrap();
        cx.activate(true);
    });
}
