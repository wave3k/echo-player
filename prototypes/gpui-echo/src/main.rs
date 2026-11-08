//! Prototype GPUI d'Écho : sert à comparer la mémoire avec la version Tauri/WebKit.
//! Contenu : menu de gauche, liste virtualisée de la bibliothèque, barre de lecture.
//! Pas de son : seule l'interface est mesurée. `PROTO_N=50000` simule une grosse bibliothèque.

use gpui::{
    div, prelude::*, px, rgb, size, uniform_list, App, Application, Bounds, Context, SharedString,
    Window, WindowBounds, WindowOptions,
};

const BG: u32 = 0x0c0d12;
const PANEL: u32 = 0x10111a;
const LINE: u32 = 0x1c1d28;
const TEXT: u32 = 0xe8e9ee;
const MUTED: u32 = 0x8b8d99;
const ACCENT: u32 = 0x38bdf8;

struct Track {
    title: SharedString,
    artist: SharedString,
    album: SharedString,
    duration: SharedString,
}

struct Echo {
    tracks: Vec<Track>,
    current: Option<usize>,
    playing: bool,
}

fn mmss(ms: u64) -> String {
    let s = ms / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

fn load_tracks() -> Vec<Track> {
    if let Some(n) = std::env::var("PROTO_N").ok().and_then(|v| v.parse::<usize>().ok()) {
        return (0..n)
            .map(|i| Track {
                title: format!("Titre {i:05}").into(),
                artist: format!("Artiste {:03}", i % 400).into(),
                album: format!("Album {:04}", i % 1500).into(),
                duration: mmss(120_000 + (i as u64 * 977) % 200_000).into(),
            })
            .collect();
    }
    let path = std::env::var("HOME").unwrap_or_default() + "/.config/com.echo.player/library.json";
    let Ok(text) = std::fs::read_to_string(&path) else { return Vec::new() };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else { return Vec::new() };
    json["tracks"]
        .as_array()
        .map(|list| {
            list.iter()
                .map(|t| {
                    let s = |k: &str| t[k].as_str().unwrap_or("").to_string();
                    Track {
                        title: s("title").into(),
                        artist: s("artist").into(),
                        album: s("album").into(),
                        duration: mmss(t["duration_ms"].as_u64().unwrap_or(0)).into(),
                    }
                })
                .collect()
        })
        .unwrap_or_default()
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
        let now = self.current.and_then(|i| self.tracks.get(i)).map(|t| (t.title.clone(), t.artist.clone()));
        let count = self.tracks.len();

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
            cx.processor(|this, range: std::ops::Range<usize>, _window, cx| {
                range
                    .map(|ix| {
                        let t = &this.tracks[ix];
                        let selected = this.current == Some(ix);
                        div()
                            .id(ix)
                            .flex()
                            .items_center()
                            .px_6()
                            .h(px(48.0))
                            .cursor_pointer()
                            .when(selected, |d| d.bg(rgb(0x10202c)))
                            .hover(|d| d.bg(rgb(PANEL)))
                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                this.current = Some(ix);
                                this.playing = true;
                                cx.notify();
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

        let (title, artist) = now.unwrap_or(("Aucun morceau".into(), "".into()));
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
                    .child(round_button("⏮", false))
                    .child(
                        div()
                            .id("play")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                this.playing = !this.playing;
                                cx.notify();
                            }))
                            .child(round_button(if self.playing { "⏸" } else { "▶" }, true)),
                    )
                    .child(round_button("⏭", false)),
            )
            .child(div().w(px(220.0)).h(px(4.0)).rounded_full().bg(rgb(LINE)).child(div().w(px(70.0)).h_full().rounded_full().bg(rgb(ACCENT))));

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
    Application::new().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1280.0), px(800.0)), cx);
        cx.open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
            |_, cx| cx.new(|_| Echo { tracks: load_tracks(), current: None, playing: false }),
        )
        .unwrap();
        cx.activate(true);
    });
}
