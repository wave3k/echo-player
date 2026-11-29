//! Actions « système » des réglages : cache, sauvegarde des réglages, démarrage avec la
//! session, mises à jour, services (touches média, Discord).

use crate::app::Echo;
use crate::overlay::{Prompt, PromptAct};
use echo_core::store;
use gpui::Context;
use std::path::PathBuf;

fn folder_size(path: &std::path::Path) -> u64 {
    std::fs::read_dir(path).map(|r| r.flatten().filter_map(|e| e.metadata().ok()).filter(|m| m.is_file()).map(|m| m.len()).sum()).unwrap_or(0)
}

impl Echo {
    /// Place prise par le cache jetable : vignettes, aperçus de pochettes en ligne, photos.
    pub fn cache_bytes(&self) -> u64 {
        let covers = self.dirs.covers();
        folder_size(&echo_core::thumbs::dir(&covers)) + folder_size(&covers.join("candidates")) + folder_size(&covers.join("artists")) + folder_size(&self.dirs.my_covers())
    }

    /// Vide ce qui se refait tout seul (les pochettes d'origine restent).
    pub fn clear_cache(&mut self, cx: &mut Context<Self>) {
        // Une seule définition de ce qui est jetable (echo_core::sweep).
        echo_core::sweep::clear_all(&self.dirs.my_cache, &self.dirs.covers());
        // Les vignettes sont refaites par le scan : sans lui, les listes gardent les
        // grandes pochettes décodées jusqu'au prochain redémarrage.
        self.rescan(cx);
        self.toast("Cache cleared: thumbnails are being rebuilt.");
    }

    pub fn open_path(&self, path: PathBuf) {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }

    pub fn export_settings(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_new_path(&PathBuf::from(std::env::var("HOME").unwrap_or_default()), Some("echo-reglages.json"));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(path))) = rx.await {
                let _ = this.update(cx, |this: &mut Echo, cx| {
                    match serde_json::to_vec_pretty(&this.settings).map_err(|e| e.to_string()).and_then(|b| std::fs::write(&path, b).map_err(|e| e.to_string())) {
                        Ok(()) => this.toast("Settings exported."),
                        Err(e) => this.toast(format!("Could not export: {e}")),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn import_settings(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Import settings".into()) });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                if let Some(path) = paths.into_iter().next() {
                    let _ = this.update(cx, |this: &mut Echo, cx| {
                        match std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| serde_json::from_slice::<store::Settings>(&b).map_err(|e| e.to_string())) {
                            Ok(mut s) => {
                                // Les dossiers de ce poste restent ceux de ce poste.
                                s.folders = this.settings.folders.clone();
                                this.settings = s;
                                this.settings_changed(cx);
                                this.toast("Settings imported.");
                            }
                            Err(e) => this.toast(format!("Could not read that settings file: {e}")),
                        }
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    pub fn ask_reset(&mut self) {
        self.ask(Prompt::with_inputs(
            "Reset the settings?".into(),
            "Everything goes back to default (appearance, sound, playback). Your folders, playlists and favorites stay.".into(),
            Vec::new(),
            None,
            vec![("Cancel", false, PromptAct::Cancel), ("Reset", true, PromptAct::ResetSettings)],
        ));
    }

    /// Touches média, Discord et démarrage avec la session suivent les réglages.
    pub fn apply_services(&mut self) {
        let retired = self.services.mpris.lock().ok().and_then(|mut m| m.set_enabled(self.settings.media_keys));
        drop(retired);
        self.services.set_discord(self.settings.discord);
        self.services.set_tray(self.settings.tray, self.player.clone(), self.raise.clone(), self.quit.clone());
        let desktop = PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".config/autostart/groove.desktop");
        if self.settings.autostart {
            if let Ok(exe) = std::env::current_exe() {
                let entry = format!("[Desktop Entry]\nType=Application\nName=Groove\nComment=Local music player\nExec={}\nX-GNOME-Autostart-enabled=true\n", exe.display());
                if let Some(dir) = desktop.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                let _ = std::fs::write(&desktop, entry);
            }
        } else {
            let _ = std::fs::remove_file(&desktop);
        }
        // Le fichier de l'ancienne version ne doit plus lancer deux sessions.
        let old = PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".config/autostart/echo-gpui.desktop");
        if old != desktop {
            let _ = std::fs::remove_file(&old);
        }
    }

    /// Au lancement : vérifie les mises à jour selon le réglage. « Automatic » et
    /// « Notify me » vérifient toutes les deux ; seule la seconde le dit.
    /// (Avant : le réglage était enregistré et jamais lu.)
    pub fn check_update_on_start(&mut self, cx: &mut Context<Self>) {
        match self.settings.updates.as_str() {
            "auto" => self.check_update_quiet(cx),
            "notify" => self.check_update(cx),
            _ => {}
        }
    }

    /// La même vérification, sans le « Checking… » dans les réglages : au lancement,
    /// seul un toast compte.
    fn check_update_quiet(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let work = cx.background_executor().spawn(async move {
                let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
                rt.block_on(async {
                    let client = echo_core::lyrics::client()?;
                    let res = client.get("https://api.github.com/repos/wave3k/echo-player/releases/latest").send().await.map_err(|e| e.to_string())?;
                    let json: serde_json::Value = res.json().await.map_err(|e| e.to_string())?;
                    Ok::<String, String>(json["tag_name"].as_str().unwrap_or("").trim_start_matches('v').to_string())
                })
            });
            let Ok(v) = work.await else { return };
            let _ = this.update(cx, |this: &mut Echo, cx| {
                if is_newer(&v, env!("CARGO_PKG_VERSION")) {
                    this.toast(format!("Groove {v} is available ({} installed).", env!("CARGO_PKG_VERSION")));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Cherche une version plus récente sur GitHub (releases du dépôt).
    pub fn check_update(&mut self, cx: &mut Context<Self>) {
        self.update_note = Some("Checking…".into());
        cx.spawn(async move |this, cx| {
            let work = cx.background_executor().spawn(async move {
                let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
                rt.block_on(async {
                    let client = echo_core::lyrics::client()?;
                    let res = client.get("https://api.github.com/repos/wave3k/echo-player/releases/latest").send().await.map_err(|e| e.to_string())?;
                    let json: serde_json::Value = res.json().await.map_err(|e| e.to_string())?;
                    Ok::<String, String>(json["tag_name"].as_str().unwrap_or("").trim_start_matches('v').to_string())
                })
            });
            let result = work.await;
            let _ = this.update(cx, |this: &mut Echo, cx| {
                let current = env!("CARGO_PKG_VERSION");
                this.update_note = Some(match result {
                    Ok(v) if v.is_empty() => "Could not read the version.".to_string(),
                    Ok(v) if is_newer(&v, current) => format!("Groove {v} is available ({current} installed)."),
                    Ok(_) => format!("Groove is up to date ({current})."),
                    Err(e) => format!("No response: {e}"),
                });
                cx.notify();
            });
        })
        .detach();
    }
}

/// `remote` est strictement plus récente que `local` (x.y.z, comparés nombre par nombre).
fn is_newer(remote: &str, local: &str) -> bool {
    let parse = |v: &str| -> Vec<u64> { v.trim_start_matches('v').split('.').map(|p| p.parse().unwrap_or(0)).collect() };
    let (r, l) = (parse(remote), parse(local));
    !remote.is_empty() && r > l
}

#[cfg(test)]
mod tests {
    use super::is_newer;

    #[test]
    fn compare_les_versions_sans_alerter_a_tort() {
        assert!(is_newer("2.1.0", "2.0.0"));
        assert!(is_newer("2.10.0", "2.9.0"));
        assert!(!is_newer("1.5.0", "2.0.0"));
        assert!(!is_newer("2.0.0", "2.0.0"));
        assert!(!is_newer("", "2.0.0"));
    }
}
