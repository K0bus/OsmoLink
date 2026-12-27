# Paquet RPM d'OsmoLink pour Fedora, construit par COPR (voir docs/publier.md).
#
# Il reconditionne le binaire de la version GitHub (osmolink-linux-x86_64.tar.gz),
# sans recompiler : COPR n'a pas d'accès réseau pendant la construction, et le
# binaire installé est ainsi exactement celui de la version publiée. La somme
# SHA-256 de l'archive est vérifiée dans %prep avec SHA256SUMS.txt.
# Une préversion 0.2.0-rc.1 devient la version RPM 0.2.0~rc.1.
%global upstream_version 0.2.0

# Binaire déjà compilé : rien à extraire en paquet debuginfo, rien à retirer.
%global debug_package %{nil}
%global __strip /bin/true

Name:           osmolink
Version:        %{lua: print((string.gsub(rpm.expand("%{upstream_version}"), "-", "~")))}
Release:        1%{?dist}
Summary:        Your Android phone on your PC, with no cloud
Summary(fr):    Ton téléphone Android sur ton PC, sans cloud
License:        GPL-3.0-or-later
URL:            https://github.com/K0bus/OsmoLink
Source0:        %{url}/releases/download/v%{upstream_version}/osmolink-linux-x86_64.tar.gz
Source1:        %{url}/releases/download/v%{upstream_version}/SHA256SUMS.txt
ExclusiveArch:  x86_64

BuildRequires:  desktop-file-utils
Recommends:     bluez
Suggests:       v4l2loopback

%description
OsmoLink links your Android phone to your computer directly, over Wi-Fi or
Bluetooth, end-to-end encrypted: texts, calls, notifications, clipboard, files,
music and screen mirroring. No account, no server, no ads, no tracking.

%description -l fr
OsmoLink relie ton téléphone Android à ton ordinateur directement, en Wi-Fi ou
en Bluetooth, chiffré de bout en bout : messages, appels, notifications,
presse-papiers, fichiers, musique et miroir d'écran. Sans compte, sans serveur,
sans publicité, sans pistage.

%prep
cd %{_sourcedir}
grep ' osmolink-linux-x86_64.tar.gz$' SHA256SUMS.txt | sha256sum -c -
cd %{_builddir}
%setup -q -T -b 0 -n osmolink-%{upstream_version}

%build
# Rien à compiler.

%install
install -Dpm755 osmolink-desktop %{buildroot}%{_bindir}/osmolink-desktop
install -Dpm644 dev.osmolink.OsmoLink.desktop \
  %{buildroot}%{_datadir}/applications/dev.osmolink.OsmoLink.desktop
install -Dpm644 dev.osmolink.OsmoLink.metainfo.xml \
  %{buildroot}%{_metainfodir}/dev.osmolink.OsmoLink.metainfo.xml
install -Dpm644 app.png \
  %{buildroot}%{_datadir}/icons/hicolor/256x256/apps/dev.osmolink.OsmoLink.png
# Service firewalld : « sudo firewall-cmd --permanent --add-service=osmolink ».
install -Dpm644 osmolink.firewalld.xml \
  %{buildroot}%{_prefix}/lib/firewalld/services/osmolink.xml

%check
desktop-file-validate %{buildroot}%{_datadir}/applications/dev.osmolink.OsmoLink.desktop

%files
%license LICENSE
%{_bindir}/osmolink-desktop
%{_datadir}/applications/dev.osmolink.OsmoLink.desktop
%{_metainfodir}/dev.osmolink.OsmoLink.metainfo.xml
%{_datadir}/icons/hicolor/256x256/apps/dev.osmolink.OsmoLink.png
%{_prefix}/lib/firewalld/services/osmolink.xml

%changelog
* Thu Dec 24 2026 K0bus <https://github.com/K0bus/OsmoLink> - 0.2.0-1
- Voir CHANGELOG.md du projet pour le détail de chaque version.
