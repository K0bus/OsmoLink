# OsmoLink

[![CI](https://github.com/K0bus/OsmoLink/actions/workflows/ci.yml/badge.svg)](https://github.com/K0bus/OsmoLink/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/K0bus/OsmoLink?include_prereleases&label=release)](https://github.com/K0bus/OsmoLink/releases)
[![License GPL-3.0](https://img.shields.io/badge/license-GPL--3.0--or--later-blue)](LICENSE)

*[Version française](README.md) (the reference documentation).*

OsmoLink links your Android phone to your computer (Linux, Windows, macOS):
texts (SMS, MMS, RCS through notifications), calls, notifications, music,
battery, clipboard, files, a network drive, remote control, screen mirroring
and the phone camera as a webcam. **No account, no cloud, no ads, no
tracking**: everything goes straight between your devices, over Wi-Fi or
Bluetooth, end-to-end encrypted (mutual TLS 1.3 with pinned keys).

## Install

Download from the [releases page](https://github.com/K0bus/OsmoLink/releases)
(check them against `SHA256SUMS.txt`):

- **Android**: `osmolink-X.Y.Z-arm64-v8a.apk` for nearly all recent phones
  (`armeabi-v7a` for older ones, universal `osmolink-X.Y.Z.apk` if unsure);
  F-Droid coming.
- **Linux, Debian / Ubuntu / Mint (x86_64)**: signed apt repository, updated
  with the rest of the system (`sudo apt upgrade`).

  ```bash
  sudo install -d -m 0755 /etc/apt/keyrings
  sudo curl -fsSL https://k0bus.github.io/OsmoLink/osmolink.gpg -o /etc/apt/keyrings/osmolink.gpg
  echo "deb [signed-by=/etc/apt/keyrings/osmolink.gpg] https://k0bus.github.io/OsmoLink stable main" \
    | sudo tee /etc/apt/sources.list.d/osmolink.list
  sudo apt update && sudo apt install osmolink
  ```

  The `.deb` alone is on the releases page too
  (`sudo apt install ./osmolink_X.Y.Z_amd64.deb`), without automatic updates.
  With firewalld the service is provided:
  `sudo firewall-cmd --permanent --add-service=osmolink && sudo firewall-cmd --reload`.
- **Linux, Fedora / Nobara (x86_64)**: COPR repository, updated with
  `dnf upgrade`.

  ```bash
  sudo dnf copr enable k0bus/osmolink
  sudo dnf install osmolink
  ```

  With firewalld the service is provided:
  `sudo firewall-cmd --permanent --add-service=osmolink && sudo firewall-cmd --reload`.
- **Linux, other distributions (x86_64)**: `osmolink-linux-x86_64.tar.gz`
  (`curl` is needed for updates).

  ```bash
  tar xzf osmolink-linux-x86_64.tar.gz && cd osmolink-*/
  AUTOSTART=1 FIREWALL=1 ./install.sh   # both options are optional
  ```

  Installs into `~/.local` without admin rights (`AUTOSTART=1`: start with the
  session; `FIREWALL=1`: open the port, using `sudo`). To update, run
  `osmolink-update` (`--check` only checks). Nothing updates by itself: the
  command contacts GitHub only when you run it, then verifies `SHA256SUMS.txt`.
- **Windows**: `osmolink-windows-x86_64.zip` (not code-signed yet: SmartScreen
  asks “More info → Run anyway”).
- **macOS** (Apple Silicon): `osmolink-macos-arm64.tar.gz` (not notarized:
  right-click → Open the first time).

The phone connects to TCP port **47120** on the PC; the desktop app offers to
open it in the firewall for you.

## Build

```bash
cargo test --workspace --features osmolink-core/webdav-server
cargo run -p osmolink-desktop
cd android && flutter run
```

See [CONTRIBUTING.md](CONTRIBUTING.md) and the protocol spec in
[docs/protocole.md](docs/protocole.md). Security issues: [SECURITY.md](SECURITY.md).

## License

[GPL-3.0-or-later](LICENSE).
