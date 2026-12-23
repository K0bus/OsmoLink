# Publier une version

## Branches et étiquettes

- `main` est toujours publiable : on n'y entre que par pull request, avec la CI
  au vert.
- Une version = une étiquette `vX.Y.Z` sur `main`. Une préversion (test) prend
  un suffixe : `v0.2.0-rc.1`, `v0.2.0-beta.2` ; elle est publiée comme
  « Pre-release » et F-Droid l'ignore.

## Étapes

1. Choisir le numéro ([versionnage sémantique](https://semver.org/lang/fr/)) :
   correctif `0.1.1`, nouveauté `0.2.0`, rupture du protocole `1.0.0`.
2. Mettre le numéro partout :

   ```bash
   python3 scripts/version.py 0.2.0
   ```

3. Dans [CHANGELOG.md](../CHANGELOG.md), renommer `## [Non publié]` en
   `## [0.2.0] - AAAA-MM-JJ`, rouvrir une section `## [Non publié]` vide et
   mettre à jour les liens du bas.
4. Écrire la note F-Droid : `fastlane/metadata/android/fr-FR/changelogs/<versionCode>.txt`
   et `en-US` (500 caractères max ; versionCode affiché par le script, 0.2.0 → 200).
5. Ouvrir une pull request « Version 0.2.0 », la fusionner quand la CI est verte.
6. Étiqueter le commit fusionné et pousser l'étiquette :

   ```bash
   git switch main && git pull
   git tag -a v0.2.0 -m "OsmoLink 0.2.0"
   git push origin v0.2.0
   ```

7. Le workflow **Publication** vérifie que l'étiquette correspond à la version,
   construit l'APK, les applications Linux (archive et `.deb`), Windows et macOS, calcule
   `SHA256SUMS.txt` et crée une version GitHub **en brouillon** avec la section
   du changelog comme note.
8. Relire le brouillon (fichiers, note), installer l'APK et le binaire de ton
   système, puis cliquer sur **Publish release**.
9. Publier une version (hors préversion) lance le workflow **Dépôt apt** : il
   ajoute le `.deb` au dépôt `https://k0bus.github.io/OsmoLink` (branche
   `gh-pages`) et le signe. Les utilisateurs d'apt la reçoivent avec
   `apt upgrade`, ceux de l'archive avec `osmolink-update`.

## Signature de l'APK

Les APK des versions GitHub sont signés avec la clé de publication, rangée dans
les secrets du dépôt (Settings → Secrets and variables → Actions) :

| Secret | Contenu |
|---|---|
| `ANDROID_KEYSTORE` | le fichier `.jks` en base64 (`base64 -w0 release.jks`) |
| `ANDROID_KEY_PASSWORD` | mot de passe du keystore et de la clé |
| `ANDROID_KEY_ALIAS` | alias de la clé (par défaut `osmolink`) |

Créer la clé une seule fois, puis l'envoyer dans ces secrets :

```bash
scripts/android-signing-key.sh
```

Le script demande un mot de passe (jamais affiché), crée
`~/.osmolink-signing/release.jks` sans jamais écraser une clé existante, affiche
son empreinte SHA-256 et remplit les trois secrets avec `gh`. Pour renvoyer les
secrets d'une clé existante (nouveau dépôt, mot de passe changé côté GitHub) :
`scripts/android-signing-key.sh --secrets`.

**Sauvegarde le fichier `.jks` et son mot de passe hors du PC** (gestionnaire de
mots de passe, clé USB) : les perdre empêche toute mise à jour de l'app chez les
utilisateurs.

Sans ces secrets, le workflow publie un APK signé avec une clé de debug
(installable, mais impossible à mettre à jour avec un APK signé plus tard).

## Dépôt apt (une seule fois)

1. Créer la clé de signature et l'envoyer dans le secret `APT_GPG_PRIVATE_KEY` :

   ```bash
   scripts/apt-signing-key.sh
   ```

   Même règle que pour l'APK : **sauvegarde `~/.osmolink-signing/apt-private.asc`
   hors du PC**. Changer de clé oblige chaque utilisateur à réinstaller la clé
   publique.
2. Lancer une première fois le workflow **Dépôt apt** à la main (Actions →
   Dépôt apt → Run workflow, étiquette `v0.2.0`) pour créer la branche
   `gh-pages`.
3. Settings → Pages → Source : branche `gh-pages`, dossier `/`.

Le `.deb` se construit aussi à la main : `cargo build --release -p
osmolink-desktop && cargo deb -p osmolink-desktop --no-build` (il faut
`cargo install cargo-deb` et `dpkg-dev` pour calculer les dépendances).

F-Droid compile et signe l'app lui-même à partir de l'étiquette. La recette est
`packaging/fdroid/dev.osmolink.app.yml`, à proposer une fois à
[fdroiddata](https://gitlab.com/fdroid/fdroiddata) ; ensuite F-Droid suit les
nouvelles étiquettes tout seul.
