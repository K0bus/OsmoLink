// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'app_localizations.dart';

// ignore_for_file: type=lint

/// The translations for English (`en`).
class AppLocalizationsEn extends AppLocalizations {
  AppLocalizationsEn([String locale = 'en']) : super(locale);

  @override
  String get appTitle => 'OsmoLink';

  @override
  String get tabHome => 'Home';

  @override
  String get tabRemote => 'Remote';

  @override
  String get tabSettings => 'Settings';

  @override
  String get homeGreeting => 'Your phone, linked to your computer.';

  @override
  String connectedTo(String name) {
    return 'Connected to $name';
  }

  @override
  String get connectedBody =>
      'Notifications, texts, calls, music and files are available on your computer.';

  @override
  String get searchingTitle => 'Looking for your computer…';

  @override
  String get searchingBody =>
      'Make sure OsmoLink is open on your computer and both are on the same Wi-Fi.';

  @override
  String get noComputerTitle => 'No paired computer';

  @override
  String get noComputerBody =>
      'Open OsmoLink on your computer, then pair it with this phone.';

  @override
  String get pairComputer => 'Pair a computer';

  @override
  String get reconnect => 'Retry';

  @override
  String get quickActions => 'Quick actions';

  @override
  String get sendClipboard => 'Send clipboard';

  @override
  String get sendFiles => 'Send files';

  @override
  String get clipboardSent => 'Clipboard sent';

  @override
  String get clipboardEmpty => 'The clipboard is empty';

  @override
  String get shareHint =>
      'Tip: in any app, tap “Share” then OsmoLink to send a link, text or file to your PC.';

  @override
  String get permissionsMissingTitle => 'A few permissions are missing';

  @override
  String get permissionsMissingBody => 'Without them, some features stay off.';

  @override
  String get review => 'Review';

  @override
  String get transfers => 'Transfers';

  @override
  String get received => 'Received';

  @override
  String get sent => 'Sent';

  @override
  String get failed => 'Failed';

  @override
  String get thisDevice => 'This device';

  @override
  String deviceKey(String key) {
    return 'Key $key';
  }

  @override
  String get pairingTitle => 'Pair a computer';

  @override
  String get pairingNearby => 'Nearby computers';

  @override
  String get pairingSearching => 'Searching your Wi-Fi network…';

  @override
  String get pairingManual => 'Enter an address';

  @override
  String get pairingAddressHint => '192.168.1.20';

  @override
  String get pairingConnect => 'Connect';

  @override
  String get pairingQrTitle => 'With the QR code';

  @override
  String get pairingQrBody =>
      'Scan the QR code shown on your computer with your camera: it opens OsmoLink directly. You can also paste the link below.';

  @override
  String get pairingLinkHint => 'osmolink://pair?…';

  @override
  String get pairingCheck => 'Pair';

  @override
  String pairingCompare(String name) {
    return 'Check that $name shows the same code, then confirm on the computer.';
  }

  @override
  String get pairingWaiting => 'Connecting…';

  @override
  String pairingDone(String name) {
    return 'Paired with $name';
  }

  @override
  String get pairingDoneBody =>
      'Your phone will reconnect on its own whenever both devices are on the same network.';

  @override
  String pairingFailed(String error) {
    return 'Pairing failed: $error';
  }

  @override
  String get close => 'Close';

  @override
  String get alreadyPaired => 'Already paired';

  @override
  String get remoteTitle => 'PC remote';

  @override
  String get notConnected => 'Connect a computer to use this.';

  @override
  String get touchpad => 'Touchpad';

  @override
  String get touchpadHint =>
      'Slide to move · tap to click · two fingers to scroll · long press to right-click';

  @override
  String get keyboard => 'Keyboard';

  @override
  String get typeHere => 'Type here to write on the PC';

  @override
  String get presentation => 'Presentation';

  @override
  String get previousSlide => 'Previous';

  @override
  String get nextSlide => 'Next';

  @override
  String get leftClick => 'Click';

  @override
  String get rightClick => 'Right click';

  @override
  String get settingsTitle => 'Settings';

  @override
  String get pairedComputers => 'Paired computers';

  @override
  String get noPaired => 'No paired computer yet.';

  @override
  String get connected => 'Connected';

  @override
  String get notConnectedShort => 'Not connected';

  @override
  String get forget => 'Forget';

  @override
  String forgetConfirm(String name) {
    return 'Forget $name? You will need to pair it again.';
  }

  @override
  String get cancel => 'Cancel';

  @override
  String get permissionsTitle => 'Permissions';

  @override
  String get permissionsIntro =>
      'OsmoLink only asks for what a feature needs. Everything stays between your phone and your computer.';

  @override
  String get permNotifications => 'Notifications';

  @override
  String get permNotificationsDesc =>
      'Show them on the PC, reply, and control music.';

  @override
  String get permSms => 'Text messages';

  @override
  String get permSmsDesc => 'Read and send your texts from the PC.';

  @override
  String get permCalls => 'Calls';

  @override
  String get permCallsDesc =>
      'See who is calling, answer, hang up and call from the PC.';

  @override
  String get permContacts => 'Contacts';

  @override
  String get permContactsDesc => 'Show names instead of numbers.';

  @override
  String get permFiles => 'All files';

  @override
  String get permFilesDesc => 'Browse your phone as a network drive on the PC.';

  @override
  String get permAccessibility => 'Remote control';

  @override
  String get permAccessibilityDesc =>
      'Touch the screen from the PC during screen mirroring.';

  @override
  String get permBattery => 'Stay connected';

  @override
  String get permBatteryDesc =>
      'Keep the system from cutting the link in the background.';

  @override
  String get permBluetooth => 'Bluetooth';

  @override
  String get permBluetoothDesc => 'Connect to the PC without Wi-Fi.';

  @override
  String get permPostNotifications => 'Alerts';

  @override
  String get permPostNotificationsDesc =>
      'File received, screen sharing request, ringing.';

  @override
  String get grant => 'Allow';

  @override
  String get granted => 'Allowed';

  @override
  String get appearance => 'Appearance';

  @override
  String get themeSystem => 'System';

  @override
  String get themeLight => 'Light';

  @override
  String get themeDark => 'Dark';

  @override
  String get about => 'About';

  @override
  String get aboutBody =>
      'Free software (GPL-3.0). No account, no cloud, no ads, no tracking.';

  @override
  String version(String version) {
    return 'Version $version';
  }

  @override
  String get onboardingTitle => 'Welcome to OsmoLink';

  @override
  String get onboardingBody =>
      'Link your phone to your computer, directly, with no account or server. Start by choosing what you want to share.';

  @override
  String get onboardingContinue => 'Continue';

  @override
  String get onboardingLater => 'Later';

  @override
  String sharedFile(String name) {
    return 'Sending $name…';
  }

  @override
  String get sharedUrl => 'Link opened on your PC';

  @override
  String get sharedText => 'Text copied on your PC';

  @override
  String shareFailed(String reason) {
    return 'Could not send: $reason';
  }
}
