//! Regras de navegação: o que abre dentro do app e o que vai para o navegador.

use url::Url;

pub const HOME: &str = "https://www.youtube.com/";

#[derive(Debug, PartialEq, Eq)]
pub enum Route {
    /// Abre dentro do app.
    Internal,
    /// Abre no navegador padrão do sistema.
    External,
    /// Ignorado (esquemas como `file:` ou `ms-settings:`).
    Blocked,
}

pub fn route(raw: &str) -> Route {
    let Ok(url) = Url::parse(raw) else {
        return Route::Blocked;
    };
    if raw == "about:blank" || is_test_origin(&url) {
        return Route::Internal;
    }
    match url.scheme() {
        "https" => match url.host_str() {
            // O link "sair do YouTube" das descrições redireciona para outro site.
            Some(h) if is_youtube_host(h) && url.path() == "/redirect" => Route::External,
            Some(h) if is_youtube_host(h) || is_login_host(h) => Route::Internal,
            Some(_) => Route::External,
            None => Route::Blocked,
        },
        "http" => Route::External,
        _ => Route::Blocked,
    }
}

/// Só páginas do próprio YouTube podem enviar comandos ao app.
pub fn is_trusted_page(raw: &str) -> bool {
    Url::parse(raw).is_ok_and(|u| {
        is_test_origin(&u) || (u.scheme() == "https" && u.host_str().is_some_and(is_youtube_host))
    })
}

pub fn is_video_page(raw: &str) -> bool {
    is_trusted_page(raw)
        && Url::parse(raw).is_ok_and(|u| u.path() == "/watch" || u.path().starts_with("/live/"))
}

/// Normaliza um link digitado, copiado ou recebido pela linha de comando.
/// Devolve `None` se não for um link do YouTube.
pub fn youtube_link(text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() || text.contains(char::is_whitespace) {
        return None;
    }
    let full = if text.contains("://") {
        text.to_owned()
    } else {
        format!("https://{text}")
    };
    let mut url = Url::parse(&full).ok()?;
    if is_test_origin(&url) {
        return Some(url.into());
    }
    if !matches!(url.scheme(), "http" | "https") || !is_youtube_host(url.host_str()?) {
        return None;
    }
    if url.scheme() == "http" {
        url.set_scheme("https").ok()?;
    }
    Some(url.into())
}

fn is_youtube_host(host: &str) -> bool {
    host == "youtu.be" || host == "youtube.com" || host.ends_with(".youtube.com")
}

/// Domínios usados pelo login do Google, incluindo os por país
/// (`accounts.google.com.br`), por onde o login passa ao gravar a sessão.
fn is_login_host(host: &str) -> bool {
    if matches!(
        host,
        "consent.google.com" | "myaccount.google.com" | "gds.google.com"
    ) {
        return true;
    }
    let Some(suffix) = host.strip_prefix("accounts.google.") else {
        return false;
    };
    let is_country = |s: &str| s.len() == 2 && s.bytes().all(|b| b.is_ascii_lowercase());
    match suffix.split_once('.') {
        None => suffix == "com" || is_country(suffix),
        Some((second, country)) => matches!(second, "com" | "co") && is_country(country),
    }
}

/// Em builds de depuração, permite apontar o app para um servidor local de teste.
#[cfg(debug_assertions)]
fn is_test_origin(url: &Url) -> bool {
    std::env::var("TUBERUST_TEST_ORIGIN")
        .is_ok_and(|origin| url.origin().ascii_serialization() == origin)
}

#[cfg(not(debug_assertions))]
fn is_test_origin(_: &Url) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn youtube_and_login_stay_inside() {
        for u in [
            HOME,
            "https://m.youtube.com/watch?v=abc",
            "https://youtu.be/abc",
            "https://accounts.google.com/ServiceLogin?x=1",
            "https://accounts.google.com.br/accounts/SetSID",
            "https://accounts.google.co.uk/accounts/SetSID",
            "https://accounts.google.pt/accounts/SetSID",
            "https://accounts.youtube.com/accounts/SetSID",
            "https://consent.youtube.com/m",
        ] {
            assert_eq!(route(u), Route::Internal, "{u}");
        }
    }

    #[test]
    fn other_sites_open_in_browser() {
        for u in [
            "https://example.com/",
            "http://www.youtube.com/",
            "https://www.google.com/search?q=a",
            "https://www.youtube.com/redirect?q=https%3A%2F%2Fexample.com",
            "https://youtube.com.evil.com/",
            "https://notyoutube.com/",
            "https://accounts.google.evil.com/",
            "https://accounts.google.com.evil/",
            "https://youtube.com@evil.com/",
        ] {
            assert_eq!(route(u), Route::External, "{u}");
        }
    }

    #[test]
    fn dangerous_schemes_are_blocked() {
        for u in [
            "file:///C:/Windows/System32/calc.exe",
            "ms-settings:privacy",
            "javascript:alert(1)",
            "nada",
        ] {
            assert_eq!(route(u), Route::Blocked, "{u}");
        }
    }

    #[test]
    fn only_youtube_pages_are_trusted() {
        assert!(is_trusted_page("https://www.youtube.com/watch?v=1"));
        assert!(!is_trusted_page("https://accounts.google.com/"));
        assert!(!is_trusted_page("http://www.youtube.com/"));
        assert!(!is_trusted_page("https://example.com/"));
    }

    #[test]
    fn video_pages() {
        assert!(is_video_page("https://www.youtube.com/watch?v=1"));
        assert!(is_video_page("https://www.youtube.com/live/abc"));
        assert!(!is_video_page(HOME));
        assert!(!is_video_page("https://example.com/watch?v=1"));
    }

    #[test]
    fn links_are_normalized() {
        assert_eq!(
            youtube_link("  youtu.be/abc?t=5\n").as_deref(),
            Some("https://youtu.be/abc?t=5")
        );
        assert_eq!(
            youtube_link("http://www.youtube.com/watch?v=1").as_deref(),
            Some("https://www.youtube.com/watch?v=1")
        );
        assert_eq!(youtube_link("https://example.com/youtube.com"), None);
        assert_eq!(youtube_link("um texto youtube.com"), None);
        assert_eq!(youtube_link("file://youtube.com/x"), None);
        assert_eq!(youtube_link(""), None);
    }
}
