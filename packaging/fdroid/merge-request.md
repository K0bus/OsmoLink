<!--
Texte de la merge request fdroiddata « New app: OsmoLink » (en anglais, langue
de fdroiddata). À coller dans GitLab avec metadata/dev.osmolink.app.yml.
Les cases cochées ont été vérifiées le 2026-12-21 : fdroid lint, rewritemeta,
scanner sur les sources et build simulé de la recette (APK non signé, versionCode 100).
-->

## Abstract for new app inclusion

### Please introduce the functions and usage of your app in summary, and also attach some screenshots.

OsmoLink links an Android phone to a computer (Linux, Windows, macOS), directly
over Wi-Fi or Bluetooth, with no account, no server and no cloud:

- texts (SMS, MMS, RCS received through Google Messages notifications) with
  replies from the PC, local spam filtering;
- calls: ring, answer, hang up, dial, call log and contacts; call audio on the
  PC as a Bluetooth hands-free device (Linux);
- notifications mirrored on the PC with quick reply;
- music control, battery, clipboard, links and files both ways, the phone's
  storage as a WebDAV network drive;
- remote control of the PC from the phone (touchpad, keyboard, presentation),
  screen mirroring with touch control, phone camera as a PC webcam (Linux).

Pairing is done with a QR code or a short code; every link uses mutual TLS 1.3
with pinned Ed25519 keys. The desktop app is in the same repository (Rust +
Slint). Screenshots are in `fastlane/metadata/android/en-US/images/phoneScreenshots` (and `fr-FR`).

### Please elaborate why you wrote this app. Please highlight the unique functions it provides over other similar apps in F-Droid.

KDE Connect is the reference here, and OsmoLink is not meant to replace it for
KDE users. OsmoLink targets people who want a "Phone Link"-like experience on
every desktop OS with a single, consistent app:

- one shared Rust core (protocol, TLS, pairing) used by both the phone and the
  desktop, tested once;
- RCS messages and replies through Google Messages notifications, since Android
  no longer exposes encrypted RCS to non-default SMS apps;
- call audio and microphone on the PC through Bluetooth HFP, and the phone
  camera as a webcam;
- a WebDAV drive that is only reachable through a local bridge inside the
  encrypted link (no file port opened on the network).

No ads, no tracking, no proprietary dependency (no Google Play Services).

## Checklist

### Policy

* [ ] The app complies with the [inclusion policy](https://f-droid.org/docs/Inclusion_Policy). **We require the app the be actively maintained for at least 6 month in public.** If the exceptions apply here, please declare that.
  <!-- Dépôt public depuis le 2026-12-21 : voir la discussion avec le mainteneur avant d'envoyer. -->
* [x] The original app author has been notified (and does not oppose the inclusion). I am the author.
* [x] The upstream app source code repo contains the app metadata in a Fastlane folder structure, with `en-US` and `fr-FR` (title, summary, description, icon, changelog, screenshots).

### Docs

* [x] Please read [the guide](https://gitlab.com/fdroid/fdroiddata/-/blob/master/CONTRIBUTING.md) first if this is your first contribution.
* [x] Please make sure your metadata follows the best practice in [our templates](https://gitlab.com/fdroid/fdroiddata/tree/master/templates).
* [x] Please read the [Build Metadata Reference](https://f-droid.org/docs/Build_Metadata_Reference/) and make sure your metadata is valid.
* [x] Please read the [Quick Start Guide](https://f-droid.org/en/docs/Submitting_to_F-Droid_Quick_Start_Guide/).

### Merge Request Setup

* [x] The title of this merge request should follow "New app: app name" format.
* [x] Please make sure your fdroiddata fork is public and your branch is not protected.
* [x] Please read [our Git guide](https://gitlab.com/fdroid/wiki/-/wikis/Tips-for-fdroiddata-contributors/Git-Usage).
* [x] All related fdroiddata and RFP issues have been referenced in this merge request (none exist).
* [x] Please only submit one app in one MR.

### Metadata

* [x] Metadata must be put in `metadata/<applicationId>.yml`.
* [x] Metadata must be a valid YAML file.
* [x] Metadata must use LF as line ending.
* [x] Don't add summary/description/changelog/images or anything that should be provided in upstream repo.
* [x] Releases are tagged and auto update is enabled.
* [x] There is an issue tracker and contact info of the author.
* [x] An AuthorName must be added.
* [x] External repos are added as git submodules instead of srclibs (none besides Flutter).
* [ ] Enable [Reproducible Builds](https://f-droid.org/docs/Reproducible_Builds).
  <!-- Décision du mainteneur à prendre avant d'envoyer. -->
* [x] Setup abi split if the APK is large and the splitted ones can be much smaller (78 MB universal → 22–30 MB per ABI; versionCode = 10 × pubspec code + ABI).
* [x] Only the latest versions should be kept in the metadata before it's merged.
* [x] Don't add any disabled versions in the metadata.
* [x] The `commit` field should be the full hash.
* [x] Choose exact categories from the list.

### Pipeline

* [ ] All pipelines should pass.
* [ ] All warnings and errors in the Reports tab should be fixed or explained.

/label ~"New App"
