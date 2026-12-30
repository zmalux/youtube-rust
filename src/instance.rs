//! Instância única: abrir o app de novo manda o pedido para a janela existente.
//! Usa named pipe no Windows e socket local nos outros sistemas.

use interprocess::local_socket::{GenericNamespaced, ListenerOptions, Name, Stream, prelude::*};
use std::io::{self, BufRead, BufReader, Read, Write};

pub enum Instance {
    /// Somos a primeira instância.
    Primary(LocalSocketListener),
    /// Já existe outra, que recebeu a mensagem.
    Forwarded,
}

fn name() -> io::Result<Name<'static>> {
    // O nome leva o usuário para não misturar contas do mesmo PC.
    let user = std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_default();
    format!("youtube-desktop-{user}.sock").to_ns_name::<GenericNamespaced>()
}

pub fn send(message: &str) -> io::Result<()> {
    let mut stream = Stream::connect(name()?)?;
    writeln!(stream, "{message}")?;
    stream.flush()
}

pub fn acquire(message: &str) -> io::Result<Instance> {
    if send(message).is_ok() {
        return Ok(Instance::Forwarded);
    }
    let listener = ListenerOptions::new().name(name()?).create_sync()?;
    Ok(Instance::Primary(listener))
}

pub fn listen(listener: LocalSocketListener, on_message: impl Fn(String) + Send + 'static) {
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut line = String::new();
            if BufReader::new(stream.take(4096))
                .read_line(&mut line)
                .is_ok()
            {
                on_message(line.trim().to_owned());
            }
        }
    });
}
