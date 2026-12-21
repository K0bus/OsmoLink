# Journal des modifications

Toutes les modifications visibles d'OsmoLink. Le format suit
[Keep a Changelog](https://keepachangelog.com/fr/1.1.0/) et les versions suivent
le [versionnage sémantique](https://semver.org/lang/fr/). Le texte d'une version
sert de note de publication sur GitHub.

## [Non publié]

### Ajouté

- Bureau : notifications propres à OsmoLink, en cartes de verre empilées dans
  le coin de l'écran, identiques sous KDE, GNOME et Windows : clic pour ouvrir
  la bonne page, réponse rapide, décrocher ou refuser un appel, pause au survol.
  Le réglage « Utiliser les notifications du système » revient à celles du
  bureau ; un bouton « Essayer » en montre une.

### Corrigé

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

[Non publié]: https://github.com/K0bus/OsmoLink/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/K0bus/OsmoLink/releases/tag/v0.1.0
