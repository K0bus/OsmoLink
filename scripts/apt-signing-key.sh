#!/usr/bin/env bash
# Crée la clé qui signe le dépôt apt d'OsmoLink et l'envoie dans le secret
# APT_GPG_PRIVATE_KEY du dépôt GitHub.
#
#   scripts/apt-signing-key.sh              crée la clé et envoie le secret
#   scripts/apt-signing-key.sh --secrets    renvoie le secret d'une clé existante
#
# La clé vit dans un trousseau GnuPG temporaire : ton trousseau personnel n'est
# pas touché. Elle n'a pas de phrase secrète (la CI doit signer seule) ; elle
# est rangée en 600 dans ~/.osmolink-signing/.
#
# Variables : OSMOLINK_APT_KEY (défaut ~/.osmolink-signing/apt-private.asc),
#             OSMOLINK_REPO (défaut K0bus/OsmoLink),
#             NO_GITHUB=1 pour ne rien envoyer (essai).
set -euo pipefail

key=${OSMOLINK_APT_KEY:-$HOME/.osmolink-signing/apt-private.asc}
repo=${OSMOLINK_REPO:-K0bus/OsmoLink}
only_secrets=0
[ "${1:-}" = --secrets ] && only_secrets=1

die() { echo "Erreur : $*" >&2; exit 1; }
command -v gpg >/dev/null || die "gpg introuvable."
if [ "${NO_GITHUB:-0}" != 1 ]; then
  command -v gh >/dev/null || die "gh (GitHub CLI) introuvable."
  gh auth status >/dev/null 2>&1 || die "gh n'est pas connecté : lance « gh auth login »."
fi

GNUPGHOME=$(mktemp -d)
export GNUPGHOME
trap 'gpgconf --kill gpg-agent >/dev/null 2>&1 || true; rm -rf "$GNUPGHOME"' EXIT

if [ "$only_secrets" = 1 ]; then
  [ -f "$key" ] || die "aucune clé dans $key."
  gpg --batch --import "$key" 2>/dev/null
else
  # Ne jamais écraser une clé : la changer oblige tous les utilisateurs à
  # réinstaller la clé publique.
  [ -e "$key" ] && die "une clé existe déjà dans $key. Pour renvoyer son secret : $0 --secrets"
  gpg --batch --pinentry-mode loopback --passphrase '' \
    --quick-generate-key "OsmoLink dépôt apt" rsa4096 sign never
  mkdir -p "$(dirname "$key")"
  chmod 700 "$(dirname "$key")"
  ( umask 077; gpg --batch --armor --export-secret-keys > "$key" )
  echo "Clé créée : $key"
fi

fpr=$(gpg --list-secret-keys --with-colons | awk -F: '/^fpr/{print $10; exit}')
echo "Empreinte : $fpr"

if [ "${NO_GITHUB:-0}" = 1 ]; then
  echo "NO_GITHUB=1 : secret non envoyé."
else
  gh secret set APT_GPG_PRIVATE_KEY -R "$repo" < "$key"
  echo "Secret envoyé dans $repo."
fi

cat <<EOT

IMPORTANT : sauvegarde $key hors de ce PC. La perdre oblige à
créer une nouvelle clé et à faire réinstaller la clé publique à chaque
utilisateur. Active aussi GitHub Pages (Settings → Pages → branche gh-pages).
EOT
