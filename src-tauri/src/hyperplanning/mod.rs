//! Notes Hyperplanning : lues dans la page Hyperplanning de l'étudiant pour être affichées dans
//! la page Notes, sur l'accueil (« Dernières notes ») et signalées par une notification Windows.
//!
//! ## Pourquoi lire la page plutôt que parler à Hyperplanning
//!
//! Hyperplanning (Index Éducation, comme Pronote) est une application JavaScript qui échange
//! avec son serveur des messages JSON chiffrés (AES, clé négociée en RSA, session liée à la
//! page) : voir pronotepy ou pawnote pour Pronote. Deux façons de lire les notes :
//! 1. reproduire ce protocole en Rust avec les cookies de la webview : il faudrait ouvrir une
//!    seconde session (connexion CAS en plus), réimplémenter le chiffrement, et chaque mise à
//!    jour du protocole par Index Éducation casserait la lecture ;
//! 2. **laisser la page faire son travail** et observer les données qu'elle a déjà déchiffrées.
//!
//! C'est la seconde qui est retenue : la page Hyperplanning déjà intégrée (`portal-hyperplanning`,
//! même dossier WebView2, donc même session) se connecte comme d'habitude, y compris par le CAS
//! YNOV rempli avec le compte enregistré (`crate::portal::sso`) : aucune connexion de plus, aucun
//! mot de passe manipulé ici. Un script d'initialisation ([`capture::CAPTURE_SCRIPT`]) observe
//! les messages que l'application décode (`JSON.parse`…) et garde ceux qui portent des notes ;
//! c'est indépendant de la mise en page, et seul le format des données compte. Rien n'est envoyé
//! au serveur par Ynov Desktop : au plus, la rubrique « Résultats » (celle où l'étudiant voit ses
//! notes) est ouverte comme d'un clic ([`capture::OPEN_NOTES_SCRIPT`]), ce qui ne modifie rien.
//!
//! ## Déroulement d'une lecture ([`service`])
//!
//! 1. La webview Hyperplanning est rechargée masquée, ou créée masquée hors de la fenêtre
//!    ([`crate::portal::load_hidden`]). Si l'interface l'affiche, elle n'est pas touchée : on
//!    prend ce qu'elle a déjà reçu.
//! 2. Toutes les 1,5 s, [`capture::PROBE_SCRIPT`] renvoie l'hôte de la page et les messages
//!    copiés ; [`reading::Reading`] décide : attendre (connexion automatique en cours), ouvrir
//!    « Résultats › Dernières notes », ou conclure : pas connecté, page sans notes reconnues,
//!    Hyperplanning injoignable (au plus une minute). Le relevé gardé est celui reçu par
//!    « Dernières notes » (période par défaut, « Annuel » sur l'Hyperplanning YNOV : toute
//!    l'année) ; celui de la page d'arrivée ne sert que si la rubrique n'en envoie pas (déjà
//!    affichée). Des notes illisibles sont décrites au journal (niveau debug) par leur forme,
//!    sans aucune valeur ([`parse::describe_grades`]).
//! 3. Le relevé lu ([`parse`], pur et testé sur des fixtures anonymes) est gardé en base (table
//!    `cache`, clé [`CACHE_KEY`]) : la page Notes et l'accueil l'affichent hors ligne.
//!
//! Lectures : à l'ouverture de la page Notes (et de l'accueil si le relevé date), et en arrière-
//! plan toutes les `syncIntervalMinutes` (30 minutes par défaut) quand les notifications des
//! nouvelles notes sont activées. Quand l'étudiant consulte la page Hyperplanning dans
//! l'application, ce qu'elle reçoit met aussi le relevé à jour (toutes les 10 s).
//!
//! ## Notifications ([`notify`])
//!
//! « Nouvelle note en <matière> : <note> », sous l'interrupteur « Nouvelles notes » de
//! **Paramètres → Notifications**, premier passage silencieux, regroupées au-delà de trois.
//!
//! Coût : la page Hyperplanning masquée reste chargée après la première lecture (comme tous les
//! sites intégrés, voir `crate::portal`), soit un processus de rendu WebView2 de plus (de l'ordre
//! de 100 à 200 Mo) pour qui ne l'avait pas encore ouverte.

pub mod capture;
pub mod commands;
pub mod notify;
pub mod parse;
pub mod reading;
pub mod service;

use tauri::{AppHandle, Manager};

use crate::error::AppResult;

pub use service::HyperplanningState;

/// Événement émis après chaque lecture (charge utile : `HyperplanningGrades`).
pub const GRADES_EVENT: &str = "hyperplanning-grades";
/// Clé du dernier relevé dans la table `cache` (sans expiration).
pub const CACHE_KEY: &str = "hyperplanning:report";
/// Clé de l'état du suivi des notes dans la table `kv`.
pub const POLL_STATE_KV_KEY: &str = "hyperplanning.poll";

/// Initialisation au démarrage, appelée par `lib.rs` après `portal::init`.
pub fn init(app: &AppHandle) -> AppResult<()> {
    app.manage(HyperplanningState::default());
    service::start(app);
    Ok(())
}
