#!/bin/sh
# Met OsmoLink à jour depuis la dernière version publiée sur GitHub.
#   osmolink-update            installe la dernière version si elle est plus récente
#   osmolink-update --check    dit seulement s'il y en a une (code 10 = oui)
#
# Installé par install.sh dans ~/.local/bin. Ne fait aucune requête tant qu'on
# ne le lance pas : OsmoLink ne se met jamais à jour tout seul.
# Si OsmoLink vient du paquet .deb, c'est apt qui s'en charge.
set -eu

repo=${OSMOLINK_REPO:-K0bus/OsmoLink}
prefix=${PREFIX:-$HOME/.local}
asset=osmolink-linux-x86_64.tar.gz
check_only=0
[ "${1:-}" = --check ] && check_only=1

die() { echo "Erreur : $*" >&2; exit 1; }
for cmd in curl tar sha256sum sort; do
  command -v "$cmd" >/dev/null 2>&1 || die "« $cmd » est introuvable."
done

if command -v dpkg >/dev/null 2>&1 && dpkg -s osmolink >/dev/null 2>&1; then
  echo "OsmoLink est installé par apt : « sudo apt update && sudo apt install --only-upgrade osmolink »."
  exit 0
fi
[ "$(uname -m)" = x86_64 ] || die "les versions publiées ne couvrent que x86_64 (ici : $(uname -m))."

current=inconnue
[ -r "$prefix/share/osmolink/VERSION" ] && current=$(cat "$prefix/share/osmolink/VERSION")

# « latest » ignore les brouillons et les préversions.
latest=$(curl -fsSL --proto '=https' "https://api.github.com/repos/$repo/releases/latest" \
  | sed -n 's/.*"tag_name": *"v\{0,1\}\([^"]*\)".*/\1/p' | head -n 1) \
  || die "impossible de joindre GitHub."
[ -n "$latest" ] || die "aucune version publiée sur $repo."

echo "Version installée : $current — dernière version : $latest"
if [ "$current" = "$latest" ] || { [ "$current" != inconnue ] && \
   [ "$(printf '%s\n%s\n' "$current" "$latest" | sort -V | tail -n 1)" = "$current" ]; }; then
  echo "OsmoLink est à jour."
  exit 0
fi
if [ "$check_only" = 1 ]; then
  echo "Une nouvelle version est disponible : lance « osmolink-update »."
  exit 10
fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
url="https://github.com/$repo/releases/download/v$latest"
cd "$tmp"
curl -fsSL --proto '=https' -O "$url/$asset" -O "$url/SHA256SUMS.txt" \
  || die "téléchargement impossible depuis $url"
# La somme de contrôle détecte un téléchargement corrompu ; elle vient du même
# dépôt que l'archive, elle ne remplace pas la confiance dans ce dépôt.
grep " $asset\$" SHA256SUMS.txt | sha256sum -c - >/dev/null \
  || die "somme de contrôle incorrecte pour $asset : rien n'est installé."
tar -xzf "$asset"

# Garde le démarrage avec la session si l'utilisateur l'avait activé.
autostart=0
[ -e "$HOME/.config/autostart/dev.osmolink.OsmoLink.desktop" ] && autostart=1
AUTOSTART=$autostart PREFIX=$prefix "osmolink-$latest/install.sh"

if pgrep -x osmolink-desktop >/dev/null 2>&1; then
  echo "OsmoLink tourne encore : quitte-le puis relance-le pour passer en $latest."
fi
