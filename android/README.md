# OsmoLink — application Android

Application Flutter, avec un service natif en Kotlin et le cœur Rust partagé.

```
lib/                          interface Flutter (features/<x>/{state,ui}, core/)
android/app/src/main/kotlin/  service au premier plan : SMS, MMS, RCS, appels,
                              notifications, écran, caméra, Bluetooth…
rust/                         pont JNI vers osmolink-core (le moteur réseau)
rust_builder/                 cargokit : Gradle compile rust/ pour chaque ABI
```

```bash
flutter run
flutter test
flutter build apk --release
```

Voir le [README principal](../README.md) et [CONTRIBUTING.md](../CONTRIBUTING.md).
