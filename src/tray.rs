use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, OnceLock};
use std::thread;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, DeleteObject, HGDIOBJ,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, HICON,
    HWND_MESSAGE, ICONINFO, MF_SEPARATOR, MF_STRING, MSG, PostQuitMessage, RegisterClassW,
    SetForegroundWindow, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TrackPopupMenu, TranslateMessage,
    WM_APP, WM_COMMAND, WM_DESTROY, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP, WNDCLASSW,
};
use windows::core::PCWSTR;

const WM_TRAY_ICON: u32 = WM_APP + 1;
const TRAY_ICON_ID: u32 = 1;

const MENU_OPEN: usize = 1001;
const MENU_TOGGLE_WIDGETS: usize = 1002;
const MENU_QUIT: usize = 1003;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayCommand {
    ShowManager,
    ToggleWidgets,
    Quit,
}

static TRAY_TX: OnceLock<Sender<TrayCommand>> = OnceLock::new();
static WIDGETS_VISIBLE_FLAG: OnceLock<Arc<std::sync::atomic::AtomicBool>> = OnceLock::new();

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Generates a crisp 16x16 dark-blue rounded clock badge icon for the Windows system tray.
unsafe fn create_clock_tray_icon() -> HICON {
    const W: i32 = 16;
    const H: i32 = 16;
    let mut pixels = vec![0u32; (W * H) as usize];

    for y in 0..H {
        for x in 0..W {
            let idx = (y * W + x) as usize;
            let dx = (x as f32 - 7.5).abs();
            let dy = (y as f32 - 7.5).abs();
            let dist = (dx * dx + dy * dy).sqrt();

            if dist <= 7.2 {
                // Dark indigo/slate background circle
                let mut color = 0xFF1E293Bu32;
                // Subtle bright ring border
                if dist >= 5.7 {
                    color = 0xFF60A5FAu32;
                }
                // Clock hands: vertical minute hand + horizontal hour hand
                let is_minute_hand = x == 7 && (4..=8).contains(&y);
                let is_hour_hand = y == 8 && (7..=11).contains(&x);
                if is_minute_hand || is_hour_hand {
                    color = 0xFFFFFFFFu32;
                }
                pixels[idx] = color;
            }
        }
    }

    let color_bmp = unsafe { CreateBitmap(W, H, 1, 32, Some(pixels.as_ptr() as *const _)) };
    let mask_bytes = vec![0u8; ((W * H) / 8) as usize];
    let mask_bmp = unsafe { CreateBitmap(W, H, 1, 1, Some(mask_bytes.as_ptr() as *const _)) };

    let icon_info = ICONINFO {
        fIcon: true.into(),
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: mask_bmp,
        hbmColor: color_bmp,
    };

    let icon = unsafe { CreateIconIndirect(&icon_info) }.unwrap_or_default();
    unsafe {
        let _ = DeleteObject(HGDIOBJ(color_bmp.0));
        let _ = DeleteObject(HGDIOBJ(mask_bmp.0));
    }
    icon
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TRAY_ICON => {
            let event = (lparam.0 & 0xFFFF) as u32;
            match event {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                    if let Some(tx) = TRAY_TX.get() {
                        let _ = tx.send(TrayCommand::ShowManager);
                    }
                }
                WM_RBUTTONUP => unsafe {
                    let menu = CreatePopupMenu();
                    if let Ok(menu) = menu {
                        let visible = WIDGETS_VISIBLE_FLAG
                            .get()
                            .map(|f| f.load(std::sync::atomic::Ordering::Relaxed))
                            .unwrap_or(true);
                        let open_lbl = to_wide("Open Alaat Widgets");
                        let toggle_lbl = to_wide(if visible {
                            "Hide Desktop Widgets"
                        } else {
                            "Show Desktop Widgets"
                        });
                        let quit_lbl = to_wide("Quit Alaat");

                        let _ = AppendMenuW(menu, MF_STRING, MENU_OPEN, PCWSTR(open_lbl.as_ptr()));
                        let _ = AppendMenuW(
                            menu,
                            MF_STRING,
                            MENU_TOGGLE_WIDGETS,
                            PCWSTR(toggle_lbl.as_ptr()),
                        );
                        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                        let _ = AppendMenuW(menu, MF_STRING, MENU_QUIT, PCWSTR(quit_lbl.as_ptr()));

                        let mut pt = POINT::default();
                        let _ = GetCursorPos(&mut pt);
                        let _ = SetForegroundWindow(hwnd);
                        let _ = TrackPopupMenu(
                            menu,
                            TPM_LEFTALIGN | TPM_BOTTOMALIGN,
                            pt.x,
                            pt.y,
                            Some(0),
                            hwnd,
                            None,
                        );
                        let _ = DestroyMenu(menu);
                    }
                },
                _ => {}
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = wparam.0 & 0xFFFF;
            if let Some(tx) = TRAY_TX.get() {
                match id {
                    MENU_OPEN => {
                        let _ = tx.send(TrayCommand::ShowManager);
                    }
                    MENU_TOGGLE_WIDGETS => {
                        let _ = tx.send(TrayCommand::ToggleWidgets);
                    }
                    MENU_QUIT => {
                        let _ = tx.send(TrayCommand::Quit);
                    }
                    _ => {}
                }
            }
            LRESULT(0)
        }
        WM_DESTROY => unsafe {
            PostQuitMessage(0);
            LRESULT(0)
        },
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub struct TrayHandle {
    pub rx: Receiver<TrayCommand>,
    pub widgets_visible: Arc<std::sync::atomic::AtomicBool>,
}

/// Spawns the Windows system tray icon on a dedicated message-loop thread.
pub fn spawn_tray(initial_visible: bool) -> TrayHandle {
    let (tx, rx) = mpsc::channel();
    let visible_flag = Arc::new(std::sync::atomic::AtomicBool::new(initial_visible));

    let _ = TRAY_TX.set(tx);
    let _ = WIDGETS_VISIBLE_FLAG.set(Arc::clone(&visible_flag));

    thread::spawn(|| unsafe {
        let class_name = to_wide("AlaatTrayMessageWindow");
        let hinstance = GetModuleHandleW(None).unwrap_or_default();

        let wc = WNDCLASSW {
            lpfnWndProc: Some(tray_wnd_proc),
            hInstance: hinstance.into(),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            Default::default(),
            PCWSTR(class_name.as_ptr()),
            PCWSTR(class_name.as_ptr()),
            Default::default(),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(hinstance.into()),
            None,
        );

        let Ok(hwnd) = hwnd else {
            return;
        };

        let hicon = create_clock_tray_icon();

        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: TRAY_ICON_ID,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_TRAY_ICON,
            hIcon: hicon,
            ..Default::default()
        };

        let tip = to_wide("Alaat Desktop Widgets");
        for (i, ch) in tip.iter().enumerate().take(nid.szTip.len()) {
            nid.szTip[i] = *ch;
        }

        let _ = Shell_NotifyIconW(NIM_ADD, &nid);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        if !hicon.is_invalid() {
            let _ = DestroyIcon(hicon);
        }
        let _ = DestroyWindow(hwnd);
    });

    TrayHandle {
        rx,
        widgets_visible: visible_flag,
    }
}
