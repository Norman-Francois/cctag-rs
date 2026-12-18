# Fixtures

- `sample.png` : marqueur 3 couronnes synthétique historique (smoke test). Les tests
  synthétiques exacts sont générés dynamiquement dans `crates/cctag-core/tests/synthetic.rs`
  avec la convention `r_i = r_outer / ratio` (IDs 0-based `0..31`).

Utilisation :

```bash
cargo run -p cctag-cli -- -i fixtures/sample.png --json
```

Les images réelles du projet CCTag (`sample/01.png`, etc.) peuvent être ajoutées
ici pour les golden tests ; l'oracle C++ reste hors du workspace (ADR-0012).
