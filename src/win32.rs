use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GWL_STYLE, GetCursorPos, GetForegroundWindow, GetWindowLongPtrW, HWND_BOTTOM,
    HWND_TOP, HWND_TOPMOST, IsIconic, IsWindowVisible, SPI_GETWORKAREA, SW_HIDE, SW_RESTORE,
    SW_SHOW, SW_SHOWNOACTIVATE, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_NOZORDER, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    SystemParametersInfoW, WS_BORDER, WS_CAPTION, WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU,
    WS_THICKFRAME,
};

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
/// - Strips all native window chrome
/// - No taskbar / Alt-Tab entry (`WS_EX_TOOLWINDOW`)
/// - Never steals focus (`WS_EX_NOACTIVATE`)
/// - Leaves window unowned (`GWLP_HWNDPARENT = 0`) so **Win + D** toggles apps open/closed properly
pub fn setup_desktop_canvas_window(hwnd: HWND) {
    strip_window_chrome(hwnd);
    unsafe {
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let new_style = (ex_style & !(WS_EX_APPWINDOW.0 as isize))
            | (WS_EX_TOOLWINDOW.0 as isize)
            | (WS_EX_NOACTIVATE.0 as isize)
            | (WS_EX_LAYERED.0 as isize);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_style);

        let _ = SetWindowPos(
            hwnd,
            Some(HWND_BOTTOM),
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

/// Places the single desktop canvas window flush over the monitor work area (ending at taskbar).
pub fn place_desktop_canvas(hwnd: HWND, work_area: RECT, on_top: bool) {
    let w = (work_area.right - work_area.left).max(100);
    let h = (work_area.bottom - work_area.top).max(100);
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

/// Re-shows the desktop canvas if Windows hid/minimized it (e.g. after pressing Win+D),
/// without stealing focus or breaking the second Win+D restore of other apps.
pub fn ensure_canvas_visible(hwnd: HWND, on_top: bool) {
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

/// Brings the canvas temporarily to `HWND_TOPMOST` (initial launch or Position Mode).
pub fn set_canvas_zorder(hwnd: HWND, on_top: bool) {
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

/// Shows and focuses the main manager window.
pub fn show_manager_window(hwnd: HWND) {
    unsafe {
        let _ = ShowWindow(hwnd, SW_RESTORE);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetWindowPos(hwnd, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
        let _ = SetForegroundWindow(hwnd);
    }
}

/// Hides a window.
pub fn hide_window(hwnd: HWND) {
    unsafe {
        let _ = ShowWindow(hwnd, SW_HIDE);
    }
}
