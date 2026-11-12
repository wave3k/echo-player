# Écho en GPUI

La même application qu'Écho (Tauri), sans WebKit : interface native en [GPUI](https://gpui.rs)
(le framework de Zed), sur le moteur partagé `crates/echo-core` (bibliothèque, tags, pochettes,
paroles, recherche, lecteur GStreamer). Mêmes couleurs, mêmes icônes (Hugeicons), même police
(Space Grotesk, Sora, Outfit), mêmes dispositions : les dimensions viennent de `src/styles.css`.

**Fait**
- Les trois dispositions : normale (menu, barre de lecture), compacte (carrousel de pochettes, dock)
  et minimaliste (album, voisins, pistes, recherche en haut), avec les feuilles qu'elles ouvrent
  (bibliothèque, playlists, réglages, file d'attente).
- Écouter (pochette, visualiseur, file éditable avec glisser-déposer), Bibliothèque (morceaux,
  albums, artistes et leurs pages), Playlists (les tiennes, intelligentes, automatiques), paroles.
- Recherche avancée (`artiste:ninho année>2018 -live`, `est:favori`…) et son aide.
- Menu clic droit, modification d'un morceau, pochette en ligne, photos d'artistes, doublons,
  import et export M3U, « Vitesse et effets » (vitesse, tonalité, réverbération, volume du morceau).
- Réglages complets, relecture et surveillance des dossiers, touches média (MPRIS), Discord,
  notifications, icône dans la barre du système (lecture, suivant, précédent, afficher, quitter),
  instance unique, reprise de la lecture, écoutes comptées, images des clips.

**À venir** : mises à jour intégrées, paquets (AppImage, deb…).
**Limite** : « Réduire dans la barre » à la fermeture n'existe pas ici : GPUI 0.2.2 arrête tout dès que la
dernière fenêtre se ferme et ne sait pas la cacher. Fermer la fenêtre quitte (ou demande d'abord).

```bash
python3 gen_assets.py            # icônes et polices (une fois, ou si src/icons.js change)
cargo build --release            # long : GPUI tire beaucoup de dépendances
./target/release/echo-gpui
```

L'application lit la bibliothèque d'Écho (`~/.config/com.echo.player/library.json`, pochettes dans
`~/.cache/com.echo.player`) sans y écrire. Ses réglages, favoris, playlists et corrections sont dans
`~/.config/com.echo.player-gpui`, copiés depuis ceux d'Écho au premier lancement ; les pochettes
qu'elle ajoute sont dans `~/.cache/com.echo.player-gpui/covers`.

Pour les essais (rien n'est écrit chez l'utilisateur sauf mention) :
- `ECHO_MODE=normal|compact|minimal`, `ECHO_THEME=light|dark`, `ECHO_VIEW=library|playlists|settings`,
  `ECHO_TAB=albums|artists`, `ECHO_SHEET=library|playlists|settings|queue` : l'écran de départ.
- `ECHO_PLAY=<n>` lance le morceau n° n sans son (volume à zéro) ; `ECHO_QUERY=…` remplit la recherche.
- `ECHO_SOUND`, `ECHO_HELP`, `ECHO_DUPS`, `ECHO_COVER=<n>` ouvrent une fenêtre ; avec
  `ECHO_COVER_FAKE`, la fenêtre des pochettes montre de fausses sorties sans interroger Internet.
- `ECHO_NORESUME=1` : ni reprise de la lecture, ni sauvegarde de la progression.
  `ECHO_MULTI=1` : plusieurs fenêtres à la fois.

Mesures sur un i5 de 7ᵉ génération (mémoire réellement utilisée, PSS) : environ 100 Mo avec le
lecteur en marche, contre plus de 300 Mo pour Écho avec Tauri.

`vendor-xattr/` est une copie de `xattr` 0.2.3 où `ENOATTR` devient `ENODATA` : sans cela,
GPUI 0.2.2 ne compile plus avec `libc` 0.2.191.
