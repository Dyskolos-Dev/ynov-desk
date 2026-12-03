//! Jeton de l'application mobile Moodle renvoyé par `admin/tool/mobile/launch.php`.
//!
//! Après la connexion SSO, Moodle redirige vers `<urlscheme>://token=<base64>`, où la partie
//! base64 contient `signature:::jeton[:::jeton_privé]` et `signature = md5(wwwroot . passport)`.
//! Le `passport` est une valeur aléatoire choisie par l'application pour chaque tentative :
//! la signature relie donc la réponse à notre demande.

use std::fmt;

use base64::engine::general_purpose::{STANDARD_PAD_INDIFFERENT, URL_SAFE_PAD_INDIFFERENT};
use base64::Engine;
use url::Url;

use super::md5::md5_hex;
use crate::error::{AppError, AppResult};

/// Schéma d'URL demandé à Moodle pour le retour du jeton.
pub const URL_SCHEME: &str = "ynovdesk";
/// Service Web de l'application mobile officielle, activé sur les sites qui autorisent l'app.
pub const MOBILE_SERVICE: &str = "moodle_mobile_app";

/// Jeton décodé. `Debug` masque les secrets.
#[derive(Clone, PartialEq, Eq)]
pub struct LaunchToken {
    /// `md5(wwwroot . passport)` en hexadécimal.
    pub signature: String,
    pub token: String,
    /// Jeton privé (renvoyé seulement juste après une connexion, en HTTPS).
    pub private_token: Option<String>,
}

impl fmt::Debug for LaunchToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LaunchToken")
            .field("signature", &self.signature)
            .field("token", &"***")
            .field("private_token", &self.private_token.as_ref().map(|_| "***"))
            .finish()
    }
}

impl LaunchToken {
    /// `true` si la signature correspond à `md5(site_url . passport)`.
    /// `site_url` est comparé avec et sans `/` final (Moodle n'en met jamais dans `wwwroot`).
    pub fn is_signed_for(&self, site_url: &str, passport: &str) -> bool {
        let trimmed = site_url.trim_end_matches('/');
        [site_url, trimmed].iter().any(|root| {
            self.signature
                .eq_ignore_ascii_case(&signature_for(root, passport))
        })
    }
}

/// Signature attendue pour `site_url` et `passport`.
pub fn signature_for(site_url: &str, passport: &str) -> String {
    md5_hex(format!("{site_url}{passport}").as_bytes())
}

/// Valeur aléatoire propre à une tentative de connexion (128 bits en hexadécimal).
pub fn new_passport() -> String {
    format!("{:032x}", rand::random::<u128>())
}

/// URL de `launch.php` qui lance la connexion SSO puis renvoie le jeton.
pub fn launch_url(base_url: &str, passport: &str) -> AppResult<Url> {
    let mut url = Url::parse(&format!(
        "{}/admin/tool/mobile/launch.php",
        base_url.trim_end_matches('/')
    ))?;
    url.query_pairs_mut()
        .append_pair("service", MOBILE_SERVICE)
        .append_pair("passport", passport)
        .append_pair("urlscheme", URL_SCHEME);
    Ok(url)
}

/// Décision prise pour une navigation de la fenêtre de connexion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Navigation {
    /// Page web ordinaire (Moodle, CAS, Microsoft…) : on laisse passer.
    Allow,
    /// Redirection finale vers `<schéma>://token=…` : la charge utile base64.
    Token(String),
    /// Autre schéma (lancement d'une application externe) : bloqué.
    Block,
}

/// Classe une navigation de la fenêtre de connexion.
///
/// Le jeton est accepté quel que soit le schéma personnalisé : un site peut imposer le sien
/// (réglage `tool_mobile | forcedurlscheme`, `moodlemobile` par défaut) à la place de celui
/// demandé.
pub fn classify_navigation(url: &Url) -> Navigation {
    match url.scheme() {
        "http" | "https" | "about" | "data" | "blob" => Navigation::Allow,
        _ => match token_payload(url.as_str()) {
            Some(payload) => Navigation::Token(payload),
            None => Navigation::Block,
        },
    }
}

/// Extrait la partie base64 de `<schéma>://token=<base64>`.
pub fn token_payload(url: &str) -> Option<String> {
    let (_, rest) = url.split_once("://")?;
    let payload = rest.strip_prefix("token=")?;
    let payload = percent_decode(payload);
    (!payload.is_empty()).then_some(payload)
}

/// Décode la charge utile base64 et la découpe en `signature:::jeton[:::jeton_privé]`.
pub fn parse_launch_payload(payload: &str) -> AppResult<LaunchToken> {
    let invalid = |detail: &str| AppError::Parse(format!("jeton Moodle invalide ({detail})"));

    // Certains navigateurs ajoutent un `/` final à l'URL : on réessaie sans lui.
    let candidates = [payload, payload.trim_end_matches('/')];
    let decoded = candidates
        .iter()
        .find_map(|candidate| {
            STANDARD_PAD_INDIFFERENT
                .decode(candidate)
                .or_else(|_| URL_SAFE_PAD_INDIFFERENT.decode(candidate))
                .ok()
        })
        .ok_or_else(|| invalid("base64 illisible"))?;
    let decoded = String::from_utf8(decoded).map_err(|_| invalid("texte non UTF-8"))?;

    let mut parts = decoded.split(":::");
    let signature = parts.next().unwrap_or_default().trim();
    let token = parts.next().unwrap_or_default().trim();
    let private_token = parts.next().map(str::trim).filter(|part| !part.is_empty());
    if parts.next().is_some() {
        return Err(invalid("trop de parties"));
    }

    if signature.len() != 32 || !signature.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(invalid("signature absente"));
    }
    let is_token =
        |value: &str| !value.is_empty() && value.chars().all(|c| c.is_ascii_alphanumeric());
    if !is_token(token) {
        return Err(invalid("jeton absent"));
    }
    if private_token.is_some_and(|private| !is_token(private)) {
        return Err(invalid("jeton privé mal formé"));
    }

    Ok(LaunchToken {
        signature: signature.to_ascii_lowercase(),
        token: token.to_owned(),
        private_token: private_token.map(str::to_owned),
    })
}

/// Décode les séquences `%XX` (sans traiter `+`, qui fait partie de l'alphabet base64).
fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
            if let Some(byte) = hex.and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
                out.push(byte);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SITE: &str = "https://moodle.learn.ynov.com";
    const PASSPORT: &str = "5f2b8e0c9a7d4e1f";

    fn encode(raw: &str) -> String {
        base64::engine::general_purpose::STANDARD.encode(raw)
    }

    #[test]
    fn launch_url_targets_the_mobile_service_with_our_scheme() {
        let url = launch_url("https://moodle.example.com/", "abc").unwrap();
        assert_eq!(
            url.as_str(),
            "https://moodle.example.com/admin/tool/mobile/launch.php?service=moodle_mobile_app&passport=abc&urlscheme=ynovdesk"
        );
    }

    #[test]
    fn passports_are_random_hex() {
        let a = new_passport();
        let b = new_passport();
        assert_eq!(a.len(), 32);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, b);
    }

    #[test]
    fn parses_token_with_and_without_private_token() {
        let signature = signature_for(SITE, PASSPORT);
        let payload = encode(&format!("{signature}:::0123456789abcdef0123456789abcdef"));
        let token = parse_launch_payload(&payload).unwrap();
        assert_eq!(token.token, "0123456789abcdef0123456789abcdef");
        assert_eq!(token.private_token, None);
        assert!(token.is_signed_for(SITE, PASSPORT));
        assert!(token.is_signed_for(&format!("{SITE}/"), PASSPORT));
        assert!(!token.is_signed_for(SITE, "another-passport"));
        assert!(!token.is_signed_for("https://evil.example.com", PASSPORT));

        let payload = encode(&format!("{signature}:::tok123:::PrivateToken456"));
        let token = parse_launch_payload(&payload).unwrap();
        assert_eq!(token.token, "tok123");
        assert_eq!(token.private_token.as_deref(), Some("PrivateToken456"));
    }

    #[test]
    fn signature_matches_php_md5_of_wwwroot_and_passport() {
        // md5("https://moodle.learn.ynov.com5f2b8e0c9a7d4e1f"), calculé hors de l'application.
        assert_eq!(
            signature_for(SITE, PASSPORT),
            md5_hex(b"https://moodle.learn.ynov.com5f2b8e0c9a7d4e1f")
        );
        assert_eq!(signature_for("", "abc"), "900150983cd24fb0d6963f7d28e17f72");
    }

    #[test]
    fn rejects_malformed_payloads() {
        for payload in [
            "",
            "pas du base64 !",
            &encode("sans-separateur"),
            &encode("abc:::token"),
            &encode("900150983cd24fb0d6963f7d28e17f72:::"),
            &encode("900150983cd24fb0d6963f7d28e17f72:::tok en"),
            &encode("900150983cd24fb0d6963f7d28e17f72:::tok:::priv:::encore"),
        ] {
            let err = parse_launch_payload(payload).unwrap_err();
            assert_eq!(err.kind(), "parse", "accepté à tort : {payload:?}");
        }
    }

    #[test]
    fn debug_output_hides_secrets() {
        let token = LaunchToken {
            signature: "900150983cd24fb0d6963f7d28e17f72".into(),
            token: "supersecret".into(),
            private_token: Some("evenmoresecret".into()),
        };
        let debug = format!("{token:?}");
        assert!(!debug.contains("supersecret"));
        assert!(!debug.contains("evenmoresecret"));
    }

    #[test]
    fn classifies_navigations() {
        let allow = Url::parse("https://login.microsoftonline.com/common/oauth2").unwrap();
        assert_eq!(classify_navigation(&allow), Navigation::Allow);
        let blank = Url::parse("about:blank").unwrap();
        assert_eq!(classify_navigation(&blank), Navigation::Allow);

        // Payload base64 avec `+`, `/` et `=` : la casse et les caractères doivent survivre au
        // passage par `url::Url` (ce que reçoit `on_navigation`).
        let raw = format!(
            "{}:::AbCdEf0123456789:::ZyXw9876",
            signature_for(SITE, PASSPORT)
        );
        let payload = encode(&raw);
        let url = Url::parse(&format!("ynovdesk://token={payload}")).unwrap();
        let Navigation::Token(extracted) = classify_navigation(&url) else {
            panic!("jeton non détecté dans {url}");
        };
        let token = parse_launch_payload(&extracted).unwrap();
        assert_eq!(token.token, "AbCdEf0123456789");
        assert_eq!(token.private_token.as_deref(), Some("ZyXw9876"));

        // Schéma imposé par le site (`forcedurlscheme`).
        let forced = Url::parse(&format!("moodlemobile://token={payload}")).unwrap();
        assert!(matches!(classify_navigation(&forced), Navigation::Token(_)));

        // Autre lien d'application : bloqué, pas de jeton.
        let other = Url::parse("ms-outlook://compose").unwrap();
        assert_eq!(classify_navigation(&other), Navigation::Block);
    }

    #[test]
    fn payload_survives_slashes_trailing_slash_and_percent_encoding() {
        // `/` final ajouté par le navigateur.
        let payload = encode(&format!("{}:::tok", signature_for(SITE, PASSPORT)));
        let url = format!("ynovdesk://token={payload}/");
        let extracted = token_payload(&url).unwrap();
        assert_eq!(parse_launch_payload(&extracted).unwrap().token, "tok");

        let escaped = payload.replace('=', "%3D").replace('+', "%2B");
        let extracted = token_payload(&format!("ynovdesk://token={escaped}")).unwrap();
        assert_eq!(parse_launch_payload(&extracted).unwrap().token, "tok");

        assert_eq!(token_payload("ynovdesk://autre=abc"), None);
        assert_eq!(token_payload("ynovdesk://token="), None);
    }
}
