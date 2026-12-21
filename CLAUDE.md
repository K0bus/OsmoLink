# OsmoLink — consignes pour les agents

Lire d'abord [README.md](README.md) et [CONTRIBUTING.md](CONTRIBUTING.md) : ils
font foi (principes éthiques, commandes, fichiers générés).

- Répondre et écrire en **français** (code commenté en français, textes FR + EN).
- Ne jamais ajouter de compte, de serveur, de télémétrie ni de dépendance Google
  Play Services : le projet vise F-Droid.
- Travail par branche et pull request vers `main` ; la CI doit être verte.
  Publier : [docs/publier.md](docs/publier.md) (`python3 scripts/version.py X.Y.Z`).
- Toute modification visible → `CHANGELOG.md`, section « Non publié ».

## Vérifier avant de rendre la main

```bash
cargo fmt --all
cargo clippy --workspace --all-targets --features osmolink-core/webdav-server -- -D warnings
cargo test --workspace --features osmolink-core/webdav-server
```

```bash
cd android && dart format lib test && flutter analyze && flutter test
```

Textes du bureau : `python3 desktop/lang/update.py` puis traduire les `msgstr`
vides ; design : `python3 design/generate.py`.

## Pièges connus

- Le moteur réseau tourne dans le service Kotlin via JNI (`android/rust`), pas
  via flutter_rust_bridge : tout nouveau message du protocole doit être géré
  côté Kotlin (`OsmoLinkService.kt`) et par un test de contrat dans
  `android/rust/src/jni_api.rs`.
- Une seule instance du bureau peut écouter le port 47120 : pour des captures,
  utiliser `OSMOLINK_DEMO=1` ou `--screenshot` plutôt qu'une seconde instance.
- RCS : seulement via les notifications de Google Messages (Google réserve le
  RCS chiffré à l'appli SMS par défaut depuis 2026).
