import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show GlobalMaterialLocalizations;
import 'package:intl/intl.dart' as intl;

import 'app_localizations_en.dart';
import 'app_localizations_fr.dart';

// ignore_for_file: type=lint

/// Callers can lookup localized strings with an instance of AppLocalizations
/// returned by `AppLocalizations.of(context)`.
///
/// Applications need to include `AppLocalizations.delegate()` in their app's
/// `localizationDelegates` list, and the locales they support in the app's
/// `supportedLocales` list. For example:
///
/// ```dart
/// import 'l10n/app_localizations.dart';
///
/// return MaterialApp(
///   localizationsDelegates: AppLocalizations.localizationsDelegates,
///   supportedLocales: AppLocalizations.supportedLocales,
///   home: MyApplicationHome(),
/// );
/// ```
///
/// ## Update pubspec.yaml
///
/// Please make sure to update your pubspec.yaml to include the following
/// packages:
///
/// ```yaml
/// dependencies:
///   # Internationalization support.
///   flutter_localizations:
///     sdk: flutter
///   intl: any # Use the pinned version from flutter_localizations
///
///   # Rest of dependencies
/// ```
///
/// ## iOS Applications
///
/// iOS applications define key application metadata, including supported
/// locales, in an Info.plist file that is built into the application bundle.
/// To configure the locales supported by your app, you’ll need to edit this
/// file.
///
/// First, open your project’s ios/Runner.xcworkspace Xcode workspace file.
/// Then, in the Project Navigator, open the Info.plist file under the Runner
/// project’s Runner folder.
///
/// Next, select the Information Property List item, select Add Item from the
/// Editor menu, then select Localizations from the pop-up menu.
///
/// Select and expand the newly-created Localizations item then, for each
/// locale your application supports, add a new item and select the locale
/// you wish to add from the pop-up menu in the Value field. This list should
/// be consistent with the languages listed in the AppLocalizations.supportedLocales
/// property.
abstract class AppLocalizations {
  AppLocalizations(String locale)
    : localeName = intl.Intl.canonicalizedLocale(locale.toString());

  final String localeName;

  static AppLocalizations of(BuildContext context) {
    return Localizations.of<AppLocalizations>(context, AppLocalizations)!;
  }

  static const LocalizationsDelegate<AppLocalizations> delegate =
      _AppLocalizationsDelegate();

  /// A list of this localizations delegate along with the default localizations
  /// delegates.
  ///
  /// Returns a list of localizations delegates containing this delegate along with
  /// GlobalMaterialLocalizations.delegates.
  ///
  /// Additional delegates can be added by appending to this list in
  /// MaterialApp. This list does not have to be used at all if a custom list
  /// of delegates is preferred or required.
  static const List<LocalizationsDelegate<dynamic>> localizationsDelegates =
      <LocalizationsDelegate<dynamic>>[
        delegate,
        ...GlobalMaterialLocalizations.delegates,
      ];

  /// A list of this localizations delegate's supported locales.
  static const List<Locale> supportedLocales = <Locale>[
    Locale('en'),
    Locale('fr'),
  ];

  /// No description provided for @appTitle.
  ///
  /// In fr, this message translates to:
  /// **'OsmoLink'**
  String get appTitle;

  /// No description provided for @tabHome.
  ///
  /// In fr, this message translates to:
  /// **'Accueil'**
  String get tabHome;

  /// No description provided for @tabRemote.
  ///
  /// In fr, this message translates to:
  /// **'Contrôle'**
  String get tabRemote;

  /// No description provided for @tabSettings.
  ///
  /// In fr, this message translates to:
  /// **'Réglages'**
  String get tabSettings;

  /// No description provided for @homeGreeting.
  ///
  /// In fr, this message translates to:
  /// **'Ton téléphone, relié à ton ordinateur.'**
  String get homeGreeting;

  /// No description provided for @connectedTo.
  ///
  /// In fr, this message translates to:
  /// **'Connecté à {name}'**
  String connectedTo(String name);

  /// No description provided for @connectedBody.
  ///
  /// In fr, this message translates to:
  /// **'Notifications, SMS, appels, musique et fichiers sont disponibles sur ton ordinateur.'**
  String get connectedBody;

  /// No description provided for @searchingTitle.
  ///
  /// In fr, this message translates to:
  /// **'Recherche de ton ordinateur…'**
  String get searchingTitle;

  /// No description provided for @searchingBody.
  ///
  /// In fr, this message translates to:
  /// **'Vérifie qu\'OsmoLink est ouvert sur ton ordinateur et que vous êtes sur le même Wi-Fi.'**
  String get searchingBody;

  /// No description provided for @noComputerTitle.
  ///
  /// In fr, this message translates to:
  /// **'Aucun ordinateur appairé'**
  String get noComputerTitle;

  /// No description provided for @noComputerBody.
  ///
  /// In fr, this message translates to:
  /// **'Ouvre OsmoLink sur ton ordinateur, puis appaire-le avec ce téléphone.'**
  String get noComputerBody;

  /// No description provided for @pairComputer.
  ///
  /// In fr, this message translates to:
  /// **'Appairer un ordinateur'**
  String get pairComputer;

  /// No description provided for @reconnect.
  ///
  /// In fr, this message translates to:
  /// **'Réessayer'**
  String get reconnect;

  /// No description provided for @quickActions.
  ///
  /// In fr, this message translates to:
  /// **'Actions rapides'**
  String get quickActions;

  /// No description provided for @sendClipboard.
  ///
  /// In fr, this message translates to:
  /// **'Envoyer le presse-papiers'**
  String get sendClipboard;

  /// No description provided for @sendFiles.
  ///
  /// In fr, this message translates to:
  /// **'Envoyer des fichiers'**
  String get sendFiles;

  /// No description provided for @clipboardSent.
  ///
  /// In fr, this message translates to:
  /// **'Presse-papiers envoyé'**
  String get clipboardSent;

  /// No description provided for @clipboardEmpty.
  ///
  /// In fr, this message translates to:
  /// **'Le presse-papiers est vide'**
  String get clipboardEmpty;

  /// No description provided for @shareHint.
  ///
  /// In fr, this message translates to:
  /// **'Astuce : dans n\'importe quelle appli, touche « Partager » puis OsmoLink pour envoyer un lien, un texte ou un fichier à ton PC.'**
  String get shareHint;

  /// No description provided for @permissionsMissingTitle.
  ///
  /// In fr, this message translates to:
  /// **'Quelques autorisations manquent'**
  String get permissionsMissingTitle;

  /// No description provided for @permissionsMissingBody.
  ///
  /// In fr, this message translates to:
  /// **'Sans elles, certaines fonctions restent éteintes.'**
  String get permissionsMissingBody;

  /// No description provided for @review.
  ///
  /// In fr, this message translates to:
  /// **'Voir'**
  String get review;

  /// No description provided for @transfers.
  ///
  /// In fr, this message translates to:
  /// **'Transferts'**
  String get transfers;

  /// No description provided for @received.
  ///
  /// In fr, this message translates to:
  /// **'Reçu'**
  String get received;

  /// No description provided for @sent.
  ///
  /// In fr, this message translates to:
  /// **'Envoyé'**
  String get sent;

  /// No description provided for @failed.
  ///
  /// In fr, this message translates to:
  /// **'Échec'**
  String get failed;

  /// No description provided for @thisDevice.
  ///
  /// In fr, this message translates to:
  /// **'Cet appareil'**
  String get thisDevice;

  /// No description provided for @deviceKey.
  ///
  /// In fr, this message translates to:
  /// **'Clé {key}'**
  String deviceKey(String key);

  /// No description provided for @pairingTitle.
  ///
  /// In fr, this message translates to:
  /// **'Appairer un ordinateur'**
  String get pairingTitle;

  /// No description provided for @pairingNearby.
  ///
  /// In fr, this message translates to:
  /// **'Ordinateurs à proximité'**
  String get pairingNearby;

  /// No description provided for @pairingSearching.
  ///
  /// In fr, this message translates to:
  /// **'Recherche sur ton réseau Wi-Fi…'**
  String get pairingSearching;

  /// No description provided for @pairingManual.
  ///
  /// In fr, this message translates to:
  /// **'Saisir une adresse'**
  String get pairingManual;

  /// No description provided for @pairingAddressHint.
  ///
  /// In fr, this message translates to:
  /// **'192.168.1.20'**
  String get pairingAddressHint;

  /// No description provided for @pairingConnect.
  ///
  /// In fr, this message translates to:
  /// **'Se connecter'**
  String get pairingConnect;

  /// No description provided for @pairingQrTitle.
  ///
  /// In fr, this message translates to:
  /// **'Avec le QR code'**
  String get pairingQrTitle;

  /// No description provided for @pairingQrBody.
  ///
  /// In fr, this message translates to:
  /// **'Scanne le QR code affiché par ton ordinateur avec l\'appareil photo : il ouvre directement OsmoLink. Tu peux aussi coller le lien ci-dessous.'**
  String get pairingQrBody;

  /// No description provided for @pairingLinkHint.
  ///
  /// In fr, this message translates to:
  /// **'osmolink://pair?…'**
  String get pairingLinkHint;

  /// No description provided for @pairingCheck.
  ///
  /// In fr, this message translates to:
  /// **'Appairer'**
  String get pairingCheck;

  /// No description provided for @pairingCompare.
  ///
  /// In fr, this message translates to:
  /// **'Vérifie que {name} affiche le même code, puis confirme sur l\'ordinateur.'**
  String pairingCompare(String name);

  /// No description provided for @pairingWaiting.
  ///
  /// In fr, this message translates to:
  /// **'Connexion…'**
  String get pairingWaiting;

  /// No description provided for @pairingDone.
  ///
  /// In fr, this message translates to:
  /// **'Appairé avec {name}'**
  String pairingDone(String name);

  /// No description provided for @pairingDoneBody.
  ///
  /// In fr, this message translates to:
  /// **'Ton téléphone se reconnectera tout seul dès que les deux appareils seront sur le même réseau.'**
  String get pairingDoneBody;

  /// No description provided for @pairingFailed.
  ///
  /// In fr, this message translates to:
  /// **'Échec de l\'appairage : {error}'**
  String pairingFailed(String error);

  /// No description provided for @close.
  ///
  /// In fr, this message translates to:
  /// **'Fermer'**
  String get close;

  /// No description provided for @alreadyPaired.
  ///
  /// In fr, this message translates to:
  /// **'Déjà appairé'**
  String get alreadyPaired;

  /// No description provided for @remoteTitle.
  ///
  /// In fr, this message translates to:
  /// **'Contrôle du PC'**
  String get remoteTitle;

  /// No description provided for @notConnected.
  ///
  /// In fr, this message translates to:
  /// **'Connecte un ordinateur pour l\'utiliser.'**
  String get notConnected;

  /// No description provided for @touchpad.
  ///
  /// In fr, this message translates to:
  /// **'Pavé tactile'**
  String get touchpad;

  /// No description provided for @touchpadHint.
  ///
  /// In fr, this message translates to:
  /// **'Glisse pour déplacer · touche pour cliquer · deux doigts pour défiler · appui long pour le clic droit'**
  String get touchpadHint;

  /// No description provided for @keyboard.
  ///
  /// In fr, this message translates to:
  /// **'Clavier'**
  String get keyboard;

  /// No description provided for @typeHere.
  ///
  /// In fr, this message translates to:
  /// **'Tape ici pour écrire sur le PC'**
  String get typeHere;

  /// No description provided for @presentation.
  ///
  /// In fr, this message translates to:
  /// **'Présentation'**
  String get presentation;

  /// No description provided for @previousSlide.
  ///
  /// In fr, this message translates to:
  /// **'Précédente'**
  String get previousSlide;

  /// No description provided for @nextSlide.
  ///
  /// In fr, this message translates to:
  /// **'Suivante'**
  String get nextSlide;

  /// No description provided for @leftClick.
  ///
  /// In fr, this message translates to:
  /// **'Clic'**
  String get leftClick;

  /// No description provided for @rightClick.
  ///
  /// In fr, this message translates to:
  /// **'Clic droit'**
  String get rightClick;

  /// No description provided for @settingsTitle.
  ///
  /// In fr, this message translates to:
  /// **'Réglages'**
  String get settingsTitle;

  /// No description provided for @pairedComputers.
  ///
  /// In fr, this message translates to:
  /// **'Ordinateurs appairés'**
  String get pairedComputers;

  /// No description provided for @noPaired.
  ///
  /// In fr, this message translates to:
  /// **'Aucun ordinateur appairé pour l\'instant.'**
  String get noPaired;

  /// No description provided for @connected.
  ///
  /// In fr, this message translates to:
  /// **'Connecté'**
  String get connected;

  /// No description provided for @notConnectedShort.
  ///
  /// In fr, this message translates to:
  /// **'Non connecté'**
  String get notConnectedShort;

  /// No description provided for @forget.
  ///
  /// In fr, this message translates to:
  /// **'Oublier'**
  String get forget;

  /// No description provided for @forgetConfirm.
  ///
  /// In fr, this message translates to:
  /// **'Oublier {name} ? Il faudra l\'appairer à nouveau.'**
  String forgetConfirm(String name);

  /// No description provided for @cancel.
  ///
  /// In fr, this message translates to:
  /// **'Annuler'**
  String get cancel;

  /// No description provided for @permissionsTitle.
  ///
  /// In fr, this message translates to:
  /// **'Autorisations'**
  String get permissionsTitle;

  /// No description provided for @permissionsIntro.
  ///
  /// In fr, this message translates to:
  /// **'OsmoLink ne demande que ce qui sert à une fonction. Tout reste entre ton téléphone et ton ordinateur.'**
  String get permissionsIntro;

  /// No description provided for @permNotifications.
  ///
  /// In fr, this message translates to:
  /// **'Notifications'**
  String get permNotifications;

  /// No description provided for @permNotificationsDesc.
  ///
  /// In fr, this message translates to:
  /// **'Les afficher sur le PC, y répondre, et piloter la musique.'**
  String get permNotificationsDesc;

  /// No description provided for @permSms.
  ///
  /// In fr, this message translates to:
  /// **'SMS'**
  String get permSms;

  /// No description provided for @permSmsDesc.
  ///
  /// In fr, this message translates to:
  /// **'Lire et envoyer tes SMS depuis le PC.'**
  String get permSmsDesc;

  /// No description provided for @permCalls.
  ///
  /// In fr, this message translates to:
  /// **'Appels'**
  String get permCalls;

  /// No description provided for @permCallsDesc.
  ///
  /// In fr, this message translates to:
  /// **'Voir qui appelle, décrocher, raccrocher et appeler depuis le PC.'**
  String get permCallsDesc;

  /// No description provided for @permContacts.
  ///
  /// In fr, this message translates to:
  /// **'Contacts'**
  String get permContacts;

  /// No description provided for @permContactsDesc.
  ///
  /// In fr, this message translates to:
  /// **'Afficher les noms plutôt que les numéros.'**
  String get permContactsDesc;

  /// No description provided for @permFiles.
  ///
  /// In fr, this message translates to:
  /// **'Tous les fichiers'**
  String get permFiles;

  /// No description provided for @permFilesDesc.
  ///
  /// In fr, this message translates to:
  /// **'Parcourir ton téléphone comme un lecteur réseau sur le PC.'**
  String get permFilesDesc;

  /// No description provided for @permAccessibility.
  ///
  /// In fr, this message translates to:
  /// **'Contrôle à distance'**
  String get permAccessibility;

  /// No description provided for @permAccessibilityDesc.
  ///
  /// In fr, this message translates to:
  /// **'Toucher l\'écran depuis le PC pendant le miroir d\'écran.'**
  String get permAccessibilityDesc;

  /// No description provided for @permBattery.
  ///
  /// In fr, this message translates to:
  /// **'Rester connecté'**
  String get permBattery;

  /// No description provided for @permBatteryDesc.
  ///
  /// In fr, this message translates to:
  /// **'Éviter que le système coupe la liaison en arrière-plan.'**
  String get permBatteryDesc;

  /// No description provided for @permBluetooth.
  ///
  /// In fr, this message translates to:
  /// **'Bluetooth'**
  String get permBluetooth;

  /// No description provided for @permBluetoothDesc.
  ///
  /// In fr, this message translates to:
  /// **'Se connecter au PC sans Wi-Fi.'**
  String get permBluetoothDesc;

  /// No description provided for @permPostNotifications.
  ///
  /// In fr, this message translates to:
  /// **'Alertes'**
  String get permPostNotifications;

  /// No description provided for @permPostNotificationsDesc.
  ///
  /// In fr, this message translates to:
  /// **'Fichier reçu, demande de partage d\'écran, sonnerie.'**
  String get permPostNotificationsDesc;

  /// No description provided for @grant.
  ///
  /// In fr, this message translates to:
  /// **'Autoriser'**
  String get grant;

  /// No description provided for @granted.
  ///
  /// In fr, this message translates to:
  /// **'Autorisé'**
  String get granted;

  /// No description provided for @appearance.
  ///
  /// In fr, this message translates to:
  /// **'Apparence'**
  String get appearance;

  /// No description provided for @themeSystem.
  ///
  /// In fr, this message translates to:
  /// **'Système'**
  String get themeSystem;

  /// No description provided for @themeLight.
  ///
  /// In fr, this message translates to:
  /// **'Clair'**
  String get themeLight;

  /// No description provided for @themeDark.
  ///
  /// In fr, this message translates to:
  /// **'Sombre'**
  String get themeDark;

  /// No description provided for @about.
  ///
  /// In fr, this message translates to:
  /// **'À propos'**
  String get about;

  /// No description provided for @aboutBody.
  ///
  /// In fr, this message translates to:
  /// **'Logiciel libre (GPL-3.0). Sans compte, sans cloud, sans pub, sans pistage.'**
  String get aboutBody;

  /// No description provided for @version.
  ///
  /// In fr, this message translates to:
  /// **'Version {version}'**
  String version(String version);

  /// No description provided for @onboardingTitle.
  ///
  /// In fr, this message translates to:
  /// **'Bienvenue dans OsmoLink'**
  String get onboardingTitle;

  /// No description provided for @onboardingBody.
  ///
  /// In fr, this message translates to:
  /// **'Relie ton téléphone à ton ordinateur, directement, sans compte ni serveur. Commence par choisir ce que tu veux partager.'**
  String get onboardingBody;

  /// No description provided for @onboardingContinue.
  ///
  /// In fr, this message translates to:
  /// **'Continuer'**
  String get onboardingContinue;

  /// No description provided for @onboardingLater.
  ///
  /// In fr, this message translates to:
  /// **'Plus tard'**
  String get onboardingLater;

  /// No description provided for @sharedFile.
  ///
  /// In fr, this message translates to:
  /// **'Envoi de {name}…'**
  String sharedFile(String name);

  /// No description provided for @sharedUrl.
  ///
  /// In fr, this message translates to:
  /// **'Lien ouvert sur ton PC'**
  String get sharedUrl;

  /// No description provided for @sharedText.
  ///
  /// In fr, this message translates to:
  /// **'Texte copié sur ton PC'**
  String get sharedText;

  /// No description provided for @shareFailed.
  ///
  /// In fr, this message translates to:
  /// **'Envoi impossible : {reason}'**
  String shareFailed(String reason);
}

class _AppLocalizationsDelegate
    extends LocalizationsDelegate<AppLocalizations> {
  const _AppLocalizationsDelegate();

  @override
  Future<AppLocalizations> load(Locale locale) {
    return SynchronousFuture<AppLocalizations>(lookupAppLocalizations(locale));
  }

  @override
  bool isSupported(Locale locale) =>
      <String>['en', 'fr'].contains(locale.languageCode);

  @override
  bool shouldReload(_AppLocalizationsDelegate old) => false;
}

AppLocalizations lookupAppLocalizations(Locale locale) {
  // Lookup logic when only language code is specified.
  switch (locale.languageCode) {
    case 'en':
      return AppLocalizationsEn();
    case 'fr':
      return AppLocalizationsFr();
  }

  throw FlutterError(
    'AppLocalizations.delegate failed to load unsupported locale "$locale". This is likely '
    'an issue with the localizations generation tool. Please file an issue '
    'on GitHub with a reproducible sample app and the gen-l10n configuration '
    'that was used.',
  );
}
