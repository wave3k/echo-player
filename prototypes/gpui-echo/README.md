# Prototype GPUI d'Écho

Fenêtre GPUI (le framework de Zed) branchée sur le **vrai moteur d'Écho** (`crates/echo-core`) :
la bibliothèque d'Écho dans une liste virtualisée avec ses pochettes (vignettes lues dans le
cache d'Écho), l'écran « Écouter » (morceau en cours, grande pochette, visualiseur, file
d'attente éditable : monter, descendre, retirer, vider ; aléatoire), la recherche (on tape,
sans accents ni majuscules ; Échap efface), les paroles synchronisées (fichier .lrc, tags ou
cache d'Écho ; un clic sur une ligne y saute), les réglages (égaliseur, volume égal, fondu
enchaîné, vitesse, tonalité liée, réverbération, saut des flèches, thème clair ou sombre ;
enregistrés dans `~/.config/com.echo.player-gpui-proto`) et son lecteur audio GStreamer
(lecture au double-clic, pause, suivant, précédent, barre de progression). Il sert à mesurer
la mémoire d'une interface sans WebKit.

```bash
cargo build --release          # long : GPUI tire beaucoup de dépendances
./target/release/echo-gpui-proto
PROTO_N=50000 ./target/release/echo-gpui-proto       # bibliothèque simulée de 50 000 morceaux (sans son)
PROTO_AUTOPLAY=74 ./target/release/echo-gpui-proto   # lance le morceau n° 74, volume coupé (pour mesurer)
PROTO_LISTEN=1 ./target/release/echo-gpui-proto      # démarre sur l'écran « Écouter »
PROTO_SELFTEST=1 ./target/release/echo-gpui-proto    # scénario automatique (file, recherche, paroles), affiché en sortie
```

Il lit `~/.config/com.echo.player/library.json` (la bibliothèque d'Écho) et garde ses propres
réglages dans `~/.config/com.echo.player-gpui-proto`.

Mesures du 9 novembre 2026 sur un i5 de 7ᵉ génération (mémoire réellement utilisée, PSS) :

| | Mémoire |
|---|---|
| Écho (Tauri + WebKit), 93 morceaux, au repos | environ 301 Mo |
| Prototype, interface seule, 93 morceaux | environ 42 Mo |
| Prototype, interface seule, 50 000 morceaux | environ 49 Mo |
| Prototype avec le lecteur audio d'Écho qui joue | environ 93 Mo (4 % d'un cœur) |
| Prototype avec pochettes, écran « Écouter » et lecture | environ 119 Mo (4 % d'un cœur) |
| Prototype avec file éditable, recherche, paroles, réglages et lecture | entre 94 et 113 Mo selon les mesures (2 à 4 % d'un cœur) |

La mémoire graphique n'est pas comptée.

`vendor-xattr/` est une copie de `xattr` 0.2.3 où `ENOATTR` devient `ENODATA` : sans cela,
GPUI 0.2.2 ne compile plus avec `libc` 0.2.191.
