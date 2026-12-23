//! Traductions des textes produits côté Rust (notifications système, messages
//! éphémères). Les textes de l'interface passent par `@tr` dans Slint.

use std::sync::atomic::{AtomicBool, Ordering};

static FRENCH: AtomicBool = AtomicBool::new(true);

/// Français par défaut, anglais si la langue du système est l'anglais.
pub fn init() -> &'static str {
    let lang = std::env::var("LC_ALL")
        .or_else(|_| std::env::var("LC_MESSAGES"))
        .or_else(|_| std::env::var("LANG"))
        .unwrap_or_default();
    let fr = !lang.starts_with("en");
    FRENCH.store(fr, Ordering::Relaxed);
    if fr { "fr" } else { "en" }
}

pub fn tr(en: &str) -> String {
    if !FRENCH.load(Ordering::Relaxed) {
        return en.to_owned();
    }
    let fr = match en {
        "Yesterday" => "Hier",
        "Today" => "Aujourd'hui",
        "Monday" => "Lundi",
        "Tuesday" => "Mardi",
        "Wednesday" => "Mercredi",
        "Thursday" => "Jeudi",
        "Friday" => "Vendredi",
        "Saturday" => "Samedi",
        "Sunday" => "Dimanche",
        "Incoming call" => "Appel entrant",
        "Missed call" => "Appel manqué",
        "Answer" => "Décrocher",
        "Decline" => "Refuser",
        "File received" => "Fichier reçu",
        "OsmoLink notifications" => "Notifications d'OsmoLink",
        "Phone notifications, calls and received files appear here." => {
            "Les notifications du téléphone, les appels et les fichiers reçus s'affichent ici."
        }
        "Open" => "Ouvrir",
        "Phone battery low" => "Batterie du téléphone faible",
        "Paired with {}" => "Appairé avec {}",
        "Starting the phone camera…" => "Démarrage de la caméra du téléphone…",
        "Could not start the webcam: {}" => "Impossible de démarrer la webcam : {}",
        "Webcam stopped: {}" => "Webcam arrêtée : {}",
        "Use your phone's camera in video calls on this PC." => {
            "Utilise la caméra de ton téléphone dans les visios sur ce PC."
        }
        "Use your phone's camera in video calls on this PC. The first time, your administrator password is asked to add a virtual camera." => {
            "Utilise la caméra de ton téléphone dans les visios sur ce PC. La première fois, ton mot de passe administrateur est demandé pour ajouter une caméra virtuelle."
        }
        "Install the v4l2loopback package of your distribution to use your phone as a webcam." => {
            "Installe le paquet v4l2loopback de ta distribution pour utiliser ton téléphone comme webcam."
        }
        "Video apps can now pick “OsmoLink” ({}) as their camera." => {
            "Les applis de visio peuvent maintenant choisir « OsmoLink » ({}) comme caméra."
        }
        "To reply, open this conversation once on your phone: Messages only lets OsmoLink answer a chat it has notified." => {
            "Pour répondre, ouvre une fois cette conversation sur ton téléphone : Messages ne laisse OsmoLink répondre qu'aux discussions qu'il a notifiées."
        }
        "Your reply will go as an SMS. To answer in chat (RCS), open this conversation once on your phone." => {
            "Ta réponse partira en SMS. Pour répondre en chat (RCS), ouvre une fois cette conversation sur ton téléphone."
        }
        "Could not change the startup setting: {}" => {
            "Impossible de modifier le lancement au démarrage : {}"
        }
        "Minimize" => "Réduire",
        "Maximize" => "Agrandir",
        "Restore" => "Restaurer",
        "Close" => "Fermer",
        "Phone paired over Bluetooth" => "Téléphone associé en Bluetooth",
        "Bluetooth pairing failed: {}" => "Association Bluetooth impossible : {}",
        "Confirm the code {} on your phone" => "Confirme le code {} sur ton téléphone",
        "Accept the pairing request on your phone" => {
            "Accepte la demande d'association sur ton téléphone"
        }
        "No contact with this name" => "Aucun contact à ce nom",
        "Add a recipient first" => "Ajoute d'abord un destinataire",
        "Moved to Filtered" => "Rangé dans Filtrés",
        "Moved back to Conversations" => "Remis dans les conversations",
        "OsmoLink is now allowed by the firewall" => "Le pare-feu autorise maintenant OsmoLink",
        "Firewall not changed: {}" => "Pare-feu inchangé : {}",
        "Pairing failed: {}" => "Échec de l'appairage : {}",
        "Device forgotten" => "Appareil oublié",
        "Clipboard sent" => "Presse-papiers envoyé",
        "Clipboard is empty" => "Le presse-papiers est vide",
        "Your phone is ringing" => "Ton téléphone sonne",
        "Sending {}…" => "Envoi de {}…",
        "Mounted at {}" => "Monté dans {}",
        "Could not mount the drive: {}" => "Impossible de monter le lecteur : {}",
        "Drive unmounted" => "Lecteur démonté",
        "Phone not connected" => "Téléphone non connecté",
        "Your phone shared a link" => "Ton téléphone a partagé un lien",
        "Choose files to send" => "Choisis les fichiers à envoyer",
        "Received files folder" => "Dossier des fichiers reçus",
        "Unknown number" => "Numéro inconnu",
        "Bluetooth is not available on this PC." => "Le Bluetooth n'est pas disponible sur ce PC.",
        "Pair your phone with this PC over Bluetooth first: OsmoLink can do it for you." => {
            "Associe d'abord ton téléphone à ce PC en Bluetooth : OsmoLink peut le faire pour toi."
        }
        "Your phone's calls can be heard and answered with this PC's microphone and speakers." => {
            "Les appels de ton téléphone passent par le micro et les haut-parleurs de ce PC."
        }
        "This PC is your phone's hands-free kit." => {
            "Ce PC est le kit mains-libres de ton téléphone."
        }
        "Could not connect: {}" => "Connexion impossible : {}",
        "Only available on Linux for now." => "Disponible uniquement sous Linux pour l'instant.",
        "Screen sharing refused on the phone" => "Partage d'écran refusé sur le téléphone",
        "Message not sent" => "Message non envoyé",
        _ => en,
    };
    fr.to_owned()
}

/// `tr` avec remplacement du premier `{}`.
pub fn trf(en: &str, arg: impl std::fmt::Display) -> String {
    tr(en).replacen("{}", &arg.to_string(), 1)
}
