# YouTube

App de desktop do YouTube para Windows, com a casca escrita em Rust. Ele abre o YouTube oficial em uma janela própria, usando o WebView2 que já vem no Windows, então login, inscrições, histórico, comentários e Premium funcionam como no site.

## O que o app faz

- Guarda o login e lembra tamanho e posição da janela.
- Mini-player sempre no topo, no canto da tela.
- Ao fechar, continua na bandeja, com o áudio tocando. O menu tem reproduzir/pausar, próximo vídeo e sair.
- Quando está escondido ou minimizado e nada toca, pede ao WebView2 para reduzir a memória.
- Uma janela só: `youtube.exe https://youtu.be/...` abre o vídeo no app que já está aberto.
- Links para outros sites abrem no seu navegador.

| Atalho | Ação |
| --- | --- |
| Ctrl+Shift+M | Liga/desliga o mini-player (em uma página de vídeo) |
| Ctrl+Shift+O | Abre o link do YouTube copiado |
| F11 | Tela cheia |
| Alt+← / Alt+→ | Voltar / avançar |

## Como funciona

| Arquivo | Papel |
| --- | --- |
| `src/main.rs` | Janela, WebView e eventos |
| `src/urls.rs` | O que abre no app e o que vai para o navegador |
| `src/titlebar.rs` | Barra de título na cor do YouTube, sem texto |
| `src/tray.rs` | Ícone e menu da bandeja |
| `src/instance.rs` | Instância única, por named pipe |
| `src/config.rs` | Preferências em `%LOCALAPPDATA%\YouTube\config.json` |
| `src/inject.js` | Avisa o app sobre reprodução, tela cheia e atalhos |

A página e o vídeo são renderizados pelo WebView2 (Chromium), não por Rust. A maior parte da memória usada é dele. Só páginas do YouTube podem mandar comandos ao app, e a lista de comandos é fixa.

## Compilar

No Windows, com o Rust instalado: `cargo build --release`.

No Linux, para gerar o instalador e a versão portátil: `installer/build.sh`.

Testes: `cargo test`.

## Limites

- O executável não tem assinatura digital, então o SmartScreen pode avisar na primeira execução.
- O mini-player depende do HTML do YouTube e pode precisar de ajuste se o site mudar.
- Notificações push do YouTube não são suportadas.

Projeto pessoal e não oficial. O nome e a logo do YouTube são marcas do Google.
