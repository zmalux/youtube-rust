//! Mostra no perfil do Discord o vídeo que está tocando (Rich Presence).
//! A conversa é só com o Discord deste PC, por um named pipe local.

use discord_rich_presence::{
    DiscordIpc, DiscordIpcClient,
    activity::{Activity, ActivityType, Assets, StatusDisplayType, Timestamps},
};
use serde::Deserialize;
use std::{
    sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// Reconhece um Application ID do Discord: um número de 17 a 20 dígitos.
/// Ele fica só na configuração deste PC; não há nenhum no código nem no instalador.
pub fn app_id(text: &str) -> Option<&str> {
    let text = text.trim();
    ((17..=20).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit())).then_some(text)
}

/// O Discord aceita cerca de 5 mudanças a cada 20 segundos.
const MIN_INTERVAL: Duration = Duration::from_secs(4);
/// Intervalo entre tentativas quando o Discord está fechado.
const RETRY: Duration = Duration::from_secs(15);

/// O que o `inject.js` informa sobre o vídeo que está tocando.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Watching {
    id: String,
    title: String,
    channel: String,
    position: f64,
    duration: f64,
    rate: f64,
    live: bool,
    music: bool,
}

/// Um vídeo já conferido, com os horários no formato do Discord.
#[derive(Debug, Clone, PartialEq)]
struct Presence {
    id: String,
    title: String,
    channel: String,
    start: i64,
    end: Option<i64>,
    music: bool,
}

impl Watching {
    /// `None` se os dados vindos da página não fizerem sentido.
    pub fn parse(json: &str) -> Option<Self> {
        let w: Self = serde_json::from_str(json).ok()?;
        let id_ok = w.id.len() == 11
            && w.id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        let times_ok = w.position >= 0.0 && w.duration >= 0.0 && (0.1..=16.0).contains(&w.rate);
        (id_ok && times_ok && !w.title.trim().is_empty()).then_some(w)
    }

    fn presence(&self, now_ms: i64) -> Presence {
        let ms = |seconds: f64| (seconds / self.rate * 1000.0) as i64;
        let start = now_ms - ms(self.position);
        let timed = !self.live && self.duration > 0.0;
        Presence {
            id: self.id.clone(),
            title: fit(&self.title),
            channel: fit(&self.channel),
            start,
            end: timed.then(|| start + ms(self.duration)),
            music: self.music,
        }
    }
}

/// Ajusta o texto aos limites do Discord: de 2 a 128 caracteres.
fn fit(text: &str) -> String {
    let text = text.trim();
    let mut out: String = text.chars().take(128).collect();
    if text.chars().count() > 128 {
        out.pop();
        out.push('…');
    }
    while out.chars().count() < 2 {
        out.push('\u{200b}');
    }
    out
}

pub struct Discord(Sender<Option<Presence>>);

impl Discord {
    /// `None` se o identificador não for válido.
    pub fn start(id: &str) -> Option<Self> {
        let id = app_id(id)?.to_owned();
        let (tx, rx) = channel();
        std::thread::spawn(move || run(&id, &rx));
        Some(Self(tx))
    }

    pub fn show(&self, watching: Option<&Watching>) {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as i64);
        let _ = self.0.send(watching.map(|w| w.presence(now)));
    }
}

fn run(id: &str, rx: &Receiver<Option<Presence>>) {
    let mut client: Option<DiscordIpcClient> = None;
    let mut wanted: Option<Presence> = None;
    let mut shown: Option<Presence> = None;
    let mut next_try = Instant::now();
    loop {
        // Sem nada pendente, dorme até a próxima mudança.
        if wanted == shown {
            match rx.recv() {
                Ok(p) => wanted = p,
                Err(_) => return,
            }
        }
        // Até a hora de enviar, junta as mudanças e fica com a última.
        while let Some(left) = next_try.checked_duration_since(Instant::now()) {
            match rx.recv_timeout(left) {
                Ok(p) => wanted = p,
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        while let Ok(p) = rx.try_recv() {
            wanted = p;
        }
        if wanted == shown {
            continue;
        }
        if client.is_none() {
            if wanted.is_none() {
                // Sem conexão, o Discord já não mostra nada.
                shown = None;
                continue;
            }
            let mut c = DiscordIpcClient::new(id);
            if c.connect().is_err() {
                next_try = Instant::now() + RETRY;
                continue;
            }
            client = Some(c);
        }
        if let Some(c) = &mut client {
            match send(c, wanted.as_ref()) {
                Ok(()) => {
                    shown.clone_from(&wanted);
                    next_try = Instant::now() + MIN_INTERVAL;
                }
                Err(e) => {
                    eprintln!("Discord: {e}");
                    client = None;
                    shown = None;
                    next_try = Instant::now() + RETRY;
                }
            }
        }
    }
}

fn send(client: &mut DiscordIpcClient, presence: Option<&Presence>) -> Result<(), String> {
    match presence {
        Some(p) => client.set_activity(activity(p)),
        None => client.clear_activity(),
    }
    .map_err(|e| e.to_string())?;
    let (_, reply) = client.recv().map_err(|e| e.to_string())?;
    if reply["evt"] == "ERROR" {
        return Err(reply["data"]["message"].to_string());
    }
    Ok(())
}

fn activity(p: &Presence) -> Activity<'_> {
    let mut times = Timestamps::new().start(p.start);
    if let Some(end) = p.end {
        times = times.end(end);
    }
    let url = format!("https://www.youtube.com/watch?v={}", p.id);
    Activity::new()
        .name("YouTube")
        .activity_type(if p.music {
            ActivityType::Listening
        } else {
            ActivityType::Watching
        })
        // Na lista de amigos aparece o título, não só "YouTube".
        .status_display_type(StatusDisplayType::Details)
        .details(p.title.as_str())
        .details_url(url)
        .state(p.channel.as_str())
        .timestamps(times)
        .assets(
            Assets::new()
                .large_image(format!("https://i.ytimg.com/vi/{}/mqdefault.jpg", p.id))
                .large_text(p.title.as_str()),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    const OK: &str = r#"{"id":"aqz-KE-bpKQ","title":"Big Buck Bunny","channel":"Blender",
        "position":60,"duration":600,"rate":2,"live":false,"music":false}"#;

    #[test]
    fn times_follow_position_and_rate() {
        let p = Watching::parse(OK).unwrap().presence(1_000_000);
        assert_eq!((p.start, p.end), (970_000, Some(1_270_000)));
        let live = OK.replace("\"live\":false", "\"live\":true");
        assert_eq!(Watching::parse(&live).unwrap().presence(0).end, None);
    }

    #[test]
    fn bad_page_data_is_ignored() {
        for bad in [
            OK.replace("aqz-KE-bpKQ", "../../../ab"),
            OK.replace("aqz-KE-bpKQ", "curto"),
            OK.replace("Big Buck Bunny", " "),
            OK.replace("\"rate\":2", "\"rate\":0"),
            OK.replace("\"position\":60", "\"position\":null"),
            "null".to_owned(),
        ] {
            assert_eq!(Watching::parse(&bad), None, "{bad}");
        }
    }

    #[test]
    fn only_numeric_ids_are_accepted() {
        assert_eq!(app_id(" 123456789012345678\n"), Some("123456789012345678"));
        for bad in [
            "",
            "123",
            "12345678901234567a",
            "https://discord.com/123456789012345678",
        ] {
            assert_eq!(app_id(bad), None);
        }
    }

    #[test]
    fn text_fits_discord_limits() {
        assert_eq!(fit(&"é".repeat(200)).chars().count(), 128);
        assert_eq!(fit("X").chars().count(), 2);
        assert_eq!(fit(" normal "), "normal");
    }
}
