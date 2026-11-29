//! Statut Discord (Rich Presence) : « Écoute <titre> », avec l'artiste et la
//! progression. Tourne dans son propre fil et se reconnecte si Discord est lancé
//! après Groove ; désactivé, il ne fait rien et ne garde aucune connexion ouverte.

use discord_rich_presence::activity::{Activity, ActivityType, Assets, StatusDisplayType, Timestamps};
use discord_rich_presence::{DiscordIpc, DiscordIpcClient};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Identifiant de l'application Discord de Groove, créée sur le portail développeur
/// de Discord (discord.com/developers/applications). Le nom de l'application est
/// celui que Discord affiche. Vide : le statut Discord reste inactif.
/// La variable d'environnement ECHO_DISCORD_APP_ID le remplace (pour essayer).
pub const APP_ID: &str = "1560984989225586780";

pub fn app_id() -> Option<String> {
    let id = std::env::var("ECHO_DISCORD_APP_ID").unwrap_or_else(|_| APP_ID.to_string());
    let id = id.trim().to_string();
    (!id.is_empty() && id.chars().all(|c| c.is_ascii_digit())).then_some(id)
}

/// Le logo de Groove (l'icône de l'application Discord), en https.
///
/// Discord n'affiche **pas** les `data:` URI en image : l'activité est acceptée par
/// l'IPC puis ignorée en silence (vérifié à l'écran). Il faut une vraie adresse.
const ICON_URL: &str = "https://cdn.discordapp.com/app-icons/1560984989225586780/8058c020abc43f58851e77e99e1331a2.png";

/// Le nom du statut : « Écoute Groove ».
const APP_NAME: &str = "Groove";

#[derive(Clone, Debug)]
pub struct NowPlaying {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub playing: bool,
    /// Pochette en ligne (Discord n'affiche que des adresses https) ; sinon le logo.
    pub cover_url: Option<String>,
}

impl NowPlaying {
    /// Ce qui change l'affichage Discord. La position avance chaque seconde : la
    /// comparer renverrait l'activité en boucle, et Discord ignore alors les mises à
    /// jour trop rapprochées (la présence ne s'affichait jamais).
    fn same_presence(&self, other: &Self) -> bool {
        self.title == other.title
            && self.artist == other.artist
            && self.album == other.album
            && self.duration_ms == other.duration_ms
            && self.playing == other.playing
            && self.cover_url == other.cover_url
    }
}

enum Command {
    Enable(bool),
    Update(Option<NowPlaying>),
}

pub struct Discord {
    tx: Sender<Command>,
}

impl Discord {
    pub fn start(enabled: bool) -> Self {
        let (tx, rx) = channel::<Command>();
        std::thread::Builder::new()
            .name("discord".into())
            .spawn(move || {
                let mut enabled = enabled;
                let mut client: Option<DiscordIpcClient> = None;
                let mut current: Option<NowPlaying> = None;
                let mut dirty = true;
                loop {
                    // Attente d'un ordre ; toutes les 15 s, on retente la connexion si besoin.
                    match rx.recv_timeout(Duration::from_secs(15)) {
                        Ok(Command::Enable(on)) => {
                            enabled = on;
                            dirty = true;
                        }
                        Ok(Command::Update(now)) => {
                            // La position change chaque seconde ; seul un vrai changement
                            // d'affichage mérite un nouvel envoi.
                            let changed = match (&now, &current) {
                                (Some(a), Some(b)) => !a.same_presence(b),
                                (None, None) => false,
                                _ => true,
                            };
                            if changed {
                                current = now;
                                dirty = true;
                            }
                        }
                        Err(RecvTimeoutError::Timeout) => {}
                        Err(RecvTimeoutError::Disconnected) => break,
                    }
                    if !enabled {
                        if let Some(mut c) = client.take() {
                            let _ = c.clear_activity();
                            let _ = c.close();
                        }
                        continue;
                    }
                    let Some(id) = app_id() else { continue };
                    if client.is_none() {
                        let mut c = DiscordIpcClient::new(id);
                        if c.connect().is_ok() {
                            client = Some(c);
                            dirty = true;
                        } else {
                            continue;
                        }
                    }
                    if !dirty {
                        continue;
                    }
                    let ok = match (&mut client, &current) {
                        (Some(c), Some(now)) if now.playing => c.set_activity(activity(now)).is_ok(),
                        (Some(c), _) => c.clear_activity().is_ok(),
                        _ => true,
                    };
                    if ok {
                        dirty = false;
                    } else {
                        // Discord fermé entre-temps : on se reconnectera au prochain tour.
                        client = None;
                    }
                }
            })
            .expect("fil Discord");
        Self { tx }
    }

    pub fn set_enabled(&self, on: bool) {
        let _ = self.tx.send(Command::Enable(on));
    }

    pub fn update(&self, now: Option<NowPlaying>) {
        let _ = self.tx.send(Command::Update(now));
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Le statut tel que Discord l'affiche : titre, artiste, barre de progression.
fn activity(now: &NowPlaying) -> Activity<'_> {
    let start = now_ms() - now.position_ms as i64;
    let mut times = Timestamps::new().start(start);
    if now.duration_ms > 0 {
        times = times.end(start + now.duration_ms as i64);
    }
    let artist = if now.artist.is_empty() { "Unknown artist" } else { now.artist.as_str() };
    // La pochette en grand et le logo de Groove en petit ; sans pochette, le logo seul.
    let mut assets = match now.cover_url.as_deref() {
        Some(url) => Assets::new().large_image(url).small_image(ICON_URL).small_text(APP_NAME),
        None => Assets::new().large_image(ICON_URL),
    };
    if !now.album.is_empty() {
        assets = assets.large_text(now.album.as_str());
    }
    Activity::new()
        .name(APP_NAME)
        .activity_type(ActivityType::Listening)
        .status_display_type(StatusDisplayType::Details)
        .details(clip(&now.title))
        .state(clip(artist))
        .timestamps(times)
        .assets(assets)
}

/// Discord refuse les textes de moins de 2 ou plus de 128 caractères.
fn clip(text: &str) -> String {
    let mut out: String = text.chars().take(127).collect();
    while out.chars().count() < 2 {
        out.push(' ');
    }
    out
}
