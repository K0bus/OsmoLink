# Contribuer à OsmoLink

Merci de ton intérêt ! Les issues et les pull requests peuvent être écrites en
français ou en anglais.

## Principes du projet

Toute contribution doit les respecter, sinon elle sera refusée :

- **Pas de compte, pas de serveur, pas de cloud** : les données ne quittent
  jamais les appareils de l'utilisateur.
- **Pas de publicité, pas de pistage, pas de télémétrie**, y compris dans les
  dépendances (pas de SDK Google Play Services, Firebase, Crashlytics…).
- **Dépendances libres** uniquement, compatibles GPL-3.0 et F-Droid.
- Toute permission Android demandée doit être expliquée à l'utilisateur.

## Préparer son poste

- Rust stable (`rustup`), avec les cibles Android si tu touches au téléphone :
  `rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android`
- Flutter stable, SDK Android et NDK (Gradle compile le Rust via cargokit).
- Linux : `libdbus-1-dev libxkbcommon-dev libfontconfig1-dev` (Debian/Ubuntu)
  ou `dbus-devel libxkbcommon-devel fontconfig-devel` (Fedora), BlueZ pour le
  Bluetooth.

## Avant d'ouvrir une pull request

La CI lance exactement ces commandes ; lance-les en local pour gagner du temps :

```bash
cargo fmt --all
cargo clippy --workspace --all-targets --features osmolink-core/webdav-server -- -D warnings
cargo test --workspace --features osmolink-core/webdav-server
```

```bash
cd android && dart format lib test && flutter analyze && flutter test
```

Si tu as modifié des fichiers sources de fichiers générés, régénère-les et
commite le résultat (la CI vérifie qu'ils sont à jour) :

- design : `design/tokens.json` → `python3 design/generate.py`
- textes du bureau : `@tr("…")` dans `desktop/ui` → `python3 desktop/lang/update.py`,
  puis traduis les `msgstr` vides du `.po`
- textes Android : `android/lib/l10n/app_fr.arb` et `app_en.arb` (les deux)

## Règles de travail

- Une pull request = un sujet. Décris ce qui change pour l'utilisateur et
  comment tu l'as testé (téléphone, version d'Android, système du PC).
- Titres de commits et de PR au présent, courts, en français ou en anglais :
  « Ajoute la reprise des transferts », « Fix pairing timeout ».
- Toute modification visible va dans la section `## [Non publié]` de
  [CHANGELOG.md](CHANGELOG.md).
- Le protocole est versionné (`PROTOCOL_MINOR` dans `core/src/protocol.rs`) :
  un nouveau message doit être ignoré sans erreur par une version plus ancienne,
  et [docs/protocole.md](docs/protocole.md) doit être mis à jour.
- Toute la sécurité (TLS, appairage, épinglage) vit dans `core/` et doit être
  couverte par des tests.

## Licence des contributions

En proposant une contribution, tu acceptes qu'elle soit publiée sous la
licence du projet, [GPL-3.0-or-later](LICENSE).
