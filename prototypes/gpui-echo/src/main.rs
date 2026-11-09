//! Prototype GPUI d'Écho : l'interface GPUI branchée sur le vrai moteur (echo-core) :
//! la bibliothèque d'Écho, et son lecteur audio GStreamer (lecture, pause, suivant, précédent).
//! `PROTO_N=50000` simule une grosse bibliothèque, sans son, pour mesurer la mémoire.

use echo_core::library::Track as CoreTrack;
use echo_core::player::{Host, Player};
use gpui::{
    div, prelude::*, px, rgb, size, uniform_list, App, Application, Bounds, Context, SharedString,
    Window, WindowBounds, WindowOptions,
};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const BG: u32 = 0x0c0d12;
const PANEL: u32 = 0x10111a;
const LINE: u32 = 0x1c1d28;
const TEXT: u32 = 0xe8e9ee;
const MUTED: u32 = 0x8b8d99;
const ACCENT: u32 = 0x38bdf8;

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
}

/// L'application vue par le lecteur d'echo-core.
struct ProtoHost {
    tracks: HashMap<String, CoreTrack>,
    now: Arc<Mutex<Now>>,
    dir: PathBuf,
}

impl Host for ProtoHost {
    fn emit(&self, event: &str, payload: serde_json::Value) {
        if event == "player" {
            let mut now = self.now.lock().unwrap();
            now.id = payload["id"].as_str().map(str::to_string);
            now.position_ms = payload["position_ms"].as_u64().unwrap_or(0);
            now.duration_ms = payload["duration_ms"].as_u64().unwrap_or(0);
            now.playing = payload["playing"].as_bool().unwrap_or(false);
        } else if event == "player-error" {
            eprintln!("lecteur : {payload}");
        }
    }
    fn track(&self, id: &str) -> Option<CoreTrack> {
        self.tracks.get(id).cloned()
    }
    fn settings(&self) -> echo_core::store::Settings {
        echo_core::store::Settings::default()
    }
    fn config_dir(&self) -> PathBuf {
        self.dir.clone()
    }
    fn track_started(&self, _track: &CoreTrack) {}
    fn playback_changed(&self, _playing: bool, _position_ms: u64) {}
    fn save_progress(&self, _id: String, _position_ms: u64, _playing: bool, _force: bool) {}
}

struct Echo {
    rows: Vec<Row>,
    ids: Vec<String>,
    index_of: HashMap<String, usize>,
    player: Option<Arc<Player>>,
    now: Arc<Mutex<Now>>,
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

fn nav_item(label: &'static str, active: bool) -> impl IntoElement {
    div()
        .px_3()
        .py_2()
        .rounded_md()
        .text_color(rgb(if active { ACCENT } else { MUTED }))
        .when(active, |d| d.bg(rgb(0x10202c)))
        .child(label)
}

fn round_button(label: &'static str, big: bool) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_center()
        .size(px(if big { 44.0 } else { 32.0 }))
        .rounded_full()
        .bg(rgb(if big { 0xf3f4f8 } else { PANEL }))
        .text_color(rgb(if big { BG } else { TEXT }))
        .child(label)
}

impl Render for Echo {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = self.now.lock().unwrap().clone();
        let current = now.id.as_ref().and_then(|id| self.index_of.get(id)).copied();
        let count = self.rows.len();

        let sidebar = div()
            .flex()
            .flex_col()
            .gap_1()
            .w(px(232.0))
            .p_3()
            .bg(rgb(BG))
            .border_r_1()
            .border_color(rgb(LINE))
            .child(div().px_3().py_2().text_lg().child("Écho"))
            .child(nav_item("Écouter", false))
            .child(nav_item("Bibliothèque", true))
            .child(nav_item("Playlists", false))
            .child(nav_item("Réglages", false))
            .child(div().flex_1())
            .child(div().px_3().text_xs().text_color(rgb(MUTED)).child(format!("{count} morceaux")));

        let header = div()
            .flex()
            .px_6()
            .py_3()
            .text_color(rgb(MUTED))
            .text_xs()
            .child(div().w(px(48.0)).child("#"))
            .child(div().flex_1().child("TITRE"))
            .child(div().flex_1().child("ALBUM"))
            .child(div().w(px(60.0)).child("DURÉE"));

        let list = uniform_list(
            "tracks",
            count,
            cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
                range
                    .map(|ix| {
                        let t = &this.rows[ix];
                        let selected = current == Some(ix);
                        div()
                            .id(ix)
                            .flex()
                            .items_center()
                            .px_6()
                            .h(px(48.0))
                            .cursor_pointer()
                            .when(selected, |d| d.bg(rgb(0x10202c)))
                            .hover(|d| d.bg(rgb(PANEL)))
                            .on_click(cx.listener(move |this, _ev, _window, _cx| {
                                if let Some(player) = &this.player {
                                    player.play(this.ids.clone(), ix, true, None, false, "off".into());
                                }
                            }))
                            .child(div().w(px(48.0)).text_color(rgb(MUTED)).child(format!("{}", ix + 1)))
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .flex_col()
                                    .child(div().text_color(rgb(if selected { ACCENT } else { TEXT })).child(t.title.clone()))
                                    .child(div().text_xs().text_color(rgb(MUTED)).child(t.artist.clone())),
                            )
                            .child(div().flex_1().text_color(rgb(MUTED)).child(t.album.clone()))
                            .child(div().w(px(60.0)).text_color(rgb(MUTED)).child(t.duration.clone()))
                    })
                    .collect()
            }),
        )
        .h_full();

        let main = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(div().px_6().pt_5().pb_2().text_xl().child("Bibliothèque"))
            .child(header)
            .child(div().flex_1().min_h_0().child(list));

        let (title, artist) = current
            .map(|i| (self.rows[i].title.clone(), self.rows[i].artist.clone()))
            .unwrap_or(("Aucun morceau".into(), "".into()));
        let fraction = if now.duration_ms > 0 { (now.position_ms as f32 / now.duration_ms as f32).clamp(0.0, 1.0) } else { 0.0 };
        let time = format!("{} / {}", mmss(now.position_ms), mmss(now.duration_ms));

        let player = div()
            .flex()
            .items_center()
            .gap_4()
            .h(px(78.0))
            .px_4()
            .bg(rgb(PANEL))
            .border_t_1()
            .border_color(rgb(LINE))
            .child(div().size(px(42.0)).rounded_md().bg(rgb(0x4a67d8)))
            .child(
                div()
                    .w(px(220.0))
                    .flex()
                    .flex_col()
                    .child(div().child(title))
                    .child(div().text_xs().text_color(rgb(MUTED)).child(artist)),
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
            .child(div().text_xs().text_color(rgb(MUTED)).child(time))
            .child(
                div()
                    .w(px(220.0))
                    .h(px(4.0))
                    .rounded_full()
                    .bg(rgb(LINE))
                    .child(div().w(px(220.0 * fraction)).h_full().rounded_full().bg(rgb(ACCENT))),
            );

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .text_sm()
            .child(div().flex().flex_1().min_h_0().child(sidebar).child(main))
            .child(player)
    }
}

fn main() {
    let (rows, tracks) = load_library();
    let ids: Vec<String> = tracks.iter().map(|t| t.id.clone()).collect();
    let index_of: HashMap<String, usize> = ids.iter().cloned().enumerate().map(|(i, id)| (id, i)).collect();
    let now = Arc::new(Mutex::new(Now::default()));

    // Le lecteur d'Écho, avec cette interface comme hôte (réglages propres au prototype).
    let player = if tracks.is_empty() {
        None
    } else {
        let host = ProtoHost {
            tracks: tracks.into_iter().map(|t| (t.id.clone(), t)).collect(),
            now: now.clone(),
            dir: PathBuf::from(home()).join(".config/com.echo.player-gpui-proto"),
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
                    cx.spawn(async move |this, cx| loop {
                        cx.background_executor().timer(Duration::from_millis(250)).await;
                        if this.update(cx, |_, cx| cx.notify()).is_err() {
                            break;
                        }
                    })
                    .detach();
                    Echo { rows, ids, index_of, player, now }
                })
            },
        )
        .unwrap();
        cx.activate(true);
    });
}
