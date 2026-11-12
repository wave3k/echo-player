//! Écho en GPUI : la même application que la version Tauri, sans WebKit, sur le moteur
//! echo-core (bibliothèque, tags, pochettes, paroles, lecteur GStreamer).

mod app;
mod assets;
mod browse;
mod browse_ui;
mod edit;
mod embedded;
mod field;
mod minimal;
mod compact;
mod sheet;
mod sound;
mod help;
mod dups;
mod covers_ui;
mod overlay;
mod playlists_ui;
mod services;
mod settings;
mod sysact;
mod theme;
mod ui;
mod views;

use app::{AppHost, Dirs, Echo};
use echo_core::player::Player;
use gpui::{prelude::*, px, size, App, Application, Bounds, WindowBounds, WindowOptions};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

fn main() {
    Application::new().with_assets(assets::Assets).run(|cx: &mut App| {
        assets::load_fonts(cx);
        let dirs = Dirs::new();
        // Touches média du système : elles pilotent le lecteur, dont la place est remplie plus bas.
        let player_slot: Arc<OnceLock<Arc<Player>>> = Arc::new(OnceLock::new());
        let quit = Arc::new(AtomicBool::new(false));
        let mpris = {
            let (slot, quit) = (player_slot.clone(), quit.clone());
            echo_core::mpris::Mpris::new(move |label| match label.as_str() {
                "quit" => quit.store(true, std::sync::atomic::Ordering::SeqCst),
                "raise" => {}
                action => {
                    if let Some(p) = slot.get() {
                        p.media_control(action);
                    }
                }
            })
        };
        let discord_on = echo_core::store::load_settings(&dirs.config).discord;
        let services = Arc::new(services::Services::new(mpris, discord_on));
        let services_for_host = services.clone();
        let bounds = Bounds::centered(None, size(px(1280.0), px(800.0)), cx);
        cx.open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
            move |_, cx| {
                cx.new(|cx| {
                    let echo = Echo::load(cx, dirs, services, quit, |shared, now, dirs, settings| {
                        let host = AppHost { services: services_for_host, tracks: shared, now, dir: dirs.config.clone(), settings: settings.clone() };
                        let player = Arc::new(Player::new(Arc::new(host)));
                        player.start();
                        let _ = player_slot.set(player.clone());
                        Some(player)
                    });
                    // L'état du lecteur vient d'un autre fil : on redessine souvent quand le
                    // visualiseur bouge, rarement sinon.
                    cx.spawn(async move |this, cx| loop {
                        let fast = this
                            .update(cx, |this: &mut Echo, cx| {
                                this.refresh_lyrics();
                                this.expire_toast();
                                if this.quit.load(std::sync::atomic::Ordering::SeqCst) {
                                    cx.quit();
                                }
                                if this.dirty.swap(false, std::sync::atomic::Ordering::SeqCst) {
                                    this.rescan(cx);
                                }
                                this.smooth_spectrum();
                                cx.notify();
                                this.view == app::View::Listen && this.settings.visualizer != "off" && this.now.lock().unwrap().playing
                            })
                            .unwrap_or(false);
                        cx.background_executor().timer(Duration::from_millis(if fast { 33 } else { 250 })).await;
                    })
                    .detach();
                    // Au démarrage : la bibliothèque est relue (réglage « Actualiser au démarrage ») ou
                    // créée si elle est vide ; la surveillance des dossiers suit.
                    let mut echo = echo;
                    if echo.settings.refresh_on_start || echo.items.is_empty() {
                        echo.rescan(cx);
                    } else {
                        echo.start_watch();
                    }
                    echo
                })
            },
        )
        .unwrap();
        cx.activate(true);
    });
}
