#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod updater;

use lilyco_webview_core::Manifest;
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

enum UserEvent {
    Navigate(String),
    UpdateAvailable(updater::UpdateNotice),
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
    let cache_dir = update_cache_dir(&m.id);
    std::thread::spawn(move || {
        if let Ok(Some(notice)) = updater::check_latest(cache_dir) {
            let _ = update_proxy.send_event(UserEvent::UpdateAvailable(notice));
        }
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
    let mut web_context = WebContext::new(profile_dir(&m.id));
    let builder = WebViewBuilder::new_with_web_context(&mut web_context)
        .with_url(&m.entry)
        .with_navigation_handler(move |url| {
            if nav_policy.allows_navigation(&url) {
                return true;
            }
            if allows_external_checkout(&url) {
                open_in_system_browser(&url);
            }
            false
        })
        .with_new_window_req_handler(move |url, _| {
            if popup_policy.allows_navigation(&url) {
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
    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(UserEvent::Navigate(url)) => {
                let _ = webview.load_url(&url);
            }
            Event::UserEvent(UserEvent::UpdateAvailable(notice)) => {
                window.set_title(&format!("{base_title} · 新版本 v{} 可用", notice.version));
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                *flow = ControlFlow::Exit;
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
        assert!(m.allows_navigation("https://2fa.lilyco42.top/"));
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
}
