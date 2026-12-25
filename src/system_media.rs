use crate::lyrics_overlay::MediaStatePayload;
use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
};
use std::time::Duration;
use tao::event_loop::EventLoopProxy;
use tao::window::Window;

/// Cross-platform OS media controls bridge:
/// - Linux: MPRIS2 (`org.mpris.MediaPlayer2.lilyco42_app`) over D-Bus
/// - Windows: System Media Transport Controls (SMTC) bound to the main `HWND`
/// - macOS: `MPNowPlayingInfoCenter` & `MPRemoteCommandCenter`
pub struct SystemMediaBridge {
    controls: MediaControls,
    last_meta_sig: String,
    last_playing: Option<bool>,
}

impl SystemMediaBridge {
    pub fn try_new<T: Send + 'static>(
        window: &Window,
        proxy: EventLoopProxy<T>,
        map_action: impl Fn(&'static str) -> T + Send + Sync + 'static,
    ) -> Option<Self> {
        #[cfg(target_os = "windows")]
        let hwnd = {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            match window.window_handle().ok()?.as_raw() {
                RawWindowHandle::Win32(handle) => Some(handle.hwnd.get() as *mut std::ffi::c_void),
                _ => None,
            }
        };
        #[cfg(not(target_os = "windows"))]
        let hwnd = {
            let _ = window;
            None
        };

        let config = PlatformConfig {
            dbus_name: "lilyco42_app",
            display_name: "Lilyco",
            hwnd,
        };
        let mut controls = MediaControls::new(config).ok()?;
        controls
            .attach(move |event: MediaControlEvent| {
                let action = match event {
                    MediaControlEvent::Play => Some("play"),
                    MediaControlEvent::Pause => Some("pause"),
                    MediaControlEvent::Toggle => Some("toggle"),
                    MediaControlEvent::Next => Some("next"),
                    MediaControlEvent::Previous => Some("prev"),
                    _ => None,
                };
                if let Some(act) = action {
                    let _ = proxy.send_event(map_action(act));
                }
            })
            .ok()?;

        Some(Self {
            controls,
            last_meta_sig: String::new(),
            last_playing: None,
        })
    }

    pub fn sync(&mut self, state: &MediaStatePayload) {
        let clean = state.clone().sanitized();
        if clean.title.is_empty() {
            if self.last_playing.is_some() {
                let _ = self.controls.set_playback(MediaPlayback::Stopped);
                self.last_playing = None;
            }
            return;
        }

        let meta_sig = format!(
            "{}|{}|{}|{}|{}",
            clean.title, clean.artist, clean.album, clean.cover, clean.duration_ms
        );
        if meta_sig != self.last_meta_sig {
            self.last_meta_sig = meta_sig;
            let duration = if clean.duration_ms > 0 {
                Some(Duration::from_millis(clean.duration_ms))
            } else {
                None
            };
            let _ = self.controls.set_metadata(MediaMetadata {
                title: Some(&clean.title),
                artist: (!clean.artist.is_empty()).then_some(clean.artist.as_str()),
                album: (!clean.album.is_empty()).then_some(clean.album.as_str()),
                cover_url: (!clean.cover.is_empty()).then_some(clean.cover.as_str()),
                duration,
            });
        }

        let progress = Some(MediaPosition(Duration::from_millis(clean.position_ms)));
        let pb = if clean.playing {
            MediaPlayback::Playing { progress }
        } else {
            MediaPlayback::Paused { progress }
        };
        if self.last_playing != Some(clean.playing) || clean.playing {
            let _ = self.controls.set_playback(pb);
            self.last_playing = Some(clean.playing);
        }
    }
}
