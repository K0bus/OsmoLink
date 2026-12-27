#!/usr/bin/env bash
# Prépare COPR pour OsmoLink : crée le projet « osmolink » sur COPR et envoie
# ton jeton COPR dans le secret COPR_CONFIG du dépôt GitHub.
#
# Avant de lancer ce script (une seule fois, dans le navigateur) :
#   1. te connecter à https://copr.fedorainfracloud.org avec un compte Fedora ;
#   2. ouvrir https://copr.fedorainfracloud.org/api/ , copier le bloc
#      « [copr-cli] … » dans ~/.config/copr (chmod 600).
#
#   scripts/copr-setup.sh              crée le projet et envoie le secret
#   scripts/copr-setup.sh --secrets    renvoie seulement le secret (jeton renouvelé)
#
# Le jeton COPR expire au bout de 180 jours : en renouveler un sur la page de
# l'API puis relancer « scripts/copr-setup.sh --secrets ».
#
# Variables : OSMOLINK_COPR_CHROOTS (défaut « fedora-44-x86_64 fedora-43-x86_64
#             fedora-rawhide-x86_64 »), OSMOLINK_REPO (défaut K0bus/OsmoLink),
#             NO_GITHUB=1 pour ne rien envoyer à GitHub (essai).
set -euo pipefail

config=${COPR_CONFIG_FILE:-$HOME/.config/copr}
repo=${OSMOLINK_REPO:-K0bus/OsmoLink}
chroots=${OSMOLINK_COPR_CHROOTS:-"fedora-44-x86_64 fedora-43-x86_64 fedora-rawhide-x86_64"}
only_secrets=0
[ "${1:-}" = --secrets ] && only_secrets=1

die() { echo "Erreur : $*" >&2; exit 1; }
[ -f "$config" ] || die "$config introuvable : copie-y le jeton de https://copr.fedorainfracloud.org/api/"
grep -q '^token *=' "$config" || die "$config ne contient pas de jeton (ligne « token = … »)."
owner=$(sed -n 's/^username *= *//p' "$config")
[ -n "$owner" ] || die "$config ne contient pas de ligne « username = … »."
if [ "${NO_GITHUB:-0}" != 1 ]; then
  command -v gh >/dev/null || die "gh (GitHub CLI) introuvable."
  gh auth status >/dev/null 2>&1 || die "gh n'est pas connecté : lance « gh auth login »."
fi

if [ "$only_secrets" = 0 ]; then
  command -v copr-cli >/dev/null || die "copr-cli introuvable (sudo dnf install copr-cli)."
  args=()
  for c in $chroots; do args+=(--chroot "$c"); done
  if copr-cli create osmolink "${args[@]}" \
      --description "OsmoLink : ton téléphone Android sur ton PC, sans cloud. / Your Android phone on your PC, with no cloud." \
      --instructions "Code source, versions et documentation : https://github.com/K0bus/OsmoLink — ce paquet reconditionne le binaire de chaque version GitHub (somme SHA-256 vérifiée)." \
      --homepage "https://github.com/K0bus/OsmoLink" 2>create.log; then
    echo "Projet COPR créé : $owner/osmolink"
  elif grep -qi "already exists" create.log; then
    echo "Le projet COPR $owner/osmolink existe déjà."
  else
    cat create.log >&2; rm -f create.log; die "création du projet COPR impossible."
  fi
  rm -f create.log
fi

if [ "${NO_GITHUB:-0}" = 1 ]; then
  echo "NO_GITHUB=1 : secret non envoyé."
else
  gh secret set COPR_CONFIG -R "$repo" < "$config"
  echo "Secret COPR_CONFIG envoyé dans $repo."
fi

cat <<EOT

Pour installer : sudo dnf copr enable $owner/osmolink && sudo dnf install osmolink
Première construction : Actions → COPR → Run workflow (étiquette d'une version
stable publiée), ou publie la prochaine version.
EOT
