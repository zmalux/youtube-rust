//! Barra de título na cor da página, sem texto.
//! A barra continua sendo a do Windows: arrastar, encaixar e os botões não mudam.

use tao::window::Window;

#[cfg(windows)]
pub fn apply(window: &Window, dark: bool) {
    use std::ffi::c_void;
    use tao::platform::windows::WindowExtWindows;
    use windows_sys::Win32::{
        Graphics::Dwm::{
            DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR,
            DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute,
        },
        UI::Controls::{SetWindowThemeAttribute, WTA_NONCLIENT, WTA_OPTIONS, WTNCA_NODRAWCAPTION},
    };

    let hwnd = window.hwnd() as *mut c_void;
    // Formato 0x00BBGGRR. São os fundos dos temas escuro e claro do YouTube.
    let (caption, border): (u32, u32) = if dark {
        (0x000F_0F0F, 0x0030_3030)
    } else {
        (0x00FF_FFFF, 0x00D0_D0D0)
    };
    let hide = WTNCA_NODRAWCAPTION;
    let options = WTA_OPTIONS {
        dwFlags: hide,
        dwMask: hide,
    };
    // SAFETY: `hwnd` é uma janela viva desta thread, e cada ponteiro aponta para
    // um valor local do tamanho informado. As cores exigem Windows 11; no
    // Windows 10 a chamada falha sem efeito e fica só o modo escuro.
    unsafe {
        SetWindowThemeAttribute(
            hwnd,
            WTA_NONCLIENT,
            (&raw const options).cast(),
            size_of::<WTA_OPTIONS>() as u32,
        );
        for (attribute, value) in [
            (DWMWA_USE_IMMERSIVE_DARK_MODE, u32::from(dark)),
            (DWMWA_CAPTION_COLOR, caption),
            (DWMWA_TEXT_COLOR, caption),
            (DWMWA_BORDER_COLOR, border),
        ] {
            DwmSetWindowAttribute(hwnd, attribute as u32, (&raw const value).cast(), 4);
        }
    }
}

#[cfg(not(windows))]
pub fn apply(_: &Window, _: bool) {}
