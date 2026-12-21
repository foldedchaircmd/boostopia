//! Hosts the supplied Redline HTML/CSS/JS inside Boostopia's existing Win32 window.
use std::{cell::RefCell, ffi::c_void, sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering}, time::{SystemTime, UNIX_EPOCH}};
use windows_webview::{HostResourceAccessKind, WebViewHost};

static NAVIGATION_READY: AtomicBool = AtomicBool::new(false);
static UI_READY: AtomicBool = AtomicBool::new(false);
static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);
static SHOW_WHEN_READY: AtomicBool = AtomicBool::new(false);
static STATE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

thread_local! {
    static HOST: RefCell<Option<WebViewHost>> = const { RefCell::new(None) };
    static COM_READY: RefCell<bool> = const { RefCell::new(false) };
    static LAST_GAMES: RefCell<String> = const { RefCell::new(String::new()) };
}

fn reveal_if_ready() {
    let navigation_ready = NAVIGATION_READY.load(Ordering::SeqCst);
    let ui_ready = UI_READY.load(Ordering::SeqCst);
    let hwnd = MAIN_HWND.load(Ordering::SeqCst);
    let show = SHOW_WHEN_READY.load(Ordering::SeqCst);
    crate::log(&format!("Native reveal check: navigation_ready={}, ui_ready={}, hwnd=0x{:X}, show_when_ready={}", navigation_ready, ui_ready, hwnd, show));
    if navigation_ready && ui_ready && show {
        // Showing the parent HWND does not make the WebView2 controller visible.
        // WebView2 has its own IsVisible flag; set it explicitly before revealing
        // the parent, otherwise Windows can show a correctly-sized blank window.
        let browser_visible = HOST.with(|slot| {
            if let Some(host) = slot.borrow().as_ref() {
                match host.controller().set_visible(true) {
                    Ok(()) => {
                        crate::log("WebView2 controller visibility explicitly enabled.");
                        true
                    }
                    Err(error) => {
                        crate::log(&format!("WebView2 controller visibility failed: {error}"));
                        false
                    }
                }
            } else {
                crate::log("WebView2 controller visibility failed: host is not available on the UI thread.");
                false
            }
        });
        unsafe {
            use windows_sys::Win32::UI::WindowsAndMessaging::*;
            if IsWindow(hwnd as _) == 0 {
                crate::log("Native reveal failed: HWND is not a valid window.");
                return;
            }
            let was_visible = IsWindowVisible(hwnd as _) != 0;
            ShowWindow(hwnd as _, SW_SHOW);
            ShowWindow(hwnd as _, SW_RESTORE);
            let visible = IsWindowVisible(hwnd as _) != 0;
            crate::log(&format!("Native reveal executed: parent_was_visible={}, parent_visible_after={}, webview_controller_visible={}, hwnd=0x{:X}", was_visible, visible, browser_visible, hwnd));
        }
    }
}

pub fn initialize(hwnd: isize, show_when_ready: bool) -> Result<(), String> {
    NAVIGATION_READY.store(false, Ordering::SeqCst);
    UI_READY.store(false, Ordering::SeqCst);
    STATE_SEQUENCE.store(0, Ordering::SeqCst);
    MAIN_HWND.store(hwnd, Ordering::SeqCst);
    SHOW_WHEN_READY.store(show_when_ready, Ordering::SeqCst);
    crate::log(&format!("Native WebView startup state initialized: hwnd=0x{:X}, show_when_ready={}", hwnd, show_when_ready));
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
                    "appassets.boostopia", &web_dir, HostResourceAccessKind::Allow,
                ) {
                    crate::log(&format!("WebView2 resource mapping failed: {e}"));
                    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(0, crate::w(&format!("Could not map Boostopia's bundled UI assets: {e}")).as_ptr(), crate::w("Boostopia UI error").as_ptr(), 0x10); }
                    return;
                }
                let _ = web.settings().map(|s| {
                    let _ = s.set_dev_tools_enabled(false);
                    let _ = s.set_default_context_menus_enabled(false);
                });
                let _ = web.add_script_to_execute_on_document_created(
                    "window.__boostopiaPendingRequests=window.__boostopiaPendingRequests||new Map();window.boostopiaNative={invoke:function(action){var value=String(action);if(!window.chrome||!window.chrome.webview)return false;if(value==='__boostopia_ui_ready__'||value.indexOf('__boostopia_ui_error__:')===0){window.chrome.webview.postMessage(value);return true;}var sequence=(window.__boostopiaRequestSequence=(window.__boostopiaRequestSequence||0)+1);var requestId=Date.now().toString(36)+'-'+sequence.toString(36);window.__boostopiaPendingRequests.set(requestId,{action:value,phase:'sent',createdAt:Date.now()});try{window.chrome.webview.postMessage('__boostopia_request__:'+requestId+':'+value);return requestId;}catch(error){window.__boostopiaPendingRequests.delete(requestId);return false;}}};window.addEventListener('error',function(e){window.boostopiaNative.invoke('__boostopia_ui_error__:'+String(e.message||'script error'))});window.addEventListener('unhandledrejection',function(e){window.boostopiaNative.invoke('__boostopia_ui_error__:'+String(e.reason||'unhandled rejection'))});",
                    |_| {},
                );
                match web.on_web_message_received(|args| {
                    if let Ok(action) = args.try_web_message_as_string() {
                        if action == "__boostopia_ui_ready__" {
                            UI_READY.store(true, Ordering::SeqCst);
                            reveal_if_ready();
                            // A worker may have delivered the library before the WebView page
                            // registered receiveGames. Replay the latest snapshot after first paint.
                            sync_games_force();
                            sync_state_force();
                            crate::log("Redline UI signaled that initialization and first paint completed; current Game Library and canonical application state were replayed.");
                        } else if let Some(detail) = action.strip_prefix("__boostopia_ui_error__:") {
                            crate::log(&format!("Redline UI JavaScript error: {detail}"));
                            unsafe { windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(0, crate::w(&format!("Boostopia's Redline interface failed to initialize:\n\n{detail}")).as_ptr(), crate::w("Boostopia UI error").as_ptr(), 0x10); }
                        } else {
                            match boostopia::core::web_bridge::parse_request(&action) {
                                Ok(Some(request)) => crate::handle_web_action(request.action, Some(request.request_id)),
                                Ok(None) => crate::handle_web_action(&action, None),
                                Err(error) => crate::log(&format!("Rejected malformed Redline request envelope: {}", error)),
                            }
                        }
                    }
                }) {
                    Ok(registration) => host.retain(registration),
                    Err(e) => crate::log(&format!("WebView2 message bridge failed: {e}")),
                }
                match web.on_navigation_completed(move |args| {
                    if args.is_success() {
                        NAVIGATION_READY.store(true, Ordering::SeqCst);
                        reveal_if_ready();
                    } else {
                        crate::log("WebView2 navigation failed. Keeping the native window hidden instead of exposing the blank browser surface.");
                        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(0, crate::w("Boostopia could not load its bundled Redline interface. The window was kept hidden to avoid showing a blank screen. Check the web folder and WebView2 Runtime.").as_ptr(), crate::w("Boostopia UI load failed").as_ptr(), 0x10); }
                    }
                }) {
                    Ok(registration) => host.retain(registration),
                    Err(e) => { crate::log(&format!("WebView2 navigation-ready event failed: {e}")); unsafe { windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(0, crate::w(&format!("Could not monitor WebView2 navigation: {e}")).as_ptr(), crate::w("Boostopia UI error").as_ptr(), 0x10); } },
                }
                let navigation = web.navigate("https://appassets.boostopia/index.html");
                HOST.with(|slot| *slot.borrow_mut() = Some(host));
                if let Err(e) = navigation {
                    crate::log(&format!("Could not navigate to the bundled Redline UI: {e}"));
                    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(0, crate::w(&format!("Could not open the bundled Redline UI: {e}")).as_ptr(), crate::w("Boostopia UI error").as_ptr(), 0x10); }
                }
                resize(hwnd);
                crate::log("Redline HTML UI loaded in WebView2.");
            }
            Err(e) => {
                crate::log(&format!("WebView2 initialization failed: {e}"));
                if show_when_ready {
                    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(0, crate::w(&format!("WebView2 could not initialize: {e}")).as_ptr(), crate::w("Boostopia UI error").as_ptr(), 0x10); }
                }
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
    let script = format!("window.boostopiaNative&&typeof window.boostopiaNative.receiveGames==='function'&&window.boostopiaNative.receiveGames({});", payload);
    HOST.with(|slot| {
        if let Some(host) = slot.borrow().as_ref() {
            if let Err(e) = host.webview().execute_script(&script, |_| {}) {
                crate::log(&format!("Could not synchronize game library to Redline UI: {e}"));
            }
        }
    });
}


/// Send the current versioned application snapshot on the WebView's owning UI thread.
/// A new sequence and wall-clock observation time are assigned to every delivery.
pub fn sync_state() {
    if !active() || !UI_READY.load(Ordering::SeqCst) { return; }
    let sequence = STATE_SEQUENCE.fetch_add(1, Ordering::SeqCst) + 1;
    let observed_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(u64::MAX as u128) as u64)
        .unwrap_or(0);
    let state = crate::web_state_json();
    let payload = format!(
        "{{\"schemaVersion\":1,\"sequence\":{},\"observedAtUnixMs\":{},\"state\":{}}}",
        sequence, observed_at, state
    );
    let script = format!(
        "window.boostopiaNative&&typeof window.boostopiaNative.receiveState==='function'&&window.boostopiaNative.receiveState({});",
        payload
    );
    HOST.with(|slot| {
        if let Some(host) = slot.borrow().as_ref() {
            if let Err(e) = host.webview().execute_script(&script, |_| {}) {
                crate::log(&format!("Could not synchronize canonical state sequence {}: {e}", sequence));
            }
        }
    });
}

/// Force the current state through the same canonical path after UI initialization/reload.
pub fn sync_state_force() {
    sync_state();
}

pub fn sync_metrics(payload: &str) {
    if !active() { return; }
    let script = format!("window.boostopiaNative&&typeof window.boostopiaNative.receiveMetrics==='function'&&window.boostopiaNative.receiveMetrics({});", payload);
    HOST.with(|slot| {
        if let Some(host) = slot.borrow().as_ref() {
            if let Err(e) = host.webview().execute_script(&script, |_| {}) {
                crate::log(&format!("Could not synchronize live system telemetry to Redline UI: {e}"));
            }
        }
    });
}

pub fn sync_games_force() {
    LAST_GAMES.with(|last| last.borrow_mut().clear());
    sync_games();
}

pub fn sync_status(message: &str) {
    let script = format!("window.boostopiaNative&&typeof window.boostopiaNative.receiveStatus==='function'&&window.boostopiaNative.receiveStatus({});", crate::json_string(message));
    HOST.with(|slot| {
        if let Some(host) = slot.borrow().as_ref() {
            if let Err(e) = host.webview().execute_script(&script, |_| {}) {
                crate::log(&format!("Could not send status to Redline UI: {e}"));
            }
        }
    });
}


pub fn sync_ack(request_id: &str, action: &str, accepted: bool, message: &str) {
    let script = format!(
        "window.boostopiaNative&&typeof window.boostopiaNative.receiveAck==='function'&&window.boostopiaNative.receiveAck({{requestId:{},action:{},accepted:{},message:{}}});",
        crate::json_string(request_id),
        crate::json_string(action),
        if accepted { "true" } else { "false" },
        crate::json_string(message)
    );
    HOST.with(|slot| {
        if let Some(host) = slot.borrow().as_ref() {
            if let Err(e) = host.webview().execute_script(&script, |_| {}) {
                crate::log(&format!("Could not acknowledge Redline request {}: {e}", request_id));
            }
        }
    });
}

/// Deliver a request lifecycle/result event on the WebView's owning UI thread.
pub fn sync_result(request_id: &str, phase: &str, message: &str) {
    let script = format!(
        "window.boostopiaNative&&typeof window.boostopiaNative.receiveResult==='function'&&window.boostopiaNative.receiveResult({{requestId:{},phase:{},message:{}}});",
        crate::json_string(request_id),
        crate::json_string(phase),
        crate::json_string(message)
    );
    HOST.with(|slot| {
        if let Some(host) = slot.borrow().as_ref() {
            if let Err(error) = host.webview().execute_script(&script, |_| {}) {
                crate::log(&format!("Could not deliver Redline result for request {}: {error}", request_id));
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
            if let Err(error) = host.controller().set_bounds(rect.left, rect.top, rect.right, rect.bottom) {
                crate::log(&format!("WebView2 bounds update failed for {}x{}: {error}", rect.right - rect.left, rect.bottom - rect.top));
            }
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
