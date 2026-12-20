#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use lilyco_webview_core::Manifest;
use std::io::Cursor;
use std::path::PathBuf;
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::{Icon, WindowBuilder},
};
use wry::{WebContext, WebViewBuilder};

const EMBEDDED_MANIFEST: &str = include_str!("../app.toml");
const EMBEDDED_ICON_PNG: &[u8] = include_bytes!("../assets/lilyco-icon.png");

enum UserEvent {
    Navigate(String),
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
            .chunks_exact(3)
            .flat_map(|rgb| [rgb[0], rgb[1], rgb[2], 255])
            .collect(),
        _ => return None,
    };
    Icon::from_rgba(rgba, info.width, info.height).ok()
}

fn profile_dir(app_id: &str) -> Option<PathBuf> {
    let root = std::env::var_os("LILYCO_WEBVIEW_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("LOCALAPPDATA")
                .or_else(|| std::env::var_os("HOME"))
                .or_else(|| std::env::var_os("USERPROFILE"))
                .map(|p| PathBuf::from(p).join(".lilyco-webview"))
        })?;
    let dir = root.join("profiles").join(app_id);
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let m = Manifest::parse(EMBEDDED_MANIFEST)?;
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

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
        .with_navigation_handler(move |url| nav_policy.allows_navigation(&url))
        .with_new_window_req_handler(move |url, _| {
            if popup_policy.allows_navigation(&url) {
                let _ = proxy.send_event(UserEvent::Navigate(url));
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

    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(UserEvent::Navigate(url)) => {
                let _ = webview.load_url(&url);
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
    fn embedded_icon_decodes_cleanly() {
        assert!(load_window_icon().is_some());
    }
}
