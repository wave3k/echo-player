# Prototype GPUI d'Écho

Fenêtre GPUI (le framework de Zed) avec le menu de gauche, une liste virtualisée de la
bibliothèque d'Écho et une barre de lecture. **Sans son** : il sert à mesurer la mémoire
d'une interface sans WebKit, pas à jouer de la musique.

```bash
cargo build --release          # long : GPUI tire beaucoup de dépendances
./target/release/echo-gpui-proto
PROTO_N=50000 ./target/release/echo-gpui-proto   # bibliothèque simulée de 50 000 morceaux
```

Il lit `~/.config/com.echo.player/library.json` (la bibliothèque d'Écho).

Mesure faite le 8 novembre 2026 sur un i5 de 7ᵉ génération (mémoire réellement utilisée, PSS) :
environ 42 Mo avec 93 morceaux et 49 Mo avec 50 000, contre environ 301 Mo pour Écho
(Tauri + WebKit) avec 93 morceaux. La mémoire graphique n'est pas comptée.

`vendor-xattr/` est une copie de `xattr` 0.2.3 où `ENOATTR` devient `ENODATA` : sans cela,
GPUI 0.2.2 ne compile plus avec `libc` 0.2.191.
