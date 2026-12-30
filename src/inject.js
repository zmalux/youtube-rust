// Roda em cada página, antes dos scripts do site. Só avisa o app sobre
// tela cheia, reprodução e atalhos, e aplica o visual do mini-player.
(() => {
  if (window.top !== window || window.__ytapp) return;
  const send = (m) => window.ipc.postMessage(m);

  const css = `
    html.tr-mini, html.tr-mini body { overflow: hidden !important; background: #000 !important; }
    html.tr-mini #masthead-container, html.tr-mini #guide, html.tr-mini tp-yt-app-drawer,
    html.tr-mini ytd-mini-guide-renderer, html.tr-mini #secondary, html.tr-mini #below,
    html.tr-mini #comments, html.tr-mini #chat-container { display: none !important; }
    html.tr-mini #movie_player { position: fixed !important; inset: 0 !important;
      width: 100vw !important; height: 100vh !important; z-index: 2147483000 !important;
      border-radius: 0 !important; background: #000 !important; }
    html.tr-mini #movie_player video { left: 0 !important; top: 0 !important;
      width: 100vw !important; height: 100vh !important; object-fit: contain !important; }`;

  // `navigator.userActivation` não serve: os scripts do próprio app a ativam.
  let touched = false;
  for (const e of ["pointerdown", "keydown"])
    window.addEventListener(e, (ev) => { touched ||= ev.isTrusted; }, true);

  const video = () =>
    document.querySelector("#movie_player video") || document.querySelector("video");

  Object.defineProperty(window, "__ytapp", {
    value: Object.freeze({
      mini(on) {
        if (on && !document.getElementById("tr-style")) {
          const style = document.createElement("style");
          style.id = "tr-style";
          style.textContent = css;
          document.head.appendChild(style);
        }
        document.documentElement.classList.toggle("tr-mini", on);
        window.dispatchEvent(new Event("resize"));
      },
      playPause() {
        const v = video();
        if (v) v.paused ? v.play() : v.pause();
      },
      // Depois de hibernar, segura o autoplay até a pessoa clicar em algo.
      holdPaused() {
        if (!touched) video()?.pause();
      },
      next() {
        document.querySelector(".ytp-next-button")?.click();
      },
      reportTime() {
        send("time:" + Math.floor(video()?.currentTime || 0));
      },
      exitFullscreen() {
        if (document.fullscreenElement) document.exitFullscreen();
      },
    }),
  });

  document.addEventListener("fullscreenchange", () =>
    send(document.fullscreenElement ? "fullscreen:on" : "fullscreen:off"));

  // As prévias ao passar o mouse também contam: enquanto algo toca, não há economia.
  const report = () =>
    send([...document.querySelectorAll("video")].some((v) => !v.paused && !v.ended)
      ? "playing:on" : "playing:off");
  for (const e of ["play", "pause", "ended", "emptied"])
    document.addEventListener(e, report, true);

  // Vídeo tocando, para o Discord. Anúncios, vídeos privados e não listados
  // nunca são informados.
  const nowWatching = () => {
    const player = ["#movie_player", "#shorts-player"]
      .map((s) => document.querySelector(s))
      .find((p) => { const v = p?.querySelector("video"); return v && !v.paused && !v.ended; });
    if (!player || player.classList.contains("ad-showing")) return null;
    const data = player.getVideoData?.();
    const info = player.getPlayerResponse?.();
    const details = info?.videoDetails;
    const format = info?.microformat?.playerMicroformatRenderer;
    if (!data?.video_id || details?.videoId !== data.video_id) return null;
    if (details.isPrivate || !format || format.isUnlisted) return null;
    const v = player.querySelector("video");
    return {
      id: data.video_id, title: String(data.title || ""), channel: String(data.author || ""),
      position: v.currentTime, duration: Number.isFinite(v.duration) ? v.duration : 0,
      rate: v.playbackRate, live: Boolean(data.isLive), music: format.category === "Music",
    };
  };
  let last = null, lastAt = 0, timer;
  const reportWatching = () => {
    const now = nowWatching(), at = performance.now();
    const same = now === last || (now && last && now.id === last.id && now.title === last.title
      && now.rate === last.rate && now.duration === last.duration
      && Math.abs(last.position + (at - lastAt) / 1000 * last.rate - now.position) < 2);
    if (same) return;
    last = now; lastAt = at;
    send("watching:" + JSON.stringify(now));
  };
  const later = () => { clearTimeout(timer); timer = setTimeout(reportWatching, 700); };
  for (const e of ["playing", "pause", "ended", "emptied", "seeked", "ratechange",
    "durationchange", "yt-navigate-finish", "yt-page-data-updated"])
    document.addEventListener(e, later, true);

  // Um comentário sendo escrito impede que a página seja descarregada.
  document.addEventListener("input", (e) => {
    if (e.target.isContentEditable) send("editing");
  }, true);

  // O YouTube marca o tema escuro com <html dark>; a barra da janela acompanha.
  const theme = () =>
    send(document.documentElement.hasAttribute("dark") ? "theme:dark" : "theme:light");
  if (location.hostname === "www.youtube.com")
    document.addEventListener("DOMContentLoaded", () => {
      theme();
      new MutationObserver(theme).observe(document.documentElement,
        { attributes: true, attributeFilter: ["dark"] });
    });

  window.addEventListener("keydown", (e) => {
    if (!e.isTrusted) return;
    let m;
    if (e.key === "F11") m = "key:fullscreen";
    else if (e.ctrlKey && e.shiftKey && e.code === "KeyM") m = "key:mini";
    else if (e.ctrlKey && e.shiftKey && e.code === "KeyO") m = "key:open-link";
    else return;
    e.preventDefault();
    e.stopImmediatePropagation();
    if (!e.repeat) send(m);
  }, true);
})();
