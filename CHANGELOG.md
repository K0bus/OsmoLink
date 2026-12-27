# Journal des modifications

Toutes les modifications visibles d'OsmoLink. Le format suit
[Keep a Changelog](https://keepachangelog.com/fr/1.1.0/) et les versions suivent
le [versionnage sémantique](https://semver.org/lang/fr/). Le texte d'une version
sert de note de publication sur GitHub.

## [Non publié]

### Ajouté

- Linux (Fedora, Nobara) : paquet RPM `osmolink` et dépôt COPR, pour installer
  et mettre à jour OsmoLink avec `dnf` (`sudo dnf copr enable k0bus/osmolink`).

## [0.2.0] - 2026-12-24

### Ajouté

- Bureau : notifications propres à OsmoLink, en cartes de verre empilées dans
  le coin de l'écran, identiques sous KDE, GNOME et Windows : clic pour ouvrir
  la bonne page, réponse rapide, décrocher ou refuser un appel, pause au survol.
  Le réglage « Utiliser les notifications du système » revient à celles du
  bureau ; un bouton « Essayer » en montre une.
- Linux : paquet `.deb` (`osmolink`) joint à chaque version et dépôt apt signé
  sur GitHub Pages, pour installer et mettre à jour OsmoLink avec `apt`.
- Linux : la commande `osmolink-update`, installée avec `install.sh`, met
  OsmoLink à jour depuis la dernière version GitHub (somme SHA-256 vérifiée).
  Elle ne tourne que sur demande : aucune requête automatique.

### Modifié

- Android : un APK par architecture (22 à 30 Mo au lieu de 78 Mo) en plus de
  l'APK universel ; les numéros de version Android deviennent versionCode × 10
  + architecture.
- Bureau : au démarrage, si un téléphone est déjà appairé, OsmoLink l'attend
  quelques secondes (« Recherche de … ») avant d'afficher le code
  d'appairage.

### Corrigé

- Bureau (Linux, firewalld) : la vérification du pare-feu au démarrage ne
  demande plus le mot de passe administrateur. Quand le système ne permet pas
  de lire les règles sans mot de passe, OsmoLink ne les lit pas et le
  propose seulement au clic sur « Autoriser » ; l'alerte disparaît dès que le
  téléphone se connecte.
- Bureau : les notifications du système n'apparaissaient pas dès qu'elles
  portaient une image (icône d'application, photo d'appel), soit presque
  toujours sous Linux.

## [0.1.0] - 2026-12-21

Première version publique.

### Ajouté

- Appairage par QR code ou code à comparer, liaison TLS 1.3 mutuelle à clés
  épinglées, en Wi-Fi (découverte mDNS) ou en Bluetooth (Linux).
- SMS et MMS : conversations, envoi, contacts, images reçues, groupes, filtrage
  local des indésirables ; « lu » sur le PC marque lu sur le téléphone.
- RCS : messages reçus via les notifications de Google Messages, réponse en RCS
  quand Messages le permet, sinon en SMS.
- Appels : sonnerie, décrocher, raccrocher, composer, journal, liste des
  contacts ; audio des appels sur le PC en mains-libres Bluetooth (Linux, bêta).
- Notifications avec réponse rapide, musique, batterie, presse-papiers, liens
  et fichiers dans les deux sens, lecteur réseau WebDAV.
- Contrôle du PC depuis le téléphone (pavé tactile, clavier, présentation),
  miroir d'écran avec contrôle tactile, caméra du téléphone en webcam (Linux, bêta).
- Application de bureau : lancement à l'ouverture de session, barre de titre
  intégrée, ouverture du pare-feu, zone de notification, thèmes clair et sombre.
- Interface en français et en anglais.

[Non publié]: https://github.com/K0bus/OsmoLink/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/K0bus/OsmoLink/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/K0bus/OsmoLink/releases/tag/v0.1.0
