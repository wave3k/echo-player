# Écho en GPUI

La même application qu'Écho (Tauri), sans WebKit : interface native en [GPUI](https://gpui.rs)
(le framework de Zed), sur le moteur partagé `crates/echo-core` (bibliothèque, tags, pochettes,
paroles, lecteur GStreamer). Mêmes couleurs, mêmes icônes (Hugeicons), même police (Space Grotesk,
Sora, Outfit), même disposition : les dimensions viennent de `src/styles.css`.

**Fait** : menu, barre de lecture, Écouter (pochette, visualiseur, file éditable avec glisser-déposer),
Bibliothèque (morceaux, recherche, tri), paroles, quatre palettes claires et sombres.
**À venir** : albums et artistes, playlists, menu clic droit, fenêtres (modifier, pochettes,
doublons), réglages complets, dispositions compacte et minimaliste, Discord, zone de notification.

```bash
python3 gen_assets.py            # icônes et polices (une fois, ou si src/icons.js change)
cargo build --release            # long : GPUI tire beaucoup de dépendances
./target/release/echo-gpui
```

L'application lit la bibliothèque d'Écho (`~/.config/com.echo.player/library.json`, pochettes dans
`~/.cache/com.echo.player`) sans y écrire. Ses réglages, favoris et playlists sont dans
`~/.config/com.echo.player-gpui`, copiés depuis ceux d'Écho au premier lancement.

Pour les essais : `ECHO_VIEW=library|playlists|settings` choisit l'écran de départ, et
`ECHO_PLAY=<n>` lance le morceau n° n sans son (volume à zéro).

Mesures sur un i5 de 7ᵉ génération (mémoire réellement utilisée, PSS) : environ 100 Mo avec le
lecteur en marche, contre plus de 300 Mo pour Écho avec Tauri.

`vendor-xattr/` est une copie de `xattr` 0.2.3 où `ENOATTR` devient `ENODATA` : sans cela,
GPUI 0.2.2 ne compile plus avec `libc` 0.2.191.
