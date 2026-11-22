<div align="center">

<img src="packaging/icons/groove-256.png" width="112" alt="Icône de Groove" />

# Groove

**Un lecteur de musique local pour Linux : léger, sans publicité, sans compte, sans connexion obligatoire.**

Tu lui montres un dossier, il joue tout ce qu'il contient.

![Rust](https://img.shields.io/badge/Rust-1.77+-000000?logo=rust&logoColor=white)
![GPUI](https://img.shields.io/badge/interface-GPUI-000000)
![Linux](https://img.shields.io/badge/Linux-FCC624?logo=linux&logoColor=black)
![GStreamer](https://img.shields.io/badge/son-GStreamer-EE5A24)
![Licence MIT](https://img.shields.io/badge/licence-MIT-green)

![Groove](design/groove/screen-a.png)

</div>

---

## Sommaire

- [Fonctionnalités](#fonctionnalités)
- [Installation](#installation)
- [Utilisation](#utilisation)
- [Raccourcis clavier](#raccourcis-clavier)
- [Formats pris en charge](#formats-pris-en-charge)
- [Architecture](#architecture)
- [Développement](#développement)
- [Données et vie privée](#données-et-vie-privée)
- [Licence](#licence)

## Fonctionnalités

| | |
|---|---|
| 📁 **Bibliothèque** | Un ou plusieurs dossiers analysés en profondeur : titre, artiste, album, durée, pochette. Les nouveaux fichiers apparaissent tout seuls. Les analyses suivantes ne relisent que les fichiers modifiés. |
| 🎤 **Featurings** | Les invités sont reconnus dans l'artiste (« Tiakola x Dave », « Ninho feat. Niska ») et dans le titre (« (feat. Dave) ») : chaque artiste a sa liste, featurings compris, et le clic droit sur un morceau mène à ses artistes. |
| 🔊 **Son** | Volume égal (niveau des plateformes de streaming, sans saturer), égaliseur à 10 bandes et préréglages, fondu enchaîné de 3, 6 ou 10 s. |
| 🎤 **Paroles** | Paroles synchronisées en plein écran (touche **L**) : la ligne chantée s'illumine au centre, un clic sur une ligne y saute. Lues dans un fichier `.lrc` à côté du morceau, dans les tags du fichier, ou en ligne (à activer : seuls l'artiste, le titre, l'album et la durée sont envoyés) sur [LRCLIB](https://lrclib.net), base libre de paroles synchronisées. Un clip plus long que le son se cale en un clic : on touche la ligne au moment où elle est chantée, et le calage est retenu. |
| 🖼️ **Pochettes en ligne** | Pour les morceaux sans pochette (à activer) : recherche sur [MusicBrainz](https://musicbrainz.org) et le [Cover Art Archive](https://coverartarchive.org), bases libres et sans compte, puis Deezer en secours. Une pochette n'est posée que si l'artiste, le titre et la durée correspondent, et jamais à la place d'une pochette choisie à la main. |
| 💿 **Albums et artistes** | Onglets **Albums**, **Artistes** et **Genres** : une grille de pochettes, puis la page d'un album (pistes dans l'ordre du disque, année, durée) ou d'un artiste (ses plus écoutés, ses albums, ses morceaux et ses featurings). |
| 📃 **Playlists** | Crée tes playlists, ajoute un morceau par clic droit → « Add to a playlist », réordonne par glisser-déposer. Importe et exporte au format M3U. Une **playlist intelligente** est une recherche sauvegardée qui se remplit seule, même avec les morceaux ajoutés plus tard. |
| ❤️ **Favoris et listes automatiques** | Un cœur pour aimer un morceau. La page Favorites montre les albums qu'on aime, les morceaux (avec leur date d'ajout), les albums et les artistes. Les autres listes se remplissent seules : ajoutés récemment, les plus écoutés, écoutés récemment, jamais écoutés, une liste par artiste. |
| 🌊 **Visualiseur** | Le son mis en image, dans « Écouter ». |
| 🧹 **Doublons** | **Réglages → Bibliothèque → Find duplicates** : le même morceau en plusieurs fichiers (MP3 et FLAC, clip téléchargé deux fois…), avec le fichier de meilleure qualité signalé. Un doublon se masque d'un clic ; le fichier n'est jamais supprimé, et on peut le réafficher. |
| 🔎 **Recherche et tri** | Recherche instantanée, sans tenir compte des accents. Tri par titre, artiste, album ou durée. Reste fluide avec des dizaines de milliers de morceaux. |
| 🧠 **Recherche avancée** | Des filtres à combiner : `artist:ninho`, `year>2018`, `duration<3:00`, `plays>10`, `added<30d`, `is:favorite`, `-live`… (le bouton **?** les rappelle). |
| ▶️ **Lecture** | Aléatoire (chaque morceau passe une fois), répétition de la file ou d'un titre, reprise au morceau et à la position de la dernière fois, « Keep the music going » pour prolonger dans le même artiste ou le même genre. |
| 📋 **File d'attente** | Le **tiroir de droite** (Queue / Lyrics / Info) : glisse un morceau pour le déplacer, retire-le d'un clic, vide la file en gardant le morceau en cours, ou enregistre-la comme playlist. |
| 🎛️ **Vitesse et effets** | Vitesse de 0,5× à 2×, en gardant la voix ou avec la tonalité qui suit, comme un disque (« slowed », « sped up »), réverbération, et le **volume propre à un morceau** trop fort ou trop faible, gardé pour lui. |
| 🎨 **Une seule disposition, réglable** | La disposition de la maquette. Barre latérale repliable en rail d'icônes (**Ctrl+B**), zoom de l'interface (90 / 100 / 110 / 125 %), police Geist ou celle du système. |
| ✏️ **Modifier un morceau** | Titre, artiste, album et pochette, par clic droit ou avec le bouton **Edit**. Tes fichiers ne sont jamais modifiés, et tu peux toujours revenir à l'original. |
| 🌗 **Apparence** | Thème clair, sombre ou celui du système. Palettes réglables, arrondis, animations désactivables. |
| ⌨️ **Intégration au bureau** | Touches média et widget du bureau (MPRIS), icône dans la barre du système, notification à chaque morceau, statut Discord « Écoute… » (activable), démarrage avec la session. |

## Installation

### Compiler depuis les sources (Linux)

Prérequis : [Rust](https://rustup.rs), GTK 3, et GStreamer.

```bash
git clone https://github.com/wave3k/echo-player.git
cd echo-player
./packaging/build.sh     # compile la version optimisée
./packaging/install.sh   # installe le programme, l'icône et l'entrée de menu
```

Aucun droit administrateur n'est nécessaire : tout est installé dans `~/.local`.
Groove s'ouvre ensuite depuis le menu des applications, ou avec la commande `groove`.

## Utilisation

1. **Add folder** en haut à droite.
2. Choisis un dossier de musique : il est analysé, et les morceaux apparaissent.
3. Clique un morceau pour le jouer. Clic droit pour le reste (playlist, file, favoris, édition).

## Raccourcis clavier

| Touche | Effet |
|---|---|
| `Espace` | Lecture / pause |
| `L` | Paroles en plein écran |
| `Échap` | Ferme les paroles, le tiroir, les boîtes |
| `Ctrl+B` | Replie ou déploie la barre latérale |
| `←` / `→` | Reculer / avancer de 5 s (`Maj` : morceau précédent / suivant) |
| `↑` / `↓` | Volume |
| `[` / `]` | Vitesse de lecture |

## Formats pris en charge

MP3, AAC (M4A), FLAC, WAV, OGG Vorbis, Opus, ALAC, WavPack, AIFF — selon les greffons GStreamer installés.
Les conteneurs vidéo (MP4, WebM, MKV, MOV) sont lus pour leur son ; leur image n'est pas affichée (Groove est un lecteur de musique).

## Architecture

```
crates/echo-core/    Le moteur : bibliothèque, tags, pochettes, paroles, lecteur GStreamer.
                     Aucune dépendance à l'interface, testable seul.
crates/echo-gpui/    L'application : interface native GPUI (Rust pur, sans WebView).
  app.rs             État, file d'attente, réglages, synchronisation avec le lecteur
  views.rs           La coquille : barre latérale, barre du haut, barre de lecture
  browse_ui.rs       Albums, artistes, pages d'album et d'artiste
  favorites_ui.rs    La page Favorites (bandeau, albums, onglets, filtres)
  playlists_ui.rs    Playlists et détail d'une playlist
  pages.rs           Recently played, Local folders, recherche
  lyrics_ui.rs       L'écran des paroles
  drawer.rs          Le tiroir de droite (Queue, Lyrics, Info)
  overlay.rs         Menus contextuels et boîtes de dialogue
  settings.rs        Les réglages
packaging/           build.sh, install.sh, l'icône vectorielle et make-icons.sh
design/groove/       Les maquettes de référence
```

## Développement

```bash
./packaging/build.sh     # compile crates/echo-gpui en release
./packaging/install.sh   # installe le binaire, l'icône et l'entrée de menu

cargo test --manifest-path crates/echo-core/Cargo.toml   # moteur
cd crates/echo-gpui && cargo run --release               # lance l'app
./packaging/make-icons.sh                                # régénère l'icône
```

## Données et vie privée

Ta musique et tes réglages restent sur ta machine : aucun compte, aucune statistique envoyée. Groove ne se connecte qu'à ces services, et seulement s'ils sont activés dans les réglages :

- **[LRCLIB](https://lrclib.net)** pour les paroles : artiste, titre, album et durée.
- **MusicBrainz**, **Cover Art Archive** et **Deezer** pour les pochettes : artiste, titre et durée.
- **Deezer** pour les photos d'artistes (si activé).
- **GitHub** pour vérifier les mises à jour.

Tout est stocké dans `~/.config/com.groove.player` (réglages, playlists, favoris) et `~/.cache/com.groove.player` (pochettes et vignettes). Les données de l'ancienne version, `com.echo.player`, sont reprises au premier lancement et jamais supprimées.

## Licence

MIT. Les polices Geist et Geist Mono sont sous SIL Open Font License.
