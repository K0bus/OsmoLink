# Sécurité

OsmoLink transporte des SMS, des notifications, des fichiers et le contrôle du
PC : une faille peut exposer des données très personnelles. Merci de la
signaler **en privé**.

## Signaler une faille

Utilise le formulaire privé de GitHub :
**[Signaler une vulnérabilité](https://github.com/K0bus/OsmoLink/security/advisories/new)**.

N'ouvre pas d'issue publique. Indique si possible :

- la version d'OsmoLink (téléphone et PC) et les systèmes concernés ;
- ce qu'un attaquant peut faire, et dans quelles conditions (même réseau Wi-Fi,
  appareil déjà appairé, accès physique…) ;
- les étapes pour reproduire, ou une preuve de concept.

Tu recevras une réponse sous 7 jours. Une fois le correctif publié, la faille
est décrite dans un avis de sécurité GitHub, avec ton nom si tu le souhaites.

## Versions suivies

Seule la dernière version publiée reçoit des correctifs de sécurité.

## Ce qui compte comme faille

- connexion ou action d'un appareil non appairé ;
- contournement de l'épinglage des certificats ou de l'appairage ;
- lecture des données d'OsmoLink par une autre application ;
- accès réseau au lecteur WebDAV depuis une autre machine que le PC appairé ;
- exécution de code à distance, injection d'entrées sans action de l'utilisateur.

Le modèle de sécurité est décrit dans [docs/protocole.md](docs/protocole.md).
