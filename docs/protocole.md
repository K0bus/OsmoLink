# Protocole OsmoLink v1

Spécification du protocole entre le téléphone et l'ordinateur. Le code de
référence est dans `core/src/` ; ce document en décrit les choix.

## Principes

- **Local uniquement** : aucun serveur, aucun relais, aucune télémétrie.
- **Pas d'autorité de certification** : chaque appareil a un certificat
  auto-signé Ed25519. Son empreinte SHA-256 est son identifiant.
- **Confiance explicite** : un appareil n'est accepté que si son empreinte a été
  épinglée lors d'un appairage confirmé par l'utilisateur.

## Transport

| Couche | Wi-Fi | Bluetooth (phase 4) |
|---|---|---|
| Découverte | mDNS `_osmolink._tcp` | SDP, UUID dédié |
| Flux | TCP, port 47120 par défaut | RFCOMM |
| Chiffrement | TLS 1.3 mutuel | TLS 1.3 mutuel |

TLS 1.2 est refusé. Les deux côtés présentent un certificat ; la signature de
la poignée de main est vérifiée normalement, puis l'empreinte est comparée au
magasin de confiance (`PeerPolicy`).

## Trames

```
u32 big-endian : longueur N (≤ 1 Mio)
N octets       : message CBOR { "t": <type>, "c": <contenu> }
```

Un type inconnu (version plus récente) est décodé en `Unknown` et ignoré.
Les fichiers sont découpés en morceaux de 64 Kio (`FileChunk`).

Deux files d'envoi : **prioritaire** (tout sauf les morceaux de fichiers) et
**volumineuse**. L'écrivain vide toujours la file prioritaire d'abord : un appel
entrant n'attend jamais la fin d'un transfert.

## Ouverture de session

1. Poignée de main TLS 1.3 mutuelle.
2. Chaque côté envoie `Hello { name, kind, protocol_major, protocol_minor,
   app_version, capabilities }`, délai 10 s.
3. `protocol_major` différent → fermeture. `protocol_minor` sert à activer les
   fonctions optionnelles.
4. `Ping { nonce }` reçoit automatiquement `Pong { nonce }`.

## Appairage

### Par QR code (recommandé)

Le PC affiche `osmolink://pair?v=1&n=<nom>&p=<port>&fp=<empreinte>&t=<jeton>&h=<ip>…`.

1. Le téléphone se connecte en n'acceptant **que** l'empreinte `fp`
   (`PeerPolicy::Exactly`) : un imposteur sur le réseau est rejeté.
2. Le PC accepte provisoirement l'inconnu (`PeerPolicy::Pairing`).
3. Le téléphone envoie `PairRequest { token }`. Le jeton (128 bits, usage
   unique, comparaison en temps constant) prouve au PC que c'est bien le
   téléphone qui a scanné son écran.
4. Le PC répond `PairAccept` ; chacun épingle l'empreinte de l'autre.

### Par code de vérification

Sans caméra : les deux côtés affichent un code à 6 chiffres dérivé du
*keying material exporter* TLS de la session (`EXPORTER-osmolink-pairing-sas`).
Un intermédiaire aurait deux sessions distinctes, donc deux codes différents.
L'utilisateur confirme que les deux écrans affichent le même code.

## Messages v1.1

Encodage : `{"t": "<type en snake_case>", "c": <contenu>}`. Les champs
optionnels absents valent `null`/valeur par défaut ; un type inconnu est ignoré.

| Groupe | Messages | Sens |
|---|---|---|
| Contrôle | `hello`, `ping`, `pong`, `pair_request`, `pair_accept`, `pair_reject`, `unpair` | ↔ |
| État | `battery`, `status` (réseau, stockage, nom Bluetooth) | 📱→💻 |
| Notifications | `notification`, `notification_removed` | 📱→💻 |
| | `notification_dismiss`, `notification_action` (avec réponse rapide) | 💻→📱 |
| SMS | `sms_threads_request`, `sms_messages_request`, `sms_send`, `sms_mark_read` | 💻→📱 |
| | `sms_threads`, `sms_messages`, `sms_received`, `sms_send_result` | 📱→💻 |
| Contacts | `contacts_request` → `contacts` | 💻→📱→💻 |
| Appels | `call` (sonne, en cours, terminé, manqué), `call_log` | 📱→💻 |
| | `call_answer`, `call_reject`, `call_hang_up`, `call_dial`, `call_log_request` | 💻→📱 |
| Musique | `media_state`, `media_stopped` | ↔ |
| | `media_command` (lecture, pause, suivant, position, volume) | ↔ |
| Partage | `clipboard`, `open_url`, `file_offer`, `file_accept`, `file_chunk`, `file_done`, `file_cancel` | ↔ |
| Lecteur réseau | `file_system_available`, `stream_open`, `stream_data`, `stream_close` | ↔ |
| Saisie | `pointer_move`, `pointer_click`, `pointer_scroll`, `key_text`, `key_press` | 📱→💻 |
| Sonnerie | `ring`, `ring_stop` | 💻→📱 |
| Miroir | `screen_start`, `screen_stop`, `screen_touch`, `screen_scroll`, `screen_nav` | 💻→📱 |
| | `screen_config`, `screen_frame` (H.264 Annex B, SPS/PPS avant chaque image clé) | 📱→💻 |
| Webcam (1.1) | `camera_start` (avant/arrière, taille, débit), `camera_stop` | 💻→📱 |
| | `camera_config` (taille, rotation à appliquer), `camera_frame` (H.264), `camera_stopped` | 📱→💻 |
| Bluetooth (1.1) | `bluetooth_bond` (adresse du PC) → `bluetooth_bond_result` | 💻→📱→💻 |

Ajouts de la 1.1 (champs absents = valeur par défaut, compatibles 1.0) :

- `sms_*` : `kind` (`sms`, `mms`, `rcs`) sur chaque message et fil, `sender_name`
  dans les groupes ; `known` (contact ou déjà répondu) et `rcs_reply` sur les fils.
- `sms_send` : `via` (`auto`, `sms`, `rcs`) et `thread_id` ; `sms_send_result` : `kind`.
- `contacts_request` avec une recherche vide renvoie tout le carnet en plusieurs
  messages `contacts` (`full: true`, le dernier avec `last: true`).

### Messages RCS

Android n'offre aucune API pour lire les RCS : ils restent dans la base privée
de l'appli Messages. Le téléphone les capte dans les notifications de l'appli
(style « conversation »), écarte ceux qui existent aussi en SMS, les garde en
local (`rcs.json`) et les rattache au fil SMS du même numéro quand il existe
(sinon un fil à identifiant négatif). Répondre passe par la réponse rapide de
la notification, tant qu'elle est affichée ; sinon l'envoi repart en SMS.

### Lecteur réseau

Le téléphone sert ses fichiers en WebDAV **à l'intérieur** de la liaison TLS :
le PC ouvre un pont sur `127.0.0.1:47121`, et chaque connexion locale devient
un flux (`stream_open` nommé `webdav`). Le système monte ce pont comme un
lecteur ordinaire (`gio mount`, `mount_webdav`, `net use`). Rien n'écoute sur le
réseau côté PC ; côté téléphone, rien n'écoute du tout.

### Bluetooth

Le PC expose un service RFCOMM (UUID `7a4e1b2c-9d3f-4e8a-b5c6-0f1e2d3c4b5a`).
Le téléphone s'y connecte avec les ordinateurs déjà associés en Bluetooth, puis
fait passer exactement la même session TLS dans ce canal. Débit faible :
notifications, SMS, appels et musique ; le lecteur réseau et le miroir restent
réservés au Wi-Fi.

### Audio des appels

Android interdit aux applications de capter l'audio d'un appel. Le PC se
présente donc au téléphone comme un kit mains-libres Bluetooth (profil HFP,
BlueZ sous Linux) : c'est le téléphone lui-même qui y envoie la voix.
L'association se fait depuis l'app (le PC se rend visible deux minutes et
n'accepte que l'appareil portant le nom Bluetooth du téléphone ; le code est
confirmé sur le téléphone). Pendant un appel, le PC connecte le profil HFP,
puis relie la voix aux haut-parleurs et le micro au téléphone via PipeWire
(`pw-loopback` si WirePlumber ne le fait pas), et défait tout à la fin.
