//! Où ouvrir une page qu'un site intégré demande dans une nouvelle fenêtre (`target="_blank"`,
//! `window.open`). Ynov Desktop n'ouvre jamais de fenêtre supplémentaire : la page s'affiche dans
//! la même webview si elle fait partie du site (la session y est), sinon dans le navigateur.

use std::net::IpAddr;

use url::Url;

/// Destination d'une demande de nouvelle fenêtre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewWindowTarget {
    /// Dans la webview du site : même site, ou connexion Microsoft.
    SameView,
    /// Dans le navigateur par défaut (ou l'application associée, pour `mailto:` et `tel:`).
    Browser,
    /// Ignorée : fenêtre vide (`about:blank`), schéma inconnu.
    Ignore,
}

/// Domaines de connexion Microsoft, gardés dans la webview pour ne pas perdre la session.
const SIGN_IN_DOMAINS: &[&str] = &[
    "microsoftonline.com",
    "login.microsoft.com",
    "login.live.com",
    "login.windows.net",
];

/// Destination de `target`, demandée par une page du site. `sites` contient les adresses qui
/// définissent le site : sa page d'accueil et la page affichée.
pub fn new_window_target(target: &Url, sites: &[&Url]) -> NewWindowTarget {
    match target.scheme() {
        "http" | "https" => {}
        "mailto" | "tel" => return NewWindowTarget::Browser,
        _ => return NewWindowTarget::Ignore,
    }
    let Some(host) = target.host_str().filter(|host| !host.is_empty()) else {
        return NewWindowTarget::Ignore;
    };
    let in_site = sites
        .iter()
        .filter_map(|site| site.host_str())
        .any(|site| same_site(site, host));
    if in_site || is_sign_in_host(host) {
        NewWindowTarget::SameView
    } else {
        NewWindowTarget::Browser
    }
}

fn normalize_host(host: &str) -> String {
    host.trim_end_matches('.').to_ascii_lowercase()
}

fn is_ip(host: &str) -> bool {
    host.starts_with('[') || host.parse::<IpAddr>().is_ok()
}

/// Site d'un hôte : ses deux derniers libellés (`extranet.ynov.com` → `ynov.com`).
fn site_of(host: &str) -> &str {
    match host.rmatch_indices('.').nth(1) {
        Some((index, _)) => &host[index + 1..],
        None => host,
    }
}

/// `true` si les deux hôtes appartiennent au même site (`extranet.ynov.com` et
/// `www.ynov.com`). Les adresses IP doivent être identiques.
pub fn same_site(a: &str, b: &str) -> bool {
    let (a, b) = (normalize_host(a), normalize_host(b));
    if a == b {
        return true;
    }
    if is_ip(&a) || is_ip(&b) {
        return false;
    }
    site_of(&a) == site_of(&b)
}

fn is_sign_in_host(host: &str) -> bool {
    let host = normalize_host(host);
    SIGN_IN_DOMAINS.iter().any(|domain| {
        host == *domain
            || host
                .strip_suffix(domain)
                .is_some_and(|prefix| prefix.ends_with('.'))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(raw: &str) -> Url {
        Url::parse(raw).unwrap()
    }

    #[test]
    fn same_site_compares_the_last_two_labels() {
        assert!(same_site("extranet.ynov.com", "www.ynov.com"));
        assert!(same_site("Extranet.Ynov.com.", "ynov.com"));
        assert!(same_site("localhost", "localhost"));
        assert!(!same_site("extranet.ynov.com", "ynov.fr"));
        assert!(!same_site("ynov.com", "notynov.com"));
        assert!(same_site("10.0.0.1", "10.0.0.1"));
        assert!(!same_site("10.0.0.1", "10.0.0.2"));
        assert!(!same_site("[::1]", "localhost"));
    }

    #[test]
    fn links_of_the_site_and_microsoft_sign_in_stay_in_the_webview() {
        let home = url("https://extranet.ynov.com/");
        let current = url("https://login.microsoftonline.com/common/oauth2/authorize");
        for target in [
            "https://extranet.ynov.com/notes/bulletin.pdf",
            "http://www.ynov.com/campus",
            "https://login.microsoftonline.com/common/reprocess",
            "https://login.live.com/",
        ] {
            assert_eq!(
                new_window_target(&url(target), &[&home]),
                NewWindowTarget::SameView,
                "{target}"
            );
        }
        // Lien ouvert depuis une page Microsoft : même site que la page affichée.
        assert_eq!(
            new_window_target(&url("https://account.microsoftonline.com/x"), &[&current]),
            NewWindowTarget::SameView
        );
    }

    #[test]
    fn other_sites_open_in_the_browser_and_blank_windows_are_ignored() {
        let home = url("https://ynov.index-education.net/hp/etudiant?identifiant=X");
        assert_eq!(
            new_window_target(&url("https://www.index-education.com/fr/"), &[&home]),
            NewWindowTarget::Browser
        );
        assert_eq!(
            new_window_target(&url("https://evil-microsoftonline.com/"), &[&home]),
            NewWindowTarget::Browser
        );
        assert_eq!(
            new_window_target(&url("mailto:scolarite@ynov.com"), &[&home]),
            NewWindowTarget::Browser
        );
        for target in [
            "about:blank",
            "javascript:void(0)",
            "file:///C:/x",
            "ms-msdt:x",
        ] {
            assert_eq!(
                new_window_target(&url(target), &[&home]),
                NewWindowTarget::Ignore,
                "{target}"
            );
        }
    }
}
