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
- **Linux**: `osmolink-linux-x86_64.tar.gz`, extract and run `./install.sh`.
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
