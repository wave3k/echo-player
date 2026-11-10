//! Les services d'arrière-plan : touches média du système (MPRIS) et statut Discord.

use echo_core::discord::{Discord, NowPlaying};
use echo_core::library::Track;
use echo_core::mpris::Mpris;
use std::collections::HashMap;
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
}

impl Services {
    pub fn new(mpris: Mpris, discord_on: bool) -> Self {
        Services { mpris: Mutex::new(mpris), discord: Discord::start(discord_on), now: Mutex::new(None), covers: Mutex::new(HashMap::new()), discord_on: Mutex::new(discord_on) }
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

    /// Un morceau démarre : touches média et Discord.
    pub fn track_started(self: &std::sync::Arc<Self>, t: &Track) {
        if let Ok(mut m) = self.mpris.lock() {
            m.set_metadata(&t.title, &t.artist, &t.album, None, Some(Duration::from_millis(t.duration_ms)));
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
        self.push_discord(|now| {
            if let Some(n) = now {
                n.playing = playing;
                n.position_ms = position_ms;
            }
        });
    }
}
