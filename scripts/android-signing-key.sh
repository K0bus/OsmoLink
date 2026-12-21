#!/usr/bin/env bash
# Crée la clé de signature des APK d'OsmoLink et l'envoie dans les secrets du
# dépôt GitHub (ANDROID_KEYSTORE, ANDROID_KEY_PASSWORD, ANDROID_KEY_ALIAS).
#
#   scripts/android-signing-key.sh              crée la clé et envoie les secrets
#   scripts/android-signing-key.sh --secrets    renvoie les secrets d'une clé existante
#
# Le mot de passe est demandé au clavier : il n'apparaît ni à l'écran, ni dans
# l'historique du shell, ni sur la ligne de commande.
#
# Variables : OSMOLINK_KEYSTORE (défaut ~/.osmolink-signing/release.jks),
#             OSMOLINK_REPO (défaut K0bus/OsmoLink),
#             NO_GITHUB=1 pour ne rien envoyer (essai).
set -euo pipefail

keystore=${OSMOLINK_KEYSTORE:-$HOME/.osmolink-signing/release.jks}
repo=${OSMOLINK_REPO:-K0bus/OsmoLink}
alias=osmolink
only_secrets=0
[ "${1:-}" = --secrets ] && only_secrets=1

# keytool en anglais : sa traduction française plante sur « -list -v »
# (MissingFormatArgumentException).
kt() { keytool -J-Duser.language=en -J-Duser.country=US "$@"; }
die() { echo "Erreur : $*" >&2; exit 1; }
command -v keytool >/dev/null || die "keytool introuvable (installe un JDK, ex. java-21-openjdk-devel)."
if [ "${NO_GITHUB:-0}" != 1 ]; then
  command -v gh >/dev/null || die "gh (GitHub CLI) introuvable."
  gh auth status >/dev/null 2>&1 || die "gh n'est pas connecté : lance « gh auth login »."
fi

if [ "$only_secrets" = 1 ]; then
  [ -f "$keystore" ] || die "aucune clé dans $keystore."
else
  # Ne jamais écraser une clé : la perdre empêche toute mise à jour de l'app.
  [ -e "$keystore" ] && die "une clé existe déjà dans $keystore. Pour renvoyer ses secrets : $0 --secrets"
fi

read -rsp "Mot de passe de la clé (12 caractères minimum) : " pass; echo
[ ${#pass} -ge 12 ] || die "mot de passe trop court."
if [ "$only_secrets" = 0 ]; then
  read -rsp "Confirme le mot de passe : " pass2; echo
  [ "$pass" = "$pass2" ] || die "les deux mots de passe diffèrent."
  unset pass2
fi
export OSMOLINK_KS_PASS=$pass
unset pass

if [ "$only_secrets" = 0 ]; then
  mkdir -p "$(dirname "$keystore")"
  chmod 700 "$(dirname "$keystore")"
  # PKCS12 : un seul mot de passe pour le magasin et la clé (ce qu'attend la CI).
  kt -genkeypair -keystore "$keystore" -storetype PKCS12 \
    -alias "$alias" -keyalg RSA -keysize 4096 -validity 10000 \
    -dname "CN=OsmoLink" \
    -storepass:env OSMOLINK_KS_PASS -keypass:env OSMOLINK_KS_PASS >/dev/null
  chmod 600 "$keystore"
  echo "Clé créée : $keystore"
fi

# Vérifie le mot de passe et affiche l'empreinte (utile pour F-Droid et pour
# vérifier un APK : apksigner verify --print-certs).
kt -list -v -keystore "$keystore" -storepass:env OSMOLINK_KS_PASS -alias "$alias" \
  | grep -E "SHA256:" || die "mot de passe incorrect pour $keystore."

if [ "${NO_GITHUB:-0}" = 1 ]; then
  echo "NO_GITHUB=1 : secrets non envoyés."
else
  base64 -w0 "$keystore" | gh secret set ANDROID_KEYSTORE -R "$repo"
  printf '%s' "$OSMOLINK_KS_PASS" | gh secret set ANDROID_KEY_PASSWORD -R "$repo"
  printf '%s' "$alias" | gh secret set ANDROID_KEY_ALIAS -R "$repo"
  echo "Secrets envoyés dans $repo."
fi
unset OSMOLINK_KS_PASS

cat <<EOF

IMPORTANT : sauvegarde maintenant, hors de ce PC,
  - le fichier $keystore
  - et son mot de passe (gestionnaire de mots de passe).
Sans eux, plus aucune mise à jour de l'APK GitHub ne pourra s'installer.
EOF
