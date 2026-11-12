//! Le travail de fond d'Écho : les écoutes comptées (listes « Les plus écoutés »…) et les
//! images des clips (pochette tirée de la vidéo, un clip à la fois, à basse priorité).

use crate::app::Echo;
use echo_core::frames::{self, Frame};
use echo_core::library;
use echo_core::store;
use gpui::Context;
use std::sync::Arc;
use std::time::Instant;

/// Le morceau qui joue : dernière position vue et à quel moment, temps vraiment écouté.
pub struct Listening {
    id: String,
    pos: u64,
    at: Instant,
    listened: u64,
    counted: bool,
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

impl Echo {
    /// Compte une écoute après 30 s vraiment écoutées (ou la moitié d'un morceau plus court).
    /// Seule compte l'avance normale de la lecture : la position a avancé d'autant que
    /// l'horloge (à 2 s près). Un saut ne compte pas ; un retour au début ouvre une nouvelle écoute.
    pub fn count_listening(&mut self) {
        let (id, position_ms, playing) = {
            let n = self.now.lock().unwrap();
            (n.id.clone(), n.position_ms, n.playing)
        };
        let Some(id) = id else { return };
        let now = Instant::now();
        let restart = |me: &mut Echo| me.listening = Some(Listening { id: id.clone(), pos: position_ms, at: now, listened: 0, counted: false });
        match &self.listening {
            Some(l) if l.id == id => {}
            _ => return restart(self),
        }
        let Some(l) = self.listening.as_mut() else { return };
        if position_ms + 5_000 < l.pos && position_ms < 5_000 {
            return restart(self);
        }
        let moved = position_ms as i64 - l.pos as i64;
        let elapsed = now.duration_since(l.at).as_millis() as i64;
        if playing && moved > 0 && (moved - elapsed).abs() <= 2_000 {
            l.listened += moved as u64;
        }
        l.pos = position_ms;
        l.at = now;
        if l.counted {
            return;
        }
        let duration = self.core.get(&id).map(|t| t.duration_ms).unwrap_or(0);
        let needed = if duration > 0 { (duration / 2).min(30_000) } else { 30_000 };
        if l.listened < needed {
            return;
        }
        l.counted = true;
        if !self.persist {
            return;
        }
        let entry = self.stats.plays.entry(id).or_default();
        entry.count += 1;
        entry.last = now_secs();
        let _ = store::save_stats(&self.dirs.config, &self.stats);
        self.rebuild_browse();
    }

    /// Les clips sans pochette : une image de la vidéo, un clip à la fois.
    pub fn pump_frames(&mut self, cx: &mut Context<Self>) {
        if self.grabbing || self.scanning {
            return;
        }
        let next = self.items.iter().find(|it| it.video && it.cover.is_none() && self.core.get(&it.id).is_some_and(|t| t.video && !t.no_frame && t.cover.is_none()) && !self.frame_misses.contains(&it.id)).map(|it| it.id.clone());
        let Some(id) = next else {
            if self.frames_dirty {
                self.frames_dirty = false;
                self.save_library_cache();
            }
            return;
        };
        let Some(track) = self.core.get(&id).cloned() else { return };
        self.grabbing = true;
        let covers = self.dirs.covers();
        cx.spawn(async move |this, cx| {
            let path = std::path::PathBuf::from(&track.path);
            let work = cx.background_executor().spawn(async move {
                std::thread::Builder::new()
                    .name("images".into())
                    .spawn(move || {
                        // Le fil courant seulement : la lecture et l'interface passent avant.
                        unsafe {
                            libc::setpriority(libc::PRIO_PROCESS, libc::gettid() as libc::id_t, 19);
                        }
                        frames::grab(&path)
                    })
                    .ok()
                    .and_then(|h| h.join().ok())
                    .unwrap_or(Frame::Later)
            });
            let frame = work.await;
            let _ = this.update(cx, |this: &mut Echo, cx| {
                this.grabbing = false;
                this.store_frame(&track.id, track.mtime, &covers, frame);
                cx.notify();
            });
        })
        .detach();
    }

    fn store_frame(&mut self, id: &str, mtime: u64, covers: &std::path::Path, frame: Frame) {
        let name = match frame {
            Frame::Image(bytes) => {
                let name = library::frame_name(id, mtime);
                if store::write_atomic(&covers.join(&name), &bytes).is_err() {
                    self.frame_misses.insert(id.to_string());
                    return;
                }
                Some(name)
            }
            Frame::None => {
                let _ = std::fs::write(covers.join(library::no_frame_marker(id, mtime)), b"");
                None
            }
            Frame::Undecodable | Frame::Later => {
                self.frame_misses.insert(id.to_string());
                return;
            }
        };
        let mut map = (*self.core).clone();
        if let Some(t) = map.get_mut(id) {
            match name {
                Some(n) => t.cover = Some(n),
                None => t.no_frame = true,
            }
        }
        self.core = Arc::new(map);
        *self.shared.write().unwrap() = self.core.clone();
        if let Some(&row) = self.index_of.get(id) {
            self.refresh_item(row);
        }
        self.frames_dirty = true;
    }

    /// Le cache de la bibliothèque (ce qui est déjà lu n'est pas relu au prochain démarrage).
    pub fn save_library_cache(&self) {
        let mut tracks: Vec<library::Track> = self.core.values().cloned().collect();
        tracks.sort_by(|a, b| a.path.cmp(&b.path));
        let folder = self.settings.folders.first().cloned().unwrap_or_default();
        store::save_cache(&self.dirs.config, &store::Cache { folder, tracks });
    }
}
