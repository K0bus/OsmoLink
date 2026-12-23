// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'app_localizations.dart';

// ignore_for_file: type=lint

/// The translations for French (`fr`).
class AppLocalizationsFr extends AppLocalizations {
  AppLocalizationsFr([String locale = 'fr']) : super(locale);

  @override
  String get appTitle => 'OsmoLink';

  @override
  String get tabHome => 'Accueil';

  @override
  String get tabRemote => 'Contrôle';

  @override
  String get tabSettings => 'Réglages';

  @override
  String get homeGreeting => 'Ton téléphone, relié à ton ordinateur.';

  @override
  String connectedTo(String name) {
    return 'Connecté à $name';
  }

  @override
  String get connectedBody =>
      'Notifications, SMS, appels, musique et fichiers sont disponibles sur ton ordinateur.';

  @override
  String get searchingTitle => 'Recherche de ton ordinateur…';

  @override
  String get searchingBody =>
      'Vérifie qu\'OsmoLink est ouvert sur ton ordinateur et que vous êtes sur le même Wi-Fi.';

  @override
  String get noComputerTitle => 'Aucun ordinateur appairé';

  @override
  String get noComputerBody =>
      'Ouvre OsmoLink sur ton ordinateur, puis appaire-le avec ce téléphone.';

  @override
  String get pairComputer => 'Appairer un ordinateur';

  @override
  String get reconnect => 'Réessayer';

  @override
  String get quickActions => 'Actions rapides';

  @override
  String get sendClipboard => 'Envoyer le presse-papiers';

  @override
  String get sendFiles => 'Envoyer des fichiers';

  @override
  String get clipboardSent => 'Presse-papiers envoyé';

  @override
  String get clipboardEmpty => 'Le presse-papiers est vide';

  @override
  String get shareHint =>
      'Astuce : dans n\'importe quelle appli, touche « Partager » puis OsmoLink pour envoyer un lien, un texte ou un fichier à ton PC.';

  @override
  String get permissionsMissingTitle => 'Quelques autorisations manquent';

  @override
  String get permissionsMissingBody =>
      'Sans elles, certaines fonctions restent éteintes.';

  @override
  String get review => 'Voir';

  @override
  String get transfers => 'Transferts';

  @override
  String get received => 'Reçu';

  @override
  String get sent => 'Envoyé';

  @override
  String get failed => 'Échec';

  @override
  String get thisDevice => 'Cet appareil';

  @override
  String deviceKey(String key) {
    return 'Clé $key';
  }

  @override
  String get pairingTitle => 'Appairer un ordinateur';

  @override
  String get pairingNearby => 'Ordinateurs à proximité';

  @override
  String get pairingSearching => 'Recherche sur ton réseau Wi-Fi…';

  @override
  String get pairingManual => 'Saisir une adresse';

  @override
  String get pairingAddressHint => '192.168.1.20';

  @override
  String get pairingConnect => 'Se connecter';

  @override
  String get pairingQrTitle => 'Avec le QR code';

  @override
  String get pairingQrBody =>
      'Scanne le QR code affiché par ton ordinateur avec l\'appareil photo : il ouvre directement OsmoLink. Tu peux aussi coller le lien ci-dessous.';

  @override
  String get pairingLinkHint => 'osmolink://pair?…';

  @override
  String get pairingCheck => 'Appairer';

  @override
  String pairingCompare(String name) {
    return 'Vérifie que $name affiche le même code, puis confirme sur l\'ordinateur.';
  }

  @override
  String get pairingWaiting => 'Connexion…';

  @override
  String pairingDone(String name) {
    return 'Appairé avec $name';
  }

  @override
  String get pairingDoneBody =>
      'Ton téléphone se reconnectera tout seul dès que les deux appareils seront sur le même réseau.';

  @override
  String pairingFailed(String error) {
    return 'Échec de l\'appairage : $error';
  }

  @override
  String get close => 'Fermer';

  @override
  String get alreadyPaired => 'Déjà appairé';

  @override
  String get remoteTitle => 'Contrôle du PC';

  @override
  String get notConnected => 'Connecte un ordinateur pour l\'utiliser.';

  @override
  String get touchpad => 'Pavé tactile';

  @override
  String get touchpadHint =>
      'Glisse pour déplacer · touche pour cliquer · deux doigts pour défiler · appui long pour le clic droit';

  @override
  String get keyboard => 'Clavier';

  @override
  String get typeHere => 'Tape ici pour écrire sur le PC';

  @override
  String get presentation => 'Présentation';

  @override
  String get previousSlide => 'Précédente';

  @override
  String get nextSlide => 'Suivante';

  @override
  String get leftClick => 'Clic';

  @override
  String get rightClick => 'Clic droit';

  @override
  String get settingsTitle => 'Réglages';

  @override
  String get pairedComputers => 'Ordinateurs appairés';

  @override
  String get noPaired => 'Aucun ordinateur appairé pour l\'instant.';

  @override
  String get connected => 'Connecté';

  @override
  String get notConnectedShort => 'Non connecté';

  @override
  String get forget => 'Oublier';

  @override
  String forgetConfirm(String name) {
    return 'Oublier $name ? Il faudra l\'appairer à nouveau.';
  }

  @override
  String get cancel => 'Annuler';

  @override
  String get permissionsTitle => 'Autorisations';

  @override
  String get permissionsIntro =>
      'OsmoLink ne demande que ce qui sert à une fonction. Tout reste entre ton téléphone et ton ordinateur.';

  @override
  String get permNotifications => 'Notifications';

  @override
  String get permNotificationsDesc =>
      'Les afficher sur le PC, y répondre, et piloter la musique.';

  @override
  String get permSms => 'SMS';

  @override
  String get permSmsDesc => 'Lire et envoyer tes SMS depuis le PC.';

  @override
  String get permCalls => 'Appels';

  @override
  String get permCallsDesc =>
      'Voir qui appelle, décrocher, raccrocher et appeler depuis le PC.';

  @override
  String get permContacts => 'Contacts';

  @override
  String get permContactsDesc => 'Afficher les noms plutôt que les numéros.';

  @override
  String get permFiles => 'Tous les fichiers';

  @override
  String get permFilesDesc =>
      'Parcourir ton téléphone comme un lecteur réseau sur le PC.';

  @override
  String get permAccessibility => 'Contrôle à distance';

  @override
  String get permAccessibilityDesc =>
      'Toucher l\'écran depuis le PC pendant le miroir d\'écran.';

  @override
  String get permBattery => 'Rester connecté';

  @override
  String get permBatteryDesc =>
      'Éviter que le système coupe la liaison en arrière-plan.';

  @override
  String get permBluetooth => 'Bluetooth';

  @override
  String get permBluetoothDesc => 'Se connecter au PC sans Wi-Fi.';

  @override
  String get permPostNotifications => 'Alertes';

  @override
  String get permPostNotificationsDesc =>
      'Fichier reçu, demande de partage d\'écran, sonnerie.';

  @override
  String get grant => 'Autoriser';

  @override
  String get granted => 'Autorisé';

  @override
  String get appearance => 'Apparence';

  @override
  String get themeSystem => 'Système';

  @override
  String get themeLight => 'Clair';

  @override
  String get themeDark => 'Sombre';

  @override
  String get about => 'À propos';

  @override
  String get aboutBody =>
      'Logiciel libre (GPL-3.0). Sans compte, sans cloud, sans pub, sans pistage.';

  @override
  String version(String version) {
    return 'Version $version';
  }

  @override
  String get onboardingTitle => 'Bienvenue dans OsmoLink';

  @override
  String get onboardingBody =>
      'Relie ton téléphone à ton ordinateur, directement, sans compte ni serveur. Commence par choisir ce que tu veux partager.';

  @override
  String get onboardingContinue => 'Continuer';

  @override
  String get onboardingLater => 'Plus tard';

  @override
  String sharedFile(String name) {
    return 'Envoi de $name…';
  }

  @override
  String get sharedUrl => 'Lien ouvert sur ton PC';

  @override
  String get sharedText => 'Texte copié sur ton PC';

  @override
  String shareFailed(String reason) {
    return 'Envoi impossible : $reason';
  }
}
