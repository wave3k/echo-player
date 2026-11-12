//! Moteur d'Écho, sans interface : bibliothèque, tags, titres, pochettes, paroles,
//! Discord, miniatures. Partagé entre l'application Tauri et le prototype GPUI.
//! Rien ici ne dépend de Tauri ni d'un moteur d'affichage.

#[cfg(target_os = "linux")]
pub mod audio_only;
pub mod collection;
pub mod covers_online;
pub mod discord;
#[cfg(target_os = "linux")]
pub mod frames;
pub mod library;
pub mod lyrics;
pub mod matroska;
pub mod mp4;
pub mod mpris;
pub mod ogg;
#[cfg(target_os = "linux")]
pub mod player;
pub mod search;
pub mod store;
pub mod thumbs;
pub mod titles;
pub mod watch;

/// Exécute une tâche asynchrone jusqu'au bout (tests des modules réseau).
#[cfg(test)]
pub(crate) fn block_on<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime de test")
        .block_on(future)
}
