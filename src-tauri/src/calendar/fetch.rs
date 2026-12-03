//! Récupération d'un flux iCal : URL `https://`, `http://`, `webcal://`, `webcals://`,
//! `file://` ou chemin absolu vers un fichier `.ics`.

use std::path::PathBuf;

use url::Url;

use super::ical::{parse_ics, ParsedCalendar};
use crate::error::{AppError, AppResult};

/// Taille maximale acceptée pour un flux (les exports Hyperplanning d'une année font
/// quelques centaines de kilo-octets).
const MAX_FEED_BYTES: u64 = 20 * 1024 * 1024;

/// Origine d'un flux iCal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FeedSource {
    Http(Url),
    File(PathBuf),
}

/// Interprète l'adresse saisie par l'utilisateur.
pub fn parse_source(raw: &str) -> AppResult<FeedSource> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err(AppError::InvalidInput(
            "L'adresse du calendrier est obligatoire.".into(),
        ));
    }
    // Un chemin Windows (`C:\…`) se lirait comme une URL de schéma `c:` : on le teste d'abord.
    let path = PathBuf::from(raw);
    if path.is_absolute() {
        return Ok(FeedSource::File(path));
    }
    let invalid = || {
        AppError::InvalidInput(
            "Adresse de calendrier invalide : utilisez une URL https://, webcal:// ou le chemin d'un fichier .ics.".into(),
        )
    };
    let mut url = Url::parse(raw).map_err(|_| invalid())?;
    match url.scheme() {
        "http" | "https" => {}
        "webcal" | "webcals" => {
            // webcal:// est un alias de https:// (http:// pour quelques vieux serveurs).
            let rest = &url.as_str()[url.scheme().len()..];
            url = Url::parse(&format!("https{rest}")).map_err(|_| invalid())?;
        }
        "file" => {
            return url
                .to_file_path()
                .map(FeedSource::File)
                .map_err(|()| invalid());
        }
        _ => return Err(invalid()),
    }
    if url.host_str().is_none_or(str::is_empty) {
        return Err(invalid());
    }
    Ok(FeedSource::Http(url))
}

/// Nom lisible déduit de la source (hôte ou nom de fichier), utilisé à défaut de nom.
pub fn default_name(source: &FeedSource) -> String {
    match source {
        FeedSource::Http(url) => url.host_str().unwrap_or("Calendrier").to_owned(),
        FeedSource::File(path) => path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Calendrier".to_owned()),
    }
}

/// Télécharge (ou lit) puis analyse le flux.
pub async fn fetch_calendar(source: &FeedSource) -> AppResult<ParsedCalendar> {
    let text = match source {
        FeedSource::Http(url) => fetch_http(url).await?,
        FeedSource::File(path) => {
            let metadata = tokio::fs::metadata(path).await.map_err(|err| {
                AppError::Io(format!("lecture de {} impossible ({err})", path.display()))
            })?;
            if metadata.len() > MAX_FEED_BYTES {
                return Err(too_large());
            }
            let bytes = tokio::fs::read(path).await?;
            String::from_utf8_lossy(&bytes).into_owned()
        }
    };
    parse_ics(&text).map_err(AppError::Parse)
}

fn too_large() -> AppError {
    AppError::Parse(format!(
        "le calendrier dépasse {} Mo",
        MAX_FEED_BYTES / 1024 / 1024
    ))
}

async fn fetch_http(url: &Url) -> AppResult<String> {
    let client = crate::http::client_builder().build()?;
    let response = client
        .get(url.clone())
        .header(reqwest::header::ACCEPT, "text/calendar, */*;q=0.5")
        .send()
        .await?;
    let status = response.status();
    if !status.is_success() {
        return Err(AppError::Network(format!(
            "le serveur du calendrier a répondu {status}"
        )));
    }
    if response
        .content_length()
        .is_some_and(|length| length > MAX_FEED_BYTES)
    {
        return Err(too_large());
    }
    let bytes = response.bytes().await?;
    if bytes.len() as u64 > MAX_FEED_BYTES {
        return Err(too_large());
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_https_webcal_and_files() {
        assert_eq!(
            parse_source(" https://planning.exemple.fr/ical/abc.ics ").unwrap(),
            FeedSource::Http(Url::parse("https://planning.exemple.fr/ical/abc.ics").unwrap())
        );
        assert_eq!(
            parse_source("webcal://planning.exemple.fr/hp?id=12&key=x").unwrap(),
            FeedSource::Http(Url::parse("https://planning.exemple.fr/hp?id=12&key=x").unwrap())
        );
        assert_eq!(
            parse_source("webcals://planning.exemple.fr/a.ics").unwrap(),
            FeedSource::Http(Url::parse("https://planning.exemple.fr/a.ics").unwrap())
        );
        let file = std::env::temp_dir().join("cours.ics");
        assert_eq!(
            parse_source(file.to_str().unwrap()).unwrap(),
            FeedSource::File(file.clone())
        );
        let file_url = Url::from_file_path(&file).unwrap();
        assert_eq!(
            parse_source(file_url.as_str()).unwrap(),
            FeedSource::File(file)
        );
    }

    #[test]
    fn rejects_other_inputs() {
        for raw in [
            "",
            "   ",
            "planning.ics",
            "ftp://exemple.fr/a.ics",
            "mailto:a@b.fr",
        ] {
            assert_eq!(
                parse_source(raw).unwrap_err().kind(),
                "invalidInput",
                "accepté à tort : {raw:?}"
            );
        }
    }

    #[test]
    fn default_names() {
        assert_eq!(
            default_name(&parse_source("https://planning.exemple.fr/a.ics").unwrap()),
            "planning.exemple.fr"
        );
        let file = std::env::temp_dir().join("Emploi du temps.ics");
        assert_eq!(default_name(&FeedSource::File(file)), "Emploi du temps");
    }

    #[tokio::test]
    async fn reads_a_local_file_and_reports_bad_content() {
        let dir = std::env::temp_dir().join(format!("ynov-desk-fetch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let good = dir.join("ok.ics");
        std::fs::write(&good, include_str!("fixtures/hyperplanning.ics")).unwrap();
        let bad = dir.join("bad.ics");
        std::fs::write(&bad, "<html>pas un calendrier</html>").unwrap();

        let calendar = fetch_calendar(&FeedSource::File(good)).await.unwrap();
        assert_eq!(calendar.events.len(), 3);
        let err = fetch_calendar(&FeedSource::File(bad)).await.unwrap_err();
        assert_eq!(err.kind(), "parse");
        let missing = fetch_calendar(&FeedSource::File(dir.join("absent.ics")))
            .await
            .unwrap_err();
        assert_eq!(missing.kind(), "io");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
