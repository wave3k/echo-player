//! Écho en GPUI : la même application que la version Tauri, sans WebKit, sur le moteur
//! echo-core (bibliothèque, tags, pochettes, paroles, lecteur GStreamer).

#![allow(clippy::too_many_arguments, clippy::needless_range_loop, clippy::type_complexity, clippy::unnecessary_sort_by)]

mod app;
mod assets;
mod background;
mod browse;
mod browse_ui;
mod edit;
mod embedded;
mod field;
mod sound;
mod help;
mod dups;
mod covers_ui;
mod overlay;
mod lyrics_ui;
mod motion;
mod pages;
mod search_ui;
mod photos;
mod playlists_ui;
mod services;
mod settings;
mod sysact;
mod theme;
mod tray;
mod ui;
mod views;

use app::{AppHost, Dirs, Echo};
use echo_core::player::Player;
use gpui::{prelude::*, px, size, App, Application, Bounds, WindowBounds, WindowOptions};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

/// Une seule fenêtre d'Écho : une deuxième ouverture réveille la première puis s'efface.
/// Renvoie le drapeau « montre-toi » de la première instance, ou `None` quand on est la seconde.
fn single_instance() -> Option<Arc<AtomicBool>> {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::{UnixListener, UnixStream};
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let path = dir.join("groove.sock");
    if std::env::var("ECHO_MULTI").is_ok() {
        return Some(Arc::new(AtomicBool::new(false)));
    }
    if let Ok(mut s) = UnixStream::connect(&path) {
        let _ = s.write_all(b"raise\n");
        return None;
    }
    let _ = std::fs::remove_file(&path);
    let raise = Arc::new(AtomicBool::new(false));
    if let Ok(listener) = UnixListener::bind(&path) {
        let flag = raise.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut line = String::new();
                if BufReader::new(stream).read_line(&mut line).is_ok() {
                    flag.store(true, std::sync::atomic::Ordering::SeqCst);
                }
            }
        });
    }
    Some(raise)
}

/// La fenêtre d'Écho. Son bouton de fermeture quitte, demande d'abord, ou range la fenêtre
/// dans la barre du système (réglage « Quand je ferme la fenêtre »).
fn open_main(cx: &mut App, root: impl FnOnce(&mut gpui::Window, &mut App) -> gpui::Entity<Echo> + 'static) {
    let bounds = Bounds::centered(None, size(px(1280.0), px(800.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        // Sans titre ni identifiant, le compositeur traite la fenêtre comme anonyme :
        // pas de nom dans la barre des tâches, et les règles de fenêtre ne s'appliquent pas.
        titlebar: Some(gpui::TitlebarOptions { title: Some("Groove".into()), ..Default::default() }),
        app_id: Some("groove".into()),
        window_min_size: Some(size(px(1100.0), px(720.0))),
        ..Default::default()
    };
    cx.open_window(options, move |window, cx| {
        // Certains compositeurs ignorent le titre des options : on le repose une fois la fenêtre là.
        window.set_window_title("Groove");
        let entity = root(window, cx);
        let closing = entity.clone();
        window.on_window_should_close(cx, move |_window, cx| closing.update(cx, |this: &mut Echo, cx| this.close_requested(cx)));
        entity
    })
    .unwrap();
    cx.activate(true);
}

fn main() {
    let Some(raise) = single_instance() else { return };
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
        open_main(cx, move |_window, cx| {
                cx.new(|cx| {
                    let echo = Echo::load(cx, dirs, services, quit, raise, |shared, now, dirs, settings| {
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
                                this.refresh_lyrics(cx);
                                this.expire_toast();
                                this.persist_progress();
                                this.count_listening();
                                this.pump_frames(cx);
                                this.pump_photos(cx);
                                if this.quit.load(std::sync::atomic::Ordering::SeqCst) {
                                    cx.quit();
                                }
                                if this.dirty.swap(false, std::sync::atomic::Ordering::SeqCst) {
                                    this.rescan(cx);
                                }
                                this.smooth_spectrum();
                                // L'écran des paroles a besoin d'images régulières : le
                                // défilement vers la ligne chantée y est interpolé.
                                let lyrics_moving = this.tick_lyrics();
                                cx.notify();
                                (this.view == app::View::Library && this.settings.visualizer != "off" && this.now.lock().unwrap().playing)
                                    || (this.lyrics_open && (lyrics_moving || this.now.lock().unwrap().playing))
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
        });
        // Plus aucune fenêtre : Écho s'arrête.
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        cx.activate(true);
    });
}
