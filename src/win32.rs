use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};

use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_EXCLUDED_FROM_PEEK, DwmSetWindowAttribute};
use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, FindWindowExW, FindWindowW, GWL_EXSTYLE, GWL_STYLE, GWLP_HWNDPARENT,
    GWLP_WNDPROC, GetCursorPos, GetForegroundWindow, GetWindowLongPtrW, HWND_BOTTOM, HWND_TOP,
    HWND_TOPMOST, IsIconic, IsWindowVisible, MA_NOACTIVATE, RegisterWindowMessageW,
    SPI_GETWORKAREA, SW_HIDE, SW_RESTORE, SW_SHOW, SW_SHOWNOACTIVATE, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetForegroundWindow, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, SystemParametersInfoW, WINDOWPOS, WM_MOUSEACTIVATE,
    WM_WINDOWPOSCHANGING, WNDPROC, WS_BORDER, WS_CAPTION, WS_EX_APPWINDOW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT, WS_MAXIMIZEBOX, WS_MINIMIZEBOX,
    WS_POPUP, WS_SYSMENU, WS_THICKFRAME,
};
use windows::core::w;

static PREV_CANVAS_WNDPROC: AtomicIsize = AtomicIsize::new(0);
static CANVAS_POSITIONING: AtomicBool = AtomicBool::new(false);
static TASKBAR_CREATED_MSG: AtomicU32 = AtomicU32::new(0);

/// Extracts the Win32 HWND from a GPUI Window.
pub fn hwnd_from_window(window: &Window) -> Option<HWND> {
    let raw = HasWindowHandle::window_handle(window).ok()?;
    match raw.as_raw() {
        RawWindowHandle::Win32(h) => Some(HWND(h.hwnd.get() as *mut _)),
        _ => None,
    }
}

/// Returns the primary monitor work area (screen bounds excluding the taskbar).
pub fn get_primary_work_area() -> RECT {
    let mut rect = RECT::default();
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut rect as *mut RECT as *mut _),
            Default::default(),
        );
    }
    if rect.right <= rect.left || rect.bottom <= rect.top {
        RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        }
    } else {
        rect
    }
}

/// Reads the current cursor position in screen coordinates.
pub fn get_cursor_pos() -> (i32, i32) {
    let mut pt = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut pt);
    }
    (pt.x, pt.y)
}

/// Returns the currently focused foreground window HWND.
pub fn get_foreground_hwnd() -> Option<HWND> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() { None } else { Some(hwnd) }
    }
}

/// Finds the desktop window hosting `SHELLDLL_DefView` (`Progman` or a `WorkerW`).
unsafe fn find_desktop_window() -> Option<HWND> {
    unsafe {
        if let Ok(progman) = FindWindowW(w!("Progman"), None)
            && !progman.0.is_null()
            && FindWindowExW(Some(progman), None, w!("SHELLDLL_DefView"), None).is_ok()
        {
            return Some(progman);
        }

        let mut worker = HWND::default();
        loop {
            match FindWindowExW(None, Some(worker), w!("WorkerW"), None) {
                Ok(next) if !next.0.is_null() => {
                    worker = next;
                    if FindWindowExW(Some(worker), None, w!("SHELLDLL_DefView"), None).is_ok() {
                        return Some(worker);
                    }
                }
                _ => return None,
            }
        }
    }
}

/// Pins the desktop canvas window behind all apps, owned by the desktop shell (`SHELLDLL_DefView`),
/// and excludes it from Aero Peek.
unsafe fn pin_to_desktop(hwnd: HWND) {
    unsafe {
        if let Some(desktop) = find_desktop_window() {
            SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, desktop.0 as isize);
        }

        let exclude: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_EXCLUDED_FROM_PEEK,
            &exclude as *const _ as *const _,
            std::mem::size_of::<i32>() as u32,
        );

        let _ = SetWindowPos(
            hwnd,
            Some(HWND_BOTTOM),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

/// Subclass window procedure for the desktop canvas HWND:
/// - `WM_WINDOWPOSCHANGING`: forces `HWND_BOTTOM` whenever not in Position Mode
/// - `WM_MOUSEACTIVATE`: returns `MA_NOACTIVATE` so clicks never steal focus
/// - `TaskbarCreated`: re-pins to the desktop automatically after `explorer.exe` restarts
unsafe extern "system" fn desktop_canvas_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        let tb_msg = TASKBAR_CREATED_MSG.load(Ordering::Relaxed);
        if tb_msg != 0 && msg == tb_msg {
            pin_to_desktop(hwnd);
            return LRESULT(0);
        }

        match msg {
            WM_WINDOWPOSCHANGING if !CANVAS_POSITIONING.load(Ordering::Relaxed) => {
                let pos = &mut *(lparam.0 as *mut WINDOWPOS);
                pos.hwndInsertAfter = HWND_BOTTOM;
            }
            WM_MOUSEACTIVATE => {
                return LRESULT(MA_NOACTIVATE as isize);
            }
            _ => {}
        }

        let prev_ptr = PREV_CANVAS_WNDPROC.load(Ordering::Relaxed);
        if prev_ptr != 0 {
            let prev: WNDPROC = std::mem::transmute(prev_ptr);
            CallWindowProcW(prev, hwnd, msg, wparam, lparam)
        } else {
            LRESULT(0)
        }
    }
}

/// Removes all native Win32 frame/caption/close-button chrome from a window.
pub fn strip_window_chrome(hwnd: HWND) {
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let remove = (WS_CAPTION.0
            | WS_THICKFRAME.0
            | WS_SYSMENU.0
            | WS_MINIMIZEBOX.0
            | WS_MAXIMIZEBOX.0
            | WS_BORDER.0) as isize;
        let new_style = (style & !remove) | (WS_POPUP.0 as isize);
        SetWindowLongPtrW(hwnd, GWL_STYLE, new_style);
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

/// Configures the single Rainmeter-style desktop canvas window:
/// - Strips native chrome
/// - No taskbar / Alt-Tab entry (`WS_EX_TOOLWINDOW`)
/// - Never steals focus (`WS_EX_NOACTIVATE`)
/// - Pinned to desktop (`Progman`/`WorkerW` + `DWMWA_EXCLUDED_FROM_PEEK`)
/// - Subclassed to enforce `HWND_BOTTOM`, `MA_NOACTIVATE`, and `TaskbarCreated` re-pin
pub fn setup_desktop_canvas_window(hwnd: HWND) {
    strip_window_chrome(hwnd);
    unsafe {
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let new_style = (ex_style & !(WS_EX_APPWINDOW.0 as isize))
            | (WS_EX_TOOLWINDOW.0 as isize)
            | (WS_EX_NOACTIVATE.0 as isize)
            | (WS_EX_LAYERED.0 as isize);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_style);

        let tb_msg = RegisterWindowMessageW(w!("TaskbarCreated"));
        TASKBAR_CREATED_MSG.store(tb_msg, Ordering::Relaxed);

        if PREV_CANVAS_WNDPROC.load(Ordering::Relaxed) == 0 {
            let prev = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, desktop_canvas_wnd_proc as *const () as isize);
            PREV_CANVAS_WNDPROC.store(prev, Ordering::Relaxed);
        }

        pin_to_desktop(hwnd);
    }
}

/// Places the single desktop canvas window flush over the monitor work area (ending at taskbar).
pub fn place_desktop_canvas(hwnd: HWND, work_area: RECT, on_top: bool) {
    let w = (work_area.right - work_area.left).max(100);
    let h = (work_area.bottom - work_area.top).max(100);
    CANVAS_POSITIONING.store(on_top, Ordering::Relaxed);
    let insert_after = if on_top { HWND_TOPMOST } else { HWND_BOTTOM };
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            Some(insert_after),
            work_area.left,
            work_area.top,
            w,
            h,
            SWP_FRAMECHANGED | SWP_NOACTIVATE,
        );
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
}

/// Toggles Rainmeter-style click-through on the desktop canvas window so empty space
/// between widgets passes every click straight through to desktop icons & wallpaper.
pub fn set_click_through(hwnd: HWND, click_through: bool) {
    unsafe {
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let transparent_bit = WS_EX_TRANSPARENT.0 as isize;
        let has_it = (ex_style & transparent_bit) != 0;
        if click_through == has_it {
            return;
        }
        let new_style = if click_through {
            ex_style | (WS_EX_LAYERED.0 as isize) | transparent_bit
        } else {
            ex_style & !transparent_bit
        };
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_style);
    }
}

/// Re-shows the desktop canvas if Windows hid/minimized it (e.g. after pressing Win+D).
pub fn ensure_canvas_visible(hwnd: HWND, on_top: bool) {
    CANVAS_POSITIONING.store(on_top, Ordering::Relaxed);
    unsafe {
        if IsIconic(hwnd).as_bool() || !IsWindowVisible(hwnd).as_bool() {
            let insert_after = if on_top { HWND_TOPMOST } else { HWND_BOTTOM };
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(
                hwnd,
                Some(insert_after),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }
}

/// Brings the canvas temporarily to `HWND_TOPMOST` (Position Mode) or pins it to `HWND_BOTTOM`.
pub fn set_canvas_zorder(hwnd: HWND, on_top: bool) {
    CANVAS_POSITIONING.store(on_top, Ordering::Relaxed);
    let insert_after = if on_top { HWND_TOPMOST } else { HWND_BOTTOM };
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            Some(insert_after),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

/// Disables resizing and maximizing on a titled window (`WS_THICKFRAME | WS_MAXIMIZEBOX`).
pub fn disable_window_resize(hwnd: HWND) {
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let remove = (WS_THICKFRAME.0 | WS_MAXIMIZEBOX.0) as isize;
        SetWindowLongPtrW(hwnd, GWL_STYLE, style & !remove);
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

/// Shows and focuses the main manager window.
pub fn show_manager_window(hwnd: HWND) {
    unsafe {
        let _ = ShowWindow(hwnd, SW_RESTORE);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetWindowPos(hwnd, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
        let _ = SetForegroundWindow(hwnd);
    }
}

/// Hides a window and trims unused working-set memory pages back to Windows.
pub fn hide_window(hwnd: HWND) {
    unsafe {
        let _ = ShowWindow(hwnd, SW_HIDE);
    }
    trim_working_set();
}

/// Asks Windows to move unused memory pages out of the process working set.
/// Great for tray-resident apps once startup/Manager UI work is idle.
pub fn trim_working_set() {
    unsafe {
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}
