//! Main window placement: restored from the last run, then kept fully on a screen.
//!
//!   window-state plugin restores size + position (saved on quit)
//!        │  (it only checks that one corner lands on some screen)
//!        ▼
//!   fit_to_screen: shrink to the screen's work area, then move fully inside it
//!
//! Work area = screen minus menu bar and Dock, e.g. a saved 2560×1440 window on a
//! 1440×900 laptop screen comes back at most 1440×~860, fully visible.

use std::{
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

use tauri::{AppHandle, PhysicalPosition, PhysicalSize, WebviewWindow, WindowEvent};
use tauri_plugin_window_state::{AppHandleExt, StateFlags};

/// What is remembered: size, position, maximized.
pub const SAVED_STATE: StateFlags = StateFlags::SIZE
    .union(StateFlags::POSITION)
    .union(StateFlags::MAXIMIZED);

/// Quiet time after the last move/resize before writing to disk (drags fire ~60 events/s).
const SAVE_DELAY: Duration = Duration::from_millis(500);

/// Bumped per move/resize; a pending save only runs if no newer event came in.
static CHANGES: AtomicU64 = AtomicU64::new(0);

/// The plugin writes only on a clean quit; dev rebuilds kill the app. Save shortly after changes too.
pub fn save_on_change(app: &AppHandle, event: &WindowEvent) {
    if !matches!(event, WindowEvent::Moved(_) | WindowEvent::Resized(_)) {
        return;
    }

    let change = CHANGES.fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(SAVE_DELAY).await;
        if CHANGES.load(Ordering::SeqCst) != change {
            return;
        }
        if let Err(e) = app.save_window_state(SAVED_STATE) {
            log::warn!("saving window state: {e}");
        }
    });
}

/// `set_focus` alone leaves a window minimized to the Dock.
pub fn bring_to_front(window: &WebviewWindow) -> tauri::Result<()> {
    window.unminimize()?;
    window.show()?;
    window.set_focus()
}

pub fn fit_to_screen(window: &WebviewWindow) -> tauri::Result<()> {
    if window.is_maximized()? {
        return Ok(());
    }

    // Off every screen → no current monitor: fall back to the main one.
    let Some(monitor) = window.current_monitor()?.or(window.primary_monitor()?) else {
        return Ok(());
    };
    let area = monitor.work_area();
    let outer = window.outer_size()?;
    let inner = window.inner_size()?;
    let position = window.outer_position()?;

    // Outer size includes the title bar; set_size takes the inner size.
    let width = outer.width.min(area.size.width);
    let height = outer.height.min(area.size.height);
    if (width, height) != (outer.width, outer.height) {
        let chrome_w = outer.width - inner.width;
        let chrome_h = outer.height - inner.height;
        window.set_size(PhysicalSize::new(width - chrome_w, height - chrome_h))?;
    }

    let max_x = area.position.x + (area.size.width - width) as i32;
    let max_y = area.position.y + (area.size.height - height) as i32;
    let x = position.x.clamp(area.position.x, max_x);
    let y = position.y.clamp(area.position.y, max_y);
    if (x, y) != (position.x, position.y) {
        window.set_position(PhysicalPosition::new(x, y))?;
    }
    Ok(())
}
