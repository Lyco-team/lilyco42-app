use muda::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use std::io::Cursor;
use tao::event_loop::EventLoopProxy;
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    ToggleWindow,
    ToggleLyrics,
    UnlockLyrics,
    PlayPause,
    NextTrack,
    Quit,
}

pub struct SystemTray {
    _tray: TrayIcon,
}

fn decode_tray_icon(png_bytes: &[u8]) -> Option<Icon> {
    let mut decoder = png::Decoder::new(Cursor::new(png_bytes));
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

impl SystemTray {
    pub fn try_new<T: Send + 'static>(
        icon_png: &[u8],
        proxy: EventLoopProxy<T>,
        map_action: impl Fn(TrayAction) -> T + Send + Sync + 'static,
    ) -> Option<Self> {
        let icon = decode_tray_icon(icon_png)?;

        let item_show = MenuItem::new("显示 / 隐藏 Lilyco", true, None);
        let item_lyrics = MenuItem::new("桌面歌词 开/关", true, None);
        let item_unlock = MenuItem::new("解锁桌面歌词穿透", true, None);
        let item_play = MenuItem::new("播放 / 暂停", true, None);
        let item_next = MenuItem::new("下一首", true, None);
        let item_quit = MenuItem::new("退出 Lilyco", true, None);

        let id_show: MenuId = item_show.id().clone();
        let id_lyrics: MenuId = item_lyrics.id().clone();
        let id_unlock: MenuId = item_unlock.id().clone();
        let id_play: MenuId = item_play.id().clone();
        let id_next: MenuId = item_next.id().clone();
        let id_quit: MenuId = item_quit.id().clone();

        let menu = Menu::new();
        let _ = menu.append_items(&[
            &item_show,
            &item_lyrics,
            &item_unlock,
            &PredefinedMenuItem::separator(),
            &item_play,
            &item_next,
            &PredefinedMenuItem::separator(),
            &item_quit,
        ]);

        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Lilyco")
            .with_icon(icon)
            .build()
            .ok()?;

        let map_ref = std::sync::Arc::new(map_action);

        let proxy_menu = proxy.clone();
        let map_menu = map_ref.clone();
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            let act = if event.id == id_show {
                Some(TrayAction::ToggleWindow)
            } else if event.id == id_lyrics {
                Some(TrayAction::ToggleLyrics)
            } else if event.id == id_unlock {
                Some(TrayAction::UnlockLyrics)
            } else if event.id == id_play {
                Some(TrayAction::PlayPause)
            } else if event.id == id_next {
                Some(TrayAction::NextTrack)
            } else if event.id == id_quit {
                Some(TrayAction::Quit)
            } else {
                None
            };
            if let Some(a) = act {
                let _ = proxy_menu.send_event(map_menu(a));
            }
        }));

        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let _ = proxy.send_event(map_ref(TrayAction::ToggleWindow));
            }
        }));

        Some(Self { _tray: tray })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_embedded_png_for_tray_icon() {
        const ICON: &[u8] = include_bytes!("../assets/lilyco-icon.png");
        assert!(decode_tray_icon(ICON).is_some());
    }
}
