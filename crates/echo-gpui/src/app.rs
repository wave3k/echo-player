//! L'état d'Écho (bibliothèque, file d'attente, lecteur, réglages) et ses opérations.
//! L'affichage est dans `views.rs`.

use crate::browse::Browse;
use crate::overlay::Overlay;
use crate::theme::Theme;
use crate::ui::{mmss, Spot};
use echo_core::library::Track as CoreTrack;
use echo_core::lyrics::{Lyrics, Query};
use echo_core::player::{Host, Player};
use echo_core::store::{self, Overrides, Playlist, Settings, Stats};
use gpui::{AppContext, Context, Entity, FocusHandle, SharedString};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};

/// Les morceaux connus du moteur, partagés avec le lecteur : remplacés à chaque relecture.
pub type Shared = Arc<RwLock<Arc<HashMap<String, CoreTrack>>>>;

/// Un curseur saisi : où il est à l'écran, ce qu'il fait quand la souris bouge, et ce qu'il fait au relâchement.
#[derive(Clone)]
pub struct SliderDrag {
    pub spot: Spot,
    pub apply: std::rc::Rc<dyn Fn(&mut Echo, f32, &mut Context<Echo>)>,
    pub commit: std::rc::Rc<dyn Fn(&mut Echo, &mut Context<Echo>)>,
}

/// Où l'application lit et écrit. La bibliothèque et ses pochettes viennent d'Écho (en
/// lecture seule) ; les réglages, favoris et playlists de cette version ont leur dossier,
/// copié depuis celui d'Écho au premier lancement.
#[derive(Clone)]
pub struct Dirs {
    pub real_config: PathBuf,
    pub real_cache: PathBuf,
    pub config: PathBuf,
    pub my_cache: PathBuf,
}

impl Dirs {
    pub fn new() -> Self {
        let home = PathBuf::from(std::env::var("HOME").unwrap_or_default());
        let dirs = Dirs {
            real_config: home.join(".config/com.echo.player"),
            real_cache: home.join(".cache/com.echo.player"),
            config: home.join(".config/com.groove.player"),
            my_cache: home.join(".cache/com.groove.player"),
        };
        // Premier lancement de Groove : on reprend la bibliothèque et les réglages d'Écho.
        echo_core::store::migrate_from_echo(&dirs.config, &dirs.my_cache);
        dirs.seed();
        dirs
    }

    /// Premier lancement : reprend réglages, favoris, playlists et corrections d'Écho.
    fn seed(&self) {
        let _ = std::fs::create_dir_all(&self.config);
        for name in ["settings.json", "stats.json", "playlists.json", "overrides.json", "lyrics_sync.json", "gains.json"] {
            let (from, to) = (self.real_config.join(name), self.config.join(name));
            if from.is_file() && !to.exists() {
                let _ = std::fs::copy(from, to);
            }
        }
    }

    pub fn covers(&self) -> PathBuf {
        self.real_cache.join("covers")
    }

    /// Les pochettes ajoutées depuis cette version.
    pub fn my_covers(&self) -> PathBuf {
        let dir = self.my_cache.join("covers");
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    /// Une pochette par son nom : dans le dossier de cette version, sinon dans celui d'Écho.
    pub fn cover_file(&self, name: &str) -> PathBuf {
        let mine = self.my_cache.join("covers").join(name);
        if mine.is_file() { mine } else { self.covers().join(name) }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum View {
    Search,
    Library,
    Favorites,
    Recent,
    Folders,
    Playlists,
    Settings,
}

/// Une page quittée : les flèches de la barre du haut y reviennent.
#[derive(Clone)]
pub struct Crumb {
    pub view: View,
    pub open: Option<Open>,
    pub pl: String,
}

impl View {
    /// La page racine de la sidebar à laquelle cette vue appartient.
    pub fn root(self) -> View {
        self
    }

    pub fn title(self) -> &'static str {
        match self {
            View::Search => "Search",
            View::Library => "Your library",
            View::Favorites => "Favorites",
            View::Recent => "Recently played",
            View::Folders => "Local folders",
            View::Playlists => "Playlists",
            View::Settings => "Settings",
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tab {
    Songs,
    Albums,
    Artists,
    Genres,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Sort {
    Title,
    Artist,
    Album,
    Duration,
}

#[derive(Clone, Copy, PartialEq)]
pub enum AlbumSort {
    Name,
    Artist,
    Year,
    Added,
}

#[derive(Clone, Copy, PartialEq)]
pub enum ArtistSort {
    Name,
    Count,
    Plays,
}

/// La page ouverte dans Albums ou Artistes (clé de l'album ou de l'artiste).
#[derive(Clone, PartialEq)]
pub enum Open {
    Album(String),
    Artist(String),
}

/// Ce que le lecteur dit de lui-même (événements « player » et « spectrum »).
#[derive(Default, Clone)]
pub struct Now {
    pub id: Option<String>,
    /// Position au moment de `at`, en ms. Le lecteur ne l'envoie qu'une fois par seconde :
    /// `pos()` interpole entre deux messages.
    pub position_ms: u64,
    /// Quand `position_ms` a été reçu.
    pub at: Option<std::time::Instant>,
    pub duration_ms: u64,
    pub playing: bool,
    pub rate: f64,
    pub bands: Vec<u8>,
}

impl Now {
    /// La position maintenant : le dernier message, plus le temps écoulé depuis.
    /// (Sans elle, la ligne chantée s'allumait jusqu'à une seconde en retard et le
    /// calage manuel enregistrait un point faux — l'erreur qu'il doit corriger.)
    pub fn pos(&self) -> u64 {
        let base = self.position_ms;
        if !self.playing || self.rate <= 0.0 {
            return base;
        }
        match self.at {
            Some(at) => {
                let dt = at.elapsed().as_secs_f64() * self.rate;
                let p = base as f64 + dt * 1000.0;
                // Ne jamais dépasser la durée annoncée d'un morceau.
                if self.duration_ms > 0 { p.min(self.duration_ms as f64) as u64 } else { p as u64 }
            }
            None => base,
        }
    }
}

/// L'application vue par le lecteur d'echo-core.
pub struct AppHost {
    pub services: Arc<crate::services::Services>,
    pub tracks: Shared,
    pub now: Arc<Mutex<Now>>,
    pub dir: PathBuf,
    pub settings: Settings,
}

impl Host for AppHost {
    fn emit(&self, event: &str, payload: serde_json::Value) {
        match event {
            "player" => {
                let mut now = self.now.lock().unwrap();
                let id = payload["id"].as_str().map(str::to_string);
                // Nouveau morceau : la position repart de zéro, pas d'interpolation.
                if now.id != id {
                    now.at = None;
                }
                now.id = id;
                now.position_ms = payload["position_ms"].as_u64().unwrap_or(0);
                now.at = Some(std::time::Instant::now());
                now.duration_ms = payload["duration_ms"].as_u64().unwrap_or(0);
                now.playing = payload["playing"].as_bool().unwrap_or(false);
                now.rate = payload["rate"].as_f64().unwrap_or(1.0);
            }
            "spectrum" => {
                if let Some(list) = payload.as_array() {
                    self.now.lock().unwrap().bands = list.iter().filter_map(|v| v.as_u64().map(|n| n.min(255) as u8)).collect();
                }
            }
            "player-error" => {
                // Fichier supprimé, greffon manquant, vidéo sans son : l'utilisateur doit le voir.
                // Le lecteur vit dans son fil : on dépose, l'interface relève.
                let msg = payload.as_str().unwrap_or("Playback failed.").to_string();
                eprintln!("lecteur : {msg}");
                if let Ok(mut slot) = self.services.pending_toast.lock() {
                    *slot = Some(msg);
                }
            }
            _ => {}
        }
    }
    fn track(&self, id: &str) -> Option<CoreTrack> {
        self.tracks.read().unwrap().get(id).cloned()
    }
    fn settings(&self) -> Settings {
        self.settings.clone()
    }
    fn config_dir(&self) -> PathBuf {
        self.dir.clone()
    }
    fn track_started(&self, track: &CoreTrack) {
        self.services.track_started(track);
    }
    fn playback_changed(&self, playing: bool, position_ms: u64) {
        self.services.playback_changed(playing, position_ms);
    }
    fn save_progress(&self, _id: String, _position_ms: u64, _playing: bool, _force: bool) {}
    fn autoplay_after(&self, id: &str) -> Option<String> {
        if !echo_core::store::load_settings(&self.dir).keep_going {
            return None;
        }
        let tracks = self.tracks.read().unwrap().clone();
        let me = tracks.get(id)?;
        // Le même artiste d'abord, puis le même genre, sans reprendre un morceau déjà en file.
        let same_artist = tracks
            .values()
            .find(|t| t.has_audio && t.id != id && !t.artist.is_empty() && echo_core::lyrics::fold(&t.artist) == echo_core::lyrics::fold(&me.artist));
        let same_genre = tracks.values().find(|t| {
            t.has_audio && t.id != id && !t.genre.is_empty() && echo_core::lyrics::fold(&t.genre) == echo_core::lyrics::fold(&me.genre)
        });
        same_artist.or(same_genre).map(|t| t.id.clone())
    }
}

/// Un morceau tel qu'on l'affiche : titre, artiste et album après les corrections.
pub struct Item {
    pub id: String,
    pub title: SharedString,
    pub artist: SharedString,
    pub album: SharedString,
    pub duration_ms: u64,
    pub duration: SharedString,
    pub thumb: Option<PathBuf>,
    pub cover: Option<PathBuf>,
    pub video: bool,
}

pub struct Echo {
    pub th: Theme,
    pub settings: Settings,
    pub dirs: Dirs,
    pub items: Vec<Item>,
    pub index_of: HashMap<String, usize>,
    pub core: Arc<HashMap<String, CoreTrack>>,
    pub shared: Shared,
    pub services: Arc<crate::services::Services>,
    /// Posé par les touches média (« quit ») : l'application se ferme.
    pub quit: Arc<AtomicBool>,
    /// Une relecture de la bibliothèque est en cours.
    pub scanning: bool,
    /// Un scan a été demandé pendant qu'un autre tournait : on le rejoue à la fin.
    pub scan_again: bool,
    /// Posé par la surveillance des dossiers : la bibliothèque a changé.
    pub dirty: Arc<AtomicBool>,
    pub watch: Option<echo_core::watch::FolderWatch>,
    pub overrides: Overrides,
    pub stats: Stats,
    pub playlists: Vec<Playlist>,
    pub player: Option<Arc<Player>>,
    pub now: Arc<Mutex<Now>>,

    pub view: View,
    /// Le tiroir de droite est ouvert (file, paroles, infos).
    pub queue_open: bool,
    /// Onglet du tiroir : 0 file, 1 paroles, 2 infos.
    pub right_tab: usize,
    /// La barre latérale est réduite aux icônes.
    pub sidebar_compact: bool,
    /// Les pages poussées : les flèches de la barre du haut reculent d'une entrée.
    pub history: Vec<Crumb>,
    pub tab: Tab,
    pub sort: Sort,
    pub album_sort: AlbumSort,
    pub artist_sort: ArtistSort,
    pub lib_open: Option<Open>,
    pub browse: Browse,
    /// Identifiant de la playlist ouverte (une des siennes, ou « auto:… » / « artist:… »).
    pub pl_open: String,
    /// Onglet de la page Favorites : 0 morceaux, 1 albums, 2 artistes.
    pub fav_tab: usize,
    /// Filtre par genre de la page Favorites (vide : tous).
    pub fav_genre: String,
    /// La playlist dont le menu « … » est ouvert (par son id).
    pub pl_menu_open: Option<String>,
    /// La première fermeture de fenêtre a déjà été expliquée (le geste surprend).
    pub quit_prompted_once: Option<std::time::Instant>,
    /// La fenêtre doit se ranger (fermeture « garde la musique ») : posé par la
    /// fermeture, relevé au rendu suivant, qui minimise pour de vrai.
    pub ask_minimize: bool,
    /// La fenêtre est rangée hors de vue (« garder la musique ») : le tray ou un relancement la ramène.
    pub hidden: bool,
    /// La feuille « Find songs to add » est ouverte.
    pub add_songs_open: bool,
    /// Sa recherche.
    pub add_songs_query: String,
    /// Son champ a le focus.
    pub add_songs_focus: bool,
    /// Recherche locale à une page (album, playlist) : ne quitte jamais la page.
    pub page_query: String,
    /// Position du curseur dans ce champ.
    pub page_cur: usize,
    /// La page à laquelle `page_query` appartient : la changer vide le filtre.
    pub page_seen: String,
    /// Le dossier ouvert dans Local folders (les fichiers du dossier courant).
    pub folder_open: Option<String>,
    /// Position du curseur dans la recherche d'« Add songs ».
    pub add_songs_cur: usize,
    /// Le champ de recherche locale a le focus.
    pub page_focus: bool,
    /// Numéro de la recherche de paroles en cours : une réponse plus ancienne est ignorée.
    pub lyrics_seq: u64,
    /// Gain en cours de glissement : (morceau, dB). Retenu au relâchement seulement.
    pub gain_dirty: Option<(String, f32)>,
    pub query: String,
    /// Indices dans `items` : la bibliothèque dans l'ordre choisi, filtrée par la recherche.
    pub visible: Vec<usize>,
    pub queue: Vec<usize>,
    pub shuffle: bool,
    pub repeat: String,

    pub volume: f32,
    pub muted: bool,
    pub radius_spot: Spot,
    pub settings_section: usize,
    pub settings_scroll: gpui::ScrollHandle,
    pub sound_open: bool,
    pub help_open: bool,
    pub help_spot: Spot,
    pub sound_spot: Spot,
    pub spd_spot: Spot,
    pub rev_spot: Spot,
    pub gain_spot: Spot,
    pub update_note: Option<String>,
    pub seek_spot: Spot,
    /// La page Playlists montre dix artistes ; ce drapeau les montre tous.
    pub pl_all_artists: bool,
    /// Le curseur en cours de glissement : la fenêtre entière suit la souris jusqu'au relâchement.
    pub drag: Option<SliderDrag>,
    /// Position visée par un glissement du curseur, en ms : rien n'est envoyé au moteur
    /// avant le relâchement de la souris.
    pub seek_target: Option<u64>,
    pub vol_spot: Spot,
    pub lyrics_open: bool,
    pub search_focus: bool,
    pub query_cur: usize,
    pub overlay: Option<Overlay>,
    pub toast: Option<(String, std::time::Instant)>,
    pub sort_open: bool,
    /// Albums du mode minimaliste (dans l'ordre alphabétique), et celui qu'on regarde.
    /// L'analyseur de spectre tourne : seulement quand une vue le montre.
    pub visual_on: bool,
    pub lyrics_for: Option<String>,
    pub lyrics: Option<Lyrics>,
    /// Recherche de paroles en ligne en cours pour ce morceau (évite les doublons).
    pub lyrics_busy: Option<String>,
    /// Le fond de l'écran des paroles : la pochette floutée, calculée pour ce morceau.
    pub lyrics_bg: Option<std::path::PathBuf>,
    /// Calages faits à la main pour le morceau affiché (clips plus longs que le son).
    pub lyrics_anchors: Vec<echo_core::lyrics::Anchor>,
    /// Mode « Caler » : un clic sur une ligne dit qu'elle est chantée maintenant.
    pub lyrics_calibrating: bool,
    /// Défilement de la page de paroles, et dernière ligne suivie.
    pub lyrics_scroll: gpui::ScrollHandle,
    /// Position verticale du bloc de paroles, interpolée à chaque image (défilement fluide).
    pub lyrics_scroll_y: f32,
    pub lyrics_active: Option<usize>,
    /// Spectre lissé, de 0 à 1 par bande (montée vive, descente lente).
    pub visual: Entity<crate::visual::Visual>,
    pub focus: FocusHandle,
    /// Une autre instance demande la fenêtre au premier plan.
    pub raise: Arc<AtomicBool>,
    /// La progression de lecture est gardée dans les réglages (pas pendant les essais).
    pub persist: bool,
    pub saved: (Option<String>, bool, std::time::Instant),
    pub listening: Option<crate::background::Listening>,
    pub grabbing: bool,
    pub frame_misses: std::collections::HashSet<String>,
    pub frames_dirty: bool,
    /// Photos d'artistes (clé de l'artiste → image), et la recherche en cours.
    pub photos: std::collections::HashMap<String, PathBuf>,
    pub photo_tried: std::collections::HashSet<String>,
    pub photo_busy: bool,
}

/// Les morceaux tels qu'on les affiche : corrections appliquées, morceaux masqués retirés.
pub fn build_items(tracks: &[CoreTrack], overrides: &Overrides, dirs: &Dirs) -> Vec<Item> {
    let mut items = Vec::with_capacity(tracks.len());
    for t in tracks {
        let o = overrides.get(&t.id);
        if o.is_some_and(|o| o.hidden) {
            continue;
        }
        let cover_name = o.and_then(|o| o.cover.clone()).or_else(|| t.cover.clone());
        let full = cover_name.map(|n| dirs.cover_file(&n)).filter(|p| p.is_file());
        let thumb = full.as_ref().map(|f| echo_core::thumbs::existing(f).unwrap_or_else(|| f.clone()));
        items.push(Item {
            id: t.id.clone(),
            title: o.and_then(|o| o.title.clone()).unwrap_or_else(|| t.title.clone()).into(),
            artist: o.and_then(|o| o.artist.clone()).unwrap_or_else(|| t.artist.clone()).into(),
            album: o.and_then(|o| o.album.clone()).unwrap_or_else(|| t.album.clone()).into(),
            duration_ms: t.duration_ms,
            duration: if t.duration_ms > 0 { mmss(t.duration_ms) } else { "—".into() }.into(),
            thumb,
            cover: full,
            video: t.video,
        });
    }
    items
}

/// Le volume propre à chaque morceau (corrections) est rendu au lecteur avec le morceau.
fn with_gains(tracks: Vec<CoreTrack>, overrides: &Overrides) -> Vec<CoreTrack> {
    tracks
        .into_iter()
        .map(|mut t| {
            t.gain_db = overrides.get(&t.id).and_then(|o| o.gain_db).unwrap_or(0.0);
            t
        })
        .collect()
}

pub fn find_lyrics(dirs: &Dirs, t: &CoreTrack) -> Option<Lyrics> {
    let found = |l: &Lyrics| l.synced.is_some() || l.plain.is_some() || l.instrumental;
    if let Some(l) = echo_core::lyrics::local(Path::new(&t.path)).filter(found) {
        return Some(l);
    }
    let q = Query { artist: t.artist.clone(), title: t.title.clone(), album: t.album.clone(), duration_ms: t.duration_ms, video: t.video };
    echo_core::lyrics::cached(&dirs.real_cache, &q).filter(found)
}

impl Echo {
    pub fn load(cx: &mut Context<Self>, dirs: Dirs, services: Arc<crate::services::Services>, quit: Arc<AtomicBool>, raise: Arc<AtomicBool>, player_factory: impl FnOnce(Shared, Arc<Mutex<Now>>, &Dirs, &Settings) -> Option<Arc<Player>>) -> Self {
        let settings = store::load_settings(&dirs.config);
        // Lus avant que `settings` ne passe dans la structure.
        let open_at_start = settings.queue_open;
        let compact_at_start = settings.sidebar_compact;
        let overrides = store::load_overrides(&dirs.config);
        let mut stats = store::load_stats(&dirs.config);
        // Les favoris d'avant les dates n'en avaient pas : on leur en donne une,
        // sinon la colonne « Date added » affiche un tiret pour une ligne qui existe.
        stats.fill_favorite_dates(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0));
        let playlists = store::load_playlists(&dirs.config);
        // La bibliothèque de cette version, sinon celle d'Écho (premier lancement).
        let tracks = store::load_cache(&dirs.config).or_else(|| store::load_cache(&dirs.real_config)).map(|c| c.tracks).unwrap_or_default();

        let items = build_items(&tracks, &overrides, &dirs);
        let index_of: HashMap<String, usize> = items.iter().enumerate().map(|(i, it)| (it.id.clone(), i)).collect();
        let core: Arc<HashMap<String, CoreTrack>> = Arc::new(with_gains(tracks, &overrides).into_iter().map(|t| (t.id.clone(), t)).collect());
        let shared: Shared = Arc::new(RwLock::new(core.clone()));
        let now = Arc::new(Mutex::new(Now::default()));
        let player = player_factory(shared.clone(), now.clone(), &dirs, &settings);
        let th = Theme::with_zoom(&settings.palette, resolved_dark(&settings), settings.radius, &settings.text_size, settings.zoom, &settings.font);
        let volume = settings.volume as f32 / 100.0;
        let (settings_shuffle, settings_repeat) = (settings.shuffle_default, settings.repeat_default.clone());
        services.notify.store(settings.notify, Ordering::Relaxed);
        *services.cover_dirs.lock().unwrap() = vec![dirs.my_covers(), dirs.covers()];
        let visual = cx.new(|_| crate::visual::Visual::new(now.clone(), th));
        let mut me = Echo {
            th,
            settings,
            dirs,
            items,
            index_of,
            core,
            shared,
            services,
            quit,
            scanning: false,
            scan_again: false,
            dirty: Arc::new(AtomicBool::new(false)),
            watch: None,
            overrides,
            stats,
            playlists,
            player,
            now,
            view: View::Library,
            queue_open: open_at_start,
            right_tab: 0,
            sidebar_compact: compact_at_start,
            history: Vec::new(),
            tab: Tab::Songs,
            sort: Sort::Title,
            album_sort: AlbumSort::Name,
            artist_sort: ArtistSort::Name,
            lib_open: None,
            browse: Browse::default(),
            pl_open: String::new(),
            query: String::new(),
            visible: Vec::new(),
            queue: Vec::new(),
            shuffle: settings_shuffle,
            repeat: settings_repeat,
            volume,
            muted: false,
            radius_spot: Spot::default(),
            settings_section: 0,
            settings_scroll: gpui::ScrollHandle::new(),
            sound_open: false,
            help_open: false,
            help_spot: Spot::default(),
            sound_spot: Spot::default(),
            spd_spot: Spot::default(),
            rev_spot: Spot::default(),
            gain_spot: Spot::default(),
            update_note: None,
            seek_spot: Spot::default(),
            seek_target: None,
            pl_all_artists: false,
            drag: None,
            vol_spot: Spot::default(),
            lyrics_open: false,
            search_focus: false,
            query_cur: 0,
            overlay: None,
            toast: None,
            sort_open: false,
            visual_on: false,
            fav_tab: 0,
            fav_genre: String::new(),
            pl_menu_open: None,
            quit_prompted_once: None,
            ask_minimize: false,
            hidden: false,
            add_songs_open: false,
            add_songs_query: String::new(),
            add_songs_cur: 0,
            add_songs_focus: false,
            page_query: String::new(),
            page_cur: 0,
            page_seen: String::new(),
            folder_open: None,
            page_focus: false,
            lyrics_seq: 0,
            gain_dirty: None,
            lyrics_for: None,
            lyrics: None,
            lyrics_busy: None,
            lyrics_bg: None,
            lyrics_anchors: Vec::new(),
            lyrics_calibrating: false,
            lyrics_scroll: gpui::ScrollHandle::new(),
            lyrics_scroll_y: 0.0,
            lyrics_active: None,
            visual,
            focus: cx.focus_handle(),
            raise,
            persist: std::env::var("ECHO_NORESUME").is_err(),
            saved: (None, false, std::time::Instant::now()),
            listening: None,
            grabbing: false,
            frame_misses: std::collections::HashSet::new(),
            frames_dirty: false,
            photos: std::collections::HashMap::new(),
            photo_tried: std::collections::HashSet::new(),
            photo_busy: false,
        };
        me.refilter();
        me.rebuild_browse();
        me.resume();
        // Les réglages qui n'étaient appliqués qu'au premier changement :
        me.apply_services();
        me.check_update_on_start(cx);
        // Les caches jetables ne grossissent plus sans fin : une purge par lancement.
        {
            let (cache, covers) = (me.dirs.my_cache.clone(), me.dirs.covers());
            cx.background_executor()
                .spawn(async move {
                    let freed = echo_core::sweep::sweep(&cache, &covers);
                    if freed > 0 {
                        eprintln!("caches : {:.1} Mo libérés", freed as f64 / 1_048_576.0);
                    }
                })
                .detach();
        }
        if me.settings.tray {
            me.services.set_tray(true, me.player.clone(), me.raise.clone(), me.quit.clone());
        }
        // Pour les essais et les captures : vue de départ, et lecture sans son.
        match std::env::var("ECHO_VIEW").as_deref() {
            Ok("library") => me.view = View::Library,
            Ok("albums") | Ok("artists") | Ok("genres") => me.view = View::Library,
            Ok("search") => me.view = View::Search,
            Ok("favorites") => me.view = View::Favorites,
            Ok("recent") => me.view = View::Recent,
            Ok("folders") => me.view = View::Folders,
            Ok("playlists") => me.view = View::Playlists,
            Ok("settings") => me.view = View::Settings,
            _ => {}
        }
        if let Ok(m) = std::env::var("ECHO_MODE") {
            me.settings.mode = m;
        }
        if std::env::var("ECHO_TRAY").is_ok() {
            me.settings.tray = true;
            me.settings.close_to_tray = true;
        }
        if let Ok(t) = std::env::var("ECHO_THEME") {
            me.settings.theme = t;
            me.restyle();
        }
        if let Ok(p) = std::env::var("ECHO_IMPORT") {
            me.import_paths(vec![PathBuf::from(p)]);
        }
        if let Some(row) = std::env::var("ECHO_COVER").ok().and_then(|v| v.parse::<usize>().ok()) {
            me.open_cover(row, None, cx);
        }
        if std::env::var("ECHO_DUPS").is_ok() {
            me.open_dups();
        }
        if std::env::var("ECHO_HELP").is_ok() {
            me.help_open = true;
        }
        if std::env::var("ECHO_SOUND").is_ok() {
            me.sound_open = true;
        }
        if let Ok(q) = std::env::var("ECHO_QUERY") {
            me.query = q;
            me.refilter();
            if !me.query.trim().is_empty() {
                me.view = View::Search;
            }
        }
        match std::env::var("ECHO_TAB").as_deref() {
            Ok("albums") => me.tab = Tab::Albums,
            Ok("artists") => me.tab = Tab::Artists,
            Ok("genres") => me.tab = Tab::Genres,
            Ok("songs") => me.tab = Tab::Songs,
            _ => {}
        }
        if let Ok(v) = std::env::var("ECHO_OPEN") {
            // « artist:3 » ou « album:0 » : ouvre la page du n-ième artiste ou album.
            if let Some((kind, n)) = v.split_once(':') {
                let n: usize = n.parse().unwrap_or(0);
                if kind == "artist" {
                    let order = me.sorted_artists();
                    if let Some(&i) = order.get(n) {
                        me.tab = Tab::Artists;
                        me.lib_open = Some(Open::Artist(me.browse.artists[i].key.clone()));
                    }
                } else if kind == "album" {
                    let order = me.sorted_albums();
                    if let Some(&i) = order.get(n) {
                        me.tab = Tab::Albums;
                        me.lib_open = Some(Open::Album(me.browse.albums[i].key.clone()));
                    }
                }
            }
        }
        if let Ok(id) = std::env::var("ECHO_PL") {
            me.pl_open = id;
        }
        if let Some(row) = std::env::var("ECHO_MENU").ok().and_then(|v| v.parse::<usize>().ok()) {
            me.open_menu(row, gpui::point(gpui::px(700.0), gpui::px(260.0)), None, None);
        }
        if let Some(row) = std::env::var("ECHO_EDIT").ok().and_then(|v| v.parse::<usize>().ok()) {
            me.open_editor(row);
        }
        if std::env::var("ECHO_PROMPT").as_deref() == Ok("new") {
            me.ask_new_playlist(Vec::new());
        }
        if let Ok(t) = std::env::var("ECHO_TOAST") {
            me.toast(t);
        }
        if let Some(n) = std::env::var("ECHO_PLAY").ok().and_then(|v| v.parse::<usize>().ok()) {
            me.volume = 0.0;
            me.apply_volume();
            me.queue = me.visible.clone();
            let pos = n.min(me.queue.len().saturating_sub(1));
            me.play_at(pos);
            if let Some(p) = &me.player {
                p.visual(me.view == View::Library);
            }
        }
        me
    }

    /// Au démarrage : la lecture repart du dernier morceau (et de sa position, si on la garde).
    fn resume(&mut self) {
        if !self.persist || !self.settings.resume_last {
            return;
        }
        let Some(row) = self.settings.last_track.as_ref().and_then(|id| self.index_of.get(id).copied()) else { return };
        let Some(p) = self.player.clone() else { return };
        self.queue = self.visible.clone();
        let Some(pos) = self.queue.iter().position(|&r| r == row) else { return };
        let start = (self.settings.remember_position && self.settings.last_position_ms > 0).then_some(self.settings.last_position_ms);
        p.play(self.queue_ids(), pos, self.settings.last_playing, start, self.shuffle, self.repeat.clone());
    }

    /// Garde ce qui joue (morceau, position, lecture ou pause) : à chaque changement, puis toutes les 5 s.
    pub fn persist_progress(&mut self) {
        if !self.persist {
            return;
        }
        let (id, position, playing) = {
            let n = self.now.lock().unwrap();
            (n.id.clone(), n.position_ms, n.playing)
        };
        let Some(id) = id else { return };
        let changed = self.saved.0.as_ref() != Some(&id) || self.saved.1 != playing;
        if !changed && !(playing && self.saved.2.elapsed() >= std::time::Duration::from_secs(5)) {
            return;
        }
        self.saved = (Some(id.clone()), playing, std::time::Instant::now());
        self.settings.last_track = Some(id);
        self.settings.last_position_ms = if self.settings.remember_position { position } else { 0 };
        self.settings.last_playing = playing;
        store::save_settings(&self.dirs.config, &self.settings);
    }

    /// Une touche : saisie dans la recherche, ou raccourci du lecteur.
    pub fn key_down(&mut self, ev: &gpui::KeyDownEvent, cx: &mut Context<Self>) {
        if self.overlay_key(ev, cx) {
            return;
        }
        let k = &ev.keystroke;
        let paste = (k.modifiers.control || k.modifiers.platform) && k.key == "v";
        let clip = if paste { cx.read_from_clipboard().and_then(|c| c.text()).map(|t| t.lines().next().unwrap_or("").to_string()) } else { None };
        if self.add_songs_focus {
            // Le curseur est gardé dans l'état : recréer le champ à chaque frappe avec
            // `cur = len` cassait les flèches (elles repartaient de la fin).
            let mut f = crate::field::Field { text: self.add_songs_query.clone(), cur: self.add_songs_cur.min(self.add_songs_query.chars().count()) };
            if let Some(t) = &clip {
                f.insert(t);
            } else {
                match f.key(ev) {
                    crate::field::Edit::Escape => {
                        self.add_songs_open = false;
                        self.add_songs_focus = false;
                        f.clear();
                    }
                    crate::field::Edit::Enter => {}
                    _ => {}
                }
            }
            self.add_songs_query = f.text;
            self.add_songs_cur = f.cur;
            cx.notify();
            return;
        }
        if self.page_focus {
            let mut f = crate::field::Field { text: self.page_query.clone(), cur: self.page_cur.min(self.page_query.chars().count()) };
            if let Some(t) = &clip {
                f.insert(t);
            } else {
                match f.key(ev) {
                    crate::field::Edit::Escape => {
                        self.page_focus = false;
                        f.clear();
                    }
                    crate::field::Edit::Enter => self.page_focus = false,
                    _ => {}
                }
            }
            self.page_query = f.text;
            self.page_cur = f.cur;
            cx.notify();
            return;
        }
        if self.search_focus {
            let mut f = crate::field::Field { text: self.query.clone(), cur: self.query_cur.min(self.query.chars().count()) };
            if let Some(t) = &clip {
                f.insert(t);
            } else {
                match f.key(ev) {
                    crate::field::Edit::Escape => {
                        self.search_focus = false;
                        f.clear();
                    }
                    crate::field::Edit::Enter => self.search_focus = false,
                    _ => {}
                }
            }
            let changed = f.text != self.query;
            let was_empty = self.query.trim().is_empty();
            self.query = f.text;
            self.query_cur = f.cur;
            if changed {
                self.refilter();
                // Une recherche non vide ouvre la page de résultats ; la vider la referme.
                if was_empty && !self.query.trim().is_empty() {
                    self.remember();
                    self.view = View::Search;
                } else if self.query.trim().is_empty() && self.view == View::Search {
                    self.back();
                }
            }
            cx.notify();
            return;
        }
        if k.modifiers.control && k.key == "b" {
            self.sidebar_compact = !self.sidebar_compact;
            self.settings.sidebar_compact = self.sidebar_compact;
            store::save_settings(&self.dirs.config, &self.settings);
            cx.notify();
            return;
        }
        // Sortie explicite : elle ne dépend pas de la fermeture de fenêtre, donc elle
        // marche encore quand « garder la musique » intercepte Super+W / Super+Q.
        // Ctrl+Maj+Q plutôt que Ctrl+Q, déjà pris par Omarchy (« Close window »).
        if (k.modifiers.control || k.modifiers.platform) && k.modifiers.shift && k.key == "q" {
            self.persist_progress();
            self.quit.store(true, std::sync::atomic::Ordering::SeqCst);
            cx.notify();
            return;
        }
        if k.modifiers.control || k.modifiers.platform || k.modifiers.alt {
            return;
        }
        match k.key.as_str() {
            "space" => self.toggle_play(),
            "l" => {
                self.lyrics_open = !self.lyrics_open;
                if self.lyrics_open {
                    // Le morceau n'a jamais été cherché (écran fermé) : on demande maintenant.
                    self.lyrics_for = None;
                    self.refresh_lyrics(cx);
                }
            }
            "[" | "^" => self.nudge_speed(-0.05),
            "]" | "$" => self.nudge_speed(0.05),
            "escape" => {
                if self.lyrics_open {
                    self.lyrics_open = false;
                    cx.notify();
                    return;
                }
                if self.add_songs_open {
                    self.add_songs_open = false;
                    self.add_songs_focus = false;
                    cx.notify();
                    return;
                }
                if self.pl_menu_open.is_some() {
                    self.pl_menu_open = None;
                    cx.notify();
                    return;
                }
                if self.queue_open {
                    self.queue_open = false;
                    self.right_tab = 0;
                    self.settings.queue_open = false;
                    store::save_settings(&self.dirs.config, &self.settings);
                    cx.notify();
                    return;
                }
                self.sort_open = false;
                if !self.query.is_empty() {
                    self.query.clear();
                    self.refilter();
                }
            }
            "right" if k.modifiers.shift => {
                if let Some(p) = &self.player {
                    p.step(1);
                }
            }
            "left" if k.modifiers.shift => {
                if let Some(p) = &self.player {
                    p.step(-1);
                }
            }
            "right" => {
                if let Some(p) = &self.player {
                    p.media_control("seek-forward");
                }
            }
            "left" => {
                if let Some(p) = &self.player {
                    p.media_control("seek-backward");
                }
            }
            "up" | "down" => {
                let v = (self.volume + if k.key == "up" { 0.05 } else { -0.05 }).clamp(0.0, 1.0);
                self.set_volume(v, cx);
                self.toast(format!("Volume: {}%", (v * 100.0).round() as u32));
                return;
            }
            _ => return,
        }
        cx.notify();
    }

    /// Relit les dossiers de musique en arrière-plan, puis met la bibliothèque à jour.
    pub fn rescan(&mut self, cx: &mut Context<Self>) {
        if self.scanning {
            // Le scan en cours ne verra pas ce changement : on en redemande un à la fin.
            self.scan_again = true;
            return;
        }
        self.scan_again = false;
        let folders: Vec<std::path::PathBuf> = self.settings.folders.iter().filter(|f| Path::new(f).is_dir()).map(std::path::PathBuf::from).collect();
        self.scanning = true;
        let formats = self.settings.formats.clone();
        // Les pochettes déjà extraites restent celles d'Écho (mêmes noms, même contenu).
        let covers = self.dirs.covers();
        let previous: HashMap<String, CoreTrack> = self.core.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        let (config, overrides) = (self.dirs.config.clone(), self.overrides.clone());
        cx.spawn(async move |this, cx| {
            let work = cx.background_executor().spawn(async move {
                let (tracks, _covers) = echo_core::library::scan(&folders, &covers, &formats, &previous);
                // Les vignettes des listes, une à une (la grande pochette reste affichée en attendant).
                for t in &tracks {
                    if let Some(name) = &t.cover {
                        let _ = echo_core::thumbs::ensure(&covers.join(name));
                    }
                }
                let cache = echo_core::store::Cache { folder: folders.first().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default(), tracks: tracks.clone() };
                echo_core::store::save_cache(&config, &cache);
                let _ = overrides;
                tracks
            });
            let tracks = work.await;
            let _ = this.update(cx, |this: &mut Echo, cx| {
                this.apply_scan(tracks);
                // Un scan a été demandé pendant celui-ci : on le rejoue maintenant.
                if this.scan_again {
                    this.scan_again = false;
                    this.rescan(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// La bibliothèque relue : morceaux, albums et artistes refaits, le lecteur prévenu.
    pub fn apply_scan(&mut self, tracks: Vec<CoreTrack>) {
        self.scanning = false;
        // La file garde ses MORCEAUX, pas ses positions : le scan peut trier autrement.
        // (Avant : `queue.retain(|r| r < items.len())` — après un tri différent, les rangs
        // désignaient d'autres morceaux, et le lecteur jouait ou affichait la mauvaise piste.)
        let ids = self.queue_ids();
        let playing = self.now.lock().unwrap().id.clone();
        self.items = build_items(&tracks, &self.overrides, &self.dirs);
        self.index_of = self.items.iter().enumerate().map(|(i, it)| (it.id.clone(), i)).collect();
        self.core = Arc::new(with_gains(tracks, &self.overrides).into_iter().map(|t| (t.id.clone(), t)).collect());
        *self.shared.write().unwrap() = self.core.clone();
        self.queue = ids.iter().filter_map(|id| self.index_of.get(id).copied()).collect();
        self.refilter();
        self.rebuild_browse();
        // Le moteur doit connaître la nouvelle correspondance : même morceau, nouvelle place.
        if let Some(pos) = playing.as_ref().and_then(|id| self.queue.iter().position(|&r| self.items[r].id == *id)) {
            if let Some(p) = &self.player {
                p.queue(self.queue_ids(), pos, self.shuffle, self.repeat.clone());
            }
        } else if playing.is_some() {
            // Le morceau qui jouait a disparu du disque : la lecture s'arrête proprement.
            if let Some(p) = &self.player {
                p.set_playing(false);
            }
        }
        self.start_watch();
    }

    /// Surveille les dossiers : un fichier ajouté ou retiré déclenche une relecture.
    pub fn start_watch(&mut self) {
        let dirty = self.dirty.clone();
        self.watch = if self.settings.watch { echo_core::watch::FolderWatch::start(&self.settings.folders, move || dirty.store(true, Ordering::SeqCst)) } else { None };
    }

    /// Choisit des dossiers de musique à ajouter.
    pub fn add_folders(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions { files: false, directories: true, multiple: true, prompt: Some("Add a music folder".into()) });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                let _ = this.update(cx, |this: &mut Echo, cx| {
                    let before = this.settings.folders.len();
                    for p in paths {
                        let s = p.to_string_lossy().into_owned();
                        if !this.settings.folders.contains(&s) {
                            this.settings.folders.push(s);
                        }
                    }
                    let added = this.settings.folders.len() - before;
                    store::save_settings(&this.dirs.config, &this.settings);
                    if added > 0 {
                        this.toast(if added > 1 { format!("{added} folders added.") } else { "Folder added.".to_string() });
                        this.rescan(cx);
                    } else {
                        this.toast("That folder is already in your library.");
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Albums, artistes et listes automatiques : à refaire quand la bibliothèque, les favoris
    /// ou les écoutes changent.
    pub fn rebuild_browse(&mut self) {
        self.browse = Browse::build(&self.items, &self.core, &self.stats);
        self.load_photos();
    }

    /// Lit une liste de morceaux (album, artiste, playlist), au début ou à partir de `start`.
    /// Les vidéos sans piste son sont laissées de côté.
    pub fn play_rows(&mut self, rows: &[usize], start: Option<usize>, shuffle: bool) {
        let playable: Vec<usize> = rows.iter().copied().filter(|&r| self.core.get(&self.items[r].id).is_none_or(|t| t.has_audio)).collect();
        if playable.is_empty() {
            return;
        }
        self.queue = playable;
        if shuffle {
            self.shuffle = true;
        }
        let at = start.and_then(|s| self.queue.iter().position(|&r| r == s));
        let pos = at.unwrap_or_else(|| {
            if shuffle {
                let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos() as usize).unwrap_or(0);
                seed % self.queue.len()
            } else {
                0
            }
        });
        self.play_at(pos);
    }

    /// Ajoute des morceaux à la fin de la file.
    pub fn enqueue_rows(&mut self, rows: &[usize]) {
        let was_empty = self.queue.is_empty();
        for &r in rows {
            if self.core.get(&self.items[r].id).is_none_or(|t| t.has_audio) {
                self.queue.push(r);
            }
        }
        if !was_empty {
            self.queue_changed(self.queue.len());
        }
    }

    /// Une ligne relue après une correction : titre, artiste, album, pochette.
    pub fn refresh_item(&mut self, id: &str) {
        // Le rang peut avoir changé : l'id est la seule clé fiable.
        let Some(row) = self.index_of.get(id).copied() else { return };
        let Some(t) = self.core.get(id).cloned() else { return };
        let o = self.overrides.get(&t.id);
        let cover_name = o.and_then(|o| o.cover.clone()).or_else(|| t.cover.clone());
        let full = cover_name.map(|n| self.dirs.cover_file(&n)).filter(|p| p.is_file());
        let it = &mut self.items[row];
        it.title = o.and_then(|o| o.title.clone()).unwrap_or_else(|| t.title.clone()).into();
        it.artist = o.and_then(|o| o.artist.clone()).unwrap_or_else(|| t.artist.clone()).into();
        it.album = o.and_then(|o| o.album.clone()).unwrap_or_else(|| t.album.clone()).into();
        it.thumb = full.as_ref().map(|f| echo_core::thumbs::existing(f).unwrap_or_else(|| f.clone()));
        it.cover = full;
        self.refilter();
        self.rebuild_browse();
    }

    /// Les couleurs suivent les réglages (palette, thème, rayon, taille du texte).
    pub fn restyle(&mut self) {
        self.th = Theme::with_zoom(&self.settings.palette, resolved_dark(&self.settings), self.settings.radius, &self.settings.text_size, self.settings.zoom, &self.settings.font);
    }

    /// « Clair ou sombre » des dispositions compacte et minimaliste.
    pub fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.settings.theme = if self.th.dark { "light" } else { "dark" }.into();
        self.settings_changed(cx);
    }

    pub fn font(&self) -> &'static str {
        self.th.family()
    }

    /// La file est-elle affichée dans le tiroir (et non dans une page) ?
    pub fn queue_in_drawer(&self) -> bool {
        self.queue_open
    }

    /// Les animations sont-elles actives ? (réglage « Animations »)
    pub fn anim(&self) -> bool {
        self.settings.animations
    }

    /// Va sur une page racine (sidebar). L'historique repart de zéro.
    pub fn go(&mut self, view: View) {
        if self.view != view || self.lib_open.is_some() || !self.pl_open.is_empty() {
            self.history.clear();
            self.view = view;
            self.lib_open = None;
            self.page_query.clear();
            self.page_focus = false;
        }
    }

    /// Mémorise la page qu'on quitte, pour la flèche « précédent ».
    pub fn remember(&mut self) {
        self.history.push(Crumb { view: self.view, open: self.lib_open.clone(), pl: self.pl_open.clone() });
    }

    /// Revient à la page précédente.
    pub fn back(&mut self) -> bool {
        match self.history.pop() {
            Some(c) => {
                self.view = c.view;
                self.lib_open = c.open;
                self.pl_open = c.pl;
                true
            }
            None => false,
        }
    }

    /// Relit les morceaux depuis la mémoire après un masquage : la file garde ses morceaux.
    pub fn rebuild_library(&mut self) {
        let ids = self.queue_ids();
        let mut tracks: Vec<CoreTrack> = self.core.values().cloned().collect();
        tracks.sort_by(|a, b| a.path.cmp(&b.path));
        self.items = build_items(&tracks, &self.overrides, &self.dirs);
        self.index_of = self.items.iter().enumerate().map(|(i, it)| (it.id.clone(), i)).collect();
        self.queue = ids.iter().filter_map(|id| self.index_of.get(id).copied()).collect();
        self.refilter();
        self.rebuild_browse();
    }

    /// Un réglage a changé : enregistré, appliqué au lecteur, thème mis à jour.
    pub fn settings_changed(&mut self, cx: &mut Context<Self>) {
        store::save_settings(&self.dirs.config, &self.settings);
        // La surveillance des dossiers suit son réglage sans attendre un scan.
        self.start_watch();
        self.services.notify.store(self.settings.notify, Ordering::Relaxed);
        self.restyle();
        self.apply_services();
        if let Some(p) = &self.player {
            p.configure(&self.settings);
        }
        cx.notify();
    }

    // ---------- bibliothèque et recherche ----------

    /// Recalcule la liste affichée : recherche (sans accents ni majuscules), puis tri.
    pub fn refilter(&mut self) {
        let mut v = self.search_rows(&self.query.clone());
        let items = &self.items;
        match self.sort {
            Sort::Title => v.sort_by_cached_key(|&i| echo_core::lyrics::fold(&items[i].title)),
            Sort::Artist => v.sort_by_cached_key(|&i| (echo_core::lyrics::fold(&items[i].artist), echo_core::lyrics::fold(&items[i].title))),
            Sort::Album => v.sort_by_cached_key(|&i| (echo_core::lyrics::fold(&items[i].album), echo_core::lyrics::fold(&items[i].title))),
            Sort::Duration => v.sort_by_key(|&i| items[i].duration_ms),
        }
        self.visible = v;
    }

    /// Les morceaux qui répondent à une recherche, simple ou avancée (`artiste:ninho année>2018`),
    /// dans l'ordre de la bibliothèque.
    pub fn search_rows(&self, text: &str) -> Vec<usize> {
        let q = echo_core::search::parse(text);
        if q.is_empty() {
            return (0..self.items.len()).collect();
        }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let ctx = echo_core::search::Context { stats: &self.stats, now };
        (0..self.items.len())
            .filter(|&i| {
                let it = &self.items[i];
                let Some(t) = self.core.get(&it.id) else { return false };
                echo_core::search::matches(&q, &echo_core::search::Subject { track: t, title: &it.title, artist: &it.artist, album: &it.album }, &ctx)
            })
            .collect()
    }

    pub fn current_row(&self) -> Option<usize> {
        let id = self.now.lock().unwrap().id.clone()?;
        self.index_of.get(&id).copied()
    }

    /// Les favoris qui existent encore dans la bibliothèque, dans l'ordre des favoris.
    /// (Un favori peut viser un fichier retiré du disque : il ne doit ni compter ni s'afficher.)
    pub fn favorite_rows(&self) -> Vec<usize> {
        self.stats.favorites.iter().filter_map(|id| self.index_of.get(id).copied()).collect()
    }

    pub fn is_favorite(&self, id: &str) -> bool {
        self.stats.favorites.iter().any(|f| f == id)
    }

    pub fn toggle_favorite(&mut self, id: &str) {
        let on = !self.is_favorite(id);
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        self.stats.set_favorite(id, on, now);
        let _ = store::save_stats(&self.dirs.config, &self.stats);
        self.rebuild_browse();
        if echo_core::search::parse(&self.query).advanced {
            self.refilter();
        }
    }

    // ---------- file d'attente ----------

    pub fn queue_ids(&self) -> Vec<String> {
        self.queue.iter().filter_map(|&i| self.items.get(i).map(|it| it.id.clone())).collect()
    }

    /// Rang dans la file du morceau qui joue.
    pub fn current_pos(&self) -> Option<usize> {
        let row = self.current_row()?;
        self.queue.iter().position(|&r| r == row)
    }

    /// Clic dans la bibliothèque : la liste affichée devient la file, et le morceau joue.
    pub fn play_from_list(&mut self, row: usize) {
        if self.items.is_empty() {
            return;
        }
        self.queue = self.visible.clone();
        let pos = self.queue.iter().position(|&r| r == row).unwrap_or(0);
        self.play_at(pos);
    }

    pub fn play_at(&self, pos: usize) {
        if let Some(player) = &self.player {
            player.play(self.queue_ids(), pos, true, None, self.shuffle, self.repeat.clone());
        }
    }

    /// Aléatoire : la liste affichée devient la file, et un morceau part au hasard.
    pub fn play_shuffled(&mut self) {
        if self.items.is_empty() || self.visible.is_empty() {
            return;
        }
        self.shuffle = true;
        self.queue = self.visible.clone();
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos() as usize).unwrap_or(0);
        self.play_at(seed % self.queue.len());
    }

    /// Lecture ou pause ; sans file, joue la bibliothèque depuis le début.
    pub fn toggle_play(&mut self) {
        let playing = self.now.lock().unwrap().playing;
        if self.queue.is_empty() && !playing {
            if let Some(&first) = self.visible.first() {
                self.play_from_list(first);
            }
            return;
        }
        if let Some(p) = &self.player {
            p.set_playing(!playing);
        }
    }

    pub fn queue_changed(&self, hint: usize) {
        let Some(player) = &self.player else { return };
        let ids = self.queue_ids();
        // La file a changé sous les pieds du moteur : on la lui redonne telle quelle.
        // Ne JAMAIS démarrer la lecture ici — c'est une synchronisation, pas une action.
        match self.current_pos() {
            Some(cur) => player.queue(ids, cur, self.shuffle, self.repeat.clone()),
            None if !ids.is_empty() => {
                // Plus rien ne joue : on garde la file prête, sans autoplay.
                let pos = hint.min(ids.len().saturating_sub(1));
                player.queue(ids, pos, self.shuffle, self.repeat.clone());
                player.set_playing(false);
            }
            None => player.set_playing(false),
        }
    }

    pub fn remove_from_queue(&mut self, pos: usize) {
        if pos < self.queue.len() {
            self.queue.remove(pos);
            self.queue_changed(pos);
        }
    }

    pub fn move_in_queue(&mut self, from: usize, to: usize) {
        if from < self.queue.len() && to < self.queue.len() && from != to {
            let item = self.queue.remove(from);
            self.queue.insert(to, item);
            self.queue_changed(to);
        }
    }

    /// « Vider » garde seulement le morceau qui joue.
    pub fn clear_queue(&mut self) {
        let keep = self.current_pos().map(|p| self.queue[p]);
        self.queue.clear();
        if let Some(row) = keep {
            self.queue.push(row);
            self.queue_changed(0);
        }
    }

    pub fn set_repeat(&mut self, mode: &str) {
        self.repeat = mode.to_string();
        self.queue_changed(0);
    }

    pub fn set_shuffle(&mut self, on: bool) {
        self.shuffle = on;
        self.queue_changed(0);
    }

    pub fn apply_volume(&mut self) {
        if let Some(p) = &self.player {
            p.volume(self.volume as f64, self.muted);
        }
    }

    // ---------- paroles ----------

    pub fn refresh_lyrics(&mut self, cx: &mut Context<Self>) {
        let id = self.now.lock().unwrap().id.clone();
        // Les paroles ne se chargent que si quelqu'un les regarde (tiroir sur l'onglet
        // Paroles, ou écran plein). Avant : chaque morceau écouté partait sur LRCLIB et
        // décodait sa pochette, même sans jamais ouvrir les paroles.
        let wanted = self.lyrics_open || (self.queue_open && self.right_tab == 1);
        if id == self.lyrics_for || !wanted {
            if !wanted && self.lyrics_busy.is_some() {
                // On quitte l'écran : la recherche en vol n'a plus d'objet.
                self.lyrics_busy = None;
            }
            return;
        }
        self.lyrics_seq += 1;
        self.lyrics_for = id.clone();
        self.lyrics_busy = None;
        let Some(track) = id.as_ref().and_then(|id| self.core.get(id)).cloned() else {
            self.lyrics = None;
            return;
        };
        self.lyrics_anchors = store::load_lyrics_sync(&self.dirs.config).get(&track.id).cloned().unwrap_or_default();
        self.lyrics_active = None;
        self.lyrics_bg = None;
        if let Some(cover) = track.cover.as_deref() {
            let path = self.dirs.cover_file(cover);
            if path.is_file() {
                self.prepare_lyrics_bg(&path);
            }
        }
        // Disque (fichier .lrc voisin, tag du fichier) ou cache des recherches passées.
        if let Some(l) = find_lyrics(&self.dirs, &track) {
            self.lyrics = Some(l);
            return;
        }
        self.lyrics = None;
        // Rien sur l'ordinateur : la base libre LRCLIB, seulement si le réglage l'autorise.
        if !self.settings.lyrics_online || track.artist.trim().is_empty() || track.title.trim().is_empty() {
            return;
        }
        self.lyrics_busy = id.clone();

        // La recherche LRCLIB tourne hors du fil de l'interface ; la page se redessine à l'arrivée.
        let q = Query { artist: track.artist.clone(), title: track.title.clone(), album: track.album.clone(), duration_ms: track.duration_ms, video: track.video };
        let cache = self.dirs.real_cache.clone();
        let want = track.id.clone();
        let seq = self.lyrics_seq;
        cx.spawn(async move |this, cx| {
            let work = cx.background_executor().spawn(async move {
                let rt = tokio::runtime::Builder::new_current_thread().enable_all().build();
                match rt {
                    Ok(rt) => rt.block_on(echo_core::lyrics::online(&cache, &q)),
                    Err(_) => Lyrics::none(),
                }
            });
            let found = work.await;
            let _ = this.update(cx, |this: &mut Echo, cx| {
                // Le morceau a pu changer — ou une recherche plus récente partir — pendant
                // celle-ci : seule la dernière réponse compte.
                if this.lyrics_seq == seq && this.lyrics_busy.as_deref() == Some(want.as_str()) {
                    this.lyrics = if found.found() { Some(found) } else { None };
                    this.lyrics_busy = None;
                    this.lyrics_active = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Prépare le fond de l'écran des paroles : la pochette réduite à quelques pixels et
    /// floutée, puis enregistrée. Agrandie par le moteur d'affichage, elle donne un vrai
    /// flou lisse, sans les traînées d'un empilement de copies.
    pub fn prepare_lyrics_bg(&mut self, cover: &std::path::Path) {
        let dir = self.dirs.my_covers().join("lyrics-bg");
        let _ = std::fs::create_dir_all(&dir);
        let stem = cover.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let out = dir.join(format!("{stem}-blur2.jpg"));
        if out.is_file() {
            self.lyrics_bg = Some(out);
            return;
        }
        let Ok(bytes) = std::fs::read(cover) else { return };
        let Some(img) = image::load_from_memory(&bytes).ok() else { return };
        // 96 px de côté : assez pour garder les couleurs, assez flou pour ne garder aucun
        // détail. (48 px laissait des blocs visibles une fois étiré en plein écran.)
        let small = img.resize_to_fill(96, 96, image::imageops::FilterType::Triangle);
        let small = image::imageops::blur(&small, 4.0);
        let mut file = match std::fs::File::create(&out) {
            Ok(f) => f,
            Err(_) => return,
        };
        let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut file, 80);
        if enc.encode_image(&small).is_ok() {
            self.lyrics_bg = Some(out);
        }
    }

    /// Garde les calages du morceau affiché (lyrics_sync.json).
    pub fn save_lyrics_anchors(&self) {
        let Some(id) = self.lyrics_for.clone() else { return };
        let mut map = store::load_lyrics_sync(&self.dirs.config);
        if self.lyrics_anchors.is_empty() {
            map.remove(&id);
        } else {
            map.insert(id, self.lyrics_anchors.clone());
        }
        let _ = store::save_lyrics_sync(&self.dirs.config, &map);
    }

    /// « Caler » : la ligne cliquée est chantée à la position actuelle du fichier.
    /// La ligne chantée a changé : on garde laquelle (le défilement la suit).
    pub fn follow_lyric(&mut self, line: Option<usize>) {
        self.lyrics_active = line;
    }

    pub fn anchor_lyric(&mut self, line_ms: u64) {
        let now = self.now.lock().unwrap().pos();
        self.lyrics_anchors = echo_core::lyrics::add_anchor(&self.lyrics_anchors, now, line_ms);
        self.save_lyrics_anchors();
        self.lyrics_active = None;
    }

    /// Décale le calage courant (ou en crée un) de `delta_ms` : les paroles arrivent plus tôt
    /// quand le delta est positif.
    pub fn nudge_lyrics(&mut self, delta_ms: i64) {
        let now = self.now.lock().unwrap().pos();
        if let Some(cur) = echo_core::lyrics::active_anchor(&self.lyrics_anchors, now) {
            if let Some(i) = self.lyrics_anchors.iter().position(|a| a.at_ms == cur.at_ms) {
                self.lyrics_anchors[i].lyric_ms = (cur.lyric_ms as i64 - delta_ms).max(0) as u64;
            }
        } else {
            let lyric_now = echo_core::lyrics::lyric_time(&self.lyrics_anchors, now).max(0) as u64;
            self.lyrics_anchors = echo_core::lyrics::add_anchor(&self.lyrics_anchors, now, (lyric_now as i64 - delta_ms).max(0) as u64);
        }
        self.save_lyrics_anchors();
        self.lyrics_active = None;
    }
}

/// Le bureau préfère-t-il le sombre ? (portail XDG `org.freedesktop.appearance`)
/// Rend `None` quand personne ne répond : on garde alors le sombre de la marque.
///
/// La réponse est gardée : `gdbus` est un processus, et l'appeler à chaque `restyle()`
/// (donc à chaque réglage touché) bloquait le fil de l'interface.
fn system_prefers_dark() -> Option<bool> {
    use std::sync::OnceLock;
    static CACHE: OnceLock<Option<bool>> = OnceLock::new();
    *CACHE.get_or_init(|| {
        let out = std::process::Command::new("gdbus")
            .args([
                "call",
                "--session",
                "--dest",
                "org.freedesktop.portal.Desktop",
                "--object-path",
                "/org/freedesktop/portal/desktop",
                "--method",
                "org.freedesktop.portal.Settings.Read",
                "org.freedesktop.appearance",
                "color-scheme",
            ])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        // Réponse : « (<<uint32 1>>,) ». 1 = sombre, 2 = clair, 0 = pas de préférence.
        let text = String::from_utf8(out.stdout).ok()?;
        let n = text.split(|c: char| !c.is_ascii_digit()).filter(|s| !s.is_empty()).next().and_then(|s| s.parse::<u8>().ok());
        match n {
            Some(1) => Some(true),
            Some(2) => Some(false),
            _ => None,
        }
    })
}

/// Clair ou sombre : le réglage, ou la préférence du bureau quand il dit « Système ».
fn resolved_dark(s: &Settings) -> bool {
    match s.theme.as_str() {
        "light" => false,
        "dark" => true,
        // « system » : on demande au bureau, et on retombe sur le sombre de la marque.
        _ => system_prefers_dark().unwrap_or(true),
    }
}
