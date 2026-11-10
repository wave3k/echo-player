//! Écho en GPUI : la même application que la version Tauri, sans WebKit, sur le moteur
//! echo-core (bibliothèque, tags, pochettes, paroles, lecteur GStreamer).

mod app;
mod assets;
mod browse;
mod browse_ui;
mod edit;
mod embedded;
mod field;
mod overlay;
mod playlists_ui;
mod settings;
mod theme;
mod ui;
mod views;

use app::{AppHost, Dirs, Echo};
use echo_core::player::Player;
use gpui::{prelude::*, px, size, App, Application, Bounds, WindowBounds, WindowOptions};
use std::sync::Arc;
use std::time::Duration;

fn main() {
    Application::new().with_assets(assets::Assets).run(|cx: &mut App| {
        assets::load_fonts(cx);
        let dirs = Dirs::new();
        let bounds = Bounds::centered(None, size(px(1280.0), px(800.0)), cx);
        cx.open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
            move |_, cx| {
                cx.new(|cx| {
                    let echo = Echo::load(cx, dirs, |core, now, dirs, settings| {
                        let host = AppHost { tracks: core, now, dir: dirs.config.clone(), settings: settings.clone() };
                        let player = Arc::new(Player::new(Arc::new(host)));
                        player.start();
                        Some(player)
                    });
                    // L'état du lecteur vient d'un autre fil : on redessine souvent quand le
                    // visualiseur bouge, rarement sinon.
                    cx.spawn(async move |this, cx| loop {
                        let fast = this
                            .update(cx, |this: &mut Echo, cx| {
                                this.refresh_lyrics();
                                this.expire_toast();
                                this.smooth_spectrum();
                                cx.notify();
                                this.view == app::View::Listen && this.settings.visualizer != "off" && this.now.lock().unwrap().playing
                            })
                            .unwrap_or(false);
                        cx.background_executor().timer(Duration::from_millis(if fast { 33 } else { 250 })).await;
                    })
                    .detach();
                    echo
                })
            },
        )
        .unwrap();
        cx.activate(true);
    });
}
