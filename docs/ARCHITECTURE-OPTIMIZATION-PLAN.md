# Plan d'optimisation architecture — Écho

Suivi du passage du 15 décembre 2026. Périmètre confirmé par l'utilisateur :
**optimisation sûre par page, fluidité quotidienne prioritaire** — pas de découpage
du monolithe `app.js`, pas de backend Rust dans ce passage.

| Phase | Statut | Résultat |
|---|---|---|
| 1. Mesurer / épingler | done | 4 audits statiques + mesures (tailles, comptages de rendus, micro-benchs). Filets : `node --test` 19 (logic.js seul), `cargo test` 80, QA navigateur sur backend simulé. Voir PERFORMANCE.md. |
| 2. Frontières (clean architecture) | done (audit seul) | Le seam front↔Rust est propre (55 commandes, DTO stables). Le couplage interne (DOM TV partagé avec la Normale, `renderAll` fan-out) est contenu par les gardes ajoutées, pas retiré. |
| 3. Modules profonds | deferred | Factoriser les 6 `mark*` en un helper et découper `bindOnce` : mécanique, gain nul en runtime. À faire le jour où on touche ces zones pour une autre raison. |
| 4. Refactor des chemins chauds | done | Gardes de mémo (`renderHome`, `renderPins`, panneau File/Récents, playlists paresseuses), virtualisation du détail playlist, observer par conteneur — chaque lot testé. |
| 5. Goulot mesuré | done | Le goulot fluidité = reconstructions de vues cachées/inchangées et DOM non virtualisé des playlists. Corrigé (voir PERFORMANCE.md, Optimization Ledger). |
| 6. Données | deferred (backend) | Scan inchangé quasi no-op, amplification snapshot : voir PERFORMANCE.md § Différé. Déclencheur : plainte démarrage/CPU au repos mesurée. |
| 7. Résilience | skipped: app locale, pas de dépendance critique chaude ; timeouts réseau déjà en place côté Rust | — |
| 8. Budgets gardés | done | Budgets dans PERFORMANCE.md ; CI régénère `dist/` avant `cargo test` (le cœur l'exige) et les tests restent verts. |

## Décisions clés

- Minification en **transform par fichier** (esbuild), jamais de bundling : les
  globaux cross-fichiers (`icon`, `Sound`, `EchoLogic`, `state`) restent intacts.
  Repli automatique sur copie brute si esbuild est indisponible (build jamais bloqué).
- `frontendDist` pointe sur `dist/` (gitignoré, régénéré par `tools/minify.mjs`) :
  `packaging/build.sh`, la CI et les `before*Command` Tauri le régénèrent ;
  `cargo test` exige sa présence, d'où l'étape ajoutée en CI.
- Conversion ES modules + bundler reportée : aucun test DOM/UI n'existe en CI,
  le gain runtime n'est pas démontré (parse JS ~1,5 ms).
- Backend Rust hors périmètre ce passage : chantiers différés et documentés
  dans PERFORMANCE.md avec leur déclencheur.