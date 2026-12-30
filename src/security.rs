//! Proteções do próprio processo, aplicadas antes de qualquer outra coisa.

/// Fecha caminhos comuns para rodar código de outra origem dentro do app.
/// Falhas são ignoradas: uma proteção que o Windows não tem não impede o uso.
#[cfg(windows)]
pub fn harden() {
    use windows_sys::Win32::System::{
        LibraryLoader::{
            LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, SetDefaultDllDirectories, SetDllDirectoryW,
        },
        Threading::{
            ProcessDynamicCodePolicy, ProcessExtensionPointDisablePolicy, ProcessImageLoadPolicy,
            SetProcessMitigationPolicy,
        },
    };

    // Estas variáveis trocam o motor do WebView2 ou abrem a porta de depuração,
    // por onde outro programa leria a sessão do YouTube e controlaria a página.
    #[cfg(not(debug_assertions))]
    for (name, _) in std::env::vars_os() {
        if name
            .to_string_lossy()
            .to_ascii_uppercase()
            .starts_with("WEBVIEW2_")
        {
            // SAFETY: é o início de `main`, com uma única thread.
            unsafe { std::env::remove_var(&name) };
        }
    }

    // Cada política é um campo de bits de 32 bits.
    let policies = [
        // Sem DLLs vindas da rede ou de pastas de baixa confiança, e com
        // preferência para as do System32.
        (ProcessImageLoadPolicy, 0b111_u32),
        // Sem as DLLs que o Windows carregaria por AppInit, ganchos globais e afins.
        (ProcessExtensionPointDisablePolicy, 0b1),
        // Sem criar nem alterar código em memória. Vale só para este processo; o
        // JavaScript roda nos processos do WebView2, que têm a sandbox do Chromium.
        (ProcessDynamicCodePolicy, 0b1),
    ];
    // SAFETY: a string termina em zero, e cada política aponta para um `u32`
    // vivo, com o tamanho informado.
    unsafe {
        SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_DEFAULT_DIRS);
        SetDllDirectoryW([0_u16].as_ptr());
        for (policy, flags) in policies {
            SetProcessMitigationPolicy(policy, (&raw const flags).cast(), size_of::<u32>());
        }
    }
}

#[cfg(not(windows))]
pub fn harden() {}

/// Abre um link no navegador padrão. Só recebe links que passaram por
/// `urls::route`, e o endereço nunca passa por um interpretador de comandos.
#[cfg(windows)]
pub fn open_in_browser(url: &url::Url) -> bool {
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};

    if !matches!(url.scheme(), "http" | "https") {
        return false;
    }
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (verb, target) = (wide("open"), wide(url.as_str()));
    // SAFETY: as strings terminam em zero e vivem até o fim da chamada.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    result as isize > 32
}

#[cfg(not(windows))]
pub fn open_in_browser(url: &url::Url) -> bool {
    matches!(url.scheme(), "http" | "https") && open::that_detached(url.as_str()).is_ok()
}
