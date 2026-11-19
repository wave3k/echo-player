# Groove — plan de construction (2026-11-19)

Spec : `docs/superpowers/specs/2026-11-19-groove-design.md`.
Maquettes : `design/groove/`.
Cible : `crates/echo-gpui` uniquement. La version Tauri reste intacte sur sa branche.

Décisions prises après relecture :

- **Now playing** : la pochette et le titre vivent dans la barre de lecture ; le visualiseur
  s'affiche dans l'en-tête de l'écran Album (et en plein écran via le bouton d'expansion), pas
  sur un écran dédié. L'écran « Listen » disparaît.
- **Contrôles de maquette sans données** : l'interface est construite **maintenant** ; les
  fonctions manquantes sont branchées sur des implémentations simples et honnêtes plutôt que
  factices :
  - « Edit tags » album/artiste → applique l'éditeur existant au morceau sélectionné, en
    boucle sur les morceaux quand la modification est globale (titre d'album, genre).
  - « Custom order » → réordonnancement réel de `playlist.tracks` (glisser-déposer existant).
  - « Date added » favoris → nouveau champ `favorites_at` dans `Stats`, migrateur.
  - « Keep the music going » → autoplay même artiste / même genre, puis aléatoire local.
  - Badge qualité → profondeur et taux d'échantillonnage lus par `lofty`.
- **Genres** : découpe sur `;`, `/`, `,`, `&` ; normalisation casse et espaces ; les vides
  disparaissent ; agrégation côté moteur.
- **Cache bibliothèque** : version de cache incrémentée pour relire les nouveaux champs une fois.
- **File** : se replie automatiquement sous 1280 px de large.
- **Geist** : fichiers variables `Geist[wght].ttf` et `GeistMono[wght].ttf` (OFL), embarqués.

---

## Étape 0 — Fondations (thème, polices, jetons)

- `assets/`: ajouter `geist.ttf`, `geist_mono.ttf` ; retirer sora/outfit/space au moment du
  nettoyage final (garder pendant la bascule).
- `theme.rs` : remplacer `Pal`/`Palette` par la nouvelle table `CARBON`/`EMBER`/`IRIS` (sombre +
  clair), nouveaux jetons : `surface`, `surface2`, `highlight`, `highlight2`, `chip`, `accent`,
  `accent_ink`, `line`, `muted`, `muted2`, `text`, `bg`, `danger`.
  Conserver `soft/md/lg` (rayons) et `rem`.
- `theme.rs` : échelle typographique (`display`, `title`, `section`, `body`, `meta`, `label`,
  `mono`) qui remplace les appels `th.rem(...)` dispersés.
- `settings.rs` : palettes = Carbon / Ember / Iris ; police supprimée (Geist) ; disposition
  supprimée. Migration des valeurs `nuit/aurore/menthe/prune` → Carbon/Ember/Iris et
  `mode` ignoré.

**Vérification** : l'app compile et s'ouvre avec le nouveau fond et la nouvelle police.

## Étape 1 — Coquille (sidebar, barre du haut, barre de lecture, routeur)

- `app.rs` : nouveau `View` : `Library`, `Album(String)`, `Artist(String)`, `Playlist(String)`,
  `Favorites`, `Recent`, `Folders`, `Settings`, `Search`. `Open` disparaît au profit de `View`.
- Historique de navigation : `Vec<View>` + `push/pop`, flèches de la barre du haut, `Échap`.
- `views.rs` : `sidebar` (logo, tagline, COLLECTION, PLAYLISTS, Made by you, pied),
  `top_bar` (flèches, recherche, LOCAL LIBRARY, Import music), `player_bar` (layout maquette),
  `shell()` qui compose les trois et rend la page.
- `ui.rs` : ajouter `wordmark()`, `logo_mark()`, `pill()`, `stat_card()`, `tabs()`, `nav_row()`,
  `play_fab()`.
- Suppression de `compact.rs`, `minimal.rs`, `sheet.rs`, `embedded.rs` et de leurs appels.

**Vérification** : navigation entre les pages vides, coquille identique à la maquette.

## Étape 2 — Library

- `browse_ui.rs` / `browse.rs` : onglets Albums / Songs / Artists / Genres, tri, bascule
  grille-liste, en-tête éditorial + carte de stats, grille d'albums avec bouton lecture au
  survol, section « Back in rotation ».
- `echo-core/collection.rs` : agrégats genres, compteurs et taille totale.

**Vérification** : la page ressemble à `01-library.png` avec la vraie bibliothèque.

## Étape 3 — Album

- `browse_ui.rs` : en-tête album (pochette 300, badge qualité, actions), « All tracks »,
  colonne Quality, pied de liste (chemin, Edit tags), panneau de file.
- `echo-core` : `bit_depth`, `sample_rate`, `lossless` dans `Track`, lus par `lofty`,
  version de cache +1.
- Visualiseur déplacé dans l'en-tête.

**Vérification** : `screen-a.png`.

## Étape 4 — Artist

- `browse_ui.rs` : bandeau, photo, onglets Songs/Albums/Artist info, colonnes de droite.
- `echo-core/store.rs` : `Stats.artists: Vec<String>` (favoris d'artiste) + migration.

**Vérification** : page artiste complète.

## Étape 5 — Playlist

- `playlists_ui.rs` : en-tête mosaïque, actions, tableau, colonne « Make it your own »,
  réordonnancement, export M3U existant.

**Vérification** : `screen-b.png`.

## Étape 6 — Favorites + Recently played + Local folders + Search

- `views.rs` : trois pages, réutilisant les composants de Library.
- `echo-core/store.rs` : `favorites_at` (date d'ajout) + migration ; requêtes « récents ».
- `search.rs` déjà présent ; page de résultats groupée + aide.

**Vérification** : `favorites.png`, `local-folders.png`, recherche fonctionnelle.

## Étape 7 — Settings

- `settings.rs` : cinq onglets de la spec, en pleine page, en-tête « Make it sound like you. »,
  bouton Reset.
- `echo-core/player.rs` : `BANDS` 5 → 10, préréglages recalculés, réglages existants convertis.

**Vérification** : tous les réglages agissent ; rien de décoratif.

## Étape 8 — Fenêtres secondaires et finitions

- `overlay.rs` : menu, édition, pochette, photos, doublons, vitesse, paroles, aide, prompt,
  confirmation, toasts — restylés avec les nouveaux composants.
- `tray.rs`, `discord.rs`, MPRIS : nom, logo, tooltip Groove.
- Suppression des réglages morts (police, disposition) et des chaînes françaises de l'UI.

**Vérification** : `clippy` propre, tests cœur verts, mémoire PSS ≤ 110 Mo.

## Étape 9 — Identité et paquets

- Renommage mécanique `echo-core` → `groove-core`, `echo-gpui` → `groove-gpui`, binaire
  `groove`, identifiant `com.groove.player`, `.desktop`, icônes, migration des dossiers.
- `packaging/` : build/install pour Groove ; README et site à jour.

**Vérification** : `./packaging/build.sh && ./packaging/install.sh`, lancement depuis le menu.
