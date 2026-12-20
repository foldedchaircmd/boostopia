//! Hosts the supplied Redline HTML/CSS/JS inside Boostopia's existing Win32 window.
use std::{cell::RefCell, ffi::c_void};
use windows_webview::{HostResourceAccessKind, WebViewHost};

thread_local! {
    static HOST: RefCell<Option<WebViewHost>> = const { RefCell::new(None) };
    static COM_READY: RefCell<bool> = const { RefCell::new(false) };
    static LAST_GAMES: RefCell<String> = const { RefCell::new(String::new()) };
}

pub fn initialize(hwnd: isize, show_when_ready: bool) -> Result<(), String> {
    unsafe {
        let hr = windows_sys::Win32::System::Com::CoInitializeEx(
            std::ptr::null(),
            windows_sys::Win32::System::Com::COINIT_APARTMENTTHREADED as u32,
        );
        if hr < 0 && hr != 0x00000001 { return Err(format!("CoInitializeEx failed: 0x{:08X}", hr as u32)); }
    }
    COM_READY.with(|ready| *ready.borrow_mut() = true);
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let web_dir = exe.parent().unwrap_or(std::path::Path::new(".")).join("web");
    if !web_dir.join("index.html").is_file() {
        return Err(format!("The bundled Redline UI is missing: {}", web_dir.display()));
    }
    let web_dir = web_dir.to_string_lossy().into_owned();
    let parent = hwnd as *mut c_void;
    windows_webview::WebViewHost::builder().create_for_hwnd(parent, move |result| {
        match result {
            Ok(host) => {
                let web = host.webview();
                if let Err(e) = web.set_virtual_host_name_to_folder_mapping(
                    "appassets.boostopia", &web_dir, HostResourceAccessKind::Deny,
                ) { crate::log(&format!("WebView2 resource mapping failed: {e}")); if show_when_ready { unsafe { windows_sys::Win32::UI::WindowsAndMessaging::ShowWindow(hwnd as _, windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOW); } } return; }
                let _ = web.settings().map(|s| {
                    let _ = s.set_dev_tools_enabled(false);
                    let _ = s.set_default_context_menus_enabled(false);
                });
                let _ = web.add_script_to_execute_on_document_created(
                    "window.boostopiaNative={invoke:function(action){window.chrome.webview.postMessage(String(action));}};",
                    |_| {},
                );
                match web.on_web_message_received(|args| {
                    if let Ok(action) = args.try_web_message_as_string() {
                        crate::handle_web_action(&action);
                    }
                }) {
                    Ok(registration) => host.retain(registration),
                    Err(e) => crate::log(&format!("WebView2 message bridge failed: {e}")),
                }
                match web.on_navigation_completed(move |_| {
                    if show_when_ready {
                        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::ShowWindow(hwnd as _, windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOW); }
                    }
                }) {
                    Ok(registration) => host.retain(registration),
                    Err(e) => { crate::log(&format!("WebView2 navigation-ready event failed: {e}")); if show_when_ready { unsafe { windows_sys::Win32::UI::WindowsAndMessaging::ShowWindow(hwnd as _, windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOW); } } },
                }
                let navigation = web.navigate("https://appassets.boostopia/index.html");
                HOST.with(|slot| *slot.borrow_mut() = Some(host));
                if let Err(e) = navigation { crate::log(&format!("Could not navigate to the bundled Redline UI: {e}")); if show_when_ready { unsafe { windows_sys::Win32::UI::WindowsAndMessaging::ShowWindow(hwnd as _, windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOW); } } }
                resize(hwnd);
                crate::log("Redline HTML UI loaded in WebView2.");
            }
            Err(e) => {
                crate::log(&format!("WebView2 initialization failed: {e}"));
                if show_when_ready { unsafe { windows_sys::Win32::UI::WindowsAndMessaging::ShowWindow(hwnd as _, windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOW); } }
            },
        }
    }).map_err(|e| e.to_string())
}

pub fn sync_games() {
    if !active() { return; }
    let payload = crate::web_games_json();
    let changed = LAST_GAMES.with(|last| {
        let mut last = last.borrow_mut();
        if *last == payload { false } else { *last = payload.clone(); true }
    });
    if !changed { return; }
    let script = format!("window.boostopiaNative&&window.boostopiaNative.receiveGames({});", payload);
    HOST.with(|slot| {
        if let Some(host) = slot.borrow().as_ref() {
            if let Err(e) = host.webview().execute_script(&script, |_| {}) {
                crate::log(&format!("Could not synchronize game library to Redline UI: {e}"));
            }
        }
    });
}

pub fn sync_status(message: &str) {
    let script = format!("window.boostopiaNative&&window.boostopiaNative.receiveStatus({});", crate::json_string(message));
    HOST.with(|slot| {
        if let Some(host) = slot.borrow().as_ref() {
            if let Err(e) = host.webview().execute_script(&script, |_| {}) {
                crate::log(&format!("Could not send status to Redline UI: {e}"));
            }
        }
    });
}

pub fn sync_startup(enabled: bool) {
    let script = format!("window.boostopiaNative&&window.boostopiaNative.receiveStartup({});", if enabled { "true" } else { "false" });
    HOST.with(|slot| if let Some(host) = slot.borrow().as_ref() {
        if let Err(e) = host.webview().execute_script(&script, |_| {}) {
            crate::log(&format!("Could not synchronize Windows startup preference: {e}"));
        }
    });
}

pub fn resize(hwnd: isize) {
    let mut rect = windows_sys::Win32::Foundation::RECT { left:0, top:0, right:0, bottom:0 };
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut rect); }
    HOST.with(|slot| {
        if let Some(host) = slot.borrow().as_ref() {
            let _ = host.controller().set_bounds(rect.left, rect.top, rect.right, rect.bottom);
        }
    });
}

pub fn notify_move() {
    HOST.with(|slot| if let Some(host) = slot.borrow().as_ref() {
        let _ = host.controller().notify_parent_window_position_changed();
    });
}

pub fn focus() {}

pub fn active() -> bool { HOST.with(|slot| slot.borrow().is_some()) }

pub fn close() {
    HOST.with(|slot| { slot.borrow_mut().take(); });
    LAST_GAMES.with(|last| last.borrow_mut().clear());
    COM_READY.with(|ready| { if *ready.borrow() { unsafe { windows_sys::Win32::System::Com::CoUninitialize(); } *ready.borrow_mut() = false; } });
}
