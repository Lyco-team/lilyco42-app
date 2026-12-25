#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod lyrics_overlay;
mod magpie;
mod system_media;
mod tray;
mod updater;

use lilyco_webview_core::Manifest;
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::Cursor;
use std::path::PathBuf;
use std::process::Command;
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::{Icon, WindowBuilder},
};
use url::Url;
use wry::{WebContext, WebViewBuilder};

const EMBEDDED_MANIFEST: &str = include_str!("../app.toml");
const EMBEDDED_ICON_PNG: &[u8] = include_bytes!("../assets/lilyco-icon.png");
const EXTERNAL_CHECKOUT_HOSTS: &[&str] = &[
    "openapi.alipay.com",
    "excashier.alipay.com",
    "mclient.alipay.com",
    "afdian.com",
    "www.afdian.com",
    "afdian.net",
    "www.afdian.net",
    "checkout.stripe.com",
];

const BRIDGE_INIT_SCRIPT: &str = r#"(function(){
  var origin = window.location.origin || "";
  if (origin !== "https://lilyco42.top" && !origin.endsWith(".lilyco42.top")) return;
  if (window.LilycoNative) return;
  var pending = Object.create(null);
  var seq = 0;
  window.__lilycoNativeResolve = function(id, ok, data) {
    var cb = pending[id];
    if (!cb) return;
    delete pending[id];
    if (ok) cb.resolve(data); else cb.reject(new Error(String(data || "native error")));
  };
  function call(action, payload) {
    return new Promise(function(resolve, reject) {
      var id = "req_" + (++seq);
      pending[id] = { resolve: resolve, reject: reject };
      window.ipc.postMessage(JSON.stringify({ id: id, action: action, payload: payload || null }));
    });
  }
  window.LilycoNative = Object.freeze({
    version: "0.5.2",
    getMagpieStatus: function() { return call("magpie_status", null); },
    syncMagpie: function(cfg) { return call("magpie_sync", cfg); },
    openMagpie: function(opts) { return call("magpie_open", opts || null); },
    listAgents: function() { return call("magpie_list_agents", null); },
    switchAgent: function(cfg) { return call("magpie_switch_agent", cfg); },
    openLyricsOverlay: function() { return call("lyrics_open", null); },
    closeLyricsOverlay: function() { return call("lyrics_close", null); },
    toggleLyricsOverlay: function() { return call("lyrics_toggle", null); },
    setLyricsLock: function(locked) { return call("lyrics_set_lock", { locked: !!locked }); },
    getLyricsStatus: function() { return call("lyrics_status", null); }
  });
  // IMPORTANT: Never define window.lxmnNative here! music.lilyco42.top treats
  // Boolean(window.lxmnNative) as Electron and bypasses cross-origin <audio> fallback.
  // Instead, observe music.lilyco42.top cleanly as a standard browser WebView and
  // sync playback/lyrics via DOM + <audio> (or structured media-bridge.ts when present).
  if (origin === "https://music.lilyco42.top") {
    document.addEventListener("click", function(ev) {
      var btn = ev.target && ev.target.closest ? ev.target.closest("button") : null;
      if (!btn) return;
      var label = (btn.getAttribute("aria-label") || btn.getAttribute("title") || btn.textContent || "").trim();
      if (label === "桌面歌词" || label === "歌词" || label === "词" || label === "Lyrics") {
        // Let music.lilyco42.top run its own toggleLyric() so it fetches lyrics automatically,
        // while also toggling our native always-on-top desktop lyrics window.
        call("lyrics_toggle", null).catch(function(){});
      }
    }, true);
    var lastSent = "";
    window.setInterval(function() {
      // If upgraded media-bridge.ts is active, it already posts full structured media_state.
      if (window.__LYCO_MEDIA_CONTROL__) return;
      var a = document.querySelector("audio");
      var footer = document.querySelector("footer.music-bar, footer");
      var titleEl = footer ? footer.querySelector(".bar-info span.truncate, .bar-info div > div:first-child > span") : null;
      var artistEl = footer ? footer.querySelector(".bar-info div > div:nth-child(2)") : null;
      var title = titleEl ? (titleEl.textContent || "").trim() : "";
      var artist = artistEl ? (artistEl.textContent || "").trim() : "";
      if (title === "未在播放" || title === "Not playing") title = "";
      if (artist === "点击歌曲开始播放") artist = "";
      var activeLine = "";
      var nextLine = "";
      // Read active lyric line from either the PlayBar floating panel or full Player page
      var panelLines = footer ? footer.querySelectorAll("div.absolute p") : [];
      if (panelLines && panelLines.length) {
        for (var i = 0; i < panelLines.length; i++) {
          var cls = panelLines[i].className || "";
          if (cls.indexOf("font-semibold") >= 0 || cls.indexOf("text-ncm-accent") >= 0) {
            activeLine = (panelLines[i].textContent || "").trim();
            if (panelLines[i + 1]) nextLine = (panelLines[i + 1].textContent || "").trim();
            break;
          }
        }
      }
      if (!activeLine) {
        var playerActive = document.querySelector(".track-page [data-lyric-active='true'], .track-page .text-white.font-semibold, .track-page .scale-105");
        if (playerActive) {
          activeLine = (playerActive.textContent || "").trim();
          var sib = playerActive.nextElementSibling;
          if (sib) nextLine = (sib.textContent || "").trim();
        }
      }
      if (activeLine === "暂无歌词" || activeLine === "·") activeLine = "";
      var payload = {
        title: title,
        artist: artist,
        playing: a ? !a.paused : false,
        currentTime: a && Number.isFinite(a.currentTime) ? a.currentTime : 0,
        duration: a && Number.isFinite(a.duration) ? a.duration : 0,
        line: activeLine,
        next_line: nextLine
      };
      var sig = payload.title + "|" + payload.artist + "|" + payload.playing + "|" + payload.line + "|" + payload.next_line + "|" + Math.floor(payload.currentTime);
      if (sig === lastSent) return;
      lastSent = sig;
      try { window.ipc.postMessage(JSON.stringify({ type: "media_state", payload: payload })); } catch (e) {}
    }, 250);
  }
})();"#;

enum UserEvent {
    Navigate(String),
    UpdateAvailable(updater::UpdateNotice),
    BridgeReply(String),
    MediaState(lyrics_overlay::MediaStatePayload),
    LyricsAction {
        id: String,
        action: String,
        payload: Value,
    },
    OverlayCmd(lyrics_overlay::OverlayCommand),
    TrayCmd(tray::TrayAction),
    MediaControl(&'static str),
}

#[derive(Debug, Deserialize)]
struct MediaStateEnvelope {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    payload: lyrics_overlay::MediaStatePayload,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct IpcMessage {
    id: String,
    action: String,
    #[serde(default)]
    payload: Value,
}

fn allows_local_magpie(raw: &str) -> bool {
    let Ok(parsed) = Url::parse(raw) else {
        return false;
    };
    if parsed.scheme() != "http" || !parsed.username().is_empty() || parsed.password().is_some() {
        return false;
    }
    matches!(parsed.host_str(), Some("127.0.0.1" | "localhost"))
        && parsed.port_or_known_default() == Some(3425)
}

fn allows_external_checkout(raw: &str) -> bool {
    let Ok(parsed) = Url::parse(raw) else {
        return false;
    };
    if parsed.scheme() != "https" || !parsed.username().is_empty() || parsed.password().is_some() {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    EXTERNAL_CHECKOUT_HOSTS
        .iter()
        .any(|allowed| host.eq_ignore_ascii_case(allowed))
}

fn open_in_system_browser(url: &str) {
    #[cfg(target_os = "linux")]
    let _ = Command::new("xdg-open").arg(url).spawn();
    #[cfg(target_os = "macos")]
    let _ = Command::new("open").arg(url).spawn();
    #[cfg(target_os = "windows")]
    let _ = Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", url])
        .spawn();
}

fn load_window_icon() -> Option<Icon> {
    let mut decoder = png::Decoder::new(Cursor::new(EMBEDDED_ICON_PNG));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let bytes = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => bytes.to_vec(),
        png::ColorType::Rgb => bytes
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|rgb| [rgb[0], rgb[1], rgb[2], 255])
            .collect(),
        _ => return None,
    };
    Icon::from_rgba(rgba, info.width, info.height).ok()
}

fn app_data_root() -> Option<PathBuf> {
    std::env::var_os("LILYCO_WEBVIEW_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("LOCALAPPDATA")
                .or_else(|| std::env::var_os("HOME"))
                .or_else(|| std::env::var_os("USERPROFILE"))
                .map(|p| PathBuf::from(p).join(".lilyco-webview"))
        })
}

fn profile_dir(app_id: &str) -> Option<PathBuf> {
    let dir = app_data_root()?.join("profiles").join(app_id);
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

fn update_cache_dir(app_id: &str) -> Option<PathBuf> {
    let dir = app_data_root()?.join("update-cache").join(app_id);
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

fn format_bridge_callback(id: &str, ok: bool, data: &Value) -> Option<String> {
    if id.is_empty()
        || id.len() > 64
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return None;
    }
    let id_json = serde_json::to_string(id).ok()?;
    let data_json = serde_json::to_string(data).ok()?;
    let ok_lit = if ok { "true" } else { "false" };
    Some(format!(
        "window.__lilycoNativeResolve && window.__lilycoNativeResolve({id_json}, {ok_lit}, {data_json});"
    ))
}

struct IpcOutcome {
    reply_js: String,
    navigate_to: Option<String>,
}

fn parse_media_state_envelope(raw: &str) -> Option<lyrics_overlay::MediaStatePayload> {
    let env: MediaStateEnvelope = serde_json::from_str(raw).ok()?;
    if env.kind != "media_state" {
        return None;
    }
    Some(env.payload)
}

fn is_lyrics_action(action: &str) -> bool {
    matches!(
        action,
        "lyrics_open" | "lyrics_close" | "lyrics_toggle" | "lyrics_set_lock" | "lyrics_status"
    )
}

fn dispatch_ipc(raw: &str, data_root: Option<&std::path::Path>) -> Option<IpcOutcome> {
    let msg: IpcMessage = serde_json::from_str(raw).ok()?;
    let mut navigate_to = None;
    let (ok, val) = match msg.action.as_str() {
        "magpie_status" => {
            let st = magpie::inspect_status(data_root);
            (true, serde_json::to_value(st).unwrap_or_else(|_| json!({})))
        }
        "magpie_sync" => match serde_json::from_value::<magpie::SyncRequest>(msg.payload) {
            Ok(req) => match magpie::sync_provider(&req, data_root, true) {
                Ok(res) => (
                    true,
                    serde_json::to_value(res).unwrap_or_else(|_| json!({})),
                ),
                Err(err) => (false, Value::String(err.to_string())),
            },
            Err(err) => (false, Value::String(format!("invalid payload: {err}"))),
        },
        "magpie_open" => {
            let external = msg
                .payload
                .get("external")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            match magpie::ensure_magpie_running(data_root) {
                Ok(true) => {
                    if external {
                        open_in_system_browser(magpie::MAGPIE_WEB_URL);
                    } else {
                        navigate_to = Some(magpie::MAGPIE_WEB_URL.to_string());
                    }
                    (
                        true,
                        json!({ "ok": true, "web_url": magpie::MAGPIE_WEB_URL, "external": external }),
                    )
                }
                Ok(false) => (
                    false,
                    Value::String("magpie binary not found on this machine".into()),
                ),
                Err(err) => (false, Value::String(err.to_string())),
            }
        }
        "magpie_list_agents" => match magpie::list_agents(data_root) {
            Ok(agents) => (
                true,
                serde_json::to_value(agents).unwrap_or_else(|_| json!([])),
            ),
            Err(err) => (false, Value::String(err.to_string())),
        },
        "magpie_switch_agent" => {
            match serde_json::from_value::<magpie::SwitchAgentRequest>(msg.payload) {
                Ok(req) => match magpie::switch_agent(data_root, &req) {
                    Ok(out) => (true, json!({ "ok": true, "output": out })),
                    Err(err) => (false, Value::String(err.to_string())),
                },
                Err(err) => (false, Value::String(format!("invalid payload: {err}"))),
            }
        }
        _ => (false, Value::String("unsupported action".into())),
    };
    let reply_js = format_bridge_callback(&msg.id, ok, &val)?;
    Some(IpcOutcome {
        reply_js,
        navigate_to,
    })
}

fn handle_cli_flags(app_id: &str) -> Option<Result<(), Box<dyn std::error::Error>>> {
    let arg = std::env::args().nth(1)?;
    match arg.as_str() {
        "--version" | "-V" => {
            println!("lilyco42-app {}", env!("CARGO_PKG_VERSION"));
            Some(Ok(()))
        }
        "--check-update" => match updater::check_latest(update_cache_dir(app_id)) {
            Ok(Some(notice)) => {
                println!(
                    "update-available v{} {}",
                    notice.version, notice.download_url
                );
                Some(Ok(()))
            }
            Ok(None) => {
                println!("up-to-date v{}", env!("CARGO_PKG_VERSION"));
                Some(Ok(()))
            }
            Err(err) => Some(Err(Box::new(err))),
        },
        "--magpie-status" => {
            let root = app_data_root();
            let status = magpie::inspect_status(root.as_deref());
            match serde_json::to_string_pretty(&status) {
                Ok(out) => {
                    println!("{out}");
                    Some(Ok(()))
                }
                Err(err) => Some(Err(Box::new(err))),
            }
        }
        "--sync-magpie" => {
            let api_key = std::env::args()
                .nth(2)
                .or_else(|| std::env::var("LILYCO_API_KEY").ok())
                .unwrap_or_default();
            let req = magpie::SyncRequest {
                api_key,
                base_url: std::env::var("LILYCO_BASE_URL").ok(),
                provider_id: None,
                models: None,
            };
            let root = app_data_root();
            match magpie::sync_provider(&req, root.as_deref(), true) {
                Ok(res) => match serde_json::to_string_pretty(&res) {
                    Ok(out) => {
                        println!("{out}");
                        Some(Ok(()))
                    }
                    Err(err) => Some(Err(Box::new(err))),
                },
                Err(err) => Some(Err(Box::new(err))),
            }
        }
        _ => None,
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let m = Manifest::parse(EMBEDDED_MANIFEST)?;
    if let Some(result) = handle_cli_flags(&m.id) {
        return result;
    }

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let nav_proxy = event_loop.create_proxy();
    let update_proxy = event_loop.create_proxy();
    let ipc_proxy = event_loop.create_proxy();
    let cache_dir = update_cache_dir(&m.id);
    std::thread::spawn(move || {
        if let Ok(Some(notice)) = updater::check_latest(cache_dir) {
            let _ = update_proxy.send_event(UserEvent::UpdateAvailable(notice));
        }
    });
    let warmup_root = app_data_root();
    std::thread::spawn(move || {
        let _ = magpie::ensure_magpie_running(warmup_root.as_deref());
    });

    let mut wb = WindowBuilder::new()
        .with_title(&m.name)
        .with_inner_size(LogicalSize::new(m.width, m.height));
    if let Some(icon) = load_window_icon() {
        wb = wb.with_window_icon(Some(icon));
    }
    let window = wb.build(&event_loop)?;

    let nav_policy = m.clone();
    let popup_policy = m.clone();
    let ipc_policy = m.clone();
    let ipc_root = app_data_root();
    let ipc_nav_proxy = event_loop.create_proxy();
    let mut web_context = WebContext::new(profile_dir(&m.id));
    let builder = WebViewBuilder::new_with_web_context(&mut web_context)
        .with_url(&m.entry)
        .with_initialization_script(BRIDGE_INIT_SCRIPT)
        .with_ipc_handler(move |req| {
            let origin = req.uri().to_string();
            if !ipc_policy.allows_navigation(&origin) {
                return;
            }
            if let Some(media) = parse_media_state_envelope(req.body()) {
                let _ = ipc_proxy.send_event(UserEvent::MediaState(media));
                return;
            }
            if let Ok(msg) = serde_json::from_str::<IpcMessage>(req.body()) {
                if is_lyrics_action(&msg.action) {
                    let _ = ipc_proxy.send_event(UserEvent::LyricsAction {
                        id: msg.id,
                        action: msg.action,
                        payload: msg.payload,
                    });
                    return;
                }
            }
            if let Some(outcome) = dispatch_ipc(req.body(), ipc_root.as_deref()) {
                let _ = ipc_proxy.send_event(UserEvent::BridgeReply(outcome.reply_js));
                if let Some(target) = outcome.navigate_to {
                    let _ = ipc_nav_proxy.send_event(UserEvent::Navigate(target));
                }
            }
        })
        .with_navigation_handler(move |url| {
            if nav_policy.allows_navigation(&url) || allows_local_magpie(&url) {
                return true;
            }
            if allows_external_checkout(&url) {
                open_in_system_browser(&url);
            }
            false
        })
        .with_new_window_req_handler(move |url, _| {
            if popup_policy.allows_navigation(&url) || allows_local_magpie(&url) {
                let _ = nav_proxy.send_event(UserEvent::Navigate(url));
            } else if allows_external_checkout(&url) {
                open_in_system_browser(&url);
            }
            wry::NewWindowResponse::Deny
        });

    #[cfg(target_os = "linux")]
    let webview = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        builder.build_gtk(window.default_vbox().ok_or("missing GTK container")?)?
    };
    #[cfg(not(target_os = "linux"))]
    let webview = builder.build(&window)?;

    let base_title = m.name.clone();
    let main_window_id = window.id();
    let overlay_proxy = event_loop.create_proxy();
    let tray_proxy = event_loop.create_proxy();
    let media_proxy = event_loop.create_proxy();
    let _system_tray = tray::SystemTray::try_new(EMBEDDED_ICON_PNG, tray_proxy, UserEvent::TrayCmd);
    let has_tray = _system_tray.is_some();
    let mut system_media =
        system_media::SystemMediaBridge::try_new(&window, media_proxy, UserEvent::MediaControl);
    let mut main_visible = true;
    let mut overlay: Option<lyrics_overlay::LyricsOverlay> = None;
    let mut latest_media = lyrics_overlay::MediaStatePayload::default();

    event_loop.run(move |event, target, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(UserEvent::Navigate(url)) => {
                let _ = webview.load_url(&url);
            }
            Event::UserEvent(UserEvent::UpdateAvailable(notice)) => {
                window.set_title(&format!("{base_title} · 新版本 v{} 可用", notice.version));
            }
            Event::UserEvent(UserEvent::BridgeReply(js)) => {
                let _ = webview.evaluate_script(&js);
            }
            Event::UserEvent(UserEvent::MediaState(raw_media)) => {
                latest_media = raw_media.merged_with_prev(&latest_media);
                if let Some(ov) = overlay.as_ref() {
                    ov.push_state(&latest_media);
                }
                if let Some(sm) = system_media.as_mut() {
                    sm.sync(&latest_media);
                }
            }
            Event::UserEvent(UserEvent::MediaControl(action)) => {
                if let Some(js) = lyrics_overlay::format_media_control_js(action) {
                    let _ = webview.evaluate_script(&js);
                }
            }
            Event::UserEvent(UserEvent::TrayCmd(cmd)) => match cmd {
                tray::TrayAction::ToggleWindow => {
                    main_visible = !main_visible;
                    window.set_visible(main_visible);
                    if main_visible {
                        window.set_focus();
                    }
                }
                tray::TrayAction::ToggleLyrics => {
                    if let Some(ov) = overlay.as_mut() {
                        if ov.is_locked() {
                            ov.set_locked(false);
                        } else {
                            overlay = None;
                        }
                    } else if let Ok(ov) = lyrics_overlay::LyricsOverlay::spawn(
                        target,
                        overlay_proxy.clone(),
                        UserEvent::OverlayCmd,
                        &latest_media,
                    ) {
                        overlay = Some(ov);
                    }
                }
                tray::TrayAction::UnlockLyrics => {
                    if let Some(ov) = overlay.as_mut() {
                        ov.set_locked(false);
                    }
                }
                tray::TrayAction::PlayPause => {
                    if let Some(js) = lyrics_overlay::format_media_control_js("toggle") {
                        let _ = webview.evaluate_script(&js);
                    }
                }
                tray::TrayAction::NextTrack => {
                    if let Some(js) = lyrics_overlay::format_media_control_js("next") {
                        let _ = webview.evaluate_script(&js);
                    }
                }
                tray::TrayAction::Quit => {
                    overlay = None;
                    *flow = ControlFlow::Exit;
                }
            },
            Event::UserEvent(UserEvent::LyricsAction {
                id,
                action,
                payload,
            }) => {
                let (ok, data) = match action.as_str() {
                    "lyrics_open" => {
                        if let Ok(incoming) =
                            serde_json::from_value::<lyrics_overlay::MediaStatePayload>(payload)
                        {
                            latest_media = incoming.merged_with_prev(&latest_media);
                        }
                        if overlay.is_none() {
                            match lyrics_overlay::LyricsOverlay::spawn(
                                target,
                                overlay_proxy.clone(),
                                UserEvent::OverlayCmd,
                                &latest_media,
                            ) {
                                Ok(ov) => overlay = Some(ov),
                                Err(err) => {
                                    if let Some(js) = format_bridge_callback(
                                        &id,
                                        false,
                                        &Value::String(err.to_string()),
                                    ) {
                                        let _ = webview.evaluate_script(&js);
                                    }
                                    return;
                                }
                            }
                        } else if let Some(ov) = overlay.as_ref() {
                            ov.push_state(&latest_media);
                        }
                        (
                            true,
                            json!({ "open": overlay.is_some(), "locked": overlay.as_ref().is_some_and(|o| o.is_locked()) }),
                        )
                    }
                    "lyrics_close" => {
                        overlay = None;
                        (true, json!({ "open": false, "locked": false }))
                    }
                    "lyrics_toggle" => {
                        if let Some(ov) = overlay.as_mut() {
                            if ov.is_locked() {
                                ov.set_locked(false);
                            } else {
                                overlay = None;
                            }
                        } else if let Ok(ov) = lyrics_overlay::LyricsOverlay::spawn(
                            target,
                            overlay_proxy.clone(),
                            UserEvent::OverlayCmd,
                            &latest_media,
                        ) {
                            overlay = Some(ov);
                        }
                        (
                            true,
                            json!({ "open": overlay.is_some(), "locked": overlay.as_ref().is_some_and(|o| o.is_locked()) }),
                        )
                    }
                    "lyrics_set_lock" => {
                        let locked = payload
                            .get("locked")
                            .and_then(Value::as_bool)
                            .unwrap_or(false);
                        if let Some(ov) = overlay.as_mut() {
                            ov.set_locked(locked);
                        }
                        (
                            true,
                            json!({ "open": overlay.is_some(), "locked": overlay.as_ref().is_some_and(|o| o.is_locked()) }),
                        )
                    }
                    "lyrics_status" => (
                        true,
                        json!({ "open": overlay.is_some(), "locked": overlay.as_ref().is_some_and(|o| o.is_locked()) }),
                    ),
                    _ => (false, Value::String("unsupported lyrics action".into())),
                };
                if let Some(js) = format_bridge_callback(&id, ok, &data) {
                    let _ = webview.evaluate_script(&js);
                }
            }
            Event::UserEvent(UserEvent::OverlayCmd(cmd)) => match cmd {
                lyrics_overlay::OverlayCommand::Ready => {
                    if let Some(ov) = overlay.as_ref() {
                        ov.sync_ui_flags();
                        ov.push_state(&latest_media);
                    }
                }
                lyrics_overlay::OverlayCommand::TogglePin => {
                    if let Some(ov) = overlay.as_mut() {
                        ov.toggle_pin();
                    }
                }
                lyrics_overlay::OverlayCommand::Drag => {
                    if let Some(ov) = overlay.as_ref() {
                        ov.drag();
                    }
                }
                lyrics_overlay::OverlayCommand::Lock => {
                    if let Some(ov) = overlay.as_mut() {
                        ov.set_locked(true);
                    }
                }
                lyrics_overlay::OverlayCommand::Close => {
                    overlay = None;
                }
                lyrics_overlay::OverlayCommand::Control { action } => {
                    if let Some(js) = lyrics_overlay::format_media_control_js(&action) {
                        let _ = webview.evaluate_script(&js);
                    }
                }
            },
            Event::WindowEvent {
                window_id,
                event: WindowEvent::CloseRequested,
                ..
            } => {
                if window_id == main_window_id {
                    if has_tray && (latest_media.playing || overlay.is_some()) {
                        main_visible = false;
                        window.set_visible(false);
                    } else {
                        overlay = None;
                        *flow = ControlFlow::Exit;
                    }
                } else if overlay.as_ref().is_some_and(|o| o.id() == window_id) {
                    overlay = None;
                }
            }
            _ => {}
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_manifest_is_valid_and_enforces_origins() {
        let m = Manifest::parse(EMBEDDED_MANIFEST).expect("valid embedded manifest");
        assert_eq!(m.id, "top.lilyco42.portal");
        assert!(m.allows_navigation("https://lilyco42.top/"));
        assert!(m.allows_navigation("https://moji.lilyco42.top/"));
        assert!(m.allows_navigation("https://music.lilyco42.top/"));
        assert!(m.allows_navigation("https://cutout.lilyco42.top/"));
        assert!(m.allows_navigation("https://draw.lilyco42.top/"));
        assert!(m.allows_navigation("https://2fa.lilyco42.top/"));
        assert!(m.allows_navigation("https://ag.lilyco42.top/"));
        assert!(!m.allows_navigation("https://evil.example.com/"));
        assert!(!m.allows_navigation("http://lilyco42.top/"));
    }

    #[test]
    fn external_checkout_allows_only_trusted_https_gateways() {
        assert!(allows_external_checkout(
            "https://openapi.alipay.com/gateway.do?charset=utf-8"
        ));
        assert!(allows_external_checkout("https://afdian.com/order/create"));
        assert!(allows_external_checkout(
            "https://checkout.stripe.com/c/pay/cs_123"
        ));
        assert!(!allows_external_checkout("http://openapi.alipay.com/"));
        assert!(!allows_external_checkout(
            "https://openapi.alipay.com.evil.com/"
        ));
        assert!(!allows_external_checkout(
            "https://user@openapi.alipay.com/"
        ));
        assert!(!allows_external_checkout("javascript:alert(1)"));
    }

    #[test]
    fn embedded_icon_decodes_cleanly() {
        assert!(load_window_icon().is_some());
    }

    #[test]
    fn bridge_callback_rejects_injection_ids() {
        assert!(format_bridge_callback("req_1", true, &json!({"ok": true})).is_some());
        assert!(format_bridge_callback("req_1;alert(1)", true, &json!({})).is_none());
        assert!(format_bridge_callback("", true, &json!({})).is_none());
    }

    #[test]
    fn ipc_status_returns_valid_callback() {
        let out = dispatch_ipc(r#"{"id":"req_1","action":"magpie_status"}"#, None)
            .expect("status callback");
        assert!(out.reply_js.contains("__lilycoNativeResolve"));
        assert!(out.reply_js.contains("\"magpie_supported\":true"));
        assert!(out.navigate_to.is_none());
    }

    #[test]
    fn allows_local_magpie_only_on_loopback_3425() {
        assert!(allows_local_magpie("http://127.0.0.1:3425/"));
        assert!(allows_local_magpie("http://127.0.0.1:3425/agents"));
        assert!(allows_local_magpie("http://localhost:3425/"));
        assert!(!allows_local_magpie("http://127.0.0.1:8080/"));
        assert!(!allows_local_magpie("http://192.168.1.1:3425/"));
        assert!(!allows_local_magpie("https://127.0.0.1:3425/"));
        assert!(!allows_local_magpie("http://user@127.0.0.1:3425/"));
    }

    #[test]
    fn ipc_switch_agent_rejects_malicious_names() {
        let out = dispatch_ipc(
            r#"{"id":"req_2","action":"magpie_switch_agent","payload":{"agent":"claude;rm","model":"lilyco42/gemini-4-neon"}}"#,
            None,
        )
        .expect("error callback");
        assert!(out.reply_js.contains("false"));
        assert!(out.reply_js.contains("invalid agent name"));
    }

    #[test]
    fn parses_media_state_envelope_and_recognizes_lyrics_actions() {
        let state = parse_media_state_envelope(
            r#"{"type":"media_state","payload":{"title":"Song","artist":"Singer","playing":true,"line":"Hello"}}"#,
        )
        .expect("valid media_state");
        assert_eq!(state.title, "Song");
        assert_eq!(state.line, "Hello");
        assert!(state.playing);
        assert!(parse_media_state_envelope(r#"{"type":"other","payload":{}}"#).is_none());
        assert!(is_lyrics_action("lyrics_open"));
        assert!(is_lyrics_action("lyrics_toggle"));
        assert!(!is_lyrics_action("magpie_status"));
    }
}
