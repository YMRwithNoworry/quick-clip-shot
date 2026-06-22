use std::{thread, time::Duration};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, PhysicalSize, Size};
use tauri_plugin_global_shortcut::{Code, Modifiers, ShortcutState};

mod screenshot;

const MAIN_WINDOW_LABEL: &str = "main";
const SHORTCUT_EVENT: &str = "shortcut-capture";

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CaptureRegion {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
struct VirtualScreen {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

impl From<screenshot::ScreenRect> for VirtualScreen {
    fn from(rect: screenshot::ScreenRect) -> Self {
        Self {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
        }
    }
}

#[tauri::command]
fn virtual_screen() -> Result<VirtualScreen, String> {
    screenshot::virtual_screen_rect()
        .map(VirtualScreen::from)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn copy_region_to_clipboard(app: AppHandle, region: CaptureRegion) -> Result<(), String> {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        window.hide().map_err(|error| error.to_string())?;
    }
    thread::sleep(Duration::from_millis(120));

    screenshot::capture_region_to_clipboard(screenshot::ScreenRect {
        x: region.x,
        y: region.y,
        width: region.width,
        height: region.height,
    })
    .map_err(|error| error.to_string())
}

#[tauri::command]
fn prepare_capture_window(app: AppHandle) -> Result<VirtualScreen, String> {
    let screen = virtual_screen()?;
    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        window
            .set_decorations(false)
            .map_err(|error| error.to_string())?;
        window.set_shadow(false).map_err(|error| error.to_string())?;
        window
            .set_always_on_top(true)
            .map_err(|error| error.to_string())?;
        window
            .set_position(PhysicalPosition::new(screen.x, screen.y))
            .map_err(|error| error.to_string())?;
        window
            .set_size(Size::Physical(PhysicalSize::new(
                screen.width as u32,
                screen.height as u32,
            )))
            .map_err(|error| error.to_string())?;
        window.show().map_err(|error| error.to_string())?;
        window.set_focus().map_err(|error| error.to_string())?;
    }

    Ok(screen)
}

#[tauri::command]
fn restore_main_window(app: AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        window
            .set_always_on_top(false)
            .map_err(|error| error.to_string())?;
        window
            .set_decorations(true)
            .map_err(|error| error.to_string())?;
        window.set_shadow(true).map_err(|error| error.to_string())?;
        window
            .set_size(Size::Logical(LogicalSize::new(560.0, 420.0)))
            .map_err(|error| error.to_string())?;
        window.center().map_err(|error| error.to_string())?;
        window.show().map_err(|error| error.to_string())?;
        window.set_focus().map_err(|error| error.to_string())?;
    }

    Ok(())
}

fn emit_capture_request(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        let _ = window.show();
        let _ = window.set_focus();
    }
    let _ = app.emit(SHORTCUT_EVENT, ());
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            emit_capture_request(app);
        }))
        .setup(|app| {
            #[cfg(windows)]
            screenshot::enable_dpi_awareness();

            app.handle().plugin(
                tauri_plugin_global_shortcut::Builder::new()
                    .with_shortcut("ctrl+d")?
                    .with_handler(|app, shortcut, event| {
                        if event.state == ShortcutState::Pressed
                            && shortcut.matches(Modifiers::CONTROL, Code::KeyD)
                        {
                            emit_capture_request(app);
                        }
                    })
                    .build(),
            )?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            virtual_screen,
            prepare_capture_window,
            copy_region_to_clipboard,
            restore_main_window
        ])
        .run(tauri::generate_context!())
        .expect("error while running Quick Clip Shot");
}
