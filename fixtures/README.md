# Fixtures

- `sample.png` : marqueur 3 couronnes synthétique généré à partir de la
  signature ID 1 de la banque (`[2.0, 1.666667, 1.428571, 1.25, 1.111111]`),
  centré en (128, 128), rayon intérieur 12 px.

Utilisation :

```bash
cargo run -p cctag-cli -- -i fixtures/sample.png --json
```

Les images réelles du projet CCTag (`sample/01.png`, etc.) peuvent être ajoutées
ici pour les golden tests ; l'oracle C++ reste hors du workspace (ADR-0012).
