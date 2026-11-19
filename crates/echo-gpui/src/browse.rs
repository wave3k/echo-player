//! Albums, artistes (featurings compris) et listes automatiques : le regroupement des
//! morceaux de la bibliothèque, porté de app.js (albumGroups, artistIndex, autoLists).

use crate::app::Item;
use echo_core::library::Track as CoreTrack;
use echo_core::lyrics::fold;
use echo_core::store::Stats;
use std::collections::{HashMap, HashSet};

pub struct Album {
    pub key: String,
    pub name: String,
    pub artist: String,
    /// Vide pour « Artistes variés » : pas de page d'artiste à ouvrir.
    pub artist_key: String,
    pub year: u32,
    pub added: u64,
    pub duration: u64,
    /// Indices dans `Echo::items`, dans l'ordre du disque.
    pub rows: Vec<usize>,
    pub cover_row: Option<usize>,
}

pub struct Artist {
    pub key: String,
    pub name: String,
    pub main: Vec<usize>,
    pub guest: Vec<usize>,
    pub cover_row: Option<usize>,
}

/// Une playlist automatique (favoris, récents…) ou la page d'un artiste.
pub struct AutoList {
    pub id: String,
    pub icon: &'static str,
    pub name: String,
    pub desc: String,
    pub rows: Vec<usize>,
    pub guests: HashSet<usize>,
    pub artist: bool,
}

#[derive(Default)]
pub struct Browse {
    pub albums: Vec<Album>,
    /// Morceaux sans album dans leurs tags.
    pub loose: usize,
    pub artists: Vec<Artist>,
    pub album_by_key: HashMap<String, usize>,
    pub artist_by_key: HashMap<String, usize>,
    pub auto: Vec<AutoList>,
    /// Morceau (indice dans `items`) → album qui le contient.
    pub album_of_row: HashMap<usize, usize>,
    /// Les genres des tags, agrégés : nom, morceaux, albums.
    pub genres: Vec<Genre>,
}

/// Un genre tel qu'on le montre : son nom une fois normalisé, et ce qu'il contient.
pub struct Genre {
    pub name: String,
    pub rows: Vec<usize>,
}

/// Découpe un champ genre en genres distincts : « Rock; Pop », « Rock / Pop », « Rock, Pop ».
pub fn split_genres(raw: &str) -> Vec<String> {
    raw.split([';', '/', ',', '&', '|'])
        .map(|g| g.trim().trim_matches('.').trim().to_string())
        .filter(|g| !g.is_empty() && g.len() <= 40)
        .collect()
}

pub fn norm(s: &str) -> String {
    fold(s)
}

pub fn artist_key(name: &str) -> String {
    norm(name).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Numéro de piste : celui des tags, sinon celui du nom de fichier (« 03 - Titre.ogg »).
pub fn track_no(t: &CoreTrack) -> u32 {
    if t.track_no > 0 {
        return t.track_no;
    }
    let file = t.path.rsplit(['/', '\\']).next().unwrap_or("");
    let digits: String = file.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() || digits.len() > 3 {
        return 0;
    }
    let rest = file[digits.len()..].trim_start();
    if rest.starts_with(['-', '.', '_', ')']) {
        digits.parse().unwrap_or(0)
    } else {
        0
    }
}

pub fn hue_for(text: &str) -> f32 {
    let mut h: u32 = 0;
    for c in text.encode_utf16() {
        h = (h * 31 + c as u32) % 360;
    }
    h as f32
}

pub fn initials(name: &str) -> String {
    let cleaned: String = name.chars().map(|c| if c.is_alphanumeric() || c == ' ' { c } else { ' ' }).collect();
    let words: Vec<&str> = cleaned.split_whitespace().collect();
    let first = words.first().and_then(|w| w.chars().next()).unwrap_or('?');
    let last = if words.len() > 1 { words.last().and_then(|w| w.chars().next()) } else { None };
    format!("{}{}", first, last.map(|c| c.to_string()).unwrap_or_default()).to_uppercase()
}

impl Browse {
    pub fn build(items: &[Item], core: &HashMap<String, CoreTrack>, stats: &Stats) -> Browse {
        let t_of = |row: usize| core.get(&items[row].id);
        let audio = |row: usize| t_of(row).is_some_and(|t| t.has_audio);

        // --- albums
        let mut first: HashMap<String, (String, String, Vec<usize>)> = HashMap::new();
        let mut order: Vec<String> = Vec::new();
        let mut loose = 0;
        for row in (0..items.len()).filter(|&r| audio(r)) {
            let Some(t) = t_of(row) else { continue };
            let name = items[row].album.trim().to_string();
            if name.is_empty() {
                loose += 1;
                continue;
            }
            let dir = t.path.rsplit_once(['/', '\\']).map(|(d, _)| d).unwrap_or("").to_string();
            let key = format!("{}|{}", norm(&name), if t.album_artist.is_empty() { format!("dir:{dir}") } else { norm(&t.album_artist) });
            let g = first.entry(key.clone()).or_insert_with(|| {
                order.push(key.clone());
                (name, t.album_artist.clone(), Vec::new())
            });
            g.2.push(row);
        }
        let mut merged: HashMap<String, Album> = HashMap::new();
        let mut merged_order: Vec<String> = Vec::new();
        for key in &order {
            let (name, album_artist, rows) = &first[key];
            let artist = if !album_artist.is_empty() {
                album_artist.clone()
            } else {
                // L'artiste principal le plus présent ; aucun ne domine : une compilation.
                let mut counts: HashMap<String, usize> = HashMap::new();
                for &r in rows {
                    let a = t_of(r).and_then(|t| t.artists.first().cloned()).filter(|a| !a.is_empty()).unwrap_or_else(|| items[r].artist.to_string());
                    *counts.entry(a).or_default() += 1;
                }
                let (top, n) = counts.into_iter().max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0))).unwrap_or_default();
                if !top.is_empty() && n as f32 / rows.len() as f32 >= 0.6 {
                    top
                } else {
                    "Artistes variés".to_string()
                }
            };
            // Le même album rangé en plusieurs dossiers (CD1, CD2) : un seul album.
            let mkey = format!("{}::{}", norm(name), norm(&artist));
            match merged.get_mut(&mkey) {
                Some(m) => m.rows.extend(rows),
                None => {
                    merged_order.push(mkey.clone());
                    merged.insert(
                        mkey.clone(),
                        Album { key: mkey, name: name.clone(), artist, artist_key: String::new(), year: 0, added: 0, duration: 0, rows: rows.clone(), cover_row: None },
                    );
                }
            }
        }
        let mut albums: Vec<Album> = merged_order.into_iter().filter_map(|k| merged.remove(&k)).collect();
        for a in &mut albums {
            // Numéro inconnu : après les autres, par titre.
            a.rows.sort_by(|&x, &y| {
                let (tx, ty) = (t_of(x), t_of(y));
                let disc = |t: Option<&CoreTrack>| t.map(|t| t.disc_no).unwrap_or(0);
                let no = |t: Option<&CoreTrack>| t.map(track_no).filter(|n| *n > 0).unwrap_or(1000);
                disc(tx).cmp(&disc(ty)).then(no(tx).cmp(&no(ty))).then_with(|| norm(&items[x].title).cmp(&norm(&items[y].title)))
            });
            for &r in &a.rows {
                if let Some(t) = t_of(r) {
                    a.year = a.year.max(t.year);
                    a.added = a.added.max(t.mtime);
                }
                a.duration += items[r].duration_ms;
            }
            a.cover_row = a.rows.iter().copied().find(|&r| items[r].cover.is_some()).or_else(|| a.rows.first().copied());
            a.artist_key = if a.artist == "Artistes variés" { String::new() } else { artist_key(&a.artist) };
        }

        // --- artistes
        struct Entry {
            names: HashMap<String, usize>,
            main: Vec<usize>,
            guest: Vec<usize>,
            seen: HashSet<usize>,
        }
        let mut index: HashMap<String, Entry> = HashMap::new();
        let mut keys: Vec<String> = Vec::new();
        let mut add = |name: &str, row: usize, guest: bool| {
            let key = artist_key(name);
            if key.is_empty() {
                return;
            }
            let e = index.entry(key.clone()).or_insert_with(|| {
                keys.push(key);
                Entry { names: HashMap::new(), main: Vec::new(), guest: Vec::new(), seen: HashSet::new() }
            });
            *e.names.entry(name.to_string()).or_default() += 1;
            if e.seen.insert(row) {
                if guest { e.guest.push(row) } else { e.main.push(row) }
            }
        };
        for row in 0..items.len() {
            let Some(t) = t_of(row) else { continue };
            if !t.artists.is_empty() {
                for n in &t.artists {
                    add(n, row, false);
                }
            } else if !items[row].artist.is_empty() {
                add(&items[row].artist, row, false);
            }
            for n in &t.featured {
                add(n, row, true);
            }
        }
        let mut artists: Vec<Artist> = keys
            .into_iter()
            .filter_map(|key| {
                let e = index.remove(&key)?;
                // Le nom le plus fréquent l'emporte (« Kevin MacLeod » plutôt que « KEVIN MACLEOD »).
                let name = e.names.into_iter().max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0))).map(|(n, _)| n).unwrap_or_default();
                let cover_row = e.main.iter().chain(e.guest.iter()).copied().find(|&r| items[r].cover.is_some()).or_else(|| e.main.first().or(e.guest.first()).copied());
                Some(Artist { key, name, main: e.main, guest: e.guest, cover_row })
            })
            .collect();
        artists.sort_by(|a, b| norm(&a.name).cmp(&norm(&b.name)));

        let album_by_key = albums.iter().enumerate().map(|(i, a)| (a.key.clone(), i)).collect();
        let artist_by_key = artists.iter().enumerate().map(|(i, a)| (a.key.clone(), i)).collect();

        // --- listes automatiques
        let auto = auto_lists(items, core, stats, &artists);
        let mut album_of_row = HashMap::new();
        for (i, a) in albums.iter().enumerate() {
            for &r in &a.rows {
                album_of_row.insert(r, i);
            }
        }
        // --- genres
        let mut genre_map: HashMap<String, (String, Vec<usize>)> = HashMap::new();
        let mut genre_order: Vec<String> = Vec::new();
        for row in 0..items.len() {
            let Some(t) = t_of(row) else { continue };
            if t.genre.is_empty() {
                continue;
            }
            for g in split_genres(&t.genre) {
                let key = norm(&g);
                if key.is_empty() {
                    continue;
                }
                let e = genre_map.entry(key.clone()).or_insert_with(|| {
                    genre_order.push(key);
                    (g, Vec::new())
                });
                if !e.1.contains(&row) {
                    e.1.push(row);
                }
            }
        }
        let mut genres: Vec<Genre> = genre_order
            .into_iter()
            .filter_map(|k| genre_map.remove(&k).map(|(name, rows)| Genre { name, rows }))
            .collect();
        genres.sort_by(|a, b| b.rows.len().cmp(&a.rows.len()).then_with(|| norm(&a.name).cmp(&norm(&b.name))));

        Browse { albums, loose, artists, album_by_key, artist_by_key, auto, album_of_row, genres }
    }

    pub fn plays(&self, a: &Artist, items: &[Item], stats: &Stats) -> u32 {
        a.main.iter().chain(a.guest.iter()).map(|&r| stats.plays.get(&items[r].id).map(|p| p.count).unwrap_or(0)).sum()
    }
}

fn auto_lists(items: &[Item], core: &HashMap<String, CoreTrack>, stats: &Stats, artists: &[Artist]) -> Vec<AutoList> {
    let index: HashMap<&str, usize> = items.iter().enumerate().map(|(i, it)| (it.id.as_str(), i)).collect();
    let by_title = |a: &usize, b: &usize| norm(&items[*a].title).cmp(&norm(&items[*b].title));
    let plays = |row: usize| stats.plays.get(&items[row].id).copied().unwrap_or_default();
    let mtime = |row: usize| core.get(&items[row].id).map(|t| t.mtime).unwrap_or(0);
    let has_audio = |row: usize| core.get(&items[row].id).is_none_or(|t| t.has_audio);
    let played: Vec<usize> = (0..items.len()).filter(|&r| plays(r).count > 0).collect();

    let mut recent: Vec<usize> = (0..items.len()).collect();
    recent.sort_by_key(|&r| std::cmp::Reverse(mtime(r)));
    recent.truncate(50);
    let mut top = played.clone();
    top.sort_by(|&a, &b| plays(b).count.cmp(&plays(a).count).then_with(|| by_title(&a, &b)));
    top.truncate(50);
    let mut history = played.clone();
    history.sort_by_key(|&r| std::cmp::Reverse(plays(r).last));
    history.truncate(50);
    let mut never: Vec<usize> = (0..items.len()).filter(|&r| plays(r).count == 0 && has_audio(r)).collect();
    never.sort_by(by_title);
    never.truncate(300);

    let mk = |id: &str, icon: &'static str, name: &str, desc: &str, rows: Vec<usize>| AutoList {
        id: id.to_string(),
        icon,
        name: name.to_string(),
        desc: desc.to_string(),
        rows,
        guests: HashSet::new(),
        artist: false,
    };
    let mut lists = vec![
        mk("auto:favorites", "heart", "Favoris", "Les morceaux que tu aimes : le cœur dans la barre de lecture ou le clic droit.", stats.favorites.iter().filter_map(|id| index.get(id.as_str()).copied()).collect()),
        mk("auto:recent", "sparkles", "Ajoutés récemment", "Les 50 derniers fichiers arrivés dans tes dossiers.", recent),
        mk("auto:top", "chart", "Les plus écoutés", "Ton top 50. Une écoute compte après 30 secondes.", top),
        mk("auto:history", "history", "Écoutés récemment", "Les 50 derniers morceaux écoutés.", history),
        mk("auto:never", "magic", "Jamais écoutés", "Jusqu'à 300 morceaux de ta bibliothèque qui attendent leur tour.", never),
    ];
    let mut busy: Vec<(&Artist, usize)> = artists.iter().map(|a| (a, a.main.len() + a.guest.len())).filter(|(_, n)| *n >= 3).collect();
    busy.sort_by(|x, y| y.1.cmp(&x.1).then_with(|| norm(&x.0.name).cmp(&norm(&y.0.name))));
    for (a, _) in busy.into_iter().take(40) {
        let mut main = a.main.clone();
        main.sort_by(by_title);
        let mut guest = a.guest.clone();
        guest.sort_by(by_title);
        let desc = if guest.is_empty() {
            "Tous ses morceaux de ta bibliothèque.".to_string()
        } else {
            format!("{} à son nom, et {} en featuring.", count_label(main.len()), guest.len())
        };
        lists.push(AutoList {
            id: format!("artist:{}", a.key),
            icon: "user",
            name: a.name.clone(),
            desc,
            guests: guest.iter().copied().collect(),
            rows: main.into_iter().chain(guest).collect(),
            artist: true,
        });
    }
    lists
}

/// « Aucun morceau », « 1 morceau », « 12 morceaux ».
pub fn count_label(n: usize) -> String {
    match n {
        0 => "Aucun morceau".to_string(),
        1 => "1 morceau".to_string(),
        n => format!("{n} morceaux"),
    }
}
