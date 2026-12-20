> **Note** : Documentation française (dernière synchronisation : 2026-12-20). La référence maintenue en priorité est le site anglais (`docs/en/`).

# Oracle et métriques (phases 0 et 7)

L'implémentation C++ de référence (`alicevision/CCTag`, commit `76f79a21d40cb311842947777b6dc59d3a9cc759`)
sert **uniquement d'oracle de développement**. Elle n'est ni dépendance ni composant du workspace (ADR-0012).

## 1. Comparaison finale (`scripts/compare.py`)

```bash
# Oracle C++ (binaire ./detection ou harnais oracle)
./detection -n 3 -i /chemin/image.png > /tmp/oracle.txt

# Port Rust
cargo run --release -p cctag-cli -- \
  -n 3 -i /chemin/image.png --json > /tmp/rust.json

python3 scripts/compare.py /tmp/oracle.txt /tmp/rust.json --tolerance 1.0
```

La sortie C++ contient des lignes `x y id status` ; `status == 1` signifie `id_reliable`,
et `id` est **0-based** (`0..31` / `0..127`), aligné avec `DetectedMarker::id` (ADR-0033).

## 2. Comparaison étape par étape S1–S7 (`scripts/compare_stages.py`)

Lorsque OpenCV/Eigen ne sont pas installés, le harnais autonome `/tmp/cctag_oracle/oracle.cpp`
(compilé avec `g++ -O2 -std=c++17`) reproduit S1–S7 depuis le code source C++ et compare
chaque étape face à `cargo build --release --example dump_stages -p cctag-core` :

```bash
cargo build --release --example dump_stages -p cctag-core
python3 scripts/compare_stages.py fixtures/golden/01.png fixtures/golden/02.png
```

## 3. Jeu de validation et résultats mesurés

- `fixtures/golden/01.png` : 5 marqueurs fiables (IDs `0, 15, 16, 19, 20`) —
  S1/S2/S3 `1.0000`, précision `1.0000`, rappel `1.0000`, erreur centre max `0,35 px`.
- `fixtures/golden/02.png` : 6 marqueurs fiables (IDs `6, 11, 16, 17, 22, 25`) —
  S1/S2/S3 `1.0000`, précision `1.0000`, rappel `1.0000`, erreur centre max `0,38 px`
  (inclut l'écart volontaire `-0,5 px` à `L=0` documenté dans [ADR-0035](adr/0035-origine-pixel-coherente-l0.md)).
- Marqueurs synthétiques générés dans `crates/cctag-core/tests/synthetic.rs` (`r_i = r_outer / ratio` et mires `8×8` sur-échantillonnées).
