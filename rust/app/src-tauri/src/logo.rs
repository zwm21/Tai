//! The logo in the tray and on the window (taskbar button, Alt+Tab): 1.x 风格 has the one of 1.x.

use tauri::image::Image;
use tauri::{AppHandle, Manager};

#[cfg(windows)]
use crate::AppState;

/// `icons/1x.ico` in the exe, see build.rs.
#[cfg(windows)]
const LOGO_1X: u16 = 32513;

/// The logo at `size` pixels, `old`: the one of 1.x.
#[cfg(windows)]
pub fn at(size: u32, old: bool) -> tauri::Result<Image<'static>> {
    Image::from_icon_resource(if old { LOGO_1X } else { tauri::utils::platform::WINDOWS_APP_ICON_RESOURCE_ID }, size, size)
}

/// The logo for a window.
pub fn for_window(app: &AppHandle) -> Image<'static> {
    let usual = app.default_window_icon().cloned().expect("window icon").to_owned();
    #[cfg(windows)]
    if app.state::<AppState>().shared.active.read().general.is_simple() {
        match at(usual.width(), true) {
            Ok(img) => return img,
            Err(e) => log::warn!("logo of 1.x at {} px failed: {e}", usual.width()),
        }
    }
    usual
}

pub fn apply(app: &AppHandle) {
    let Some(w) = app.get_webview_window("main") else { return };
    if let Err(e) = w.set_icon(for_window(app)) {
        log::warn!("window icon: {e}");
    }
}
