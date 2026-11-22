//! Les caches jetables de Groove : pochettes en ligne déjà cherchées, fonds floutés
//! des paroles. Ils se refont tout seuls, mais ils ne doivent pas grossir sans fin :
//! sur une bibliothèque de plusieurs milliers de morceaux, ces dossiers atteignent des
//! gigaoctets et rien ne les nettoyait jamais.
//!
//! Les pochettes extraites (`covers/`) et les réglages ne sont pas touchés : ce n'est
//! pas du cache jetable, c'est le travail de l'utilisateur.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Ce que les caches jetables ont le droit de prendre, ensemble.
const CACHE_LIMIT: u64 = 256 * 1024 * 1024;

/// Un « introuvable » de pochettes en ligne est réessayé après ce délai.
const MISSING_MAX_AGE: Duration = Duration::from_secs(30 * 24 * 3600);

/// Les fichiers d'un dossier, du plus ancien au plus récent : (date, taille, chemin).
fn files(dir: &Path) -> Vec<(SystemTime, u64, PathBuf)> {
    let Ok(read) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<(SystemTime, u64, PathBuf)> = read
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            if !m.is_file() {
                return None;
            }
            Some((m.modified().unwrap_or(SystemTime::UNIX_EPOCH), m.len(), e.path()))
        })
        .collect();
    out.sort_by_key(|f| f.0);
    out
}

/// Vide un dossier de son contenu, sans le supprimer (il resservira).
fn clear(dir: &Path) {
    let Ok(read) = std::fs::read_dir(dir) else { return };
    for entry in read.flatten() {
        let p = entry.path();
        if p.is_dir() {
            let _ = std::fs::remove_dir_all(&p);
        } else {
            let _ = std::fs::remove_file(&p);
        }
    }
}

/// Les caches jetables d'une installation : le dossier de cache, et la liste des
/// dossiers que l'on accepte de vider.
fn disposable(cache: &Path, covers: &Path) -> Vec<PathBuf> {
    vec![
        // Recherches de pochettes en ligne (JSON par requête).
        covers.join("online-covers"),
        // Propositions d'images, jetées après 24 h de toute façon.
        covers.join("candidates"),
        // Fonds floutés de l'écran des paroles.
        cache.join("covers").join("lyrics-bg"),
        // Paroles trouvées en ligne (JSON par morceau).
        cache.join("lyrics"),
    ]
}

/// Au lancement : purge les caches trop vieux, puis ramène l'ensemble sous la limite.
/// Renvoie le nombre d'octets réellement libérés.
pub fn sweep(cache: &Path, covers: &Path) -> u64 {
    let mut freed = 0u64;
    let now = SystemTime::now();

    for dir in disposable(cache, covers) {
        for (at, len, path) in files(&dir) {
            // Un « introuvable » de pochettes ne sert plus au bout d'un mois : il est
            // redevenu possible que la base l'ait depuis.
            let verdict = now.duration_since(at).ok().is_some_and(|age| age > MISSING_MAX_AGE);
            if verdict && std::fs::remove_file(&path).is_ok() {
                freed += len;
            }
        }
    }

    // Toujours trop gros : on retire les plus anciens fichiers, tous dossiers confondus.
    let dirs = disposable(cache, covers);
    let mut all: Vec<(SystemTime, u64, PathBuf)> = dirs.iter().flat_map(|d| files(d)).collect();
    all.sort_by_key(|f| f.0);
    let mut total: u64 = all.iter().map(|f| f.1).sum();
    for (_, len, path) in all {
        if total <= CACHE_LIMIT {
            break;
        }
        if std::fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(len);
            freed += len;
        }
    }
    freed
}

/// « Vider le cache » des réglages : tout ce qui se refait tout seul, d'un coup.
/// Les pochettes extraites restent (les recréer demanderait de relire toute la musique).
pub fn clear_all(cache: &Path, covers: &Path) {
    for d in [crate::thumbs::dir(covers), covers.join("candidates"), covers.join("artists")] {
        let _ = std::fs::remove_dir_all(d);
    }
    for d in disposable(cache, covers) {
        clear(&d);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn une_purge_ne_touche_pas_aux_pochettes_extraites() {
        let root = std::env::temp_dir().join(format!("groove-sweep-{}", std::process::id()));
        let (cache, covers) = (root.join("cache"), root.join("covers"));
        std::fs::create_dir_all(covers.join("online-covers")).unwrap();
        std::fs::create_dir_all(cache.join("lyrics")).unwrap();
        // Une pochette extraite, qui doit survivre.
        std::fs::write(covers.join("abc.jpg"), b"pochette").unwrap();
        std::fs::write(covers.join("online-covers").join("x.json"), b"{}").unwrap();
        std::fs::write(cache.join("lyrics").join("x.json"), b"{}").unwrap();

        let freed = sweep(&cache, &covers);
        assert_eq!(freed, 0, "rien n'est assez vieux pour être purgé");
        assert!(covers.join("abc.jpg").is_file(), "les pochettes extraites restent");
        assert!(covers.join("online-covers").join("x.json").is_file());

        clear_all(&cache, &covers);
        assert!(covers.join("abc.jpg").is_file(), "vider le cache ne touche pas aux pochettes");
        assert!(!covers.join("online-covers").join("x.json").is_file());
        assert!(!cache.join("lyrics").join("x.json").is_file());
        let _ = std::fs::remove_dir_all(&root);
    }
}
