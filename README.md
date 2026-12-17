# CCTag Rust

Portage Rust, robuste et optimisé, de [CCTag](https://github.com/alicevision/CCTag) —
un système de marqueurs fiduciaires circulaires concentriques (Calvet et al., CVPR 2016).

## objectifs

- **Compatibilité exacte** avec les marqueurs CCTag existants (banque de ratios + seuils).
- **Pur Rust** dans le `core` : aucune dépendance native (OpenCV, CUDA) à l'exécution.
- **Déterministe** : mêmes entrées → mêmes sorties, indépendamment du nombre de threads.
- **Prêt pour les bindings** : API publique plate (structs + slices), sans generics ni trait objects.
- **Incrémental** : chaque étape du pipeline est validée isolément par des tests.

## structure

```
crates/cctag-core/   bibliothèque : pipeline complet, types, banque, paramètres
crates/cctag-cli/    binaire : détection depuis une image, sortie JSON/CSV + overlay
docs/DAT.md          document d'architecture technique
docs/adr/            décisions d'architecture (ADR)
fixtures/            images de test et données de référence
benches/             benchmarks criterion
```

## état d'avancement

| étape | statut |
|-------|--------|
| S0 fondations (types, params, banque) | ✅ |
| S1 pyramide d'images | ✅ |
| S2 Canny + points de contour | ✅ |
| S3 vote / seeds | ✅ |
| S4 flow components + ellipses | ✅ |
| S5 assemblage de segments | ✅ (simplifié, ADR-0013) |
| S6 rétro-projection pleine résolution | ✅ (homothétie, ADR-0013) |
| S7 identification | ✅ (radial déterministe, ADR-0013) |
| S8 CLI + benchmarks | ✅ |

## Feuille de route de fidélisation

Les phases 0 à 6 sont implémentées : oracle et fixtures officielles, Canny 9x9,
vote exact, LMeDs, ellipse growing strict, rétro-projection, coupes et grille
CCTag, Orazio probabiliste, assemblage strict. La calibration chiffrée à 99,9 %
(phase 7) et les benchmarks (phase 8) restent à faire ; voir
[docs/DAT.md](docs/DAT.md#11-feuille-de-route-de-fidélisation).

## Limites connues (v1)

Voir [ADR-0013](docs/adr/0013-ecarts-assumes.md) : la précision sous-pixel de
l'identification est inférieure à celle de l'optimisation LM du C++, et le
ré-ajustement en pleine résolution n'est pas encore implémenté. Le port vise
d'abord la compatibilité des IDs et le déterminisme.

## utilisation (une fois le pipeline terminé)

```bash
cargo run -p cctag-cli -- -i fixtures/sample.png --n-crowns 3 --json
```

## licence

MPL-2.0 (identique au projet CCTag original).
