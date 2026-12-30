//! Ícone e menu da bandeja do sistema.

use tray_icon::{
    Icon, TrayIcon, TrayIconBuilder,
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
};

pub const OPEN: &str = "open";
pub const PLAY: &str = "play";
pub const NEXT: &str = "next";
pub const MINI: &str = "mini";
pub const LINK: &str = "link";
pub const ON_TOP: &str = "on-top";
pub const CLOSE_TO_TRAY: &str = "close-to-tray";
pub const DISCORD: &str = "discord";
pub const QUIT: &str = "quit";

pub struct Tray {
    pub icon: TrayIcon,
    pub on_top: CheckMenuItem,
    pub close_to_tray: CheckMenuItem,
    pub discord: CheckMenuItem,
}

pub fn build(
    rgba: Vec<u8>,
    size: (u32, u32),
    on_top: bool,
    close_to_tray: bool,
    discord: bool,
) -> Result<Tray, Box<dyn std::error::Error>> {
    let item = |id: &str, text: &str| MenuItem::with_id(id, text, true, None);
    let on_top = CheckMenuItem::with_id(ON_TOP, "Sempre no topo", true, on_top, None);
    let close_to_tray = CheckMenuItem::with_id(
        CLOSE_TO_TRAY,
        "Continuar na bandeja ao fechar",
        true,
        close_to_tray,
        None,
    );
    let discord = CheckMenuItem::with_id(DISCORD, "Mostrar no Discord", true, discord, None);
    let menu = Menu::new();
    menu.append_items(&[
        &item(OPEN, "Abrir YouTube"),
        &PredefinedMenuItem::separator(),
        &item(PLAY, "Reproduzir/Pausar"),
        &item(NEXT, "Próximo vídeo"),
        &item(MINI, "Mini-player\tCtrl+Shift+M"),
        &item(LINK, "Abrir link copiado\tCtrl+Shift+O"),
        &PredefinedMenuItem::separator(),
        &on_top,
        &close_to_tray,
        &discord,
        &PredefinedMenuItem::separator(),
        &item(QUIT, "Sair"),
    ])?;
    let icon = TrayIconBuilder::new()
        .with_tooltip("YouTube")
        .with_icon(Icon::from_rgba(rgba, size.0, size.1)?)
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()?;
    Ok(Tray {
        icon,
        on_top,
        close_to_tray,
        discord,
    })
}
