# Performance — Écho

Passage optimisation du 15 décembre 2026 (périmètre choisi : page par page, fluidité
quotidienne d'abord, aucun changement de comportement visible, pas de découpage du
monolithe). Méthode : 4 audits statiques (pages Normale, playlists/panneau/réglages/
lecteur, backend Rust, architecture/build) puis correctifs mesurés avant/après.
Le backend Rust est déjà très optimisé (profil release maximal, cache incrémental,
vignettes disque, WebView détruite en tray) : ses chantiers restants sont en fin de
document, différés parce que plus risqués.

## Baselines & budgets

| Métrique | Budget | Avant | Après |
|---|---|---|---|
| Texte embarqué (JS+CSS+HTML) | le plus bas possible sans bundling | 474 142 o servis bruts | 332 093 o minifiés (−30 %) |
| Playlist de 400 titres, lignes dans le DOM | ≤ ~30 visibles | 400 (~8 000 nœuds), reconstruites à chaque frappe | 12 lignes (virtualList), hero/recherche intacts pendant la frappe |
| `renderAll` (chaque changement de morceau) | Aucun rebuild de vue cachée ou inchangée | Accueil + épinglés + playlists reconstruits même cachés | Accueil/épinglés mémoïsés (même nœud DOM), playlists non rendues si cachées, panneau File mémoïsé |
| Frappe dans une recherche | Debounce + au plus 1 reconstruction par pause | Reconstruction complète à chaque caractère | Bibliothèque 120 ms, playlist 80 ms, scan « Tout » avancé unique |
| Marque « en cours » playlist | O(1) en régime stable | Scan de toutes les lignes ~1×/s | Signature mémorisée : retour immédiat si rien n'a changé |

## Load reality

- Hypothèses d'audit : bibliothèque de 5 000–10 000 titres, playlists de 1 000+.
  À cette taille, les listes Morceaux et la file étaient déjà virtualisées ; les
  fuites étaient l'Accueil (sans garde), les grilles, le détail de playlist et
  l'onglet File du panneau.
- Le parse JS au démarrage est négligeable (~1,5 ms mesurés côté V8) : la
  minification sert la taille distribuée, pas le démarrage. Le gain fluidité
  vient des gardes de rendu et de la virtualisation.

## Optimization Ledger

| Changement | Avant | Après | Verdict |
|---|---|---|---|
| Minification par fichier au build (`tools/minify.mjs`, esbuild transform, jamais de bundling ; `frontendDist=../dist`) | 474 142 o bruts embarqués | 332 093 o (−132 Ko, −30 %) ; polices restées externes | Gardé (vérifié en navigateur sur `dist/`, 0 erreur console) |
| 18 icônes mortes retirées (`icons.js` + `tools/icons.py`) | 56 456 o | 40 326 o source (−16 130 o) | Gardé (usage réel grep-vérifié ; `icon()` inconnu → `""`) |
| CSS mort des anciens modes + doublons (`fadeIn` ×2, `.visual-compact` ×2, `viewIn` écrasé) | 96 304 o | 94 729 o source | Gardé (0 usage vérifié par classe) |
| Polices `font-display: block` → `swap` | Texte invisible jusqu'à l'arrivée (FOIT) | Rendu immédiat, police appliquée à l'arrivée | Gardé |
| `renderHome` : clé de mémo + sections cachées non calculées + tris précalculés (Map plays/last, max en 1 passe) | Reconstruction complète à chaque `renderAll`, ~18–24 ms de tris synthétiques (5 000 titres) | Hit = `markHome()` seul ; même nœud DOM après `renderAll` (QA) | Gardé |
| `renderPins`, onglet File du panneau, onglet Récents : mémoïsés | `innerHTML` neuf à chaque rendu (File : jusqu'à 200 lignes + 200 animations) | Même nœud DOM revérifié en QA ; Récents trié seulement si stats/bibliothèque changent | Gardé |
| Détail playlist : filtrer (clé en cache) avant trier, dates cachées, tableau seul reconstruit (focus/scroll préservés), virtualisation > 250 titres | ~20 000 nœuds pour 1 000 titres, refocus forcé à chaque lettre, scroll perdu | 400 titres → 12 lignes DOM ; focus `pl-search` conservé après frappe (QA) | Gardé |
| `autoLists` réutilise `artistEntries()` mémoïsé (plus de re-scan `artistIndex`) ; `mixItems` avancé = 1 scan ; observer par conteneur (bug de couvertures vierges corrigé) | Re-scan complet à chaque écoute comptée ; 3 scans en « Tout » avancé ; observer confisqué entre Accueil et Bibliothèque | 1 calcul partagé ; couvertures restaurées | Gardé |
| Réglages : pas de rebuild/morph quand masqué (dirty à l'ouverture) ; recherche réappliquée après morph (bug : le filtre disparaissait après un réglage touché pendant une recherche) | Rebuild+morph à chaque sauvegarde ; filtre perdu | Filtre conservé après `refreshSettingsPanel()` (QA) | Gardé |
| Paroles : pause = aucun travail (sauts en `jump`), `past` seulement entre ancien/nouvel index, aperçu en recherche binaire + `setText` | 10 Hz même en pause ; toggle de toutes les lignes à chaque ligne chantée | Travail nul en pause ; intervalle borné | Gardé |
| Micro : gradient visualiseur en cache, tampon loudness réutilisé (`sound.js`), `trackIndex` réutilisé dans la file, `listOrder` sans remap inutile, démarrage `get_playlists`+`get_stats` en parallèle, animations d'entrée limitées aux 12 premiers enfants, `content-visibility` sur `.mix-row`/`.browse-row`, `backdrop-filter` coupé si `prefers-reduced-transparency` | Allocations/écritures par frame et par rendu | Idem, alloués une fois | Gardé (groupé, risque quasi nul) |

Vérifié après chaque lot : `node --check` (4 fichiers), `node --test` 19/19,
`cargo test` 80 passés / 9 ignorés, QA navigateur sur `dist/` minifié avec backend
simulé (Accueil, Bibliothèque, playlist virtuelle 400 titres, recherche playlist,
panneau File, Réglages, Mode TV) — 0 erreur console.

## Différé (backend Rust, risque moyen — à mesurer avant d'y toucher)

1. Scan inchangé = quasi no-op (drapeau dirty : pas d'écriture `library.json`
   ni d'émission si rien n'a bougé ; `sort_by_cached_key` dans le tri du scan).
2. Casser l'amplification du snapshot (génération `SOLO_ARTISTS`, `with_override`
   sans clone si pas d'override, cache sérialisé sans `to_vec()`).
3. `shrink_image` : dimensions + `Limits` avant décodage ; dédup des pochettes
   d'album avant décodage dans le scan.
4. Thread joueur au repos : `recv()` bloquant sans deck ; `SLOW` ~1 s en pause posée.
5. `reqwest::Client` partagé (`OnceLock`) ; écritures `overrides.json` batchées.

Déclencheur : plainte réelle sur démarrage à froid (>2 s sur grosse bibliothèque)
ou CPU au repos mesurable — sinon, ne pas toucher au pipeline scan/snapshot.
