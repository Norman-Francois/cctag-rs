# Oracle et métriques (phase 0)

L'implémentation C++ de référence sert **uniquement d'oracle de développement**.
Elle n'est ni dépendance ni composant du workspace (ADR-0012).

## Produire les sorties

```bash
# Oracle C++ (à construire séparément depuis alicevision/CCTag)
./detection -n 3 -i /chemin/image.png > /tmp/oracle.txt

# Port Rust
cargo run --release -p cctag-cli -- \
  -n 3 -i /chemin/image.png --json > /tmp/rust.json
```

La sortie C++ contient des lignes `x y id status` ; `status == 1` signifie
`id_reliable`. Les autres statuts sont négatifs (voir `CCTag.hpp`).

## Comparer

```bash
python3 scripts/compare.py /tmp/oracle.txt /tmp/rust.json --tolerance 5
```

Le script mesure :

- la précision (correspondances / marqueurs fiables Rust) ;
- le rappel (correspondances / marqueurs fiables oracle) ;
- l'erreur maximale de centre ;
- la concordance des IDs.

## Jeu de validation

- `fixtures/golden/01.png` et `02.png` : images officielles du commit
  `76f79a21d40cb311842947777b6dc59d3a9cc759` (ADR-0027) ;
- marqueurs synthétiques générés depuis les signatures exactes de la banque ;
- `fixtures/sample.png` pour le smoke test local.

Les sorties C++ correspondantes (`./detection -n 3 -i …`) doivent être
enregistrées à côté des images pour alimenter `scripts/compare.py`.

L'objectif est une concordance de 99,9 % sur ce jeu avant de considérer le
portage comme fidèle.
