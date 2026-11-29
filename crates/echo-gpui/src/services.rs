//! Les services d'arrière-plan : touches média du système (MPRIS) et statut Discord.

use echo_core::discord::{Discord, NowPlaying};
use echo_core::library::Track;
use echo_core::mpris::Mpris;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

pub struct Services {
    pub mpris: Mutex<Mpris>,
    pub discord: Discord,
    /// Ce qui joue, pour Discord.
    now: Mutex<Option<NowPlaying>>,
    /// Pochettes en ligne déjà cherchées pour Discord : (artiste, titre) → adresse.
    covers: Mutex<HashMap<(String, String), Option<String>>>,
    pub discord_on: Mutex<bool>,
    /// Notification du système à chaque nouveau morceau, quand la fenêtre n'est pas au premier plan.
    pub notify: AtomicBool,
    pub window_active: AtomicBool,
    /// Dossiers où chercher la pochette d'un morceau (pour l'icône de la notification).
    pub cover_dirs: Mutex<Vec<PathBuf>>,
    pub tray: Mutex<Option<ksni::blocking::Handle<crate::tray::EchoTray>>>,
    /// Message du moteur à montrer à l'utilisateur (erreur de lecture, fichier disparu).
    /// Le lecteur vit dans son propre fil : il dépose ici, l'interface relève.
    pub pending_toast: Mutex<Option<String>>,
}

impl Services {
    pub fn new(mpris: Mpris, discord_on: bool) -> Self {
        Services { mpris: Mutex::new(mpris), discord: Discord::start(discord_on), now: Mutex::new(None), covers: Mutex::new(HashMap::new()), discord_on: Mutex::new(discord_on), notify: AtomicBool::new(false), window_active: AtomicBool::new(true), cover_dirs: Mutex::new(Vec::new()), tray: Mutex::new(None), pending_toast: Mutex::new(None) }
    }

    /// L'icône dans la barre du système suit le réglage.
    pub fn set_tray(&self, on: bool, player: Option<std::sync::Arc<echo_core::player::Player>>, raise: std::sync::Arc<AtomicBool>, quit: std::sync::Arc<AtomicBool>) {
        let Ok(mut slot) = self.tray.lock() else { return };
        match (on, slot.is_some()) {
            (true, false) => *slot = crate::tray::start(player, raise, quit),
            (false, true) => {
                if let Some(h) = slot.take() {
                    h.shutdown();
                }
            }
            _ => {}
        }
    }

    pub fn set_discord(&self, on: bool) {
        *self.discord_on.lock().unwrap() = on;
        self.discord.set_enabled(on);
    }

    fn push_discord(&self, change: impl FnOnce(&mut Option<NowPlaying>)) {
        let mut now = self.now.lock().unwrap();
        change(&mut now);
        self.discord.update(now.clone());
    }

    fn notify_track(&self, t: &Track) {
        if !self.notify.load(Ordering::Relaxed) || self.window_active.load(Ordering::Relaxed) || t.title.is_empty() {
            return;
        }
        let icon = t
            .cover
            .as_ref()
            .and_then(|name| self.cover_dirs.lock().ok().and_then(|d| d.iter().map(|dir| dir.join(name)).find(|p| p.is_file())))
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| "audio-x-generic".to_string());
        let body = if t.artist.is_empty() { t.album.clone() } else { t.artist.clone() };
        let _ = std::process::Command::new("notify-send")
            .args(["-a", "Groove", "-i", &icon, "-h", "string:x-canonical-private-synchronous:echo-track", &t.title, &body])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
    }

    /// Un morceau démarre : touches média, Discord et notification.
    pub fn track_started(self: &std::sync::Arc<Self>, t: &Track) {
        self.notify_track(t);
        // La pochette locale, si le fichier existe, pour le widget média du bureau.
        let art = t
            .cover
            .as_ref()
            .and_then(|name| self.cover_dirs.lock().ok().and_then(|d| d.iter().map(|dir| dir.join(name)).find(|p| p.is_file())))
            .map(|p| format!("file://{}", p.display()));
        if let Ok(mut m) = self.mpris.lock() {
            m.set_metadata(&t.title, &t.artist, &t.album, art, Some(Duration::from_millis(t.duration_ms)));
        }
        let (title, artist, album, duration_ms, video) = (t.title.clone(), t.artist.clone(), t.album.clone(), t.duration_ms, t.video);
        let key = (artist.clone(), title.clone());
        let cached = self.covers.lock().ok().and_then(|m| m.get(&key).cloned()).flatten();
        self.push_discord(|now| {
            *now = if title.is_empty() {
                None
            } else {
                let playing = now.as_ref().map(|n| n.playing).unwrap_or(false);
                Some(NowPlaying { title: title.clone(), artist: artist.clone(), album, position_ms: 0, duration_ms, playing, cover_url: cached.clone() })
            };
        });
        let wanted = *self.discord_on.lock().unwrap() && !title.is_empty() && self.covers.lock().map(|m| !m.contains_key(&key)).unwrap_or(false);
        if wanted {
            let me = self.clone();
            std::thread::spawn(move || {
                let url = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .ok()
                    .and_then(|rt| rt.block_on(echo_core::covers_online::public_cover_url(&artist, &title, duration_ms, video)));
                if let Ok(mut map) = me.covers.lock() {
                    map.insert((artist.clone(), title.clone()), url.clone());
                }
                me.push_discord(|now| {
                    if let Some(n) = now.as_mut().filter(|n| n.title == title && n.artist == artist) {
                        n.cover_url = url;
                    }
                });
            });
        }
    }

    pub fn playback_changed(&self, playing: bool, position_ms: u64) {
        if let Ok(mut m) = self.mpris.lock() {
            m.set_playback(playing, Some(Duration::from_millis(position_ms)));
        }
        // L'état de lecture compte pour Discord : `Started` arrive *avant* `Playback`,
        // donc au moment du morceau `playing` est encore faux. Sans repousser l'info ici,
        // l'activité restait vide jusqu'au morceau suivant.
        self.push_discord(|now| {
            if let Some(n) = now {
                n.playing = playing;
                n.position_ms = position_ms;
            }
        });
    }
}
