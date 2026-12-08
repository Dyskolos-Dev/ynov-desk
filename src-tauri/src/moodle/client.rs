//! Client REST typé des services Web Moodle.
//!
//! - Appels authentifiés : `POST {base}/webservice/rest/server.php?moodlewsrestformat=json`
//!   avec `wstoken`, `wsfunction` et les paramètres en `application/x-www-form-urlencoded`
//!   (tableaux à la PHP : `courseids[0]=1`).
//! - Appel anonyme `tool_mobile_get_public_config` par `lib/ajax/service-nologin.php`, utilisé
//!   avant la connexion pour vérifier que le site accepte l'application mobile.
//!
//! Moodle répond HTTP 200 même en cas d'erreur, avec un objet
//! `{"exception": …, "errorcode": …, "message": …}` : voir [`MoodleException`].

use std::fmt;

use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::Value;

use crate::error::{AppError, AppResult};

/// Message de l'erreur `notAuthenticated` renvoyée quand Moodle refuse le jeton.
pub const SESSION_EXPIRED: &str = "votre session Moodle a expiré, reconnectez-vous.";

/// Client lié à un site et à un jeton. `Debug` masque le jeton.
#[derive(Clone)]
pub struct MoodleClient {
    http: reqwest::Client,
    base_url: String,
    token: String,
}

impl fmt::Debug for MoodleClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MoodleClient")
            .field("base_url", &self.base_url)
            .field("token", &"***")
            .finish_non_exhaustive()
    }
}

impl MoodleClient {
    pub fn new(http: reqwest::Client, base_url: &str, token: &str) -> Self {
        Self {
            http,
            base_url: base_url.trim_end_matches('/').to_owned(),
            token: token.to_owned(),
        }
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    pub fn http(&self) -> &reqwest::Client {
        &self.http
    }

    /// Appelle la fonction `function` du service Web et désérialise sa réponse.
    pub async fn call<T: DeserializeOwned>(
        &self,
        function: &str,
        params: &[(String, String)],
    ) -> AppResult<T> {
        let url = format!("{}/webservice/rest/server.php", self.base_url);
        let mut form: Vec<(&str, &str)> = Vec::with_capacity(params.len() + 4);
        form.push(("wstoken", &self.token));
        form.push(("wsfunction", function));
        // Applique les filtres (textes multilingues…) et réécrit les liens de fichiers vers
        // `webservice/pluginfile.php`, comme l'application mobile officielle.
        form.push(("moodlewssettingfilter", "true"));
        form.push(("moodlewssettingfileurl", "true"));
        form.extend(
            params
                .iter()
                .map(|(key, value)| (key.as_str(), value.as_str())),
        );

        let response = self
            .http
            .post(url)
            .query(&[("moodlewsrestformat", "json"), ("wsfunction", function)])
            .form(&form)
            .send()
            .await
            .map_err(network_error)?;
        let status = response.status().as_u16();
        let body = response.text().await.map_err(network_error)?;
        parse_ws_response(function, status, &body)
    }
}

/// Convertit une erreur reqwest en erreur réseau, **sans l'URL** (qui peut contenir le jeton
/// pour les téléchargements de fichiers).
pub fn network_error(err: reqwest::Error) -> AppError {
    let timeout = err.is_timeout();
    let err = err.without_url();
    let mut message = err.to_string();
    let mut source = std::error::Error::source(&err);
    while let Some(cause) = source {
        message.push_str(" : ");
        message.push_str(&cause.to_string());
        source = cause.source();
    }
    if timeout {
        AppError::Network(format!("Moodle ne répond pas (délai dépassé) : {message}"))
    } else {
        AppError::Network(message)
    }
}

/// Erreur renvoyée par Moodle dans le corps de la réponse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoodleException {
    pub exception: Option<String>,
    pub errorcode: String,
    pub message: String,
}

impl MoodleException {
    /// Reconnaît une erreur Moodle : `{"exception", "errorcode", "message"}` (services Web) ou
    /// `{"error", "errorcode"}` (`pluginfile.php`, `login/token.php`).
    pub fn from_value(value: &Value) -> Option<Self> {
        let object = value.as_object()?;
        let text = |key: &str| object.get(key).and_then(Value::as_str).map(str::to_owned);
        let exception = text("exception");
        let errorcode = text("errorcode");
        let message = text("message").or_else(|| text("error"));
        if exception.is_none() && (errorcode.is_none() || message.is_none()) {
            return None;
        }
        Some(Self {
            exception,
            errorcode: errorcode.unwrap_or_default(),
            message: message.unwrap_or_default(),
        })
    }

    /// `true` si l'erreur signale un jeton inconnu, expiré ou révoqué.
    pub fn is_invalid_token(&self) -> bool {
        match self.errorcode.as_str() {
            "invalidtoken" => true,
            // `webservice_access_exception` : « Invalid token - token expired… ».
            "accessexception" => self.message.to_ascii_lowercase().contains("invalid token"),
            _ => false,
        }
    }

    pub fn into_app_error(self) -> AppError {
        if self.is_invalid_token() {
            return AppError::NotAuthenticated(SESSION_EXPIRED.into());
        }
        let message = self.message.trim();
        match self.errorcode.as_str() {
            "sitemaintenance" => AppError::Network("Moodle est en maintenance.".into()),
            "invalidparameter" | "invalidrecord" | "invalidrecordunknown" => {
                AppError::InvalidInput(format!("Moodle a refusé la requête : {message}"))
            }
            "servicenotavailable" | "enablewsdescription" => AppError::Internal(format!(
                "le service Web de l'application mobile n'est pas disponible sur ce site Moodle ({message})"
            )),
            code => AppError::Internal(format!("Moodle a renvoyé une erreur : {message} ({code})")),
        }
    }
}

/// Interprète la réponse d'un appel au service Web (statut HTTP + corps).
pub fn parse_ws_response<T: DeserializeOwned>(
    function: &str,
    status: u16,
    body: &str,
) -> AppResult<T> {
    let value: Option<Value> = serde_json::from_str(body).ok();
    if let Some(exception) = value.as_ref().and_then(MoodleException::from_value) {
        return Err(exception.into_app_error());
    }
    if !(200..300).contains(&status) {
        return Err(AppError::Network(match status {
            503 => "Moodle est momentanément indisponible (HTTP 503).".to_owned(),
            _ => format!("Moodle a répondu HTTP {status} à {function}."),
        }));
    }
    let value =
        value.ok_or_else(|| AppError::Parse(format!("réponse de {function} : JSON attendu")))?;
    serde_json::from_value(value)
        .map_err(|err| AppError::Parse(format!("réponse de {function} : {err}")))
}

// ---------------------------------------------------------------------------
// Configuration publique (avant connexion)
// ---------------------------------------------------------------------------

/// Méthode de connexion de l'application mobile (`tool_mobile | typeoflogin`).
pub const LOGIN_VIA_APP: i64 = 1;

/// Extrait de `tool_mobile_get_public_config`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct PublicConfig {
    /// `$CFG->wwwroot` : sert au calcul de la signature du jeton.
    pub wwwroot: String,
    pub sitename: String,
    pub enablewebservices: i64,
    pub enablemobilewebservice: i64,
    pub maintenanceenabled: i64,
    pub maintenancemessage: String,
    /// 1 : dans l'app (identifiant / mot de passe), 2 : navigateur, 3 : navigateur intégré.
    pub typeoflogin: i64,
    pub launchurl: Option<String>,
}

impl PublicConfig {
    /// Vérifie que le site accepte une connexion SSO par `launch.php`.
    pub fn ensure_sso_login_possible(&self) -> AppResult<()> {
        if self.maintenanceenabled != 0 {
            let detail = crate::moodle::mapping::html_to_text(&self.maintenancemessage);
            return Err(AppError::Network(if detail.is_empty() {
                "Moodle est en maintenance, réessayez plus tard.".into()
            } else {
                format!("Moodle est en maintenance : {detail}")
            }));
        }
        if self.enablewebservices == 0 || self.enablemobilewebservice == 0 {
            return Err(AppError::InvalidInput(
                "Ce site Moodle n'autorise pas les applications (service Web mobile désactivé) : \
                 Ynov Desktop ne peut pas s'y connecter."
                    .into(),
            ));
        }
        if self.typeoflogin == LOGIN_VIA_APP {
            return Err(AppError::InvalidInput(
                "Ce site Moodle n'accepte que la connexion par identifiant et mot de passe dans \
                 l'application, sans SSO : Ynov Desktop ne prend pas en charge ce mode."
                    .into(),
            ));
        }
        Ok(())
    }
}

/// Lit la configuration publique du site (sans authentification).
pub async fn public_config(http: &reqwest::Client, base_url: &str) -> AppResult<PublicConfig> {
    const FUNCTION: &str = "tool_mobile_get_public_config";
    let url = format!(
        "{}/lib/ajax/service-nologin.php",
        base_url.trim_end_matches('/')
    );
    let request = serde_json::json!([{ "index": 0, "methodname": FUNCTION, "args": {} }]);
    let response = http
        .post(url)
        .query(&[("info", FUNCTION)])
        .json(&request)
        .send()
        .await
        .map_err(network_error)?;
    let status = response.status().as_u16();
    let body = response.text().await.map_err(network_error)?;
    parse_ajax_response(FUNCTION, status, &body)
}

/// Interprète une réponse de `lib/ajax/service*.php` : `[{"error": false, "data": …}]`.
pub fn parse_ajax_response<T: DeserializeOwned>(
    function: &str,
    status: u16,
    body: &str,
) -> AppResult<T> {
    let value: Value = match serde_json::from_str(body) {
        Ok(value) => value,
        Err(_) if !(200..300).contains(&status) => {
            return Err(AppError::Network(format!(
                "Moodle a répondu HTTP {status} à {function}."
            )))
        }
        Err(err) => return Err(AppError::Parse(format!("réponse de {function} : {err}"))),
    };
    if let Some(exception) = MoodleException::from_value(&value) {
        return Err(exception.into_app_error());
    }
    let first = value
        .as_array()
        .and_then(|responses| responses.first())
        .ok_or_else(|| AppError::Parse(format!("réponse de {function} : tableau attendu")))?;
    if first.get("error").and_then(Value::as_bool) == Some(true) {
        let exception = first
            .get("exception")
            .and_then(MoodleException::from_value)
            .unwrap_or_else(|| MoodleException {
                exception: None,
                errorcode: String::new(),
                message: "erreur inconnue".into(),
            });
        return Err(exception.into_app_error());
    }
    let data = first
        .get("data")
        .cloned()
        .ok_or_else(|| AppError::Parse(format!("réponse de {function} : champ data absent")))?;
    serde_json::from_value(data)
        .map_err(|err| AppError::Parse(format!("réponse de {function} : {err}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::moodle::api::SiteInfo;

    const SITE_INFO: &str = include_str!("fixtures/core_webservice_get_site_info.json");
    const INVALID_TOKEN: &str = include_str!("fixtures/error_invalidtoken.json");
    const EXPIRED_TOKEN: &str = include_str!("fixtures/error_token_expired.json");
    const INVALID_PARAMETER: &str = include_str!("fixtures/error_invalidparameter.json");
    const NO_PERMISSION: &str = include_str!("fixtures/error_nopermissions.json");
    const PUBLIC_CONFIG: &str = include_str!("fixtures/tool_mobile_get_public_config.json");

    #[test]
    fn parses_a_successful_response() {
        let info: SiteInfo =
            parse_ws_response("core_webservice_get_site_info", 200, SITE_INFO).unwrap();
        assert_eq!(info.userid, 4242);
        assert_eq!(info.siteurl, "https://moodle.learn.ynov.com");
    }

    #[test]
    fn invalid_or_expired_tokens_require_a_new_login() {
        for body in [INVALID_TOKEN, EXPIRED_TOKEN] {
            let err = parse_ws_response::<SiteInfo>("core_webservice_get_site_info", 200, body)
                .unwrap_err();
            assert_eq!(err, AppError::NotAuthenticated(SESSION_EXPIRED.into()));
        }
    }

    #[test]
    fn maps_other_moodle_exceptions() {
        let err = parse_ws_response::<Value>("core_course_get_contents", 200, INVALID_PARAMETER)
            .unwrap_err();
        assert_eq!(err.kind(), "invalidInput");

        let err =
            parse_ws_response::<Value>("gradereport_user_get_grade_items", 200, NO_PERMISSION)
                .unwrap_err();
        assert_eq!(err.kind(), "internal");
        assert!(err.to_string().contains("nopermissions"), "{err}");

        let maintenance = r#"{"exception":"moodle_exception","errorcode":"sitemaintenance","message":"Site en maintenance"}"#;
        let err = parse_ws_response::<Value>("x", 200, maintenance).unwrap_err();
        assert_eq!(err.kind(), "network");

        // Format de `webservice/pluginfile.php`.
        let pluginfile =
            r#"{"error":"Invalid token - token not found","errorcode":"invalidtoken"}"#;
        let err = parse_ws_response::<Value>("pluginfile", 403, pluginfile).unwrap_err();
        assert_eq!(err.kind(), "notAuthenticated");
    }

    #[test]
    fn http_failures_and_garbage_are_reported() {
        let err = parse_ws_response::<Value>("x", 503, "<html>maintenance</html>").unwrap_err();
        assert_eq!(err.kind(), "network");
        let err = parse_ws_response::<Value>("x", 404, "").unwrap_err();
        assert_eq!(err.kind(), "network");
        let err = parse_ws_response::<Value>("x", 200, "<html>").unwrap_err();
        assert_eq!(err.kind(), "parse");
        let err = parse_ws_response::<SiteInfo>("x", 200, r#"{"unexpected": true}"#).unwrap_err();
        assert_eq!(err.kind(), "parse");
        // `null` est une réponse valide pour les fonctions sans valeur de retour.
        parse_ws_response::<()>("x", 200, "null").unwrap();
    }

    #[test]
    fn successful_payloads_with_warning_codes_are_not_errors() {
        let body = r#"{"courses":[],"warnings":[{"item":"course","itemid":3,"warningcode":"1","message":"No access"}]}"#;
        let value = parse_ws_response::<Value>("mod_assign_get_assignments", 200, body).unwrap();
        assert!(value["courses"].as_array().unwrap().is_empty());
    }

    #[test]
    fn public_config_allows_ynov_sso() {
        let config: PublicConfig =
            parse_ajax_response("tool_mobile_get_public_config", 200, PUBLIC_CONFIG).unwrap();
        assert_eq!(config.wwwroot, "https://moodle.learn.ynov.com");
        assert_eq!(config.typeoflogin, 3);
        config.ensure_sso_login_possible().unwrap();
    }

    #[test]
    fn public_config_refusals_are_explained() {
        let base: PublicConfig =
            parse_ajax_response("tool_mobile_get_public_config", 200, PUBLIC_CONFIG).unwrap();

        let disabled = PublicConfig {
            enablemobilewebservice: 0,
            ..base.clone()
        };
        let err = disabled.ensure_sso_login_possible().unwrap_err();
        assert_eq!(err.kind(), "invalidInput");
        assert!(err.to_string().contains("service Web mobile désactivé"));

        let app_only = PublicConfig {
            typeoflogin: LOGIN_VIA_APP,
            ..base.clone()
        };
        assert_eq!(
            app_only.ensure_sso_login_possible().unwrap_err().kind(),
            "invalidInput"
        );

        let maintenance = PublicConfig {
            maintenanceenabled: 1,
            maintenancemessage: "<p>Retour à 14&nbsp;h</p>".into(),
            ..base
        };
        let err = maintenance.ensure_sso_login_possible().unwrap_err();
        assert_eq!(err.kind(), "network");
        assert!(err.to_string().contains("Retour à 14 h"), "{err}");
    }

    #[test]
    fn ajax_errors_are_mapped() {
        let body = r#"[{"error":true,"exception":{"message":"Accès refusé","errorcode":"servicerequireslogin"}}]"#;
        let err = parse_ajax_response::<PublicConfig>("f", 200, body).unwrap_err();
        assert_eq!(err.kind(), "internal");
        let err = parse_ajax_response::<PublicConfig>("f", 502, "Bad gateway").unwrap_err();
        assert_eq!(err.kind(), "network");
    }

    #[test]
    fn debug_output_hides_the_token() {
        let http = crate::http::client_builder().build().unwrap();
        let client = MoodleClient::new(http, "https://m.example.com/", "s3cr3t");
        assert_eq!(client.base_url(), "https://m.example.com");
        assert!(!format!("{client:?}").contains("s3cr3t"));
    }
}
