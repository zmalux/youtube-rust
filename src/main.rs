#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod discord;
mod instance;
mod security;
mod titlebar;
mod tray;
mod urls;

use config::Config;
use discord::{Discord, Watching};
use std::{
    error::Error,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use tao::{
    dpi::{LogicalSize, PhysicalPosition, PhysicalSize},
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop, EventLoopBuilder, EventLoopProxy},
    window::{Fullscreen, Icon, Window, WindowBuilder},
};
use tray_icon::{MouseButton, MouseButtonState, TrayIconEvent, menu::MenuEvent};
use urls::Route;
use wry::{
    NewWindowResponse, PageLoadEvent, PermissionKind, PermissionResponse, WebContext, WebView,
    WebViewBuilder,
};

type Res<T> = Result<T, Box<dyn Error>>;

enum AppEvent {
    /// Mensagem do `inject.js`.
    Page(String),
    PageStarted,
    PageFinished,
    Title(String),
    Load(String),
    Menu(String),
    TrayClick,
    /// Pedido vindo de outra execução do app.
    Instance(String),
}

struct App {
    window: Window,
    /// `None` enquanto o app hiberna: sem página e sem processos do WebView2.
    webview: Option<WebView>,
    context: WebContext,
    proxy: EventLoopProxy<AppEvent>,
    tray: Option<tray::Tray>,
    discord: Option<Discord>,
    /// Vídeo tocando agora, como a página informou.
    watching: Option<Watching>,
    config: Config,
    config_path: PathBuf,
    /// Tamanho, posição e estado maximizado anteriores ao mini-player.
    before_mini: Option<(PhysicalSize<u32>, Option<PhysicalPosition<i32>>, bool)>,
    playing: bool,
    /// A janela mudou de tamanho ou lugar neste ciclo de eventos.
    moved: bool,
    low_memory: bool,
    /// Há um comentário começado na página atual.
    editing: bool,
    /// Segundos do vídeo pausado, para retomar depois de hibernar.
    video_time: u64,
    hibernate_at: Option<Instant>,
    /// Página a reabrir ao sair da hibernação.
    resume_url: String,
    /// O vídeo estava pausado ao hibernar e deve voltar pausado.
    keep_paused: bool,
    /// Até quando segurar o autoplay do YouTube depois de acordar.
    hold_until: Option<Instant>,
}

/// Opções do motor. As duas primeiras e a de autoplay são o padrão do wry, que
/// também desliga o SmartScreen; aqui ele fica ligado. As outras economizam memória: nada de processo reserva nem de páginas guardadas
/// ou carregadas por antecipação, e o JavaScript prioriza tamanho.
#[cfg(windows)]
const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,\
SpareRendererForSitePerProcess,BackForwardCache,Prerender2 \
--js-flags=--optimize-for-size --autoplay-policy=no-user-gesture-required";

fn main() {
    security::harden();
    if let Err(e) = run() {
        fatal(&e.to_string());
        std::process::exit(1);
    }
}

fn run() -> Res<()> {
    let arg = std::env::args().nth(1).unwrap_or_default();
    if arg == "--quit" {
        // Usado pelo instalador para fechar o app antes de atualizar.
        let _ = instance::send("quit");
        return Ok(());
    }
    let link = urls::youtube_link(&arg);
    let listener = match instance::acquire(link.as_deref().unwrap_or("show"))? {
        instance::Instance::Forwarded => return Ok(()),
        instance::Instance::Primary(listener) => listener,
    };

    let data = data_dir()?;
    std::fs::create_dir_all(&data)?;
    let config_path = data.join("config.json");
    let config = Config::load(&config_path);

    let event_loop: EventLoop<AppEvent> = EventLoopBuilder::with_user_event().build();
    let proxy = event_loop.create_proxy();
    instance::listen(listener, move |m| {
        let _ = proxy.send_event(AppEvent::Instance(m));
    });

    let img = image::load_from_memory(include_bytes!("../assets/icon.png"))?
        .thumbnail(64, 64)
        .into_rgba8();
    let size = img.dimensions();
    let rgba = img.into_raw();

    let window = create_window(
        &event_loop,
        &config,
        Icon::from_rgba(rgba.clone(), size.0, size.1)?,
    )?;
    titlebar::apply(&window, true);
    let mut context = WebContext::new(Some(data.join("perfil")));
    let start = link.unwrap_or_else(home);
    let webview = create_webview(&event_loop.create_proxy(), &window, &mut context, &start)
        .map_err(|e| format!("Não foi possível iniciar o WebView2: {e}"))?;

    let proxy = event_loop.create_proxy();
    MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
        let _ = proxy.send_event(AppEvent::Menu(e.id.0));
    })));
    let proxy = event_loop.create_proxy();
    TrayIconEvent::set_event_handler(Some(move |e| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = e
        {
            let _ = proxy.send_event(AppEvent::TrayClick);
        }
    }));
    let discord = Discord::start(&config.discord_app_id);
    // Sem bandeja o app continua funcionando; só não pode se esconder nela.
    let tray = tray::build(
        rgba,
        size,
        config.always_on_top,
        config.close_to_tray,
        config.discord && discord.is_some(),
    )
    .inspect_err(|e| eprintln!("bandeja indisponível: {e}"))
    .ok();

    let mut app = App {
        window,
        webview: Some(webview),
        context,
        proxy: event_loop.create_proxy(),
        tray,
        discord,
        watching: None,
        config,
        config_path,
        before_mini: None,
        playing: false,
        moved: false,
        low_memory: false,
        editing: false,
        video_time: 0,
        hibernate_at: None,
        resume_url: start,
        keep_paused: false,
        hold_until: None,
    };

    event_loop.run(move |event, _, flow| {
        if app.handle(event) {
            app.save_config();
            *flow = ControlFlow::Exit;
            return;
        }
        if app.hibernate_at.is_some_and(|t| Instant::now() >= t) {
            app.hibernate();
        }
        *flow = app
            .hibernate_at
            .map_or(ControlFlow::Wait, ControlFlow::WaitUntil);
    })
}

fn create_window(event_loop: &EventLoop<AppEvent>, config: &Config, icon: Icon) -> Res<Window> {
    let mut builder = WindowBuilder::new()
        .with_title("YouTube")
        .with_background_color((15, 15, 15, 255))
        .with_min_inner_size(LogicalSize::new(320.0, 180.0))
        .with_inner_size(PhysicalSize::new(config.width, config.height))
        .with_always_on_top(config.always_on_top)
        .with_maximized(config.maximized);
    // O Windows usa o ícone pequeno na barra de título e o grande na de tarefas.
    #[cfg(windows)]
    {
        use tao::platform::windows::WindowBuilderExtWindows;
        builder = builder.with_taskbar_icon(Some(icon.clone()));
    }
    builder = builder.with_window_icon(Some(icon));
    // Ignora a posição salva se o monitor dela não estiver mais conectado.
    if let Some((x, y)) = config.position {
        let visible = event_loop.available_monitors().any(|m| {
            let (p, s) = (m.position(), m.size());
            (p.x..p.x + s.width as i32 - 100).contains(&(x + 50))
                && (p.y..p.y + s.height as i32 - 50).contains(&(y + 10))
        });
        if visible {
            builder = builder.with_position(PhysicalPosition::new(x, y));
        }
    }
    Ok(builder.build(event_loop)?)
}

fn create_webview(
    proxy: &EventLoopProxy<AppEvent>,
    window: &Window,
    context: &mut WebContext,
    url: &str,
) -> wry::Result<WebView> {
    let (ipc, title, page, popup) = (proxy.clone(), proxy.clone(), proxy.clone(), proxy.clone());
    let builder = WebViewBuilder::new_with_web_context(context)
        .with_url(url)
        .with_background_color((15, 15, 15, 255))
        .with_initialization_script(include_str!("inject.js"))
        .with_hotkeys_zoom(true)
        .with_devtools(cfg!(debug_assertions))
        .with_ipc_handler(move |request| {
            if urls::is_trusted_page(&request.uri().to_string()) {
                let _ = ipc.send_event(AppEvent::Page(request.into_body()));
            }
        })
        .with_navigation_handler(|url| follow(&url))
        .with_new_window_req_handler(move |url, _| {
            // O app tem uma janela só: links do YouTube abrem nela mesma.
            if follow(&url) {
                let _ = popup.send_event(AppEvent::Load(url));
            }
            NewWindowResponse::Deny
        })
        .with_permission_handler(|kind| match kind {
            // O WebView2 pergunta antes de liberar.
            PermissionKind::Microphone | PermissionKind::Camera | PermissionKind::ClipboardRead => {
                PermissionResponse::Default
            }
            PermissionKind::Autoplay => PermissionResponse::Allow,
            _ => PermissionResponse::Deny,
        })
        .with_download_started_handler(|_, path| urls::is_safe_download(path))
        .with_document_title_changed_handler(move |t| {
            let _ = title.send_event(AppEvent::Title(t));
        })
        .with_on_page_load_handler(move |event, _| {
            let _ = page.send_event(match event {
                PageLoadEvent::Started => AppEvent::PageStarted,
                PageLoadEvent::Finished => AppEvent::PageFinished,
            });
        });

    // O YouTube segue o tema do sistema por padrão; aqui o "sistema" é sempre
    // escuro. Quem escolher o tema claro no menu do YouTube continua com ele.
    #[cfg(windows)]
    let builder = {
        use wry::WebViewBuilderExtWindows;
        builder
            .with_theme(wry::Theme::Dark)
            .with_additional_browser_args(BROWSER_ARGS)
    };

    #[cfg(not(target_os = "linux"))]
    return builder.build(window);
    #[cfg(target_os = "linux")]
    {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        builder.build_gtk(window.default_vbox().expect("janela sem vbox"))
    }
}

/// Aplica as regras de navegação; devolve `true` se o link abre no app.
fn follow(url: &str) -> bool {
    match urls::route(url) {
        Route::Internal => true,
        Route::External => {
            if !url::Url::parse(url).is_ok_and(|u| security::open_in_browser(&u)) {
                eprintln!("não foi possível abrir {url}");
            }
            false
        }
        Route::Blocked => false,
    }
}

impl App {
    /// Devolve `true` quando o app deve encerrar.
    fn handle(&mut self, event: Event<AppEvent>) -> bool {
        match event {
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::CloseRequested => {
                    if !self.config.close_to_tray || self.tray.is_none() {
                        return true;
                    }
                    self.hide();
                }
                WindowEvent::Resized(_) => {
                    self.moved = true;
                    self.update_memory();
                }
                WindowEvent::Moved(_) => self.moved = true,
                WindowEvent::Focused(true) => {
                    if let Some(webview) = &self.webview {
                        let _ = webview.focus();
                    }
                }
                _ => {}
            },
            Event::UserEvent(event) => return self.handle_app(event),
            // Durante o evento de tamanho, a janela ainda não se diz maximizada.
            Event::MainEventsCleared if std::mem::take(&mut self.moved) => {
                self.remember_geometry();
            }
            _ => {}
        }
        false
    }

    fn handle_app(&mut self, event: AppEvent) -> bool {
        match event {
            AppEvent::Page(message) => match message.as_str() {
                "fullscreen:on" => self.set_fullscreen(true),
                "fullscreen:off" => self.set_fullscreen(false),
                "playing:on" | "playing:off" => {
                    self.playing = message == "playing:on";
                    if self.playing && self.hold_until.is_some_and(|t| Instant::now() < t) {
                        self.call("holdPaused()");
                    }
                    self.update_memory();
                }
                "editing" => self.editing = true,
                "theme:dark" => titlebar::apply(&self.window, true),
                "theme:light" => titlebar::apply(&self.window, false),
                "key:fullscreen" => {
                    let on = self.window.fullscreen().is_none();
                    if !on {
                        self.call("exitFullscreen()");
                    }
                    self.set_fullscreen(on);
                }
                "key:mini" => self.toggle_mini(),
                "key:open-link" => self.open_copied_link(),
                other => {
                    if let Some(t) = other.strip_prefix("time:") {
                        self.video_time = t.parse().unwrap_or(0);
                    } else if let Some(json) = other.strip_prefix("watching:") {
                        self.set_watching(Watching::parse(json));
                    }
                }
            },
            AppEvent::PageStarted => {
                self.playing = false;
                self.editing = false;
                self.video_time = 0;
                self.set_watching(None);
                self.set_fullscreen(false);
            }
            AppEvent::PageFinished => {
                if self.before_mini.is_some() {
                    if self.on_video_page() {
                        self.call("mini(true)");
                    } else {
                        self.toggle_mini();
                    }
                }
            }
            AppEvent::Title(title) => {
                // A janela se chama sempre "YouTube"; o vídeo aparece só na dica da bandeja.
                let title = if title.is_empty() {
                    "YouTube".to_owned()
                } else {
                    title
                };
                if let Some(tray) = &self.tray {
                    // O Windows aceita no máximo 127 caracteres na dica.
                    let tip: String = title.chars().take(60).collect();
                    let _ = tray.icon.set_tooltip(Some(tip));
                }
            }
            AppEvent::Load(url) => self.load(&url),
            AppEvent::TrayClick => self.show(),
            AppEvent::Instance(message) => match message.as_str() {
                "quit" => return true,
                other => {
                    if let Some(url) = urls::youtube_link(other) {
                        self.load(&url);
                    }
                    self.show();
                }
            },
            AppEvent::Menu(id) => match id.as_str() {
                tray::OPEN => self.show(),
                // Hibernando, não há o que tocar: mostra a janela e recarrega o vídeo.
                tray::PLAY | tray::NEXT if self.webview.is_none() => {
                    self.keep_paused = false;
                    self.show();
                }
                tray::PLAY => {
                    self.hold_until = None;
                    self.call("playPause()");
                }
                tray::NEXT => self.call("next()"),
                tray::MINI => {
                    self.show();
                    self.toggle_mini();
                }
                tray::LINK => self.open_copied_link(),
                tray::ON_TOP => {
                    self.config.always_on_top =
                        self.tray.as_ref().is_some_and(|t| t.on_top.is_checked());
                    self.window
                        .set_always_on_top(self.config.always_on_top || self.before_mini.is_some());
                    self.save_config();
                }
                tray::CLOSE_TO_TRAY => {
                    self.config.close_to_tray = self
                        .tray
                        .as_ref()
                        .is_some_and(|t| t.close_to_tray.is_checked());
                    self.save_config();
                }
                tray::DISCORD => self.toggle_discord(),
                tray::QUIT => return true,
                _ => {}
            },
        }
        false
    }

    fn call(&self, js: &str) {
        if let Some(webview) = &self.webview {
            let _ = webview.evaluate_script(&format!("window.__ytapp?.{js}"));
        }
    }

    fn set_watching(&mut self, watching: Option<Watching>) {
        if self.watching != watching {
            self.watching = watching;
            self.update_discord();
        }
    }

    fn toggle_discord(&mut self) {
        let mut on = self.tray.as_ref().is_some_and(|t| t.discord.is_checked());
        if on && self.discord.is_none() {
            // Primeira vez: usa o identificador que a pessoa acabou de copiar.
            let copied = clipboard_text().unwrap_or_default();
            if let Some(id) = discord::app_id(&copied) {
                self.config.discord_app_id = id.to_owned();
                self.discord = Discord::start(id);
            } else {
                on = false;
                message(
                    "Para mostrar o vídeo no Discord:\n\n\
                     1. Crie um app em discord.com/developers/applications. O nome dele aparece no seu perfil.\n\
                     2. Copie o \"Application ID\".\n\
                     3. Clique de novo em \"Mostrar no Discord\".\n\n\
                     O ID fica salvo só neste PC.",
                    false,
                );
                if let Some(tray) = &self.tray {
                    tray.discord.set_checked(false);
                }
            }
        }
        self.config.discord = on;
        self.update_discord();
        self.save_config();
    }

    fn update_discord(&self) {
        if let Some(discord) = &self.discord {
            discord.show(self.watching.as_ref().filter(|_| self.config.discord));
        }
    }

    fn load(&mut self, url: &str) {
        self.keep_paused = false;
        self.hold_until = None;
        match &self.webview {
            Some(webview) => {
                if let Err(e) = webview.load_url(url) {
                    eprintln!("falha ao abrir {url}: {e}");
                }
            }
            None => {
                self.resume_url = url.to_owned();
                self.wake();
            }
        }
    }

    /// Fecha a página e, com ela, todos os processos do WebView2.
    fn hibernate(&mut self) {
        self.hibernate_at = None;
        let Some(url) = self.webview.as_ref().and_then(|w| w.url().ok()) else {
            return;
        };
        if self.playing || self.editing || self.before_mini.is_some() || !urls::can_unload(&url) {
            return;
        }
        self.resume_url = urls::resume_at(&url, self.video_time);
        self.webview = None;
        self.set_watching(None);
        self.keep_paused = urls::is_video_page(&self.resume_url);
    }

    fn wake(&mut self) {
        if self.webview.is_some() {
            return;
        }
        match create_webview(
            &self.proxy,
            &self.window,
            &mut self.context,
            &self.resume_url,
        ) {
            Ok(webview) => {
                self.webview = Some(webview);
                // O player do YouTube tenta tocar mais de uma vez ao carregar.
                self.hold_until = std::mem::take(&mut self.keep_paused)
                    .then(|| Instant::now() + Duration::from_secs(20));
            }
            Err(e) => fatal(&format!("Não foi possível reabrir a página: {e}")),
        }
    }

    fn on_video_page(&self) -> bool {
        self.webview
            .as_ref()
            .and_then(|w| w.url().ok())
            .is_some_and(|u| urls::is_video_page(&u))
    }

    fn show(&mut self) {
        self.window.set_visible(true);
        self.window.set_minimized(false);
        self.wake();
        self.set_page_visible(true);
        self.window.set_focus();
        self.update_memory();
    }

    /// Esconde na bandeja. O áudio continua se algo estiver tocando.
    fn hide(&mut self) {
        self.call("exitFullscreen()");
        self.set_fullscreen(false);
        self.save_config();
        self.set_page_visible(false);
        self.window.set_visible(false);
        self.update_memory();
    }

    fn set_page_visible(&self, visible: bool) {
        if let Some(webview) = &self.webview {
            let _ = webview.set_visible(visible);
        }
    }

    fn set_fullscreen(&self, on: bool) {
        if self.window.fullscreen().is_some() != on {
            self.window
                .set_fullscreen(on.then_some(Fullscreen::Borderless(None)));
        }
    }

    fn toggle_mini(&mut self) {
        if let Some((size, position, maximized)) = self.before_mini.take() {
            self.call("mini(false)");
            self.window.set_always_on_top(self.config.always_on_top);
            self.window.set_inner_size(size);
            if let Some(p) = position {
                self.window.set_outer_position(p);
            }
            self.window.set_maximized(maximized);
            return;
        }
        if !self.on_video_page() {
            return;
        }
        self.call("exitFullscreen()");
        self.set_fullscreen(false);
        let maximized = self.window.is_maximized();
        // Marcado antes de redimensionar, para não gravar o tamanho mini.
        self.before_mini = Some((
            PhysicalSize::new(self.config.width, self.config.height),
            self.config
                .position
                .map(|(x, y)| PhysicalPosition::new(x, y)),
            maximized,
        ));
        self.window.set_maximized(false);
        self.window.set_always_on_top(true);
        let size: PhysicalSize<u32> =
            LogicalSize::new(480.0, 270.0).to_physical(self.window.scale_factor());
        self.window.set_inner_size(size);
        if let Some(m) = self.window.current_monitor() {
            let margin = (64.0 * self.window.scale_factor()) as i32;
            self.window.set_outer_position(PhysicalPosition::new(
                m.position().x + m.size().width as i32 - size.width as i32 - margin / 2,
                m.position().y + m.size().height as i32 - size.height as i32 - margin * 3 / 2,
            ));
        }
        self.call("mini(true)");
    }

    fn open_copied_link(&mut self) {
        if let Some(url) = clipboard_text().and_then(|t| urls::youtube_link(&t)) {
            self.load(&url);
            self.show();
        }
    }

    /// Fora de vista e sem nada tocando, pede ao motor para devolver memória.
    fn update_memory(&mut self) {
        let hidden = !self.window.is_visible() || self.window.is_minimized();
        let low = hidden && !self.playing;
        if !hidden {
            self.wake();
        }
        if low == self.low_memory {
            return;
        }
        self.low_memory = low;
        self.hibernate_at = None;
        if low {
            self.call("reportTime()");
            if self.config.hibernate_seconds > 0 {
                self.hibernate_at =
                    Some(Instant::now() + Duration::from_secs(self.config.hibernate_seconds));
            }
        }
        #[cfg(windows)]
        if let Some(webview) = &self.webview {
            use wry::{MemoryUsageLevel, WebViewExtWindows};
            let _ = webview.set_memory_usage_level(if low {
                MemoryUsageLevel::Low
            } else {
                MemoryUsageLevel::Normal
            });
        }
    }

    fn remember_geometry(&mut self) {
        if self.before_mini.is_some()
            || self.window.is_minimized()
            || !self.window.is_visible()
            || self.window.fullscreen().is_some()
        {
            return;
        }
        self.config.maximized = self.window.is_maximized();
        if self.config.maximized {
            return;
        }
        let size = self.window.inner_size();
        if size.width > 0 && size.height > 0 {
            (self.config.width, self.config.height) = (size.width, size.height);
        }
        self.config.position = self.window.outer_position().ok().map(|p| (p.x, p.y));
    }

    fn save_config(&self) {
        if let Err(e) = self.config.save(&self.config_path) {
            eprintln!("não foi possível salvar as preferências: {e}");
        }
    }
}

fn home() -> String {
    #[cfg(debug_assertions)]
    if let Ok(origin) = std::env::var("YOUTUBE_TEST_ORIGIN") {
        return origin + "/";
    }
    urls::HOME.to_owned()
}

fn data_dir() -> Res<PathBuf> {
    #[cfg(windows)]
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")));
    Ok(base
        .ok_or("pasta de dados do usuário não encontrada")?
        .join("YouTube"))
}

fn clipboard_text() -> Option<String> {
    arboard::Clipboard::new()
        .and_then(|mut c| c.get_text())
        .ok()
}

fn fatal(text: &str) {
    message(
        &format!(
            "{text}\n\nSe o WebView2 não estiver instalado, baixe em:\nhttps://developer.microsoft.com/microsoft-edge/webview2/"
        ),
        true,
    );
}

#[cfg(windows)]
fn message(text: &str, error: bool) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        MB_ICONERROR, MB_ICONINFORMATION, MB_OK, MB_SETFOREGROUND, MessageBoxW,
    };
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (text, title) = (wide(text), wide("YouTube"));
    let icon = if error {
        MB_ICONERROR
    } else {
        MB_ICONINFORMATION
    };
    // SAFETY: as duas strings terminam em zero e vivem até o fim da chamada.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_SETFOREGROUND | icon,
        )
    };
}

#[cfg(not(windows))]
fn message(text: &str, _error: bool) {
    eprintln!("YouTube: {text}");
}
