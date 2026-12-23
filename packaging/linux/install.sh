#!/bin/sh
# Installe OsmoLink pour l'utilisateur courant (sans droits administrateur).
#   depuis les sources : cargo build --release -p osmolink-desktop && packaging/linux/install.sh
#   depuis l'archive d'une version : ./install.sh
set -eu
here=$(cd "$(dirname "$0")" && pwd)
if [ -x "$here/osmolink-desktop" ]; then
  # Archive de version : tout est à plat à côté du script.
  bin="$here/osmolink-desktop" data="$here" icon="$here/app.png"
  version=$(cat "$here/VERSION")
else
  root=$(cd "$here/../.." && pwd)
  bin="$root/target/release/osmolink-desktop" data="$here" icon="$root/desktop/ui/icons/app.png"
  version=$(sed -n '/^\[workspace.package\]/,/^$/s/^version = "\(.*\)"/\1/p' "$root/Cargo.toml")
fi
prefix=${PREFIX:-$HOME/.local}
install -Dm755 "$bin" "$prefix/bin/osmolink-desktop"
install -Dm644 "$data/dev.osmolink.OsmoLink.desktop" "$prefix/share/applications/dev.osmolink.OsmoLink.desktop"
install -Dm644 "$data/dev.osmolink.OsmoLink.metainfo.xml" "$prefix/share/metainfo/dev.osmolink.OsmoLink.metainfo.xml"
install -Dm644 "$icon" "$prefix/share/icons/hicolor/256x256/apps/dev.osmolink.OsmoLink.png"
# Mise à jour à la demande : « osmolink-update » (voir update.sh).
install -Dm755 "$data/update.sh" "$prefix/bin/osmolink-update"
mkdir -p "$prefix/share/osmolink"
printf '%s\n' "$version" > "$prefix/share/osmolink/VERSION"
if [ "${AUTOSTART:-0}" = 1 ]; then
  mkdir -p "$HOME/.config/autostart"
  sed 's|^Exec=.*|Exec=osmolink-desktop --hidden|' "$data/dev.osmolink.OsmoLink.desktop" \
    > "$HOME/.config/autostart/dev.osmolink.OsmoLink.desktop"
fi
echo "OsmoLink installé dans $prefix"

# Pare-feu : le téléphone doit pouvoir joindre le port 47120 (TCP) de ce PC.
if command -v firewall-cmd >/dev/null 2>&1 && firewall-cmd --state >/dev/null 2>&1; then
  if [ "${FIREWALL:-0}" = 1 ]; then
    sudo install -Dm644 "$data/osmolink.firewalld.xml" /etc/firewalld/services/osmolink.xml
    sudo firewall-cmd --reload
    sudo firewall-cmd --permanent --add-service=osmolink
    sudo firewall-cmd --reload
    echo "Pare-feu : service osmolink autorisé."
  else
    echo "firewalld est actif : relance avec FIREWALL=1 pour autoriser OsmoLink (demande sudo)."
  fi
elif command -v ufw >/dev/null 2>&1 && ufw status 2>/dev/null | grep -q "Status: active"; then
  echo "ufw est actif : autorise OsmoLink avec « sudo ufw allow 47120/tcp »."
fi
