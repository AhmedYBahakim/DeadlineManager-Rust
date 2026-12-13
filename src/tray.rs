use crate::models::{APP_ID, APP_NAME};
use std::sync::mpsc::{self, Receiver};
use tray_icon::{
    menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem},
    MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
};

pub const ICON_PNG_BYTES: &[u8] = include_bytes!("../assets/icon.png");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    ToggleVisibility,
    ShowWindow,
    NewDeadline,
    Quit,
}

pub struct TrayController {
    _tray: TrayIcon,
    rx: Receiver<TrayAction>,
}

impl TrayController {
    pub fn new(ctx: egui::Context) -> Option<Self> {
        let img = image::load_from_memory(ICON_PNG_BYTES).ok()?.into_rgba8();
        let (width, height) = img.dimensions();
        let icon = tray_icon::Icon::from_rgba(img.into_raw(), width, height).ok()?;

        let menu = Menu::new();
        let show_item = MenuItem::new("Show / Hide", true, None);
        let add_item = MenuItem::new("New deadline\u{2026}", true, None);
        let sep = PredefinedMenuItem::separator();
        let quit_item = MenuItem::new("Quit", true, None);

        let show_id: MenuId = show_item.id().clone();
        let add_id: MenuId = add_item.id().clone();
        let quit_id: MenuId = quit_item.id().clone();

        let _ = menu.append(&show_item);
        let _ = menu.append(&add_item);
        let _ = menu.append(&sep);
        let _ = menu.append(&quit_item);

        let tray = TrayIconBuilder::new()
            .with_tooltip(APP_NAME)
            .with_icon(icon)
            .with_menu(Box::new(menu))
            .build()
            .ok()?;

        let (tx, rx) = mpsc::channel();
        let tx_menu = tx.clone();
        let ctx_menu = ctx.clone();
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            if event.id == show_id {
                let _ = tx_menu.send(TrayAction::ToggleVisibility);
                wake_hidden_window();
                ctx_menu.request_repaint();
            } else if event.id == add_id {
                let _ = tx_menu.send(TrayAction::NewDeadline);
                wake_hidden_window();
                ctx_menu.request_repaint();
            } else if event.id == quit_id {
                let _ = tx_menu.send(TrayAction::Quit);
                wake_hidden_window();
                ctx_menu.request_repaint();
            }
        }));

        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let _ = tx.send(TrayAction::ShowWindow);
                wake_hidden_window();
                ctx.request_repaint();
            }
        }));

        Some(Self { _tray: tray, rx })
    }

    pub fn poll(&self) -> Vec<TrayAction> {
        let mut actions = Vec::new();
        while let Ok(act) = self.rx.try_recv() {
            actions.push(act);
        }
        actions
    }
}

pub fn set_windows_app_id() {
    #[cfg(target_os = "windows")]
    unsafe {
        use windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
        let wide: Vec<u16> = APP_ID.encode_utf16().chain(std::iter::once(0)).collect();
        let _ = SetCurrentProcessExplicitAppUserModelID(wide.as_ptr());
    }
}

/// Restores and focuses the main window at the Win32 level so hidden eframe windows wake up immediately.
pub fn wake_hidden_window() {
    #[cfg(target_os = "windows")]
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
        };
        let title: Vec<u16> = APP_NAME.encode_utf16().chain(std::iter::once(0)).collect();
        let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
        if !hwnd.is_null() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

/// Display a native Windows balloon notification via Shell_NotifyIconW on a lightweight message window,
/// ensuring reliable notifications without requiring COM Toast registration or administrator privileges.
#[cfg(target_os = "windows")]
pub fn show_balloon_notification(title: &str, body: &str) {
    let title_owned = title.to_string();
    let body_owned = body.to_string();
    let _ = std::thread::Builder::new()
        .name("deadline-balloon".to_string())
        .spawn(move || unsafe {
            use std::mem::zeroed;
            use windows_sys::Win32::UI::Shell::{
                Shell_NotifyIconW, NIF_INFO, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE,
                NIM_MODIFY, NOTIFYICONDATAW,
            };
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, HWND_MESSAGE, WS_OVERLAPPED,
            };

            let class_name: Vec<u16> = "STATIC\0".encode_utf16().collect();
            let win_name: Vec<u16> = "DeadlineManagerNotify\0".encode_utf16().collect();
            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                win_name.as_ptr(),
                WS_OVERLAPPED,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            );
            if hwnd.is_null() {
                return;
            }

            let mut nid: NOTIFYICONDATAW = zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = 4242;
            nid.uFlags = NIF_INFO | NIF_TIP;
            nid.dwInfoFlags = NIIF_INFO;

            copy_wide(&mut nid.szTip, APP_NAME);
            copy_wide(&mut nid.szInfoTitle, &title_owned);
            copy_wide(&mut nid.szInfo, &body_owned);

            if Shell_NotifyIconW(NIM_ADD, &nid) != 0 {
                let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
                std::thread::sleep(std::time::Duration::from_secs(6));
                let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            }
            let _ = DestroyWindow(hwnd);
        });
}

#[cfg(target_os = "windows")]
fn copy_wide(dst: &mut [u16], text: &str) {
    let encoded: Vec<u16> = text.encode_utf16().collect();
    let max_len = dst.len().saturating_sub(1);
    let count = encoded.len().min(max_len);
    dst[..count].copy_from_slice(&encoded[..count]);
    dst[count] = 0;
}

#[cfg(not(target_os = "windows"))]
pub fn show_balloon_notification(_title: &str, _body: &str) {}
