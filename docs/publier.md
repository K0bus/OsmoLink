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
   construit l'APK, les applications Linux, Windows et macOS, calcule
   `SHA256SUMS.txt` et crée une version GitHub **en brouillon** avec la section
   du changelog comme note.
8. Relire le brouillon (fichiers, note), installer l'APK et le binaire de ton
   système, puis cliquer sur **Publish release**.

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

## F-Droid

F-Droid compile l'app lui-même à partir de l'étiquette : trois APK, un par
architecture (versionCode = code du pubspec × 10 + 1, 2 ou 3). Une fois l'app
acceptée, il suit les nouvelles étiquettes `vX.Y.Z` tout seul.

**Première demande** (pas avant 6 mois de développement public, soit vers
juin 2027, exigence de F-Droid) :

1. Dans `packaging/fdroid/dev.osmolink.app.yml`, mettre dans les trois builds
   `versionName`, `versionCode` (× 10 + 1/2/3) et `commit` (hash complet) de la
   dernière version, puis `CurrentVersion` et `CurrentVersionCode` (le plus grand).
2. Créer un compte sur GitLab, forker
   [fdroiddata](https://gitlab.com/fdroid/fdroiddata) (fork public), y copier la
   recette en `metadata/dev.osmolink.app.yml` sur une nouvelle branche.
3. Vérifier avec les outils F-Droid (`pip install fdroidserver`) depuis le fork :
   `fdroid lint dev.osmolink.app` et `fdroid rewritemeta dev.osmolink.app`
   (ne doit rien changer).
4. Ouvrir la merge request « New app: OsmoLink » avec le texte de
   `packaging/fdroid/merge-request.md`, puis suivre la CI de fdroiddata et les
   questions des relecteurs.
