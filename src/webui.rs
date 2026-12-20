//! Hosts the supplied Redline HTML/CSS/JS inside Boostopia's existing Win32 window.
use std::{cell::RefCell, ffi::c_void, path::PathBuf};
use windows_webview::{HostResourceAccessKind, WebViewHost};

thread_local! {
    static HOST: RefCell<Option<WebViewHost>> = const { RefCell::new(None) };
}

pub fn initialize(hwnd: isize) -> Result<(), String> {
    unsafe {
        let hr = windows_sys::Win32::System::Com::CoInitializeEx(
            std::ptr::null(),
            windows_sys::Win32::System::Com::COINIT_APARTMENTTHREADED as u32,
        );
        if hr < 0 && hr != 0x00000001 { return Err(format!("CoInitializeEx failed: 0x{:08X}", hr as u32)); }
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let web_dir = exe.parent().unwrap_or(std::path::Path::new(".")).join("web");
    if !web_dir.join("index.html").is_file() {
        unsafe { windows_sys::Win32::System::Com::CoUninitialize(); }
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
                ) { crate::log(&format!("WebView2 resource mapping failed: {e}")); return; }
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
                let _ = web.navigate("https://appassets.boostopia/index.html");
                HOST.with(|slot| *slot.borrow_mut() = Some(host));
                resize(hwnd);
                crate::log("Redline HTML UI loaded in WebView2.");
            }
            Err(e) => crate::log(&format!("WebView2 initialization failed: {e}")),
        }
    }).map_err(|e| e.to_string())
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

pub fn focus() {
    HOST.with(|slot| if let Some(host) = slot.borrow().as_ref() {
        let _ = host.controller().move_focus(windows_webview::MoveFocusReason::Programmatic);
    });
}

pub fn active() -> bool { HOST.with(|slot| slot.borrow().is_some()) }

pub fn close() {
    HOST.with(|slot| { slot.borrow_mut().take(); });
    unsafe { windows_sys::Win32::System::Com::CoUninitialize(); }
}
