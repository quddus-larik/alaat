use std::fs;
use std::path::PathBuf;

use gpui::{AnyWindowHandle, Global};
use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::HWND;

use crate::win32;

/// Minimum padding from all screen edges (including the Windows taskbar).
pub const EDGE_PADDING: f32 = 20.0;

/// Grid cell step in logical pixels (matches the 20px uniform gutter & screen edge padding).
pub const GRID_STEP: f32 = 20.0;

/// Default corner radius of every widget.
pub const WIDGET_CORNER_RADIUS: f32 = 8.0;

/// Default Digital Clock font size requested by the user.
pub const DEFAULT_CLOCK_FONT_SIZE: f32 = 128.0;

/// Default Date widget square size (1 big box = 4 × 40px grid cells).
pub const DEFAULT_DATE_WIDGET_SIZE: f32 = 160.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SidebarTab {
    Widgets,
    InUse,
    Import,
    Settings,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportedThemeInfo {
    pub id: String,
    pub name: String,
    pub author: String,
    pub description: String,
    pub path: String,
    pub widget_count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WidgetKind {
    DigitalClock,
    AnalogClock,
    Date,
    DayProgress,
    YearProgress,
    MonthCalendar,
    WeekStrip,
    CalendarSplit,
    Custom,
}

impl WidgetKind {
    pub fn display_name(&self) -> &'static str {
        match self {
            WidgetKind::DigitalClock => "Digital Clock",
            WidgetKind::AnalogClock => "Analog Watch",
            WidgetKind::Date => "Date",
            WidgetKind::DayProgress => "Day Progress",
            WidgetKind::YearProgress => "Year Progress",
            WidgetKind::MonthCalendar => "Month Calendar",
            WidgetKind::WeekStrip => "Week Calendar",
            WidgetKind::CalendarSplit => "Calendar Split",
            WidgetKind::Custom => "Custom Widget",
        }
    }

    pub fn default_size(&self) -> (f32, f32) {
        match self {
            WidgetKind::DigitalClock => (460.0, 190.0),
            WidgetKind::AnalogClock => (160.0, 160.0),
            WidgetKind::Date => (160.0, 160.0),
            WidgetKind::DayProgress => (160.0, 160.0),
            WidgetKind::YearProgress => (340.0, 340.0),
            WidgetKind::MonthCalendar => (160.0, 160.0),
            WidgetKind::WeekStrip => (340.0, 160.0),
            WidgetKind::CalendarSplit => (340.0, 160.0),
            WidgetKind::Custom => (160.0, 160.0),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WidgetTheme {
    #[default]
    Light,
    Dark,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WidgetConfig {
    pub id: String,
    pub kind: WidgetKind,
    pub enabled: bool,
    /// Work-area-relative X coordinate in logical pixels.
    pub x: i32,
    /// Work-area-relative Y coordinate in logical pixels.
    pub y: i32,
    pub font_size: f32,
    pub use_24h: bool,
    pub show_seconds: bool,
    pub show_date: bool,
    pub text_opacity: f32,
    #[serde(default)]
    pub theme: WidgetTheme,
    #[serde(default)]
    pub custom_name: Option<String>,
    #[serde(default)]
    pub custom_theme_path: Option<String>,
    #[serde(default)]
    pub custom_widget_id: Option<String>,
    #[serde(default)]
    pub custom_width: Option<f32>,
    #[serde(default)]
    pub custom_height: Option<f32>,
}

impl WidgetConfig {
    pub fn display_label(&self) -> String {
        self.custom_name
            .clone()
            .unwrap_or_else(|| self.kind.display_name().to_string())
    }

    pub fn new_custom(
        id: String,
        name: String,
        theme_path: String,
        widget_id: String,
        width: f32,
        height: f32,
        x: i32,
        y: i32,
        theme: WidgetTheme,
    ) -> Self {
        Self {
            id,
            kind: WidgetKind::Custom,
            enabled: true,
            x,
            y,
            font_size: DEFAULT_DATE_WIDGET_SIZE,
            use_24h: false,
            show_seconds: false,
            show_date: true,
            text_opacity: 1.0,
            theme,
            custom_name: Some(name),
            custom_theme_path: Some(theme_path),
            custom_widget_id: Some(widget_id),
            custom_width: Some(width),
            custom_height: Some(height),
        }
    }

    pub fn new_default_clock() -> Self {
        Self {
            id: "clock-1".to_string(),
            kind: WidgetKind::DigitalClock,
            enabled: true,
            x: 820,
            y: 20,
            font_size: DEFAULT_CLOCK_FONT_SIZE,
            use_24h: false,
            show_seconds: false,
            show_date: true,
            text_opacity: 0.96,
            theme: WidgetTheme::Light,
            custom_name: None,
            custom_theme_path: None,
            custom_widget_id: None,
            custom_width: None,
            custom_height: None,
        }
    }

    pub fn new_default_date() -> Self {
        Self {
            id: "date-1".to_string(),
            kind: WidgetKind::Date,
            enabled: true,
            x: 20,
            y: 20,
            font_size: DEFAULT_DATE_WIDGET_SIZE,
            use_24h: false,
            show_seconds: false,
            show_date: true,
            text_opacity: 1.0,
            theme: WidgetTheme::Light,
            custom_name: None,
            custom_theme_path: None,
            custom_widget_id: None,
            custom_width: None,
            custom_height: None,
        }
    }

    pub fn new_default_for_kind(
        id: &str,
        kind: WidgetKind,
        enabled: bool,
        x: i32,
        y: i32,
    ) -> Self {
        Self::new_default_for_kind_themed(id, kind, enabled, x, y, WidgetTheme::Light)
    }

    pub fn new_default_for_kind_themed(
        id: &str,
        kind: WidgetKind,
        enabled: bool,
        x: i32,
        y: i32,
        theme: WidgetTheme,
    ) -> Self {
        let (w, _) = kind.default_size();
        Self {
            id: id.to_string(),
            kind,
            enabled,
            x,
            y,
            font_size: match kind {
                WidgetKind::DigitalClock => DEFAULT_CLOCK_FONT_SIZE,
                WidgetKind::Date => DEFAULT_DATE_WIDGET_SIZE,
                _ => w,
            },
            use_24h: false,
            show_seconds: false,
            show_date: true,
            text_opacity: 1.0,
            theme,
            custom_name: None,
            custom_theme_path: None,
            custom_widget_id: None,
            custom_width: None,
            custom_height: None,
        }
    }

    /// Logical `(width, height)` of the widget on the desktop canvas.
    pub fn logical_size(&self) -> (f32, f32) {
        match self.kind {
            WidgetKind::DigitalClock => {
                let w = if self.show_seconds {
                    if self.use_24h { 520.0 } else { 620.0 }
                } else if self.use_24h {
                    380.0
                } else {
                    460.0
                };
                let h = if self.show_date { 196.0 } else { 158.0 };
                (w, h)
            }
            WidgetKind::Custom => (
                self.custom_width.unwrap_or(160.0),
                self.custom_height.unwrap_or(160.0),
            ),
            other => other.default_size(),
        }
    }

    pub fn format_time(&self) -> String {
        let now = chrono::Local::now();
        let fmt = match (self.use_24h, self.show_seconds) {
            (true, true) => "%H:%M:%S",
            (true, false) => "%H:%M",
            (false, true) => "%I:%M:%S",
            (false, false) => "%I:%M",
        };
        now.format(fmt).to_string()
    }

    pub fn format_period(&self) -> Option<String> {
        if self.use_24h {
            None
        } else {
            Some(chrono::Local::now().format("%p").to_string())
        }
    }

    pub fn format_date(&self) -> String {
        chrono::Local::now().format("%A, %B %-d").to_string()
    }

    pub fn format_weekday_short(&self) -> String {
        chrono::Local::now().format("%a").to_string()
    }

    pub fn format_month_short(&self) -> String {
        chrono::Local::now().format("%b").to_string()
    }

    pub fn format_day_num(&self) -> String {
        chrono::Local::now().format("%d").to_string()
    }
}

/// Clamps a widget's top-left `(x, y)` inside `[EDGE_PADDING, canvas - size - EDGE_PADDING]`.
pub fn clamp_to_canvas(x: f32, y: f32, w: f32, h: f32, canvas_w: f32, canvas_h: f32) -> (f32, f32) {
    let min_x = EDGE_PADDING;
    let min_y = EDGE_PADDING;
    let max_x = (canvas_w - w - EDGE_PADDING).max(min_x);
    let max_y = (canvas_h - h - EDGE_PADDING).max(min_y);
    (x.clamp(min_x, max_x), y.clamp(min_y, max_y))
}

/// Snaps a widget's top-left `(x, y)` to the nearest `GRID_STEP` cell inside the 20px safe area.
pub fn snap_to_canvas_grid(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    canvas_w: f32,
    canvas_h: f32,
) -> (f32, f32) {
    let min_x = EDGE_PADDING;
    let min_y = EDGE_PADDING;
    let max_x = (canvas_w - w - EDGE_PADDING).max(min_x);
    let max_y = (canvas_h - h - EDGE_PADDING).max(min_y);

    let gx = ((x - min_x) / GRID_STEP).round() * GRID_STEP + min_x;
    let gy = ((y - min_y) / GRID_STEP).round() * GRID_STEP + min_y;
    (gx.clamp(min_x, max_x), gy.clamp(min_y, max_y))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

/// Default fallback list of widget font families.
#[allow(dead_code)]
pub const WIDGET_FONTS: &[&str] = &[
    "Segoe UI",
    "Bahnschrift",
    "Cascadia Mono",
    "Consolas",
    "Georgia",
    "Trebuchet MS",
];

pub fn default_widget_font() -> String {
    "Geist".to_string()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PersistedState {
    pub widgets: Vec<WidgetConfig>,
    pub widgets_visible: bool,
    #[serde(default)]
    pub theme_mode: ThemeMode,
    #[serde(default = "default_widget_font")]
    pub widget_font: String,
    #[serde(default)]
    pub imported_themes: Vec<ImportedThemeInfo>,
}

impl Default for PersistedState {
    fn default() -> Self {
        Self {
            widgets: vec![
                WidgetConfig::new_default_clock(),
                WidgetConfig::new_default_date(),
                WidgetConfig::new_default_for_kind("month-cal-1", WidgetKind::MonthCalendar, false, 200, 20),
                WidgetConfig::new_default_for_kind("day-progress-1", WidgetKind::DayProgress, false, 20, 200),
                WidgetConfig::new_default_for_kind("year-progress-1", WidgetKind::YearProgress, false, 200, 200),
                WidgetConfig::new_default_for_kind("week-strip-1", WidgetKind::WeekStrip, false, 380, 20),
                WidgetConfig::new_default_for_kind("analog-clock-1", WidgetKind::AnalogClock, false, 560, 20),
                WidgetConfig::new_default_for_kind("cal-split-1", WidgetKind::CalendarSplit, false, 380, 200),
                // Minima Dark pack widgets
                WidgetConfig::new_default_for_kind_themed("dark-clock-1", WidgetKind::DigitalClock, false, 820, 240, WidgetTheme::Dark),
                WidgetConfig::new_default_for_kind_themed("dark-analog-1", WidgetKind::AnalogClock, false, 560, 200, WidgetTheme::Dark),
                WidgetConfig::new_default_for_kind_themed("dark-date-1", WidgetKind::Date, false, 20, 20, WidgetTheme::Dark),
                WidgetConfig::new_default_for_kind_themed("dark-month-1", WidgetKind::MonthCalendar, false, 200, 20, WidgetTheme::Dark),
                WidgetConfig::new_default_for_kind_themed("dark-day-1", WidgetKind::DayProgress, false, 20, 200, WidgetTheme::Dark),
                WidgetConfig::new_default_for_kind_themed("dark-year-1", WidgetKind::YearProgress, false, 200, 200, WidgetTheme::Dark),
                WidgetConfig::new_default_for_kind_themed("dark-week-1", WidgetKind::WeekStrip, false, 380, 20, WidgetTheme::Dark),
                WidgetConfig::new_default_for_kind_themed("dark-split-1", WidgetKind::CalendarSplit, false, 380, 200, WidgetTheme::Dark),
            ],
            widgets_visible: true,
            theme_mode: ThemeMode::System,
            widget_font: default_widget_font(),
            imported_themes: Vec::new(),
        }
    }
}

pub fn config_path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("alaat").join("state.json")
}

pub fn load_state() -> PersistedState {
    let path = config_path();
    if let Ok(raw) = fs::read_to_string(&path)
        && let Ok(mut state) = serde_json::from_str::<PersistedState>(&raw)
    {
        let defaults = [
            ("date-1", WidgetKind::Date, true, 20, 20, WidgetTheme::Light),
            ("month-cal-1", WidgetKind::MonthCalendar, false, 200, 20, WidgetTheme::Light),
            ("day-progress-1", WidgetKind::DayProgress, false, 20, 200, WidgetTheme::Light),
            ("year-progress-1", WidgetKind::YearProgress, false, 200, 200, WidgetTheme::Light),
            ("week-strip-1", WidgetKind::WeekStrip, false, 380, 20, WidgetTheme::Light),
            ("analog-clock-1", WidgetKind::AnalogClock, false, 560, 20, WidgetTheme::Light),
            ("cal-split-1", WidgetKind::CalendarSplit, false, 380, 200, WidgetTheme::Light),
            ("dark-clock-1", WidgetKind::DigitalClock, false, 820, 240, WidgetTheme::Dark),
            ("dark-analog-1", WidgetKind::AnalogClock, false, 560, 200, WidgetTheme::Dark),
            ("dark-date-1", WidgetKind::Date, false, 20, 20, WidgetTheme::Dark),
            ("dark-month-1", WidgetKind::MonthCalendar, false, 200, 20, WidgetTheme::Dark),
            ("dark-day-1", WidgetKind::DayProgress, false, 20, 200, WidgetTheme::Dark),
            ("dark-year-1", WidgetKind::YearProgress, false, 200, 200, WidgetTheme::Dark),
            ("dark-week-1", WidgetKind::WeekStrip, false, 380, 20, WidgetTheme::Dark),
            ("dark-split-1", WidgetKind::CalendarSplit, false, 380, 200, WidgetTheme::Dark),
        ];
        for (id, kind, enabled, x, y, theme) in defaults {
            if !state.widgets.iter().any(|w| w.id == id) {
                state.widgets.push(WidgetConfig::new_default_for_kind_themed(
                    id, kind, enabled, x, y, theme,
                ));
            }
        }
        return state;
    }
    PersistedState::default()
}

pub fn save_state(state: &PersistedState) {
    let path = config_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(state) {
        let _ = fs::write(path, json);
    }
}

pub struct AppRuntimeState {
    pub persisted: PersistedState,
    pub active_tab: SidebarTab,
    pub manager_handle: Option<AnyWindowHandle>,
    pub manager_hwnd: Option<isize>,
    /// Single Rainmeter-style desktop canvas window handle & HWND.
    pub canvas_handle: Option<AnyWindowHandle>,
    pub canvas_hwnd: Option<isize>,
    /// Cached logical canvas dimensions `(width, height)` for clamping/snapping.
    pub canvas_size: (f32, f32),
    /// Cached DPI scale factor of the desktop canvas window.
    pub canvas_scale: f32,
    /// Work-area origin `(left, top)` in physical screen pixels.
    pub canvas_origin_phys: (i32, i32),
    /// Widget whose left-click `Edit | Position` menu is currently open.
    pub menu_widget_id: Option<String>,
    /// Widget currently in Android-style grid Position Mode.
    pub positioning_widget_id: Option<String>,
    /// Widgets start lifted on top on launch until the user unfocuses Alaat.
    pub initial_top_active: bool,
    pub saw_alaat_foreground: bool,
    /// Last applied click-through state on the desktop canvas HWND.
    pub is_click_through: bool,
}

impl Global for AppRuntimeState {}

impl AppRuntimeState {
    pub fn new(persisted: PersistedState) -> Self {
        let wa = win32::get_primary_work_area();
        Self {
            persisted,
            active_tab: SidebarTab::Widgets,
            manager_handle: None,
            manager_hwnd: None,
            canvas_handle: None,
            canvas_hwnd: None,
            canvas_size: (
                (wa.right - wa.left).max(400) as f32,
                (wa.bottom - wa.top).max(300) as f32,
            ),
            canvas_scale: 1.0,
            canvas_origin_phys: (wa.left, wa.top),
            menu_widget_id: None,
            positioning_widget_id: None,
            initial_top_active: true,
            saw_alaat_foreground: false,
            is_click_through: false,
        }
    }

    pub fn get_widget(&self, id: &str) -> Option<&WidgetConfig> {
        self.persisted.widgets.iter().find(|w| w.id == id)
    }

    pub fn get_widget_mut(&mut self, id: &str) -> Option<&mut WidgetConfig> {
        self.persisted.widgets.iter_mut().find(|w| w.id == id)
    }

    pub fn manager_hwnd(&self) -> Option<HWND> {
        self.manager_hwnd.map(|p| HWND(p as *mut _))
    }

    pub fn canvas_hwnd(&self) -> Option<HWND> {
        self.canvas_hwnd.map(|p| HWND(p as *mut _))
    }

    pub fn save(&self) {
        save_state(&self.persisted);
    }

    /// Returns `true` if a physical screen cursor coordinate hits any visible widget on the canvas.
    pub fn hit_test_widget_phys(&self, cursor_x: i32, cursor_y: i32) -> bool {
        if !self.persisted.widgets_visible {
            return false;
        }
        if self.positioning_widget_id.is_some() || self.menu_widget_id.is_some() {
            return true;
        }
        let scale = self.canvas_scale.max(0.5);
        let lx = (cursor_x - self.canvas_origin_phys.0) as f32 / scale;
        let ly = (cursor_y - self.canvas_origin_phys.1) as f32 / scale;

        for w in &self.persisted.widgets {
            if !w.enabled {
                continue;
            }
            let (ww, wh) = w.logical_size();
            let wx = w.x as f32;
            let wy = w.y as f32;
            if lx >= wx && lx <= wx + ww && ly >= wy && ly <= wy + wh {
                return true;
            }
        }
        false
    }
}
