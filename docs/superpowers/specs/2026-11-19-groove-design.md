# Groove — refonte complète de l'interface (2026-11-19)

Écho devient **Groove** : nouvelle identité, nouvelle typographie, nouvelles palettes, et **tous**
les écrans redessinés d'après les maquettes Figma (`design/groove/`). Le travail se fait dans
`crates/echo-gpui` (GPUI, interface native). L'application Tauri n'est pas touchée pendant la
refonte.

## Pourquoi

L'interface actuelle fonctionne et ne déplaît pas, mais elle a été dessinée pour un lecteur
générique. La maquette Groove est plus lisible, plus éditoriale, et donne envie d'ouvrir
l'application. C'est un changement d'identité assumé, pas une réparation.

## Buts

- Une seule disposition, celle de la maquette : sidebar + barre du haut + contenu + barre de lecture.
- Tous les écrans refaits : Library, Album, Artist, Playlist, Favorites, Recently played,
  Search, Local folders, Settings, plus les fenêtres secondaires.
- Une identité cohérente : nom, logo, palette, typographie, icônes, tray, Discord, notifications.
- Interface **en anglais** pour cette version ; les libellés sont centralisés pour qu'une
  traduction française soit un remplacement de table, pas une chasse dans le code.

## Non-buts

- Pas de travail visuel dans la version Tauri (`src/`, `src-tauri/`).
- Pas de nouvelle fonctionnalité métier : mêmes capacités qu'Écho 1.5.0 (lecture, bibliothèque,
  playlists, paroles, MPRIS, Discord, notifications, tray, recherche avancée, doublons, M3U,
  vitesse et effets, pochettes et photos en ligne).
- Pas de thème clair « inventé » au-delà d'une déclinaison sobre de la même palette.
- Pas de contrôles factices : un réglage qui apparaît dans l'interface doit agir.

## Anti-buts

- Une interface bilingue à moitié, avec des restes de français.
- Des réglages de maquette sans implémentation (mode exclusif, « gapless » décoratif).
- Perdre la bibliothèque, les favoris, les playlists ou les réglages de l'utilisateur.

## Contraintes

- GPUI 0.2.2 : pas de `tracking`/letter-spacing, pas d'ombre portée, pas de flou. Les maquettes
  doivent être rendues avec les moyens réels de GPUI.
- Mémoire : cible actuelle ≈ 100 Mo avec le lecteur, à ne pas dégrader (PSS mesuré).
- Aucune police ne doit être chargée par le réseau : les fichiers sont embarqués.
- Le moteur `echo-core` reste la source de vérité (bibliothèque, lecture, statistiques).

---

## Identité

- **Nom** : Groove. Binaire `groove`. Identifiant `com.groove.player`.
- **Wordmark** : « groove » en bas de casse, gras, très serré, blanc cassé.
- **Logo** : carré arrondi lime contenant trois barres verticales arrondies (pictogramme
  « égaliseur »). Décliné en 32/64/128/256/512 px, `.ico` pour Windows, icône de tray monochrome
  pour la barre système.
- **Tagline** : « YOUR MUSIC. YOUR SPACE. » en 11 px, capitales, suivi 8 %.

### Données de l'utilisateur

Pendant la refonte, Groove continue de lire le dossier **`~/.config/com.echo.player`**. Au premier
lancement de la version finale, une migration copie `com.echo.player` → `com.groove.player` et
`~/.cache/com.echo.player` → `~/.cache/com.groove.player`, comme la migration MusicApp → Écho
existante. L'ancien dossier reste en place (aucune suppression), et le cache de pochettes est
réutilisé par lien ou copie.

## Couleurs

Palette signature « Carbon & Lime », mesurée sur les maquettes :

| Jeton | Sombre | Rôle |
| --- | --- | --- |
| `bg` | `#101214` | fond de fenêtre |
| `surface` | `#151719` | cartes, barre du haut, lignes |
| `surface-2` | `#181C1B` | champs de recherche, survols |
| `highlight` | `#20291F` | carte mise en avant, ligne en lecture |
| `highlight-2` | `#262E22` | carte mise en avant plus claire |
| `text` | `#F3F5EF` | texte principal |
| `muted` | `#A2ABA3` | texte secondaire |
| `muted-2` | `#6E7573` | métadonnées, libellés |
| `accent` | `#D4F77D` | lime : action principale, onglet actif, progression |
| `accent-ink` | `#101214` | texte sur lime |
| `line` | `rgba(255,255,255,.07)` | séparateurs |
| `chip` | `#262B27` | badges FLAC, LOSSLESS |
| `danger` | `#F87171` | suppression |

Trois palettes, chacune en sombre et en clair, sélectionnables dans Réglages → Appearance :

1. **Carbon** (défaut, ci-dessus).
2. **Ember** : même structure, accent ambre `#F5C56B`, fonds légèrement chauds (`#14110F`).
3. **Iris** : même structure, accent violet `#C4B5FD`, fonds froids (`#0F1014`).

Chaque palette claire est une déclinaison : fond crème `#F7F8F4`, cartes blanches, texte
`#141614`, accent assombri pour rester lisible (`#6C8E1F` pour Carbon). Le thème suit le système
par défaut (`system` / `light` / `dark`).

## Typographie

Une seule famille : **Geist** (variable, 300–700), embarquée en `.ttf`. Elle a le dessin grotesque
et serré de la maquette, se lit bien en petit, et remplace les trois polices actuelles.
**Geist Mono** pour les durées, positions et nombres alignés.

Échelle (racine 15 px, réglage Petit / Normal / Grand conservé) :

| Usage | Taille | Graisse | Notes |
| --- | --- | --- | --- |
| Titre de page (« Your library ») | 34 px | 600 | hauteur de ligne 1.1 |
| Titre de section (« Back in rotation ») | 24 px | 600 | |
| Titre de carte album / playlist | 15 px | 600 | |
| Métadonnées de carte | 13 px | 400 | `muted` |
| Corps, lignes de morceaux | 14 px | 400/500 | |
| Libellé de groupe (« COLLECTION ») | 11 px | 500 | capitales, couleur `muted-2` |
| Temps, badge format | 12 px | 500 | Geist Mono |

Les titres sont très légèrement serrés : GPUI 0.2.2 n'ayant pas de letter-spacing, on obtient
l'effet par la graisse et les tailles, pas par un réglage inexistant.

## Disposition

Fenêtre par défaut **1440 × 900**, minimum **1100 × 720**.

```
┌───────────┬──────────────────────────────────────────────────────────┐
│ sidebar   │ top bar : ‹ ›   search (Ctrl K)      LOCAL LIBRARY  ⊕    │
│ 216 px    ├──────────────────────────────────────────────────────────┤
│           │ contenu (défile)                          │ queue 340 px │
│           │                                           │ (optionnelle)│
├───────────┴──────────────────────────────────────────────────────────┤
│ player bar 96 px : cover · titre/artiste · ♥ · transport · temps ... │
└──────────────────────────────────────────────────────────────────────┘
```

- **Sidebar** 216 px, fond `bg`, pas de bordure : logo + tagline, `COLLECTION` (Your library,
  Favorites, Recently played, Local folders), `PLAYLISTS` avec pastilles de couleur et « + »,
  carte « Made by you / Create a smart playlist + », pied : « ● All music on this device »,
  « Settings ».
- **Top bar** 76 px, fond `bg` : boutons précédent/suivant (historique de navigation), champ de
  recherche centré (largeur max 620 px, raccourci affiché `Ctrl K`), puis `LOCAL LIBRARY` et
  bouton primaire « + Import music ».
- **Contenu** : marge 24 px, fond `bg`, cartes `surface`. Le panneau de file (340 px) n'apparaît
  que sur les pages qui le montrent (Album, Playlist, Favorites, Recently played, file ouverte).
- **Player bar** 96 px, fond `surface`, séparateur `line` en haut : pochette 56 px, titre/artiste,
  cœur, shuffle / précédent / lecture / suivant / répétition, temps écoulé + barre + durée,
  badge de format, paroles, volume, file, plein écran.

## Écrans

### 1. Library

- En-tête : « Your library », sous-titre « A good day starts with your music. », carte de stats à
  droite (morceaux · albums · artistes · taille sur disque).
- Onglets : **Albums** (défaut), Songs, Artists, **Genres** (nouveau), avec soulignement lime.
- Barre d'outils de l'onglet : tri (« Recently added », Title, Artist, Year…), bascule grille /
  liste.
- Grille d'albums : 5 colonnes, pochettes carrées arrondies (rayon du réglage), bouton de lecture
  lime au survol, titre, artiste, « year · N tracks ».
- Section « Back in rotation » : les morceaux récemment écoutés (statistiques existantes), en
  tableau, avec la date d'écoute relative (« Today, 10:42 »).
- Onglet Songs : tableau Title / Album / Format / Date played / Durée (équivalent de la vue
  actuelle, restylée).
- Onglet Artists : grille de pastilles rondes + nom + nombre de morceaux.
- Onglet Genres : cartes de genre avec nombre d'albums et de morceaux.

### 2. Album

- Carte d'en-tête mise en avant (`highlight`, rayon 12) : pochette 300 px, badge `LOSSLESS ·
  24-BIT` quand c'est vrai, titre 48 px, artiste, « year · N songs · durée totale », boutons
  Play album, cœur, « … ».
- « All tracks » + recherche interne, tableau Title / Quality / Durée, ligne en cours
  surlignée `highlight`, colonne cœur.
- Pied de liste : chemin du dossier, lien « Edit tags ».
- Panneau de file à droite (Now playing, Up next, Clear, glisser-déposer, bouton « Keep the
  music going » → autoplay de morceaux proches).

### 3. Artist

- Bandeau `highlight` : nom 48 px, genres, « N albums · N songs · durée », photo d'artiste
  (ronde, déjà gérée) ou pochettes empilées.
- Boutons Play artist, Favorite artist.
- Onglets Songs / Albums / Artist info.
- Colonne de droite : « In your library » (albums) et « Artist details » (genre, source, Edit
  artist tags).

### 4. Playlist

- En-tête avec mosaïque de 4 pochettes, « YOUR PLAYLIST », titre 40 px, description, « Made by
  you · N songs · durée », « Updated … », bouton Edit playlist.
- Play all / Shuffle / « … » / recherche interne.
- Tableau des morceaux (numéro, pochette, titre, album, format, poignée, durée).
- Colonne de droite : « Make it your own » (Add songs, Custom order, Export playlist en M3U) et
  carte « Always yours. ».
- Les playlists intelligentes gardent leur requête modifiable.

### 5. Favorites

- Bandeau : icône cœur, « Favorites », « The songs you always come back to. », N songs · N albums
  · N artists, bouton Play favorites.
- « Albums you love » (3 cartes horizontales, cœur pour retirer).
- Onglets Songs / Albums / Artists, filtres genre et Lossless, tri « Recently favorited ».

### 6. Recently played

Même grammaire que Favorites, sans les albums : liste chronologique groupée par jour
(Today / Yesterday / date), avec l'heure d'écoute.

### 7. Local folders

- Trois cartes de stats : dossiers surveillés, fichiers audio, taille sur disque.
- Colonne gauche : arbre des dossiers surveillés (dépliable, compteurs) et bouton « Watch for
  new music ».
- Colonne droite : fil d'Ariane du dossier, titre, « N files · taille · bit depth / sample
  rate », bouton « Reveal in file manager » (Linux : `xdg-open` sur le dossier parent).
- Tableau NAME / FORMAT / SIZE / TIME des fichiers, pied « All files indexed · No missing
  tracks » + Rescan.

### 8. Search

- La recherche de la barre du haut filtre en place et ouvre une page de résultats groupée par
  Albums / Songs / Artists / Playlists, avec surlignage du terme.
- La syntaxe avancée existante (`artist:`, `year>`, `is:favorite`…) est conservée ; un lien
  « Search tips » ouvre l'aide actuelle, restylée.

### 9. Settings

Cinq onglets, en pleine page (plus de feuille) :

- **Audio & playback** : sortie audio (périphérique, si énumérable), égaliseur 10 bandes avec
  préréglages, « Playback » (Volume normalization, Crossfade avec curseur en secondes),
  reprise de lecture, position, aléatoire et répétition par défaut, saut avant/arrière,
  comportement en cas de fichier illisible.
- **Library & folders** : mêmes contenus que l'écran Local folders, formats acceptés, actualiser
  au démarrage, surveillance des dossiers, doublons, cache.
- **Appearance** : thème (system/light/dark), palette (Carbon/Ember/Iris, vignettes), taille du
  texte, coins arrondis, animations, pochettes.
- **Shortcuts** : tableau des raccourcis, généré depuis une table unique.
- **About** : version, licence, lien du dépôt, mises à jour, crédits des polices et des icônes,
  export / import / réinitialisation des réglages.

En-tête commun : « Make it sound like you. », sous-titre, bouton « Reset to defaults ».

### 10. Fenêtres secondaires

Restylées, pas repensées : menu contextuel, modification d'un morceau, pochette en ligne,
photos d'artiste, doublons, « Speed & effects », paroles, aide de recherche, prompt, confirmation
de fermeture, toasts.

## Interactions

- **Navigation** : clic sur la sidebar = page racine ; clic sur un album / artiste = page poussée,
  avec retour par les flèches de la barre du haut (historique) et `Échap`.
- **Survol** : cartes et lignes passent de `surface` à `surface-2` (0,12 s) ; la pochette d'album
  révèle un bouton play lime.
- **Lecture** : la ligne en cours reste surlignée `highlight` en permanence ; la barre de
  progression est lime, la partie non lue `muted-2`.
- **Recherche** : `Ctrl K` (et `Ctrl F`) donne le focus ; `Échap` efface puis quitte.
- **File** : glisser-déposer conservé, poignée visible sur les morceaux.

## Ce que le moteur doit fournir en plus

Ces ajouts sont nécessaires pour que la maquette soit honnête :

1. **Qualité réelle** : ajouter à `Track` la profondeur de bits, le taux d'échantillonnage et un
   booléen lossless, lus via `lofty` (déjà utilisées pour les tags). Badge `FLAC · 24-bit`, badge
   `LOSSLESS`.
2. **Genres** : le champ existe déjà ; exposer la liste agrégée (genre → albums, morceaux).
3. **Statistiques** : `plays` (compte + dernière écoute) existe ; exposer « Recently played » et
   « Back in rotation » triés par date.
4. **Tailles** : `size` par morceau existe ; agréger en octets lisibles pour les cartes.
5. **Égaliseur 10 bandes** : passer `BANDS` de 5 à 10 (32 Hz → 16 kHz) dans `echo-core`, en
   gardant les préréglages et la compatibilité des réglages existants.
6. **« Gapless playback »** : à implémenter réellement (enchaînement sans blanc via
   `about-to-finish`) **ou** à ne pas afficher. Décision du builder après essai ; en cas d'échec,
   le réglage disparaît.

## Hors périmètre mais décidé

- **Suppression des dispositions Compacte et Minimaliste** : le réglage, les modules
  `compact.rs`, `minimal.rs` et les feuilles disparaissent.
- **Suppression du choix de police** : Geist remplace les trois polices ; le réglage disparaît.
- Le dépôt et les crates sont renommés (`groove-core`, `groove-gpui`) **après** validation de
  l'interface, en un commit mécanique séparé. Les tags et l'historique restent.
- L'application Tauri et son pipeline de release restent sur une branche `tauri-legacy` et ne
  sont débloqués qu'après la livraison de Groove.

## Ce qui reste au builder

- Les tailles exactes et les espacements internes de chaque carte, à ajuster à l'œil sur la
  maquette (les valeurs ci-dessus sont un point de départ, pas un contrat).
- Les icônes manquantes (le jeu Hugeicons actuel suffit-il ? sinon, dessiner les SVG au même
  trait de 1,75 px).
- Le découpage en modules GPUI : quels fichiers, quelle taille, comment éviter le fichier de
  1 000 lignes.
- Les micro-animations autorisées par GPUI 0.2.2 (fondu de survol, déplacement de la ligne en
  lecture), sans dégrader la mémoire.
- L'ordre de livraison écran par écran.
