# YouTube para Windows, em Rust

> **Projeto pessoal e não oficial.** Não é feito, apoiado nem revisado pelo YouTube ou pelo Google. O nome e a logo do YouTube são marcas do Google.

O YouTube em um app de verdade no PC: janela própria, bandeja e mini-player. A casca é escrita em Rust e abre o site oficial do YouTube pelo WebView2, que já vem no Windows.

![Janela do app no tema escuro](docs/janela.png)

## O que o app faz

- Tema escuro por padrão, com a barra da janela na mesma cor.
- Guarda o login e lembra tamanho e posição da janela.
- Mini-player sempre no topo, no canto da tela.
- Ao fechar, continua na bandeja, com o áudio tocando. O menu tem reproduzir/pausar, próximo vídeo e sair.
- Depois de 5 minutos escondido ou minimizado sem tocar nada, descarrega a página e fica com poucos MB. Ao reabrir, volta para o mesmo ponto do vídeo. O tempo muda em `hibernate_seconds`, no `config.json` (0 desliga).
- Uma janela só: `youtube.exe https://youtu.be/...` abre o vídeo no app que já está aberto.
- Links para outros sites abrem no seu navegador.
- Se você ligar, mostra no Discord o vídeo que está tocando.

![Mini-player](docs/mini-player.png)

| Atalho | Ação |
| --- | --- |
| Ctrl+Shift+M | Liga/desliga o mini-player (em uma página de vídeo) |
| Ctrl+Shift+O | Abre o link do YouTube copiado |
| F11 | Tela cheia |
| Alt+← / Alt+→ | Voltar / avançar |

## Discord

Vem desligado. Para ligar:

1. Crie um app em [discord.com/developers/applications](https://discord.com/developers/applications). O nome dele aparece no seu perfil.
2. Copie o **Application ID** e clique em **Mostrar no Discord**, no menu do ícone da bandeja.

Aparecem a miniatura, o título, o canal e a barra de tempo, só enquanto o vídeo toca. Anúncios e vídeos privados ou não listados não aparecem.

O ID fica só em `%LOCALAPPDATA%\YouTube\config.json`, no seu PC. Este repositório e o instalador não trazem nenhum. O Discord recebe o ID para exibir o status, então ele não é secreto para quem vê o seu perfil.

## Como funciona

| Arquivo | Papel |
| --- | --- |
| `src/main.rs` | Janela, WebView e eventos |
| `src/urls.rs` | O que abre no app e o que vai para o navegador |
| `src/titlebar.rs` | Barra de título na cor do YouTube, sem texto |
| `src/tray.rs` | Ícone e menu da bandeja |
| `src/security.rs` | Proteções do processo e abertura de links |
| `src/discord.rs` | Vídeo atual no perfil do Discord |
| `src/instance.rs` | Instância única, por named pipe |
| `src/config.rs` | Preferências em `%LOCALAPPDATA%\YouTube\config.json` |
| `src/inject.js` | Avisa o app sobre reprodução, tela cheia e atalhos |

A página e o vídeo são renderizados pelo WebView2 (Chromium), não por Rust. A maior parte da memória usada é dele. Só páginas do YouTube podem mandar comandos ao app, e a lista de comandos é fixa.

## Segurança

- **Nenhum comando.** O app não chama `cmd` nem PowerShell. Links para outros sites vão direto para o navegador padrão, e só `http` e `https`.
- **Nada exposto na rede.** O app não abre portas. A conversa entre duas execuções usa um named pipe local, que aceita só "mostrar", "sair" ou um link do YouTube.
- **Página isolada.** O site roda na sandbox do WebView2 e só pode enviar ao app uma lista fixa de avisos, como "tocando" e "tela cheia".
- **Processo protegido.** Bloqueia DLLs vindas da rede, pontos de extensão do Windows e código criado em memória. Ignora variáveis de ambiente que abririam a depuração do WebView2.
- **Downloads.** Programas e scripts são recusados. O SmartScreen fica ligado.
- **Login.** Fica no perfil do WebView2, em `%LOCALAPPDATA%\YouTube\perfil`. Nunca envie essa pasta para ninguém.

O que isso não cobre: um vírus que já roda na sua conta do Windows pode ler os mesmos arquivos que você. O código é aberto, então não há segredo no executável a proteger de engenharia reversa. Para relatar uma falha, veja [SECURITY.md](SECURITY.md).

## Compilar

No Windows, com o Rust instalado: `cargo build --release`.

No Linux, para gerar o instalador e a versão portátil: `installer/build.sh`.

Testes: `cargo test`.

## Limites

- Não bloqueia anúncios nem baixa vídeos.
- O executável não tem assinatura digital, então o SmartScreen pode avisar na primeira execução.
- O mini-player depende do HTML do YouTube e pode precisar de ajuste se o site mudar.
- Notificações push do YouTube não são suportadas.

## Licença

O código está sob a [licença MIT](LICENSE). Ela não cobre o nome nem a logo do YouTube.
