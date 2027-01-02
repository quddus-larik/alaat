use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use gpui::{
    App, Bounds, Context, ExternalPaths, FocusHandle, FontWeight, KeyDownEvent, Render,
    SharedString, Window, WindowAppearance, canvas, div, fill, hsla, point, prelude::*, px, rgb,
    size, svg,
};

use crate::state::{
    AppRuntimeState, ImportedThemeInfo, SidebarTab, ThemeMode, WIDGET_CORNER_RADIUS, WidgetConfig,
    WidgetKind, WidgetTheme, clamp_to_canvas, snap_to_canvas_grid,
};
use crate::win32;

/// HeroUI Light & Dark Mode tokens mapped from OKLCH -> sRGB (Manager window only).
#[derive(Clone, Copy)]
struct ThemePalette {
    is_dark: bool,
    bg_shell: u32,
    bg_sidebar: u32,
    bg_pack_rail: u32,
    bg_window: u32,
    bg_card: u32,
    bg_surface: u32,
    bg_surface_hover: u32,
    bg_field: u32,
    border: u32,
    separator: u32,
    accent: u32,
    accent_hover: u32,
    accent_fg: u32,
    text_primary: u32,
    text_secondary: u32,
    text_tertiary: u32,
    text_eyebrow: u32,
}

impl ThemePalette {
    fn from_appearance(appearance: WindowAppearance) -> Self {
        match appearance {
            WindowAppearance::Light | WindowAppearance::VibrantLight => Self::light(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Self::dark(),
        }
    }

    fn light() -> Self {
        Self {
            is_dark: false,
            bg_shell: 0xf5f5f5,
            bg_sidebar: 0xebebed,
            bg_pack_rail: 0xf2f2f4,
            bg_window: 0xf7f7f8,
            bg_card: 0xffffff,
            bg_surface: 0xececee,
            bg_surface_hover: 0xe2e2e5,
            bg_field: 0xffffff,
            border: 0xe0e0e2,
            separator: 0xe4e4e7,
            accent: 0x0a0a0a,
            accent_hover: 0x262626,
            accent_fg: 0xfcfcfc,
            text_primary: 0x18181a,
            text_secondary: 0x3f3f46,
            text_tertiary: 0x6e6e73,
            text_eyebrow: 0x52525b,
        }
    }

    fn dark() -> Self {
        Self {
            is_dark: true,
            bg_shell: 0x080809,
            bg_sidebar: 0x0d0d0f,
            bg_pack_rail: 0x121214,
            bg_window: 0x09090b,
            bg_card: 0x18181a,
            bg_surface: 0x242426,
            bg_surface_hover: 0x29292b,
            bg_field: 0x18181a,
            border: 0x2b2b2d,
            separator: 0x222224,
            accent: 0xfafafa,
            accent_hover: 0xe4e4e7,
            accent_fg: 0x0c0c0d,
            text_primary: 0xfdfdfd,
            text_secondary: 0xe4e4e7,
            text_tertiary: 0xa1a1a3,
            text_eyebrow: 0x8e8e91,
        }
    }

    fn active_bg(&self) -> gpui::Hsla {
        if self.is_dark {
            hsla(0.0, 0.0, 1.0, 0.12)
        } else {
            hsla(0.0, 0.0, 0.0, 0.08)
        }
    }

    fn hover_bg(&self) -> gpui::Hsla {
        if self.is_dark {
            hsla(0.0, 0.0, 1.0, 0.07)
        } else {
            hsla(0.0, 0.0, 0.0, 0.05)
        }
    }
}

std::thread_local! {
    static CURRENT_THEME: std::cell::Cell<ThemePalette> = const {
        std::cell::Cell::new(ThemePalette {
            is_dark: true,
            bg_shell: 0x080809,
            bg_sidebar: 0x0d0d0f,
            bg_pack_rail: 0x121214,
            bg_window: 0x09090b,
            bg_card: 0x18181a,
            bg_surface: 0x242426,
            bg_surface_hover: 0x29292b,
            bg_field: 0x18181a,
            border: 0x2b2b2d,
            separator: 0x222224,
            accent: 0xfafafa,
            accent_hover: 0xe4e4e7,
            accent_fg: 0x0c0c0d,
            text_primary: 0xfdfdfd,
            text_secondary: 0xe4e4e7,
            text_tertiary: 0xa1a1a3,
            text_eyebrow: 0x8e8e91,
        })
    };
}

fn t() -> ThemePalette {
    CURRENT_THEME.with(|c| c.get())
}

// Crisp outline icons sourced from IconMCP (https://iconmcp.com)
const ICON_LIVE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M1.75 8 L4.5 8 L6.25 3 L9.75 13 L11.5 8 L14.25 8"/></svg>"#;

const ICON_STORE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M5.086 5 L10.914 5 C11.952 5 12.818 5.795 12.907 6.829 L13.314 11.579 C13.414 12.747 12.493 13.75 11.321 13.75 L4.679 13.75 C3.507 13.75 2.586 12.747 2.686 11.579 L3.093 6.829 C3.182 5.795 4.048 5 5.086 5 Z"/><path d="M5.75 7 V4.5 A2.25 2.25 0 0 1 10.25 4.5 V7"/></svg>"#;

const ICON_PLUS_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><line x1="8" y1="2.75" x2="8" y2="13.25"/><line x1="2.75" y1="8" x2="13.25" y2="8"/></svg>"#;

const ICON_SETTINGS_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M6.663 3.269 L6.631 2.646 C6.611 2.246 6.93 1.91 7.33 1.91 L8.67 1.91 C9.07 1.91 9.389 2.246 9.369 2.646 L9.337 3.269 C9.324 3.532 9.459 3.779 9.686 3.911 L10.698 4.495 C10.926 4.626 11.208 4.619 11.428 4.476 L11.953 4.137 C12.289 3.92 12.739 4.028 12.939 4.375 L13.609 5.535 C13.809 5.882 13.678 6.326 13.322 6.508 L12.766 6.793 C12.532 6.912 12.385 7.153 12.385 7.416 L12.385 8.584 C12.385 8.847 12.532 9.088 12.766 9.207 L13.322 9.492 C13.678 9.674 13.809 10.118 13.609 10.465 L12.939 11.625 C12.739 11.972 12.289 12.08 11.953 11.863 L11.428 11.524 C11.208 11.381 10.926 11.374 10.698 11.505 L9.686 12.089 C9.459 12.221 9.324 12.468 9.337 12.731 L9.369 13.354 C9.389 13.754 9.07 14.09 8.67 14.09 L7.33 14.09 C6.93 14.09 6.611 13.754 6.631 13.354 L6.663 12.731 C6.676 12.468 6.541 12.221 6.314 12.089 L5.302 11.505 C5.074 11.374 4.792 11.381 4.572 11.524 L4.047 11.863 C3.711 12.08 3.261 11.972 3.061 11.625 L2.391 10.465 C2.191 10.118 2.322 9.674 2.678 9.492 L3.234 9.207 C3.468 9.088 3.615 8.847 3.615 8.584 L3.615 7.416 C3.615 7.153 3.468 6.912 3.234 6.793 L2.678 6.508 C2.322 6.326 2.191 5.882 2.391 5.535 L3.061 4.375 C3.261 4.028 3.711 3.92 4.047 4.137 L4.572 4.476 C4.792 4.619 5.074 4.626 5.302 4.495 L6.314 3.911 C6.541 3.779 6.676 3.532 6.663 3.269 Z"/><circle cx="8" cy="8" r="2"/></svg>"#;

const ICON_SEARCH_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><circle cx="7" cy="7" r="4.75"/><line x1="10.375" y1="10.375" x2="13.75" y2="13.75"/></svg>"#;

const ICON_CLOSE_SM_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><line x1="4.25" y1="4.25" x2="11.75" y2="11.75"/><line x1="11.75" y1="4.25" x2="4.25" y2="11.75"/></svg>"#;

const ICON_FOLDER_PLUS_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M7.5 12.75 L4.25 12.75 C3.145 12.75 2.25 11.855 2.25 10.75 L2.25 5.25 C2.25 4.145 3.145 3.25 4.25 3.25 L5.33 3.25 C5.914 3.25 6.469 3.505 6.849 3.948 L7.151 4.302 C7.531 4.745 8.086 5 8.67 5 L12.5 5 C13.19 5 13.75 5.56 13.75 6.25 L13.75 7.5"/><line x1="11.75" y1="9.75" x2="11.75" y2="13.75"/><line x1="9.75" y1="11.75" x2="13.75" y2="11.75"/></svg>"#;

const ICON_TRASH_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M3.5 4.25 L4.105 11.907 C4.187 12.948 5.055 13.75 6.098 13.75 L9.902 13.75 C10.945 13.75 11.813 12.948 11.895 11.907 L12.5 4.25"/><line x1="2.25" y1="4.25" x2="13.75" y2="4.25"/><path d="M6 4.25 L6 3.25 C6 2.698 6.448 2.25 7 2.25 L9 2.25 C9.552 2.25 10 2.698 10 3.25 L10 4.25"/><line x1="6.75" y1="7" x2="6.75" y2="11"/><line x1="9.25" y1="7" x2="9.25" y2="11"/></svg>"#;

const ICON_CHECK_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M2.75 8.5 L6.25 12 L13.25 4.5"/></svg>"#;

const ICON_EYE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M2 8 C3.4 5.2 5.6 3.75 8 3.75 C10.4 3.75 12.6 5.2 14 8 C12.6 10.8 10.4 12.25 8 12.25 C5.6 12.25 3.4 10.8 2 8 Z"/><circle cx="8" cy="8" r="2.25"/></svg>"#;

const ICON_EYE_OFF_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M6.129 4.059 C6.731 3.854 7.358 3.75 8 3.75 C10.4 3.75 12.6 5.2 14 8 C13.547 8.906 13.011 9.67 12.411 10.29 M9.871 11.941 C9.269 12.146 8.642 12.25 8 12.25 C5.6 12.25 3.4 10.8 2 8 C2.453 7.094 2.989 6.33 3.589 5.71"/><path d="M8.22 10.239 A2.25 2.25 0 0 1 5.761 7.78 M7.78 5.761 A2.25 2.25 0 0 1 10.25 8 A2.25 2.25 0 0 1 10.239 8.22"/><line x1="2.75" y1="2.75" x2="13.25" y2="13.25"/></svg>"#;

const ICON_POS_TL_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><g transform="rotate(-90 8 8)"><line x1="3.5" y1="12.5" x2="12.5" y2="3.5"/><path d="M6 3.5 L12.5 3.5 L12.5 10"/></g></svg>"#;

const ICON_POS_TR_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><line x1="3.5" y1="12.5" x2="12.5" y2="3.5"/><path d="M6 3.5 L12.5 3.5 L12.5 10"/></svg>"#;

const ICON_POS_CENTER_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><rect x="2.25" y="2.75" width="11.5" height="10.5" rx="2"/><line x1="4.75" y1="5.5" x2="11.25" y2="5.5"/><line x1="6.25" y1="8" x2="9.75" y2="8"/><line x1="5.25" y1="10.5" x2="10.75" y2="10.5"/></svg>"#;

const ICON_POS_BR_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><g transform="rotate(90 8 8)"><line x1="3.5" y1="12.5" x2="12.5" y2="3.5"/><path d="M6 3.5 L12.5 3.5 L12.5 10"/></g></svg>"#;

const ICON_THEME_SYSTEM_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><rect x="1.75" y="2.5" width="12.5" height="8.5" rx="2"/><line x1="8" y1="11" x2="8" y2="13.5"/><line x1="5.25" y1="13.5" x2="10.75" y2="13.5"/></svg>"#;

const ICON_THEME_LIGHT_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><circle cx="8" cy="8" r="2.75"/><line x1="8" y1="3.25" x2="8" y2="2"/><line x1="11.3588" y1="4.6412" x2="12.2426" y2="3.7574"/><line x1="12.75" y1="8" x2="14" y2="8"/><line x1="11.3588" y1="11.3588" x2="12.2426" y2="12.2426"/><line x1="8" y1="12.75" x2="8" y2="14"/><line x1="4.6412" y1="11.3588" x2="3.7574" y2="12.2426"/><line x1="3.25" y1="8" x2="2" y2="8"/><line x1="4.6412" y1="4.6412" x2="3.7574" y2="3.7574"/></svg>"#;

const ICON_THEME_DARK_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M13.5 9.5 A5.75 5.75 0 1 1 6.5 2.5 A5 5 0 0 0 13.5 9.5 Z"/></svg>"#;

#[derive(Clone, Copy)]
struct WidgetPack {
    id: &'static str,
    name: &'static str,
    author: &'static str,
    description: &'static str,
    theme: WidgetTheme,
    kinds: &'static [WidgetKind],
}

const PACKS: &[WidgetPack] = &[
    WidgetPack {
        id: "minima",
        name: "Minima Pack",
        author: "Alaat",
        description: "Minimal clock, date, dot matrices, and live calendars.",
        theme: WidgetTheme::Light,
        kinds: &[
            WidgetKind::Date,
            WidgetKind::AnalogClock,
            WidgetKind::DayProgress,
            WidgetKind::MonthCalendar,
            WidgetKind::WeekStrip,
            WidgetKind::CalendarSplit,
            WidgetKind::YearProgress,
            WidgetKind::DigitalClock,
        ],
    },
    WidgetPack {
        id: "minima-dark",
        name: "Minima Dark",
        author: "Alaat",
        description: "Dark monochrome clock, date, dot matrices, and live calendars.",
        theme: WidgetTheme::Dark,
        kinds: &[
            WidgetKind::Date,
            WidgetKind::AnalogClock,
            WidgetKind::DayProgress,
            WidgetKind::MonthCalendar,
            WidgetKind::WeekStrip,
            WidgetKind::CalendarSplit,
            WidgetKind::YearProgress,
            WidgetKind::DigitalClock,
        ],
    },
];

#[derive(Clone, Debug, PartialEq, Eq)]
enum SelectedPack {
    Builtin(&'static str),
    Imported(String),
}

enum Anchor {
    TopLeft,
    TopRight,
    Center,
    BottomRight,
}

pub struct ManagerView {
    hwnd_configured: bool,
    selected_pack: SelectedPack,
    search_query: String,
    search_focus: FocusHandle,
    import_status: Option<(bool, String)>,
    data_runtime: alaat_engine::DataRuntime,
    theme_cache: HashMap<String, (Option<std::time::SystemTime>, alaat_engine::ThemePackage)>,
    loaded_font_paths: HashSet<PathBuf>,
}

impl ManagerView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            hwnd_configured: false,
            selected_pack: SelectedPack::Builtin("minima"),
            search_query: String::new(),
            search_focus: cx.focus_handle(),
            import_status: None,
            data_runtime: alaat_engine::DataRuntime::new(),
            theme_cache: HashMap::new(),
            loaded_font_paths: HashSet::new(),
        }
    }

    fn ensure_hwnd_setup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.hwnd_configured {
            return;
        }
        if let Some(hwnd) = win32::hwnd_from_window(window) {
            win32::disable_window_resize(hwnd);
            cx.global_mut::<AppRuntimeState>().manager_hwnd = Some(hwnd.0 as isize);
            window.on_window_should_close(cx, |window, _cx| {
                if let Some(hwnd) = win32::hwnd_from_window(window) {
                    win32::hide_window(hwnd);
                }
                false
            });
            self.hwnd_configured = true;
        }
    }

    fn refresh_canvas(cx: &mut App) {
        let handle = cx.global::<AppRuntimeState>().canvas_handle;
        if let Some(h) = handle {
            let _ = h.update(cx, |_, window, _| {
                window.refresh();
            });
        }
    }

    fn on_search_key_down(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ks = &event.keystroke;
        if ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform {
            return;
        }
        match ks.key.as_str() {
            "backspace" => {
                self.search_query.pop();
                cx.notify();
            }
            "escape" => {
                if !self.search_query.is_empty() {
                    self.search_query.clear();
                    cx.notify();
                }
            }
            "space" => {
                self.search_query.push(' ');
                cx.notify();
            }
            _ => {
                if let Some(ch) = ks.key_char.as_deref() {
                    if !ch.chars().any(|c| c.is_control()) {
                        self.search_query.push_str(ch);
                        cx.notify();
                    }
                } else if ks.key.len() == 1 {
                    self.search_query.push_str(&ks.key);
                    cx.notify();
                }
            }
        }
    }

    fn handle_dropped_paths(&mut self, paths: &ExternalPaths, cx: &mut Context<Self>) {
        let mut last_added_path: Option<String> = None;
        let mut added = 0usize;
        let mut last_error: Option<String> = None;

        for path in paths.paths() {
            match validate_theme_folder(path) {
                Ok(info) => {
                    self.theme_cache.remove(&info.path);
                    let path_str = info.path.clone();
                    let state = cx.global_mut::<AppRuntimeState>();
                    if let Some(existing) = state
                        .persisted
                        .imported_themes
                        .iter_mut()
                        .find(|t| t.path == info.path)
                    {
                        *existing = info;
                    } else {
                        state.persisted.imported_themes.push(info);
                    }
                    state.save();
                    last_added_path = Some(path_str);
                    added += 1;
                }
                Err(err) => {
                    last_error = Some(err);
                }
            }
        }

        if added > 0 && last_error.is_none() {
            self.import_status = Some((
                true,
                if added == 1 {
                    "Theme folder added successfully.".to_string()
                } else {
                    format!("{} theme folders added successfully.", added)
                },
            ));
            if let Some(p) = last_added_path {
                self.selected_pack = SelectedPack::Imported(p);
            }
            cx.global_mut::<AppRuntimeState>().active_tab = SidebarTab::Widgets;
        } else if let Some(err) = last_error {
            self.import_status = Some((false, err));
            cx.global_mut::<AppRuntimeState>().active_tab = SidebarTab::Import;
        }

        cx.notify();
    }

    fn load_cached_theme(
        &mut self,
        theme_path: &str,
        cx: &Context<Self>,
    ) -> Result<&alaat_engine::ThemePackage, String> {
        let disk_mtime = alaat_engine::theme_last_modified(theme_path);
        let needs_reload = match self.theme_cache.get(theme_path) {
            None => true,
            Some((cached_mtime, _)) => *cached_mtime != disk_mtime,
        };
        if needs_reload {
            let pkg = alaat_engine::load_theme(theme_path).map_err(|e| e.to_string())?;
            if !pkg.manifest.font_files.is_empty() {
                let mut blobs: Vec<std::borrow::Cow<'static, [u8]>> = Vec::new();
                for fp in &pkg.manifest.font_files {
                    if self.loaded_font_paths.insert(fp.clone())
                        && let Ok(bytes) = std::fs::read(fp)
                    {
                        let leaked: &'static [u8] = Box::leak(bytes.into_boxed_slice());
                        blobs.push(std::borrow::Cow::Borrowed(leaked));
                    }
                }
                if !blobs.is_empty() {
                    let _ = cx.text_system().add_fonts(blobs);
                }
            }
            self.theme_cache
                .insert(theme_path.to_string(), (disk_mtime, pkg));
        }
        self.theme_cache
            .get(theme_path)
            .map(|(_, pkg)| pkg)
            .ok_or_else(|| "Theme failed to load".to_string())
    }

    /// Renders the actual live widget at exact 1:1 `ww × wh` dimensions (matching Desktop pixel-for-pixel).
    fn render_real_widget_stage(
        &mut self,
        cfg: &WidgetConfig,
        cx: &Context<Self>,
    ) -> gpui::AnyElement {
        let (ww, wh) = cfg.logical_size();
        if cfg.kind != WidgetKind::Custom {
            let is_transparent_bg =
                cfg.kind == WidgetKind::DigitalClock && cfg.theme == WidgetTheme::Light;
            let inner = div()
                .relative()
                .w(px(ww))
                .h(px(wh))
                .rounded(px(WIDGET_CORNER_RADIUS))
                .overflow_hidden()
                .when(is_transparent_bg, |el| {
                    el.child(render_transparency_checkerboard())
                })
                .child(crate::desktop_canvas::render_widget_body(cfg));
            return div()
                .rounded(px(WIDGET_CORNER_RADIUS + 1.0))
                .border_1()
                .border_color(rgb(t().border))
                .child(inner)
                .into_any_element();
        }

        let (Some(theme_path), Some(widget_id)) = (
            cfg.custom_theme_path.as_deref(),
            cfg.custom_widget_id.as_deref(),
        ) else {
            return render_stage_error(ww, wh, "Missing theme path");
        };

        let resolved_res = {
            if let Err(err) = self.load_cached_theme(theme_path, cx) {
                return render_stage_error(ww, wh, &err);
            }
            let Some((_, theme_pkg)) = self.theme_cache.get(theme_path) else {
                return render_stage_error(ww, wh, "Theme unavailable");
            };
            let Some(widget_pkg) = theme_pkg.widgets.iter().find(|w| w.config.id == widget_id)
            else {
                return render_stage_error(ww, wh, "Widget not found");
            };
            let data = self.data_runtime.collect(&widget_pkg.config, None);
            alaat_engine::resolve_widget(theme_pkg, widget_pkg, &data).map_err(|e| e.to_string())
        };

        match resolved_res {
            Ok(resolved) => {
                let rw = resolved.size.width_px;
                let rh = resolved.size.height_px;
                let has_transparency = resolved
                    .root
                    .style
                    .background
                    .is_none_or(|c| c.a < 255);
                let inner = div()
                    .relative()
                    .w(px(rw))
                    .h(px(rh))
                    .rounded(px(WIDGET_CORNER_RADIUS))
                    .overflow_hidden()
                    .when(has_transparency, |el| {
                        el.child(render_transparency_checkerboard())
                    })
                    .child(alaat_engine::gpui_renderer::render_widget(&resolved));
                div()
                    .rounded(px(WIDGET_CORNER_RADIUS + 1.0))
                    .border_1()
                    .border_color(rgb(t().border))
                    .child(inner)
                    .into_any_element()
            }
            Err(err) => render_stage_error(ww, wh, &err),
        }
    }

    fn apply_imported_widget(
        theme_id: &str,
        theme_path: &str,
        theme_variant: alaat_engine::ThemeVariant,
        widget_id: &str,
        widget_name: &str,
        width: f32,
        height: f32,
        cx: &mut App,
    ) {
        let full_id = format!("custom:{}:{}", theme_id, widget_id);
        let wtheme = match theme_variant {
            alaat_engine::ThemeVariant::Light => WidgetTheme::Light,
            alaat_engine::ThemeVariant::Dark => WidgetTheme::Dark,
        };
        {
            let state = cx.global_mut::<AppRuntimeState>();
            let (cw, ch) = state.canvas_size;
            if let Some(existing) = state.persisted.widgets.iter_mut().find(|w| w.id == full_id) {
                existing.enabled = true;
                existing.custom_name = Some(widget_name.to_string());
                existing.custom_theme_path = Some(theme_path.to_string());
                existing.custom_widget_id = Some(widget_id.to_string());
                existing.custom_width = Some(width);
                existing.custom_height = Some(height);
                existing.theme = wtheme;
                let (sx, sy) = snap_to_canvas_grid(
                    existing.x as f32,
                    existing.y as f32,
                    width,
                    height,
                    cw,
                    ch,
                );
                existing.x = sx.round() as i32;
                existing.y = sy.round() as i32;
            } else {
                let count = state
                    .persisted
                    .widgets
                    .iter()
                    .filter(|w| w.kind == WidgetKind::Custom)
                    .count() as f32;
                let (sx, sy) =
                    snap_to_canvas_grid(20.0 + count * 180.0, 200.0, width, height, cw, ch);
                state.persisted.widgets.push(WidgetConfig::new_custom(
                    full_id,
                    widget_name.to_string(),
                    theme_path.to_string(),
                    widget_id.to_string(),
                    width,
                    height,
                    sx.round() as i32,
                    sy.round() as i32,
                    wtheme,
                ));
            }
            state.persisted.widgets_visible = true;
            state.save();
        }
        Self::refresh_canvas(cx);
    }

    fn apply_imported_pack(theme_path: &str, cx: &mut App) {
        let Ok(pkg) = alaat_engine::load_theme(theme_path) else {
            return;
        };
        for w in &pkg.widgets {
            Self::apply_imported_widget(
                &pkg.manifest.id,
                theme_path,
                pkg.manifest.variant,
                &w.config.id,
                &w.config.name,
                w.config.size.width_px,
                w.config.size.height_px,
                cx,
            );
        }
    }

    fn apply_pack(kinds: &'static [WidgetKind], theme: WidgetTheme, cx: &mut App) {
        {
            let state = cx.global_mut::<AppRuntimeState>();
            let (cw, ch) = state.canvas_size;
            for w in &mut state.persisted.widgets {
                if w.theme == theme && kinds.contains(&w.kind) {
                    w.enabled = true;
                    let (ww, wh) = w.logical_size();
                    let (cx_pos, cy_pos) =
                        clamp_to_canvas(w.x as f32, w.y as f32, ww, wh, cw, ch);
                    w.x = cx_pos.round() as i32;
                    w.y = cy_pos.round() as i32;
                }
            }
            state.persisted.widgets_visible = true;
            state.save();
        }
        Self::refresh_canvas(cx);
    }

    fn snap_widget(widget_id: &str, anchor: Anchor, cx: &mut App) {
        let state = cx.global_mut::<AppRuntimeState>();
        let (cw, ch) = state.canvas_size;
        if let Some(cfg) = state.get_widget_mut(widget_id) {
            let (ww, wh) = cfg.logical_size();
            let (tx, ty) = match anchor {
                Anchor::TopLeft => (20.0, 20.0),
                Anchor::TopRight => (cw - ww - 20.0, 20.0),
                Anchor::Center => ((cw - ww) / 2.0, (ch - wh) / 2.0),
                Anchor::BottomRight => (cw - ww - 20.0, ch - wh - 20.0),
            };
            let (sx, sy) = snap_to_canvas_grid(tx, ty, ww, wh, cw, ch);
            cfg.x = sx.round() as i32;
            cfg.y = sy.round() as i32;
        }
        state.save();
        Self::refresh_canvas(cx);
    }

    /// Left primary icon rail: Live, Store, Plus, Settings.
    fn render_primary_sidebar(
        &self,
        active_tab: SidebarTab,
        in_use_count: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .w(px(56.0))
            .h_full()
            .flex()
            .flex_col()
            .items_center()
            .py(px(14.0))
            .gap(px(8.0))
            .bg(rgb(t().bg_sidebar))
            .border_r_1()
            .border_color(rgb(t().separator))
            // 1. Live
            .child(sidebar_icon_btn(
                "tab-live",
                ICON_LIVE_SVG,
                if in_use_count > 0 {
                    Some(in_use_count)
                } else {
                    None
                },
                active_tab == SidebarTab::InUse,
                cx.listener(|_, _, _, cx| {
                    cx.global_mut::<AppRuntimeState>().active_tab = SidebarTab::InUse;
                    cx.notify();
                }),
            ))
            // 2. Store
            .child(sidebar_icon_btn(
                "tab-store",
                ICON_STORE_SVG,
                None,
                active_tab == SidebarTab::Widgets,
                cx.listener(|_, _, _, cx| {
                    cx.global_mut::<AppRuntimeState>().active_tab = SidebarTab::Widgets;
                    cx.notify();
                }),
            ))
            // 3. Plus (also accepts dropped theme folders directly)
            .child(
                div()
                    .rounded(px(4.0))
                    .border_1()
                    .border_color(hsla(0.0, 0.0, 0.0, 0.0))
                    .drag_over::<ExternalPaths>(|style, _, _, _| {
                        style
                            .bg(t().active_bg())
                            .border_color(gpui::Hsla::from(rgb(t().accent)))
                    })
                    .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                        this.handle_dropped_paths(paths, cx);
                    }))
                    .child(sidebar_icon_btn(
                        "tab-import",
                        ICON_PLUS_SVG,
                        None,
                        active_tab == SidebarTab::Import,
                        cx.listener(|_, _, _, cx| {
                            cx.global_mut::<AppRuntimeState>().active_tab = SidebarTab::Import;
                            cx.notify();
                        }),
                    )),
            )
            .child(div().flex_1())
            // 4. Settings
            .child(sidebar_icon_btn(
                "tab-settings",
                ICON_SETTINGS_SVG,
                None,
                active_tab == SidebarTab::Settings,
                cx.listener(|_, _, _, cx| {
                    cx.global_mut::<AppRuntimeState>().active_tab = SidebarTab::Settings;
                    cx.notify();
                }),
            ))
    }

    /// Second sidebar: top search input bar + vertical Pack tabs (Name + widget count).
    fn render_packs_sidebar(
        &self,
        imported_themes: &[ImportedThemeInfo],
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let query_lower = self.search_query.trim().to_ascii_lowercase();
        let is_focused = self.search_focus.is_focused(window);
        let focus_for_click = self.search_focus.clone();

        let search_bar = div()
            .id("packs-search-input")
            .track_focus(&self.search_focus)
            .on_key_down(cx.listener(Self::on_search_key_down))
            .on_click(move |_, window, cx| {
                window.focus(&focus_for_click, cx);
            })
            .h(px(34.0))
            .px(px(10.0))
            .rounded(px(4.0))
            .bg(rgb(t().bg_field))
            .border_1()
            .border_color(if is_focused {
                rgb(t().accent)
            } else {
                rgb(t().border)
            })
            .flex()
            .items_center()
            .gap(px(8.0))
            .cursor_text()
            .child(
                svg()
                    .data(ICON_SEARCH_SVG)
                    .size(px(14.0))
                    .text_color(rgb(t().text_tertiary)),
            )
            .child(
                div()
                    .flex_1()
                    .overflow_hidden()
                    .text_size(px(12.5))
                    .text_color(if self.search_query.is_empty() {
                        rgb(t().text_tertiary)
                    } else {
                        rgb(t().text_primary)
                    })
                    .child(if self.search_query.is_empty() {
                        "Search packs...".to_string()
                    } else {
                        self.search_query.clone()
                    }),
            )
            .when(!self.search_query.is_empty(), |el| {
                el.child(
                    div()
                        .id("clear-pack-search")
                        .size(px(18.0))
                        .rounded(px(4.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(t().bg_surface_hover)))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.search_query.clear();
                            cx.notify();
                        }))
                        .child(
                            svg()
                                .data(ICON_CLOSE_SM_SVG)
                                .size(px(12.0))
                                .text_color(rgb(t().text_tertiary)),
                        ),
                )
            });

        let mut tabs_list = div()
            .id("packs-tabs-scroll")
            .flex_1()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(4.0));

        let mut matched_any = false;

        for pack in PACKS {
            let matches_pack = query_lower.is_empty()
                || pack.name.to_ascii_lowercase().contains(&query_lower)
                || pack
                    .kinds
                    .iter()
                    .any(|k| k.display_name().to_ascii_lowercase().contains(&query_lower));
            if !matches_pack {
                continue;
            }
            matched_any = true;
            let pid = pack.id;
            let is_selected = self.selected_pack == SelectedPack::Builtin(pid);
            tabs_list = tabs_list.child(pack_tab_item(
                SharedString::from(format!("pack-tab-{}", pid)),
                pack.name,
                pack.kinds.len(),
                is_selected,
                cx.listener(move |this, _, _, cx| {
                    this.selected_pack = SelectedPack::Builtin(pid);
                    cx.notify();
                }),
            ));
        }

        for theme in imported_themes {
            let matches_theme = query_lower.is_empty()
                || theme.name.to_ascii_lowercase().contains(&query_lower)
                || theme.author.to_ascii_lowercase().contains(&query_lower);
            if !matches_theme {
                continue;
            }
            matched_any = true;
            let path_click = theme.path.clone();
            let is_selected =
                matches!(&self.selected_pack, SelectedPack::Imported(p) if p == &theme.path);
            tabs_list = tabs_list.child(pack_tab_item(
                SharedString::from(format!("pack-tab-imp-{}", theme.id)),
                theme.name.clone(),
                theme.widget_count,
                is_selected,
                cx.listener(move |this, _, _, cx| {
                    this.selected_pack = SelectedPack::Imported(path_click.clone());
                    cx.notify();
                }),
            ));
        }

        if !matched_any {
            tabs_list = tabs_list.child(
                div()
                    .py(px(16.0))
                    .px(px(8.0))
                    .text_size(px(12.0))
                    .text_color(rgb(t().text_tertiary))
                    .child("No matching packs."),
            );
        }

        div()
            .w(px(224.0))
            .h_full()
            .p(px(14.0))
            .bg(rgb(t().bg_pack_rail))
            .border_r_1()
            .border_color(rgb(t().separator))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(search_bar)
            .child(
                div()
                    .px(px(4.0))
                    .text_size(px(11.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(t().text_eyebrow))
                    .child("PACKS"),
            )
            .child(tabs_list)
    }

    /// Right screen for Store: Bento-style canvas showing the real widgets of the selected pack,
    /// with widget name and "Add to Screen" toggle button below each widget.
    fn render_store_bento(
        &mut self,
        all_widgets: Vec<WidgetConfig>,
        imported_themes: Vec<ImportedThemeInfo>,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        // Ensure `selected_pack` points to a valid pack (e.g., if an imported pack was removed).
        let selection_valid = match &self.selected_pack {
            SelectedPack::Builtin(id) => PACKS.iter().any(|p| p.id == *id),
            SelectedPack::Imported(path) => imported_themes.iter().any(|t| &t.path == path),
        };
        if !selection_valid {
            self.selected_pack = SelectedPack::Builtin("minima");
        }

        let query_lower = self.search_query.trim().to_ascii_lowercase();

        match self.selected_pack.clone() {
            SelectedPack::Builtin(pack_id) => {
                let pack = PACKS
                    .iter()
                    .find(|p| p.id == pack_id)
                    .unwrap_or(&PACKS[0]);
                let pack_widgets: Vec<WidgetConfig> = pack
                    .kinds
                    .iter()
                    .filter_map(|kind| {
                        all_widgets
                            .iter()
                            .find(|w| w.theme == pack.theme && w.kind == *kind)
                            .cloned()
                    })
                    .filter(|w| {
                        query_lower.is_empty()
                            || pack.name.to_ascii_lowercase().contains(&query_lower)
                            || w.display_label().to_ascii_lowercase().contains(&query_lower)
                    })
                    .collect();

                let active_count = pack_widgets.iter().filter(|w| w.enabled).count();
                let all_active = !pack_widgets.is_empty() && active_count == pack_widgets.len();
                let pack_kinds = pack.kinds;
                let pack_theme = pack.theme;

                let mut bento = div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap(px(20.0));

                for cfg in &pack_widgets {
                    let (ww, _) = cfg.logical_size();
                    let wid = cfg.id.clone();
                    let is_on = cfg.enabled;
                    let stage = self.render_real_widget_stage(cfg, cx);

                    bento = bento.child(
                        div()
                            .w(px(ww))
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(stage)
                            .child(bento_item_footer(
                                SharedString::from(format!("toggle-builtin-{}", wid)),
                                cfg.display_label(),
                                is_on,
                                cx.listener(move |_, _, _, cx| {
                                    {
                                        let state = cx.global_mut::<AppRuntimeState>();
                                        let (cw, ch) = state.canvas_size;
                                        if let Some(w) = state.get_widget_mut(&wid) {
                                            w.enabled = !w.enabled;
                                            if w.enabled {
                                                let (lw, lh) = w.logical_size();
                                                let (cx_p, cy_p) = clamp_to_canvas(
                                                    w.x as f32, w.y as f32, lw, lh, cw, ch,
                                                );
                                                w.x = cx_p.round() as i32;
                                                w.y = cy_p.round() as i32;
                                                state.persisted.widgets_visible = true;
                                            }
                                        }
                                        state.save();
                                    }
                                    Self::refresh_canvas(cx);
                                    cx.notify();
                                }),
                            )),
                    );
                }

                div()
                    .flex()
                    .flex_col()
                    .gap(px(22.0))
                    .child(
                        div()
                            .pb(px(14.0))
                            .border_b_1()
                            .border_color(rgb(t().separator))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(3.0))
                                    .child(
                                        div()
                                            .text_size(px(22.0))
                                            .line_height(px(26.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(t().text_primary))
                                            .child(pack.name),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .text_color(rgb(t().text_tertiary))
                                            .child(format!(
                                                "By {} · {} — {}/{} on screen",
                                                pack.author,
                                                pack.description,
                                                active_count,
                                                pack.kinds.len()
                                            )),
                                    ),
                            )
                            .child(header_icon_button(
                                SharedString::from(format!("apply-all-{}", pack.id)),
                                ICON_CHECK_SVG,
                                !all_active,
                                false,
                                cx.listener(move |_, _, _, cx| {
                                    Self::apply_pack(pack_kinds, pack_theme, cx);
                                    cx.notify();
                                }),
                            )),
                    )
                    .child(bento)
                    .into_any_element()
            }
            SelectedPack::Imported(theme_path) => {
                let meta = imported_themes.iter().find(|t| t.path == theme_path).cloned();
                let pkg_snapshot = match self.load_cached_theme(&theme_path, cx) {
                    Ok(pkg) => {
                        let items: Vec<(String, String, f32, f32)> = pkg
                            .widgets
                            .iter()
                            .map(|w| {
                                (
                                    w.config.id.clone(),
                                    w.config.name.clone(),
                                    w.config.size.width_px,
                                    w.config.size.height_px,
                                )
                            })
                            .collect();
                        Ok((
                            pkg.manifest.id.clone(),
                            pkg.manifest.name.clone(),
                            pkg.manifest.author.clone(),
                            pkg.manifest.description.clone(),
                            pkg.manifest.variant,
                            items,
                        ))
                    }
                    Err(err) => Err(err),
                };

                let (theme_id, theme_name, theme_author, theme_desc, theme_variant, items) =
                    match pkg_snapshot {
                        Ok(v) => v,
                        Err(err) => {
                            let fallback_name = meta
                                .as_ref()
                                .map(|m| m.name.clone())
                                .unwrap_or_else(|| "Imported Pack".to_string());
                            let remove_path = theme_path.clone();
                            return div()
                                .flex()
                                .flex_col()
                                .gap(px(16.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .text_size(px(22.0))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(rgb(t().text_primary))
                                                .child(fallback_name),
                                        )
                                        .child(header_icon_button(
                                            "remove-broken-pack",
                                            ICON_TRASH_SVG,
                                            false,
                                            true,
                                            cx.listener(move |this, _, _, cx| {
                                                let state = cx.global_mut::<AppRuntimeState>();
                                                state
                                                    .persisted
                                                    .imported_themes
                                                    .retain(|t| t.path != remove_path);
                                                state.save();
                                                this.selected_pack =
                                                    SelectedPack::Builtin("minima");
                                                cx.notify();
                                            }),
                                        )),
                                )
                                .child(
                                    div()
                                        .p(px(14.0))
                                        .rounded(px(4.0))
                                        .bg(rgb(t().bg_card))
                                        .border_1()
                                        .border_color(gpui::Hsla::from(rgb(0xdc2626)))
                                        .text_size(px(12.5))
                                        .text_color(rgb(0xdc2626))
                                        .child(err),
                                )
                                .into_any_element();
                        }
                    };

                let wtheme = match theme_variant {
                    alaat_engine::ThemeVariant::Light => WidgetTheme::Light,
                    alaat_engine::ThemeVariant::Dark => WidgetTheme::Dark,
                };

                let mut bento = div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap(px(20.0));

                let mut active_count = 0usize;
                for (wid, wname, ww, wh) in &items {
                    if !query_lower.is_empty()
                        && !theme_name.to_ascii_lowercase().contains(&query_lower)
                        && !wname.to_ascii_lowercase().contains(&query_lower)
                    {
                        continue;
                    }
                    let full_id = format!("custom:{}:{}", theme_id, wid);
                    let is_on = all_widgets
                        .iter()
                        .any(|w| w.id == full_id && w.enabled);
                    if is_on {
                        active_count += 1;
                    }

                    let preview_cfg = WidgetConfig::new_custom(
                        full_id.clone(),
                        wname.clone(),
                        theme_path.clone(),
                        wid.clone(),
                        *ww,
                        *wh,
                        20,
                        20,
                        wtheme,
                    );
                    let stage = self.render_real_widget_stage(&preview_cfg, cx);

                    let t_id = theme_id.clone();
                    let t_path = theme_path.clone();
                    let w_id = wid.clone();
                    let w_name = wname.clone();
                    let w_w = *ww;
                    let w_h = *wh;
                    let full_id_toggle = full_id.clone();

                    bento = bento.child(
                        div()
                            .w(px(*ww))
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(stage)
                            .child(bento_item_footer(
                                SharedString::from(format!("toggle-imp-{}", full_id)),
                                wname.clone(),
                                is_on,
                                cx.listener(move |_, _, _, cx| {
                                    if is_on {
                                        let state = cx.global_mut::<AppRuntimeState>();
                                        if let Some(cfg) = state.get_widget_mut(&full_id_toggle) {
                                            cfg.enabled = false;
                                        }
                                        state.save();
                                        Self::refresh_canvas(cx);
                                    } else {
                                        Self::apply_imported_widget(
                                            &t_id,
                                            &t_path,
                                            theme_variant,
                                            &w_id,
                                            &w_name,
                                            w_w,
                                            w_h,
                                            cx,
                                        );
                                    }
                                    cx.notify();
                                }),
                            )),
                    );
                }

                let all_active = !items.is_empty() && active_count == items.len();
                let apply_path = theme_path.clone();
                let remove_path = theme_path.clone();
                let subtitle = if theme_desc.trim().is_empty() {
                    format!("By {} · {}/{} on screen", theme_author, active_count, items.len())
                } else {
                    format!(
                        "By {} · {} — {}/{} on screen",
                        theme_author,
                        theme_desc,
                        active_count,
                        items.len()
                    )
                };

                div()
                    .flex()
                    .flex_col()
                    .gap(px(22.0))
                    .child(
                        div()
                            .pb(px(14.0))
                            .border_b_1()
                            .border_color(rgb(t().separator))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(3.0))
                                    .child(
                                        div()
                                            .text_size(px(22.0))
                                            .line_height(px(26.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(t().text_primary))
                                            .child(theme_name),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .text_color(rgb(t().text_tertiary))
                                            .child(subtitle),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(header_icon_button(
                                        SharedString::from(format!("remove-pack-{}", theme_id)),
                                        ICON_TRASH_SVG,
                                        false,
                                        true,
                                        cx.listener(move |this, _, _, cx| {
                                            this.theme_cache.remove(&remove_path);
                                            let state = cx.global_mut::<AppRuntimeState>();
                                            state
                                                .persisted
                                                .imported_themes
                                                .retain(|t| t.path != remove_path);
                                            state.save();
                                            this.selected_pack = SelectedPack::Builtin("minima");
                                            cx.notify();
                                        }),
                                    ))
                                    .child(header_icon_button(
                                        SharedString::from(format!("apply-imp-{}", theme_id)),
                                        ICON_CHECK_SVG,
                                        !all_active,
                                        false,
                                        cx.listener(move |_, _, _, cx| {
                                            Self::apply_imported_pack(&apply_path, cx);
                                            cx.notify();
                                        }),
                                    )),
                            ),
                    )
                    .child(bento)
                    .into_any_element()
            }
        }
    }

    /// Live tab: shows all active desktop widgets in real-widget Bento style (no copy thumbnails).
    fn render_live_tab(
        &mut self,
        active_widgets: Vec<WidgetConfig>,
        widgets_visible: bool,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        if active_widgets.is_empty() {
            return div()
                .py(px(80.0))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(10.0))
                .child(
                    div()
                        .text_size(px(18.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(t().text_primary))
                        .child("No live widgets on desktop"),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(rgb(t().text_tertiary))
                        .child("Open Store to toggle widgets onto your screen."),
                )
                .child(
                    div().pt(px(8.0)).child(action_button(
                        "live-open-store",
                        "Open Store",
                        true,
                        cx.listener(|_, _, _, cx| {
                            cx.global_mut::<AppRuntimeState>().active_tab = SidebarTab::Widgets;
                            cx.notify();
                        }),
                    )),
                )
                .into_any_element();
        }

        let mut bento = div()
            .flex()
            .flex_wrap()
            .items_start()
            .gap(px(20.0));

        for cfg in &active_widgets {
            let (ww, _) = cfg.logical_size();
            let id_toggle = cfg.id.clone();
            let id_24h = cfg.id.clone();
            let id_sec = cfg.id.clone();
            let id_date = cfg.id.clone();
            let id_tl = cfg.id.clone();
            let id_tr = cfg.id.clone();
            let id_c = cfg.id.clone();
            let id_br = cfg.id.clone();

            let stage = self.render_real_widget_stage(cfg, cx);

            let mut item = div()
                .w(px(ww))
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(stage)
                .child(bento_item_footer(
                    SharedString::from(format!("live-toggle-{}", cfg.id)),
                    cfg.display_label(),
                    true,
                    cx.listener(move |_, _, _, cx| {
                        {
                            let state = cx.global_mut::<AppRuntimeState>();
                            if let Some(w) = state.get_widget_mut(&id_toggle) {
                                w.enabled = false;
                            }
                            state.save();
                        }
                        Self::refresh_canvas(cx);
                        cx.notify();
                    }),
                ))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(6.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .child(icon_action_button(
                                    SharedString::from(format!("tl-{}", cfg.id)),
                                    ICON_POS_TL_SVG,
                                    cx.listener(move |_, _, _, cx| {
                                        Self::snap_widget(&id_tl, Anchor::TopLeft, cx);
                                        cx.notify();
                                    }),
                                ))
                                .child(icon_action_button(
                                    SharedString::from(format!("tr-{}", cfg.id)),
                                    ICON_POS_TR_SVG,
                                    cx.listener(move |_, _, _, cx| {
                                        Self::snap_widget(&id_tr, Anchor::TopRight, cx);
                                        cx.notify();
                                    }),
                                ))
                                .child(icon_action_button(
                                    SharedString::from(format!("c-{}", cfg.id)),
                                    ICON_POS_CENTER_SVG,
                                    cx.listener(move |_, _, _, cx| {
                                        Self::snap_widget(&id_c, Anchor::Center, cx);
                                        cx.notify();
                                    }),
                                ))
                                .child(icon_action_button(
                                    SharedString::from(format!("br-{}", cfg.id)),
                                    ICON_POS_BR_SVG,
                                    cx.listener(move |_, _, _, cx| {
                                        Self::snap_widget(&id_br, Anchor::BottomRight, cx);
                                        cx.notify();
                                    }),
                                )),
                        ),
                );

            if cfg.kind == WidgetKind::DigitalClock {
                item = item.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(chip_button(
                            SharedString::from(format!("24h-{}", cfg.id)),
                            "24h",
                            cfg.use_24h,
                            cx.listener(move |_, _, _, cx| {
                                {
                                    let state = cx.global_mut::<AppRuntimeState>();
                                    if let Some(w) = state.get_widget_mut(&id_24h) {
                                        w.use_24h = !w.use_24h;
                                    }
                                    state.save();
                                }
                                Self::refresh_canvas(cx);
                                cx.notify();
                            }),
                        ))
                        .child(chip_button(
                            SharedString::from(format!("sec-{}", cfg.id)),
                            "Sec",
                            cfg.show_seconds,
                            cx.listener(move |_, _, _, cx| {
                                {
                                    let state = cx.global_mut::<AppRuntimeState>();
                                    if let Some(w) = state.get_widget_mut(&id_sec) {
                                        w.show_seconds = !w.show_seconds;
                                    }
                                    state.save();
                                }
                                Self::refresh_canvas(cx);
                                cx.notify();
                            }),
                        ))
                        .child(chip_button(
                            SharedString::from(format!("date-{}", cfg.id)),
                            "Date",
                            cfg.show_date,
                            cx.listener(move |_, _, _, cx| {
                                {
                                    let state = cx.global_mut::<AppRuntimeState>();
                                    if let Some(w) = state.get_widget_mut(&id_date) {
                                        w.show_date = !w.show_date;
                                    }
                                    state.save();
                                }
                                Self::refresh_canvas(cx);
                                cx.notify();
                            }),
                        )),
                );
            }

            bento = bento.child(item);
        }

        div()
            .flex()
            .flex_col()
            .gap(px(22.0))
            .child(
                div()
                    .pb(px(14.0))
                    .border_b_1()
                    .border_color(rgb(t().separator))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .child(
                                div()
                                    .text_size(px(22.0))
                                    .line_height(px(26.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(t().text_primary))
                                    .child("Live"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(rgb(t().text_tertiary))
                                    .child(if widgets_visible {
                                        format!(
                                            "{} widgets currently active on your desktop.",
                                            active_widgets.len()
                                        )
                                    } else {
                                        "Desktop canvas is hidden.".to_string()
                                    }),
                            ),
                    )
                    .child(header_icon_button(
                        "live-toggle-visibility",
                        if widgets_visible {
                            ICON_EYE_OFF_SVG
                        } else {
                            ICON_EYE_SVG
                        },
                        !widgets_visible,
                        false,
                        cx.listener(|_, _, _, cx| {
                            {
                                let state = cx.global_mut::<AppRuntimeState>();
                                state.persisted.widgets_visible = !state.persisted.widgets_visible;
                                state.save();
                            }
                            Self::refresh_canvas(cx);
                            cx.notify();
                        }),
                    )),
            )
            .child(bento)
            .into_any_element()
    }

    fn render_import_tab(
        &self,
        imported_themes: Vec<ImportedThemeInfo>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let status = self.import_status.clone();
        let mut root = div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .child(
                div()
                    .pb(px(14.0))
                    .border_b_1()
                    .border_color(rgb(t().separator))
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .child(
                        div()
                            .text_size(px(22.0))
                            .line_height(px(26.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(t().text_primary))
                            .child("Import Theme"),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(rgb(t().text_tertiary))
                            .child("Drag a theme folder containing theme.ini and widget folders here."),
                    ),
            )
            .child(
                div()
                    .id("theme-drop-zone")
                    .w_full()
                    .min_h(px(200.0))
                    .p(px(28.0))
                    .rounded(px(4.0))
                    .bg(rgb(t().bg_card))
                    .border_1()
                    .border_dashed()
                    .border_color(rgb(t().border))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(10.0))
                    .drag_over::<ExternalPaths>(|style, _, _, _| {
                        style
                            .bg(rgb(t().bg_surface))
                            .border_color(gpui::Hsla::from(rgb(t().accent)))
                    })
                    .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                        this.handle_dropped_paths(paths, cx);
                    }))
                    .child(
                        div()
                            .size(px(44.0))
                            .rounded(px(4.0))
                            .bg(rgb(t().bg_surface))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                svg()
                                    .data(ICON_FOLDER_PLUS_SVG)
                                    .size(px(20.0))
                                    .text_color(rgb(t().text_primary)),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(15.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(t().text_primary))
                            .child("Drop theme folder here"),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(rgb(t().text_tertiary))
                            .child("Required: theme.ini and at least one widget folder (config.ini + layout.kdl)"),
                    ),
            );

        if let Some((ok, msg)) = status {
            root = root.child(
                div()
                    .px(px(14.0))
                    .py(px(10.0))
                    .rounded(px(4.0))
                    .bg(rgb(t().bg_card))
                    .border_1()
                    .border_color(if ok {
                        gpui::Hsla::from(rgb(0x16a34a))
                    } else {
                        gpui::Hsla::from(rgb(0xdc2626))
                    })
                    .text_size(px(12.5))
                    .text_color(if ok {
                        rgb(0x16a34a)
                    } else {
                        rgb(0xdc2626)
                    })
                    .child(msg),
            );
        }

        if !imported_themes.is_empty() {
            let mut list = div().flex().flex_col().gap(px(10.0)).child(
                div()
                    .text_size(px(12.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(t().text_eyebrow))
                    .child("Imported Theme Folders"),
            );

            for theme in imported_themes {
                let theme_path = theme.path.clone();
                let open_path = theme.path.clone();
                let count_label = if theme.widget_count == 1 {
                    "1 widget".to_string()
                } else {
                    format!("{} widgets", theme.widget_count)
                };
                list = list.child(
                    div()
                        .p(px(14.0))
                        .rounded(px(4.0))
                        .bg(rgb(t().bg_card))
                        .border_1()
                        .border_color(rgb(t().border))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(3.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .text_size(px(14.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(t().text_primary))
                                                .child(theme.name),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.0))
                                                .text_color(rgb(t().text_tertiary))
                                                .child(format!("by {} · {}", theme.author, count_label)),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(rgb(t().text_tertiary))
                                        .child(theme.path),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(header_icon_button(
                                    SharedString::from(format!("view-theme-{}", theme.id)),
                                    ICON_STORE_SVG,
                                    false,
                                    false,
                                    cx.listener(move |this, _, _, cx| {
                                        this.selected_pack =
                                            SelectedPack::Imported(open_path.clone());
                                        cx.global_mut::<AppRuntimeState>().active_tab =
                                            SidebarTab::Widgets;
                                        cx.notify();
                                    }),
                                ))
                                .child(header_icon_button(
                                    SharedString::from(format!("remove-theme-{}", theme.id)),
                                    ICON_TRASH_SVG,
                                    false,
                                    true,
                                    cx.listener(move |this, _, _, cx| {
                                        this.theme_cache.remove(&theme_path);
                                        let state = cx.global_mut::<AppRuntimeState>();
                                        state
                                            .persisted
                                            .imported_themes
                                            .retain(|t| t.path != theme_path);
                                        state.save();
                                        cx.notify();
                                    }),
                                )),
                        ),
                );
            }
            root = root.child(list);
        }

        root
    }

    fn render_settings_tab(
        &self,
        widgets_visible: bool,
        in_use_count: usize,
        theme_mode: ThemeMode,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(18.0))
            .child(
                div()
                    .pb(px(14.0))
                    .border_b_1()
                    .border_color(rgb(t().separator))
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .child(
                        div()
                            .text_size(px(22.0))
                            .line_height(px(26.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(t().text_primary))
                            .child("Settings"),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(rgb(t().text_tertiary))
                            .child("Manager appearance and desktop canvas controls."),
                    ),
            )
            .child(
                div()
                    .p(px(16.0))
                    .rounded(px(4.0))
                    .bg(rgb(t().bg_card))
                    .border_1()
                    .border_color(rgb(t().border))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .child(
                                div()
                                    .text_size(px(14.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(t().text_primary))
                                    .child("Appearance"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(rgb(t().text_tertiary))
                                    .child("Applies to the manager window only (desktop widgets stay unchanged)."),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(theme_mode_button(
                                "theme-system",
                                "System",
                                ICON_THEME_SYSTEM_SVG,
                                theme_mode == ThemeMode::System,
                                cx.listener(|_, _, _, cx| {
                                    let state = cx.global_mut::<AppRuntimeState>();
                                    state.persisted.theme_mode = ThemeMode::System;
                                    state.save();
                                    cx.notify();
                                }),
                            ))
                            .child(theme_mode_button(
                                "theme-light",
                                "Light",
                                ICON_THEME_LIGHT_SVG,
                                theme_mode == ThemeMode::Light,
                                cx.listener(|_, _, _, cx| {
                                    let state = cx.global_mut::<AppRuntimeState>();
                                    state.persisted.theme_mode = ThemeMode::Light;
                                    state.save();
                                    cx.notify();
                                }),
                            ))
                            .child(theme_mode_button(
                                "theme-dark",
                                "Dark",
                                ICON_THEME_DARK_SVG,
                                theme_mode == ThemeMode::Dark,
                                cx.listener(|_, _, _, cx| {
                                    let state = cx.global_mut::<AppRuntimeState>();
                                    state.persisted.theme_mode = ThemeMode::Dark;
                                    state.save();
                                    cx.notify();
                                }),
                            )),
                    ),
            )
            .child(
                div()
                    .p(px(16.0))
                    .rounded(px(4.0))
                    .bg(rgb(t().bg_card))
                    .border_1()
                    .border_color(rgb(t().border))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .child(
                                div()
                                    .text_size(px(14.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(t().text_primary))
                                    .child("Desktop Canvas"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(rgb(t().text_tertiary))
                                    .child(format!(
                                        "{} active · 20px safe area · 20px grid step",
                                        in_use_count
                                    )),
                            ),
                    )
                    .child(header_icon_button(
                        "settings-toggle-canvas",
                        if widgets_visible {
                            ICON_EYE_OFF_SVG
                        } else {
                            ICON_EYE_SVG
                        },
                        !widgets_visible,
                        false,
                        cx.listener(|_, _, _, cx| {
                            {
                                let state = cx.global_mut::<AppRuntimeState>();
                                state.persisted.widgets_visible = !state.persisted.widgets_visible;
                                state.save();
                            }
                            Self::refresh_canvas(cx);
                            cx.notify();
                        }),
                    )),
            )
            .child(
                div()
                    .p(px(16.0))
                    .rounded(px(4.0))
                    .bg(rgb(t().bg_card))
                    .border_1()
                    .border_color(rgb(t().border))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .child(
                                div()
                                    .text_size(px(14.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(t().text_primary))
                                    .child("System Tray"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(rgb(t().text_tertiary))
                                    .child("Closing this window hides it to the tray while widgets keep running."),
                            ),
                    )
                    .child(action_button(
                        "settings-quit",
                        "Quit Alaat",
                        false,
                        cx.listener(|_, _, _, cx| {
                            cx.global_mut::<AppRuntimeState>().save();
                            cx.quit();
                        }),
                    )),
            )
    }
}

/// Classic subtle PNG-style transparency checkerboard rendered behind transparent/translucent widgets in Store.
fn render_transparency_checkerboard() -> impl IntoElement {
    let is_dark = t().is_dark;
    let (c_a, c_b) = if is_dark {
        (rgb(0x151518), rgb(0x202024))
    } else {
        (rgb(0xc6c6cc), rgb(0xdadadf))
    };

    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let ox: f32 = bounds.origin.x.into();
                    let oy: f32 = bounds.origin.y.into();
                    let w: f32 = bounds.size.width.into();
                    let h: f32 = bounds.size.height.into();
                    window.paint_quad(fill(bounds, c_a));
                    let cell = 12.0_f32;
                    let cols = (w / cell).ceil() as i32;
                    let rows = (h / cell).ceil() as i32;
                    for r in 0..rows {
                        for c in 0..cols {
                            if (r + c) % 2 == 1 {
                                let x = ox + c as f32 * cell;
                                let y = oy + r as f32 * cell;
                                let cw = (ox + w - x).min(cell);
                                let ch = (oy + h - y).min(cell);
                                if cw > 0.0 && ch > 0.0 {
                                    window.paint_quad(fill(
                                        Bounds::new(point(px(x), px(y)), size(px(cw), px(ch))),
                                        c_b,
                                    ));
                                }
                            }
                        }
                    }
                },
            )
            .size_full(),
        )
}

fn render_stage_error(w: f32, h: f32, msg: &str) -> gpui::AnyElement {
    div()
        .w(px(w))
        .h(px(h))
        .p(px(12.0))
        .rounded(px(WIDGET_CORNER_RADIUS))
        .bg(rgb(0x18181b))
        .border_1()
        .border_color(rgb(0xdc2626))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(11.5))
        .text_color(rgb(0xfca5a5))
        .child(msg.to_string())
        .into_any_element()
}

/// Tab row inside the second sidebar: `[Pack Name ............. count]`
fn pack_tab_item(
    id: impl Into<gpui::ElementId>,
    name: impl Into<SharedString>,
    count: usize,
    active: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let fg = if active {
        t().text_primary
    } else {
        t().text_secondary
    };

    div()
        .id(id)
        .w_full()
        .h(px(34.0))
        .px(px(10.0))
        .rounded(px(4.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .bg(if active {
            t().active_bg()
        } else {
            hsla(0.0, 0.0, 0.0, 0.0)
        })
        .cursor_pointer()
        .hover(|s| {
            s.bg(if active {
                t().active_bg()
            } else {
                t().hover_bg()
            })
        })
        .on_click(on_click)
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .text_size(px(13.0))
                .font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .text_color(rgb(fg))
                .child(name.into()),
        )
        .child(
            div()
                .flex_shrink_0()
                .min_w(px(22.0))
                .h(px(20.0))
                .px(px(6.0))
                .rounded(px(4.0))
                .bg(if active {
                    rgb(t().accent)
                } else {
                    rgb(t().bg_surface)
                })
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(11.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if active {
                    rgb(t().accent_fg)
                } else {
                    rgb(t().text_tertiary)
                })
                .child(count.to_string()),
        )
}

/// Footer directly below each real widget on the Bento canvas: `[Widget Name]   [Toggle Switch]`
fn bento_item_footer(
    id: impl Into<gpui::ElementId>,
    name: impl Into<SharedString>,
    active: bool,
    on_toggle: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .w_full()
        .pt(px(2.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .text_size(px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(t().text_primary))
                .child(name.into()),
        )
        .child(
            div()
                .id(id)
                .flex_shrink_0()
                .cursor_pointer()
                .on_click(on_toggle)
                .child(
                    // HeroUI neutral toggle switch (`34x18`, `4px` radius)
                    div()
                        .w(px(34.0))
                        .h(px(18.0))
                        .p(px(2.0))
                        .rounded(px(4.0))
                        .bg(if active {
                            rgb(t().accent)
                        } else {
                            rgb(t().bg_surface)
                        })
                        .border_1()
                        .border_color(if active {
                            rgb(t().accent)
                        } else {
                            rgb(t().border)
                        })
                        .flex()
                        .items_center()
                        .when(active, |el| el.justify_end())
                        .when(!active, |el| el.justify_start())
                        .child(
                            div()
                                .size(px(12.0))
                                .rounded(px(2.0))
                                .bg(if active {
                                    rgb(t().accent_fg)
                                } else {
                                    rgb(t().text_tertiary)
                                }),
                        ),
                ),
        )
}

fn sidebar_icon_btn(
    id: &'static str,
    icon_svg: &'static [u8],
    count: Option<usize>,
    active: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let fg = if active {
        t().text_primary
    } else {
        t().text_tertiary
    };

    div()
        .id(id)
        .relative()
        .size(px(36.0))
        .rounded(px(4.0))
        .flex()
        .items_center()
        .justify_center()
        .bg(if active {
            t().active_bg()
        } else {
            hsla(0.0, 0.0, 0.0, 0.0)
        })
        .border_1()
        .border_color(if active {
            t().active_bg()
        } else {
            hsla(0.0, 0.0, 0.0, 0.0)
        })
        .cursor_pointer()
        .hover(|s| {
            s.bg(if active {
                t().active_bg()
            } else {
                t().hover_bg()
            })
        })
        .on_click(on_click)
        .child(svg().data(icon_svg).size(px(18.0)).text_color(rgb(fg)))
        .when_some(count, |el, c| {
            el.child(
                div()
                    .absolute()
                    .top(px(3.0))
                    .right(px(3.0))
                    .min_w(px(14.0))
                    .h(px(14.0))
                    .px(px(3.0))
                    .rounded(px(999.0))
                    .bg(rgb(t().text_primary))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(9.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(t().accent_fg))
                    .child(c.to_string()),
            )
        })
}

fn theme_mode_button(
    id: &'static str,
    label: &'static str,
    icon_svg: &'static [u8],
    active: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let fg = if active {
        t().accent_fg
    } else {
        t().text_secondary
    };

    div()
        .id(id)
        .h(px(32.0))
        .px(px(12.0))
        .rounded(px(4.0))
        .flex()
        .items_center()
        .gap(px(6.0))
        .bg(if active {
            rgb(t().accent)
        } else {
            rgb(t().bg_surface)
        })
        .cursor_pointer()
        .hover(|s| {
            s.bg(if active {
                rgb(t().accent_hover)
            } else {
                rgb(t().bg_surface_hover)
            })
        })
        .on_click(on_click)
        .child(svg().data(icon_svg).size(px(14.0)).text_color(rgb(fg)))
        .child(
            div()
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(fg))
                .child(label),
        )
}

fn header_icon_button(
    id: impl Into<gpui::ElementId>,
    icon_svg: &'static [u8],
    primary: bool,
    danger: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let fg = if primary {
        t().accent_fg
    } else if danger {
        0xdc2626
    } else {
        t().text_secondary
    };

    div()
        .id(id)
        .size(px(32.0))
        .rounded(px(4.0))
        .flex()
        .items_center()
        .justify_center()
        .bg(if primary {
            rgb(t().accent)
        } else {
            rgb(t().bg_surface)
        })
        .cursor_pointer()
        .hover(|s| {
            s.bg(if primary {
                rgb(t().accent_hover)
            } else {
                rgb(t().bg_surface_hover)
            })
        })
        .on_click(on_click)
        .child(svg().data(icon_svg).size(px(15.0)).text_color(rgb(fg)))
}

fn icon_action_button(
    id: impl Into<gpui::ElementId>,
    icon_svg: &'static [u8],
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .size(px(28.0))
        .rounded(px(4.0))
        .flex()
        .items_center()
        .justify_center()
        .bg(rgb(t().bg_surface))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(t().bg_surface_hover)))
        .on_click(on_click)
        .child(
            svg()
                .data(icon_svg)
                .size(px(14.0))
                .text_color(rgb(t().text_secondary)),
        )
}

fn action_button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    primary: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .h(px(32.0))
        .px(px(14.0))
        .rounded(px(4.0))
        .flex()
        .items_center()
        .justify_center()
        .bg(if primary {
            rgb(t().accent)
        } else {
            rgb(t().bg_surface)
        })
        .cursor_pointer()
        .hover(|s| {
            s.bg(if primary {
                rgb(t().accent_hover)
            } else {
                rgb(t().bg_surface_hover)
            })
        })
        .on_click(on_click)
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if primary {
            rgb(t().accent_fg)
        } else {
            rgb(t().text_secondary)
        })
        .child(label.into())
}

fn chip_button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .h(px(24.0))
        .px(px(9.0))
        .rounded(px(4.0))
        .flex()
        .items_center()
        .justify_center()
        .bg(if active {
            rgb(t().accent)
        } else {
            rgb(t().bg_surface)
        })
        .cursor_pointer()
        .hover(|s| {
            s.bg(if active {
                rgb(t().accent_hover)
            } else {
                rgb(t().bg_surface_hover)
            })
        })
        .on_click(on_click)
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if active {
            rgb(t().accent_fg)
        } else {
            rgb(t().text_secondary)
        })
        .child(label.into())
}

fn validate_theme_folder(path: &Path) -> Result<ImportedThemeInfo, String> {
    let pkg = alaat_engine::load_theme(path).map_err(|e| e.to_string())?;
    Ok(ImportedThemeInfo {
        id: pkg.manifest.id,
        name: pkg.manifest.name,
        author: pkg.manifest.author,
        description: pkg.manifest.description,
        path: path.display().to_string(),
        widget_count: pkg.widgets.len(),
    })
}

impl Render for ManagerView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.ensure_hwnd_setup(window, cx);
        let theme_mode = cx.global::<AppRuntimeState>().persisted.theme_mode;
        let theme = match theme_mode {
            ThemeMode::System => ThemePalette::from_appearance(window.appearance()),
            ThemeMode::Light => ThemePalette::light(),
            ThemeMode::Dark => ThemePalette::dark(),
        };
        CURRENT_THEME.with(|c| c.set(theme));

        let (active_tab, widgets_visible, all_widgets, active_widgets, imported_themes) = {
            let state = cx.global::<AppRuntimeState>();
            let all = state.persisted.widgets.clone();
            let active: Vec<WidgetConfig> = state
                .persisted
                .widgets
                .iter()
                .filter(|w| w.enabled)
                .cloned()
                .collect();
            let imported = state.persisted.imported_themes.clone();
            (
                state.active_tab,
                state.persisted.widgets_visible,
                all,
                active,
                imported,
            )
        };

        let in_use_count = active_widgets.len();
        let show_packs_rail = active_tab == SidebarTab::Widgets;

        let primary_rail = self.render_primary_sidebar(active_tab, in_use_count, cx);
        let packs_rail = if show_packs_rail {
            Some(self.render_packs_sidebar(&imported_themes, window, cx))
        } else {
            None
        };

        let body = match active_tab {
            SidebarTab::Widgets => self.render_store_bento(all_widgets, imported_themes, cx),
            SidebarTab::InUse => self.render_live_tab(active_widgets, widgets_visible, cx),
            SidebarTab::Import => self
                .render_import_tab(imported_themes, cx)
                .into_any_element(),
            SidebarTab::Settings => self
                .render_settings_tab(widgets_visible, in_use_count, theme_mode, cx)
                .into_any_element(),
        };

        div()
            .size_full()
            .flex()
            .bg(rgb(t().bg_shell))
            .text_color(rgb(t().text_primary))
            .child(primary_rail)
            .when_some(packs_rail, |el, rail| el.child(rail))
            .child(
                div()
                    .id("manager-content-scroll")
                    .flex_1()
                    .h_full()
                    .bg(rgb(t().bg_window))
                    .p(px(24.0))
                    .overflow_y_scroll()
                    .child(body),
            )
    }
}
