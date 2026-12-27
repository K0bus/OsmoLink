# OsmoLink

[![CI](https://github.com/K0bus/OsmoLink/actions/workflows/ci.yml/badge.svg)](https://github.com/K0bus/OsmoLink/actions/workflows/ci.yml)
[![Dernière version](https://img.shields.io/github/v/release/K0bus/OsmoLink?include_prereleases&label=version)](https://github.com/K0bus/OsmoLink/releases)
[![Licence GPL-3.0](https://img.shields.io/badge/licence-GPL--3.0--or--later-blue)](LICENSE)

*[English version](README.en.md)*

Relie ton téléphone Android à ton ordinateur (Linux, Windows, macOS) : messages,
appels, notifications, musique, batterie, presse-papiers, fichiers, contrôle à
distance et miroir d'écran. **Sans compte, sans cloud, sans publicité, sans
pistage** : tout passe directement entre tes appareils, en Wi-Fi ou en Bluetooth,
chiffré de bout en bout.

| Accueil (sombre) | Appairage | Bienvenue (clair) |
|---|---|---|
| ![](android/test/screenshots/accueil-sombre.png) | ![](android/test/screenshots/appairage-sombre.png) | ![](android/test/screenshots/bienvenue-clair.png) |

## Fonctions

| | Linux | Windows | macOS |
|---|---|---|---|
| SMS (fils, envoi, contacts, images reçues) | ✅ | ✅ | ✅ |
| Appels : sonnerie, décrocher, raccrocher, composer, journal | ✅ | ✅ | ✅ |
| Notifications : affichage natif, ignorer, réponse rapide | ✅ | ✅ | ✅ |
| Musique du téléphone pilotée depuis le PC | ✅ (+ MPRIS) | ✅ | ✅ |
| Batterie et état | ✅ | ✅ | ✅ |
| Presse-papiers, liens, fichiers (glisser-déposer, partage Android) | ✅ | ✅ | ✅ |
| Lecteur réseau (fichiers du téléphone) | ✅ `gio` | ✅ `net use` | ✅ `mount_webdav` |
| Pavé tactile, clavier, présentation depuis le téléphone | ✅ | ✅ | ✅ |
| Miroir d'écran avec contrôle tactile | ✅ | ✅ | ✅ |
| Faire sonner le téléphone | ✅ | ✅ | ✅ |
| Bluetooth (sans Wi-Fi) | ✅ | — | — |
| Audio des appels sur le PC (mains-libres HFP, automatique) | 🧪 bêta | — | — |
| Caméra du téléphone en webcam (v4l2loopback) | 🧪 bêta | — | — |
| Messages RCS (reçus via les notifications de Messages) | ✅ | ✅ | ✅ |
| Filtrage des messages indésirables (local) | ✅ | ✅ | ✅ |
| Ouverture du pare-feu depuis l'app | ✅ firewalld/ufw | ✅ | — |

Limites connues :

- **Indésirables** : le dossier « spam » de Google Messages est privé. OsmoLink
  range donc dans « Filtrés » les numéros inconnus auxquels tu n'as jamais
  répondu, plus ceux que tu marques toi-même.
- **RCS** : depuis 2026, Google Messages réserve les RCS chiffrés à l'appli SMS
  par défaut. OsmoLink les lit donc dans les notifications de Messages : seuls
  les messages notifiés sont vus (pas l'historique plus ancien). Répondre en RCS
  et « marquer comme lu » passent par les actions de ces notifications, gardées
  après leur disparition tant que Messages les accepte ; sinon la réponse part
  en SMS (le PC le signale).
- **Webcam** : Linux uniquement, avec le paquet `v4l2loopback` installé
  (l'app charge le module au premier usage, mot de passe administrateur demandé).

- MMS en envoi non pris en charge (réception d'images et de groupes oui).
- Le numéro d'un appel sortant passé depuis le téléphone n'est pas toujours connu.
- Miroir : les gestes sont rejoués au relâchement du doigt (glisser, appui long).
- Les touches multimédia du PC ne pilotent pas encore la musique du PC depuis le téléphone.
- Windows ne monte en WebDAV que des fichiers ≤ 50 Mo sans réglage du registre
  (`FileSizeLimitInBytes` du service WebClient).

## Sécurité et vie privée

- Chaque appareil a une clé Ed25519 ; l'appairage (QR code ou code à comparer)
  épingle l'empreinte de l'autre. Toute liaison est en TLS 1.3 mutuel.
- Aucun serveur : découverte mDNS sur le réseau local, ou Bluetooth.
- Le PC n'ouvre aucun port de fichiers sur le réseau : le lecteur passe par un
  pont local `127.0.0.1` à l'intérieur de la liaison chiffrée.
- Pas de sauvegarde cloud Android (`allowBackup=false`), aucune dépendance Google.

Détails : [docs/protocole.md](docs/protocole.md).

## Organisation

```
core/        cœur Rust partagé : identité, protocole, TLS, appairage, moteur, WebDAV
desktop/     application de bureau Rust + Slint (ui/*.slint, src/platform/*)
android/     application Flutter
  android/app/src/main/kotlin/   service natif (SMS, appels, notifications, écran…)
  rust/                          pont JNI vers le cœur (le moteur tourne dans le service)
design/      tokens.json, source unique du design → Dart et Slint
docs/        spécification du protocole
fastlane/    fiche F-Droid (FR/EN)
packaging/   lanceur Linux, AppStream, recette F-Droid
```

Le cœur est **le même code** sur le PC et sur le téléphone : la sécurité et le
protocole ne sont écrits et testés qu'une fois.

## Développer

Prérequis : Rust stable, Flutter, SDK et NDK Android (Rust est compilé
automatiquement par Gradle via cargokit). Sous Linux : `libdbus-1-dev`,
`libxkbcommon-dev`, `libfontconfig1-dev`, BlueZ pour le Bluetooth.

```bash
cargo test --workspace --features osmolink-core/webdav-server
```

```bash
cargo run -p osmolink-desktop
```

```bash
OSMOLINK_DEMO=1 cargo run -p osmolink-desktop
```

```bash
cd android && flutter run
```

Captures : `target/debug/osmolink-desktop --screenshot dark messages sortie.ppm`
(pages : pairing, home, messages, calls, notifications, media, files, remote,
settings, call, sas) et, côté Android,
`flutter test --update-goldens --dart-define=SCREENSHOTS=true test/screenshots_test.dart`.

Traductions : Flutter dans `android/lib/l10n/*.arb` ; desktop dans
`desktop/lang/` (`python3 desktop/lang/update.py` régénère le `.po`).

Design : modifier `design/tokens.json` puis `python3 design/generate.py`.

## Installer

Les fichiers sont sur la page des [versions](https://github.com/K0bus/OsmoLink/releases)
(vérifiables avec `SHA256SUMS.txt`).

- **Android** : `osmolink-X.Y.Z-arm64-v8a.apk` pour presque tous les téléphones
  récents (`armeabi-v7a` pour les anciens, `osmolink-X.Y.Z.apk` universel si
  tu ne sais pas), puis F-Droid dès que l'app y est acceptée.
- **Linux, Debian / Ubuntu / Mint (x86_64)** : dépôt apt signé. OsmoLink se met
  à jour avec le reste du système (`sudo apt upgrade`).

  ```bash
  sudo install -d -m 0755 /etc/apt/keyrings
  sudo curl -fsSL https://k0bus.github.io/OsmoLink/osmolink.gpg -o /etc/apt/keyrings/osmolink.gpg
  echo "deb [signed-by=/etc/apt/keyrings/osmolink.gpg] https://k0bus.github.io/OsmoLink stable main" \
    | sudo tee /etc/apt/sources.list.d/osmolink.list
  sudo apt update && sudo apt install osmolink
  ```

  Le `.deb` seul est aussi sur la page des versions (`sudo apt install ./osmolink_X.Y.Z_amd64.deb`),
  sans mise à jour automatique. Avec firewalld, le service est fourni :
  `sudo firewall-cmd --permanent --add-service=osmolink && sudo firewall-cmd --reload`.
- **Linux, Fedora / Nobara (x86_64)** : dépôt COPR, mises à jour avec `dnf upgrade`.

  ```bash
  sudo dnf copr enable k0bus/osmolink
  sudo dnf install osmolink
  ```

  Avec firewalld, le service est fourni :
  `sudo firewall-cmd --permanent --add-service=osmolink && sudo firewall-cmd --reload`.
- **Linux, autres distributions (x86_64)** : `osmolink-linux-x86_64.tar.gz`
  (`curl` requis pour les mises à jour).

  ```bash
  tar xzf osmolink-linux-x86_64.tar.gz && cd osmolink-*/
  AUTOSTART=1 FIREWALL=1 ./install.sh   # les deux options sont facultatives
  ```

  Installe dans `~/.local` sans droits administrateur (`AUTOSTART=1` : démarrage
  avec la session ; `FIREWALL=1` : ouvre le port, avec `sudo`). Pour mettre à
  jour, lance `osmolink-update` (`--check` pour seulement vérifier). Rien ne se
  met à jour tout seul : la commande interroge GitHub uniquement quand tu la
  lances, puis vérifie `SHA256SUMS.txt`.
- **Windows** : `osmolink-windows-x86_64.zip`, puis lancer `osmolink-desktop.exe`.
  Le binaire n'est pas encore signé : SmartScreen demande « Informations
  complémentaires → Exécuter quand même ».
- **macOS** (Apple Silicon) : `osmolink-macos-arm64.tar.gz`. Non notarisé : clic
  droit → Ouvrir au premier lancement.

**Pare-feu du PC** : le téléphone se connecte au port **47120 (TCP)** du PC.
L'app propose de l'ouvrir elle-même (firewalld, ufw, Windows), avec ton mot de
passe administrateur. À la main : `sudo firewall-cmd --permanent --add-port=47120/tcp`
ou `sudo ufw allow 47120/tcp`.

## Contribuer

Les contributions sont bienvenues : lis [CONTRIBUTING.md](CONTRIBUTING.md).
Une faille de sécurité se signale en privé : voir [SECURITY.md](SECURITY.md).
Publier une version : [docs/publier.md](docs/publier.md).

## Licence

[GPL-3.0-or-later](LICENSE). Copyright © 2026 K0bus et les contributeurs d'OsmoLink.
