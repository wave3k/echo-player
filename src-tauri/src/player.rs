//! Lecteur audio d'Écho sous Linux : le moteur (GStreamer) vit dans `echo_core::player` ;
//! ce module le branche à Tauri (événements vers la page, état de l'app, commandes).

use echo_core::library::Track;
use echo_core::player::{Caps, Host, Player as Engine, Snapshot};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};

/// Le lecteur partagé, rangé dans l'état de Tauri.
pub type Player = Arc<Engine>;

/// L'application vue par le lecteur.
struct TauriHost(AppHandle);

impl Host for TauriHost {
    fn emit(&self, event: &str, payload: serde_json::Value) {
        let _ = self.0.emit(event, payload);
    }

    fn track(&self, id: &str) -> Option<Track> {
        let mut track = {
            let state = self.0.state::<crate::AppData>();
            let data = state.0.lock().unwrap();
            data.tracks.iter().find(|t| t.id == id).cloned()?
        };
        let overrides = self.0.state::<crate::AppOverrides>();
        track.gain_db = overrides.0.lock().unwrap().get(id).and_then(|o| o.gain_db).unwrap_or(0.0);
        Some(track)
    }

    fn settings(&self) -> echo_core::store::Settings {
        self.0.state::<crate::AppSettings>().0.lock().unwrap().clone()
    }

    fn config_dir(&self) -> PathBuf {
        crate::config_dir(&self.0)
    }

    fn track_started(&self, track: &Track) {
        crate::announce_track(&self.0, track);
    }

    fn playback_changed(&self, playing: bool, position_ms: u64) {
        crate::playback_changed(&self.0, playing, position_ms);
    }

    fn save_progress(&self, id: String, position_ms: u64, playing: bool, force: bool) {
        crate::save_progress_impl(&self.0, Some(id), position_ms, playing, force);
    }
}

/// Crée le lecteur, à ranger dans l'état de Tauri.
pub fn create(app: &AppHandle) -> Player {
    Arc::new(Engine::new(Arc::new(TauriHost(app.clone()))))
}

fn player(app: &AppHandle) -> Option<Player> {
    app.try_state::<Player>().map(|p| p.inner().clone())
}

/// Vrai si le lecteur du cœur est en service (sinon, la page lit elle-même).
pub fn available(app: &AppHandle) -> bool {
    player(app).is_some_and(|p| p.available())
}

/// Démarre le fil « lecteur » (si le lecteur est en service).
pub fn start(app: &AppHandle) {
    if let Some(p) = player(app) {
        p.start();
    }
}

/// Réglages du son modifiés.
pub fn configure(app: &AppHandle, settings: &echo_core::store::Settings) {
    if let Some(p) = player(app) {
        p.configure(settings);
    }
}

/// Touches média, icône de la barre et widget du bureau. Faux : action inconnue ici.
pub fn media_control(app: &AppHandle, action: &str) -> bool {
    let Some(p) = player(app) else { return false };
    if !p.available() {
        return false;
    }
    if action == "quit" {
        p.save_now();
        app.exit(0);
        return true;
    }
    p.media_control(action)
}

/// Position du moment enregistrée (à la fermeture d'Écho).
pub fn save_now(app: &AppHandle) {
    if let Some(p) = player(app) {
        p.save_now();
    }
}

/// La page va disparaître (fenêtre rangée dans la barre) : plus de spectre à calculer.
pub fn visual_off(app: &AppHandle) {
    if let Some(p) = player(app) {
        p.visual(false);
    }
}

/// Volume d'un morceau changé : appliqué tout de suite s'il joue.
pub fn track_gain(app: &AppHandle, id: String, db: f32) {
    if let Some(p) = player(app) {
        p.track_gain(id, db);
    }
}

/* ---------------- commandes de la page ---------------- */

#[tauri::command]
pub fn player_play(app: AppHandle, ids: Vec<String>, index: usize, autoplay: bool, start_ms: Option<u64>, shuffle: bool, repeat: String) {
    if let Some(p) = player(&app) {
        p.play(ids, index, autoplay, start_ms, shuffle, repeat);
    }
}

#[tauri::command]
pub fn player_queue(app: AppHandle, ids: Vec<String>, index: usize, shuffle: bool, repeat: String) {
    if let Some(p) = player(&app) {
        p.queue(ids, index, shuffle, repeat);
    }
}

#[tauri::command]
pub fn player_set_playing(app: AppHandle, playing: bool) {
    if let Some(p) = player(&app) {
        p.set_playing(playing);
    }
}

#[tauri::command]
pub fn player_step(app: AppHandle, delta: i32) {
    if let Some(p) = player(&app) {
        p.step(delta);
    }
}

#[tauri::command]
pub fn player_seek(app: AppHandle, ms: u64) {
    if let Some(p) = player(&app) {
        p.seek(ms);
    }
}

#[tauri::command]
pub fn player_volume(app: AppHandle, volume: f64, muted: bool) {
    if let Some(p) = player(&app) {
        p.volume(volume, muted);
    }
}

/// Le visualiseur s'affiche (ou disparaît) : le spectre n'est calculé que s'il est vu.
#[tauri::command]
pub fn player_visual(app: AppHandle, on: bool) {
    if let Some(p) = player(&app) {
        p.visual(on);
    }
}

/// Ce que la chaîne sait faire ici : vitesse, tonalité, réverbération.
#[tauri::command]
pub fn player_caps(app: AppHandle) -> Caps {
    player(&app).map(|p| p.caps()).unwrap_or_default()
}

/// État complet, pour une page qui (re)vient : la file, le morceau, la position.
#[tauri::command]
pub fn player_snapshot(app: AppHandle) -> Option<Snapshot> {
    player(&app)?.snapshot()
}
