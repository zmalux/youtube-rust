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

/// Páginas que podem ser descarregadas sem perder trabalho. Fica de fora o
/// Studio, onde pode haver um envio em andamento, e as páginas de login.
pub fn can_unload(raw: &str) -> bool {
    Url::parse(raw).is_ok_and(|u| {
        is_test_origin(&u) || (is_trusted_page(raw) && u.host_str() == Some("www.youtube.com"))
    })
}

/// O mesmo vídeo, a partir do ponto em que parou.
pub fn resume_at(raw: &str, seconds: u64) -> String {
    let Ok(mut url) = Url::parse(raw) else {
        return raw.to_owned();
    };
    if seconds == 0 || url.path() != "/watch" {
        return raw.to_owned();
    }
    let kept: Vec<(String, String)> = url
        .query_pairs()
        .filter(|(k, _)| k != "t")
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    url.query_pairs_mut()
        .clear()
        .extend_pairs(kept)
        .append_pair("t", &format!("{seconds}s"));
    url.into()
}

/// Tipos de arquivo que o YouTube oferece para baixar. O resto, em especial
/// programas e scripts, é recusado.
pub fn is_safe_download(path: &std::path::Path) -> bool {
    const ALLOWED: &[&str] = &[
        "csv", "gif", "jpeg", "jpg", "m4a", "mov", "mp3", "mp4", "pdf", "png", "sbv", "srt", "tsv",
        "txt", "vtt", "wav", "webm", "webp", "zip",
    ];
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| ALLOWED.contains(&e.to_ascii_lowercase().as_str()))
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
    std::env::var("YOUTUBE_TEST_ORIGIN")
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
    fn unload_and_resume() {
        assert!(can_unload(HOME));
        assert!(!can_unload("https://studio.youtube.com/channel/x"));
        assert!(!can_unload("https://accounts.google.com/"));
        assert_eq!(
            resume_at("https://www.youtube.com/watch?v=a&t=5s&list=b", 90),
            "https://www.youtube.com/watch?v=a&list=b&t=90s"
        );
        assert_eq!(
            resume_at("https://www.youtube.com/watch?v=a", 0),
            "https://www.youtube.com/watch?v=a"
        );
        assert_eq!(resume_at(HOME, 90), HOME);
    }

    #[test]
    fn programs_are_not_downloaded() {
        let safe = |p: &str| is_safe_download(std::path::Path::new(p));
        assert!(safe("video.MP4") && safe("legenda.srt"));
        for p in [
            "a.exe",
            "a.mp4.exe",
            "a.ps1",
            "a.lnk",
            "a.bat",
            "a.scr",
            "a",
            "a.exe.",
            "a.txt:b.exe",
        ] {
            assert!(!safe(p), "{p}");
        }
    }

    #[test]
    fn links_cannot_carry_commands() {
        // Aspas e quebras de linha saem codificadas; não há como sair do endereço.
        let link = youtube_link("https://youtu.be/a\"&calc.exe").unwrap();
        assert!(!link.contains('"'));
        assert_eq!(youtube_link("--quit"), None);
        assert_eq!(youtube_link("https://youtu.be/a\nquit"), None);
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
