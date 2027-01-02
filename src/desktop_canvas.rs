use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use chrono::{Datelike, Local, NaiveDate, Timelike};
use gpui::{
    App, BorderStyle, Bounds, Context, CursorStyle, FontWeight, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, PathBuilder, Render, SharedString, Window, canvas, div, fill,
    hsla, outline, point, prelude::*, px, rgb, size, svg,
};

use crate::state::{
    AppRuntimeState, EDGE_PADDING, GRID_STEP, WIDGET_CORNER_RADIUS, WidgetConfig, WidgetKind,
    WidgetTheme, snap_to_canvas_grid,
};
use crate::win32;

const DOT_SIZE: f32 = 3.5;

// Crisp outline icons sourced from IconMCP (https://iconmcp.com)
const ICON_MOVE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><line x1="8" y1="1.75" x2="8" y2="14.25"/><line x1="1.75" y1="8" x2="14.25" y2="8"/><path d="M6 3.75 L8 1.75 L10 3.75"/><path d="M6 12.25 L8 14.25 L10 12.25"/><path d="M3.75 6 L1.75 8 L3.75 10"/><path d="M12.25 6 L14.25 8 L12.25 10"/></svg>"#;

const ICON_CLOSE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><line x1="3.75" y1="3.75" x2="12.25" y2="12.25"/><line x1="12.25" y1="3.75" x2="3.75" y2="12.25"/></svg>"#;

const ICON_MINUS_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="3.25" y1="8" x2="12.75" y2="8"/></svg>"#;

const ICON_CHECK_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M2.75 8.5 L6.25 12 L13.25 4.5"/></svg>"#;

pub struct DesktopCanvasView {
    hwnd_configured: bool,
    has_geist: bool,
    dragging_id: Option<String>,
    drag_start_mouse: (f32, f32),
    drag_start_pos: (f32, f32),
    /// Snapshot of widget `(x, y, enabled)` before entering Position Mode (for Discard).
    saved_positions: Option<HashMap<String, (i32, i32, bool)>>,
    /// Smoothly animated visual `(x, y)` coordinates per widget ID.
    visual_pos: HashMap<String, (f32, f32)>,
    /// Smooth fade-in opacity (`0.0 -> 1.0`) per widget ID.
    widget_opacity: HashMap<String, f32>,
    /// Zero-allocation tick key `(year, month, day, hour, minute, second)`.
    tick_key: (i32, u32, u32, u32, u32, u32),
    data_runtime: alaat_engine::DataRuntime,
    theme_cache: HashMap<String, (Option<std::time::SystemTime>, alaat_engine::ThemePackage)>,
    resolved_cache: HashMap<String, (Instant, alaat_engine::ResolvedWidget)>,
    loaded_font_paths: HashSet<PathBuf>,
}

impl DesktopCanvasView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut initial_pos = HashMap::new();
        for w in &cx.global::<AppRuntimeState>().persisted.widgets {
            initial_pos.insert(w.id.clone(), (w.x as f32, w.y as f32));
        }
        // Query DirectWrite once instead of every render frame.
        let has_geist = cx
            .text_system()
            .all_font_names()
            .iter()
            .any(|n| n.eq_ignore_ascii_case("Geist"));

        // Adaptive cadence: 16ms while animating, 500ms if seconds/analog clock shown, 1000ms idle.
        cx.spawn(async move |this, cx| {
            let mut animating = true;
            let mut needs_seconds = false;
            loop {
                let interval = if animating {
                    16
                } else if needs_seconds {
                    500
                } else {
                    1000
                };
                cx.background_executor()
                    .timer(Duration::from_millis(interval))
                    .await;
                let mut still_animating = false;
                let keep_going = this
                    .update(cx, |view, cx| {
                        let mut changed = false;

                        let (visible, show_secs, has_custom, targets) = {
                            let state = cx.global::<AppRuntimeState>();
                            let vis = state.persisted.widgets_visible;
                            let show_secs = vis
                                && state.persisted.widgets.iter().any(|w| {
                                    w.enabled
                                        && ((w.kind == WidgetKind::DigitalClock && w.show_seconds)
                                            || w.kind == WidgetKind::AnalogClock)
                                });
                            let has_custom = vis
                                && state
                                    .persisted
                                    .widgets
                                    .iter()
                                    .any(|w| w.enabled && w.kind == WidgetKind::Custom);
                            let targets: Vec<(String, bool, f32, f32)> = state
                                .persisted
                                .widgets
                                .iter()
                                .map(|w| (w.id.clone(), w.enabled, w.x as f32, w.y as f32))
                                .collect();
                            (vis, show_secs, has_custom, targets)
                        };
                        needs_seconds = show_secs;

                        // Smooth ease-out position interpolation + fade-in (0 -> 1) & fade-out (1 -> 0).
                        for (id, enabled, tx, ty) in targets {
                            if !visible {
                                view.widget_opacity.remove(&id);
                                continue;
                            }

                            if !enabled {
                                if let Some(op) = view.widget_opacity.get_mut(&id) {
                                    *op *= 0.78;
                                    if *op <= 0.02 {
                                        view.widget_opacity.remove(&id);
                                    } else {
                                        still_animating = true;
                                    }
                                    changed = true;
                                }
                                continue;
                            }

                            let op = view.widget_opacity.entry(id.clone()).or_insert(0.0);
                            if *op < 0.995 {
                                *op += (1.0 - *op) * 0.16;
                                if *op >= 0.995 {
                                    *op = 1.0;
                                } else {
                                    still_animating = true;
                                }
                                changed = true;
                            }

                            let entry = view.visual_pos.entry(id).or_insert((tx, ty));
                            let dx = tx - entry.0;
                            let dy = ty - entry.1;
                            if dx.abs() > 0.4 || dy.abs() > 0.4 {
                                entry.0 += dx * 0.24;
                                entry.1 += dy * 0.24;
                                still_animating = true;
                                changed = true;
                            } else if entry.0 != tx || entry.1 != ty {
                                entry.0 = tx;
                                entry.1 = ty;
                                changed = true;
                            }
                        }

                        if visible {
                            let now = Local::now();
                            let key = if show_secs || has_custom {
                                (
                                    now.year(),
                                    now.month(),
                                    now.day(),
                                    now.hour(),
                                    now.minute(),
                                    now.second(),
                                )
                            } else {
                                (now.year(), now.month(), now.day(), now.hour(), now.minute(), 0)
                            };
                            if key != view.tick_key {
                                view.tick_key = key;
                                changed = true;
                            }
                        }

                        if changed {
                            cx.notify();
                        }
                    })
                    .is_ok();
                animating = still_animating;
                if !keep_going {
                    break;
                }
            }
        })
        .detach();

        Self {
            hwnd_configured: false,
            has_geist,
            dragging_id: None,
            drag_start_mouse: (0.0, 0.0),
            drag_start_pos: (0.0, 0.0),
            saved_positions: None,
            visual_pos: initial_pos,
            widget_opacity: HashMap::new(),
            tick_key: (0, 0, 0, 0, 0, 0),
            data_runtime: alaat_engine::DataRuntime::new(),
            theme_cache: HashMap::new(),
            resolved_cache: HashMap::new(),
            loaded_font_paths: HashSet::new(),
        }
    }

    fn ensure_hwnd_setup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.hwnd_configured {
            return;
        }
        if let Some(hwnd) = win32::hwnd_from_window(window) {
            win32::setup_desktop_canvas_window(hwnd);
            let wa = win32::get_primary_work_area();
            let scale = window.scale_factor();
            let w_logical = ((wa.right - wa.left).max(100) as f32) / scale;
            let h_logical = ((wa.bottom - wa.top).max(100) as f32) / scale;

            let on_top = {
                let state = cx.global_mut::<AppRuntimeState>();
                state.canvas_hwnd = Some(hwnd.0 as isize);
                state.canvas_size = (w_logical, h_logical);
                state.canvas_scale = scale;
                state.canvas_origin_phys = (wa.left, wa.top);
                false
            };

            window.resize(size(px(w_logical), px(h_logical)));
            win32::place_desktop_canvas(hwnd, wa, on_top);
            self.hwnd_configured = true;
        }
    }

    fn enter_position_mode(&mut self, widget_id: String, window: &Window, cx: &mut Context<Self>) {
        let (hwnd, snapshot) = {
            let state = cx.global_mut::<AppRuntimeState>();
            let snap: HashMap<String, (i32, i32, bool)> = state
                .persisted
                .widgets
                .iter()
                .map(|w| (w.id.clone(), (w.x, w.y, w.enabled)))
                .collect();
            state.menu_widget_id = None;
            state.positioning_widget_id = Some(widget_id);
            state.is_click_through = false;
            (
                state.canvas_hwnd().or_else(|| win32::hwnd_from_window(window)),
                snap,
            )
        };
        self.saved_positions = Some(snapshot);
        if let Some(hwnd) = hwnd {
            win32::set_click_through(hwnd, false);
            win32::set_canvas_zorder(hwnd, true);
        }
        cx.notify();
    }

    fn save_position_mode(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.dragging_id = None;
        self.saved_positions = None;
        let hwnd = {
            let state = cx.global_mut::<AppRuntimeState>();
            state.positioning_widget_id = None;
            state.menu_widget_id = None;
            state.save();
            state.canvas_hwnd().or_else(|| win32::hwnd_from_window(window))
        };
        if let Some(hwnd) = hwnd {
            win32::set_canvas_zorder(hwnd, false);
        }
        refresh_manager(cx);
        cx.notify();
    }

    fn discard_position_mode(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.dragging_id = None;
        let snapshot = self.saved_positions.take();
        let hwnd = {
            let state = cx.global_mut::<AppRuntimeState>();
            if let Some(snap) = snapshot {
                for w in &mut state.persisted.widgets {
                    if let Some(&(ox, oy, was_enabled)) = snap.get(&w.id) {
                        w.x = ox;
                        w.y = oy;
                        w.enabled = was_enabled;
                    }
                }
            }
            state.positioning_widget_id = None;
            state.menu_widget_id = None;
            state.canvas_hwnd().or_else(|| win32::hwnd_from_window(window))
        };
        if let Some(hwnd) = hwnd {
            win32::set_canvas_zorder(hwnd, false);
        }
        refresh_manager(cx);
        cx.notify();
    }

    fn remove_widget(&mut self, widget_id: String, cx: &mut Context<Self>) {
        let exit_pos_hwnd = {
            let state = cx.global_mut::<AppRuntimeState>();
            if let Some(w) = state.get_widget_mut(&widget_id) {
                w.enabled = false;
            }
            if state.menu_widget_id.as_deref() == Some(widget_id.as_str()) {
                state.menu_widget_id = None;
            }
            // Keep Position Mode active if other widgets remain; only exit if none left.
            let next_active = state
                .persisted
                .widgets
                .iter()
                .find(|w| w.enabled)
                .map(|w| w.id.clone());
            let mut drop_hwnd = None;
            if state.positioning_widget_id.as_deref() == Some(widget_id.as_str()) {
                state.positioning_widget_id = next_active;
                if state.positioning_widget_id.is_none() {
                    drop_hwnd = state.canvas_hwnd();
                }
            }
            // Only persist immediately outside Position Mode; in Position Mode, Save commits changes.
            if state.positioning_widget_id.is_none() {
                state.save();
            }
            drop_hwnd
        };
        if let Some(hwnd) = exit_pos_hwnd {
            win32::set_canvas_zorder(hwnd, false);
        }
        refresh_manager(cx);
        cx.notify();
    }

    fn on_canvas_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ref wid) = self.dragging_id else {
            return;
        };
        let mx: f32 = event.position.x.into();
        let my: f32 = event.position.y.into();
        let dx = mx - self.drag_start_mouse.0;
        let dy = my - self.drag_start_mouse.1;
        let target_x = self.drag_start_pos.0 + dx;
        let target_y = self.drag_start_pos.1 + dy;

        let state = cx.global_mut::<AppRuntimeState>();
        let (cw, ch) = state.canvas_size;
        if let Some(cfg) = state.get_widget_mut(wid) {
            let (ww, wh) = cfg.logical_size();
            let (sx, sy) = snap_to_canvas_grid(target_x, target_y, ww, wh, cw, ch);
            cfg.x = sx.round() as i32;
            cfg.y = sy.round() as i32;
        }
        cx.notify();
    }

    fn on_canvas_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.dragging_id.take().is_some() {
            cx.global_mut::<AppRuntimeState>().save();
            refresh_manager(cx);
            cx.notify();
        }
    }

    fn on_widget_mouse_down(
        &mut self,
        widget_id: String,
        event: &MouseDownEvent,
        cx: &mut Context<Self>,
    ) {
        let (is_edit_mode, start_pos) = {
            let state = cx.global::<AppRuntimeState>();
            let pos = state
                .get_widget(&widget_id)
                .map(|c| (c.x as f32, c.y as f32))
                .unwrap_or((EDGE_PADDING, EDGE_PADDING));
            (state.positioning_widget_id.is_some(), pos)
        };

        if is_edit_mode {
            // In Position Mode, ANY widget can be dragged freely onto the grid.
            let mx: f32 = event.position.x.into();
            let my: f32 = event.position.y.into();
            self.dragging_id = Some(widget_id.clone());
            self.drag_start_mouse = (mx, my);
            self.drag_start_pos = start_pos;
            cx.global_mut::<AppRuntimeState>().positioning_widget_id = Some(widget_id);
            cx.notify();
        } else {
            let canvas_hwnd = {
                let state = cx.global_mut::<AppRuntimeState>();
                if state.menu_widget_id.as_deref() == Some(widget_id.as_str()) {
                    state.menu_widget_id = None;
                } else {
                    state.menu_widget_id = Some(widget_id);
                }
                state.canvas_hwnd()
            };
            if let Some(hwnd) = canvas_hwnd {
                win32::set_canvas_zorder(hwnd, false);
            }
            cx.notify();
        }
    }
}

fn refresh_manager(cx: &mut App) {
    let handle = cx.global::<AppRuntimeState>().manager_handle;
    if let Some(h) = handle {
        let _ = h.update(cx, |_, window, _| {
            window.refresh();
        });
    }
}

fn day_progress_pct() -> f32 {
    let now = Local::now();
    let secs = (now.hour() * 3600 + now.minute() * 60 + now.second()) as f32;
    (secs / 86400.0).clamp(0.0, 1.0)
}

fn year_progress_pct() -> f32 {
    let now = Local::now();
    let year = now.year();
    let is_leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
    let total_days = if is_leap { 366.0 } else { 365.0 };
    (now.ordinal() as f32 / total_days).clamp(0.0, 1.0)
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let next = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    };
    next.and_then(|d| d.pred_opt())
        .map(|d| d.day())
        .unwrap_or(30)
}

pub fn render_analog_clock_canvas(theme: WidgetTheme) -> impl IntoElement {
    let dark = theme == WidgetTheme::Dark;
    let now = Local::now();
    let secs = now.second() as f32;
    let mins = now.minute() as f32 + secs / 60.0;
    let hrs = (now.hour() % 12) as f32 + mins / 60.0;

    // Angles in radians where 0 is 12 o'clock and increases clockwise.
    let tau = std::f32::consts::TAU;
    let hour_angle = (hrs / 12.0) * tau;
    let min_angle = (mins / 60.0) * tau;
    let sec_angle = (secs / 60.0) * tau;

    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let ox: f32 = bounds.origin.x.into();
            let oy: f32 = bounds.origin.y.into();
            let w: f32 = bounds.size.width.into();
            let h: f32 = bounds.size.height.into();
            let cx_pt = ox + w * 0.5;
            let cy_pt = oy + h * 0.5;
            let r = w.min(h) * 0.5;
            let scale = r / 80.0;
            let ink = if dark {
                hsla(0.0, 0.0, 0.96, 1.0)
            } else {
                hsla(0.0, 0.0, 0.04, 1.0)
            };

            let draw_hand = |angle: f32, forward: f32, tail: f32, stroke_w: f32, window: &mut Window| {
                let sin_a = angle.sin();
                let cos_a = angle.cos();
                let p0 = point(px(cx_pt - sin_a * tail), px(cy_pt + cos_a * tail));
                let p1 = point(px(cx_pt + sin_a * forward), px(cy_pt - cos_a * forward));
                let mut builder = PathBuilder::stroke(px(stroke_w.max(1.0)));
                builder.move_to(p0);
                builder.line_to(p1);
                if let Ok(path) = builder.build() {
                    window.paint_path(path, ink);
                }
            };

            draw_hand(hour_angle, r * 0.44, r * 0.14, 4.6 * scale, window);
            draw_hand(min_angle, r * 0.68, r * 0.16, 2.5 * scale, window);
            draw_hand(sec_angle, r * 0.78, r * 0.20, 1.15 * scale, window);
        },
    )
    .size_full()
}

pub fn render_dot_matrix(cols: usize, rows: usize, progress: f32, theme: WidgetTheme) -> impl IntoElement {
    let dark = theme == WidgetTheme::Dark;
    let total = cols * rows;
    let filled = (progress * total as f32).round() as usize;

    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let ox: f32 = bounds.origin.x.into();
            let oy: f32 = bounds.origin.y.into();
            let w: f32 = bounds.size.width.into();
            let h: f32 = bounds.size.height.into();
            if cols == 0 || rows == 0 || w <= 2.0 || h <= 2.0 {
                return;
            }
            let cell_w = w / cols as f32;
            let cell_h = h / rows as f32;
            let d = (cell_w.min(cell_h) * 0.66).max(2.0);
            let active_col = if dark {
                hsla(0.0, 0.0, 0.96, 1.0)
            } else {
                hsla(0.0, 0.0, 0.05, 1.0)
            };
            let rest_col = if dark {
                hsla(0.0, 0.0, 0.20, 1.0)
            } else {
                hsla(0.0, 0.0, 0.88, 1.0)
            };

            for r in 0..rows {
                for c in 0..cols {
                    let idx = r * cols + c;
                    let cx_pt = ox + (c as f32 + 0.5) * cell_w;
                    let cy_pt = oy + (r as f32 + 0.5) * cell_h;
                    let db = Bounds::new(
                        point(px(cx_pt - d / 2.0), px(cy_pt - d / 2.0)),
                        size(px(d), px(d)),
                    );
                    let mut q = fill(db, if idx < filled { active_col } else { rest_col });
                    q.corner_radii = px(d / 2.0).into();
                    window.paint_quad(q);
                }
            }
        },
    )
    .size_full()
}

fn render_mini_month_grid(compact: bool, theme: WidgetTheme) -> impl IntoElement {
    let dark = theme == WidgetTheme::Dark;
    let now = Local::now();
    let year = now.year();
    let month = now.month();
    let today = now.day();
    let total = days_in_month(year, month);
    let first_offset = NaiveDate::from_ymd_opt(year, month, 1)
        .map(|d| d.weekday().num_days_from_monday())
        .unwrap_or(0);

    let header_fs = if compact { 9.5 } else { 10.0 };
    let day_fs = if compact { 9.5 } else { 10.0 };
    let cell_sz = if compact { 16.5 } else { 18.5 };
    let fg_main = if dark { 0xfafafa } else { 0x111827 };
    let fg_muted = if dark { 0x71717a } else { 0x9ca3af };
    let today_bg = if dark {
        hsla(0.0, 0.0, 0.96, 1.0)
    } else {
        hsla(0.0, 0.0, 0.04, 1.0)
    };
    let today_fg = if dark { 0x0a0a0a } else { 0xffffff };

    let mut grid = div().flex().flex_col().gap(px(if compact { 1.0 } else { 2.0 }));

    let mut hdr = div().flex().items_center().justify_between();
    for (i, lbl) in ["M", "T", "W", "T", "F", "S", "S"].iter().enumerate() {
        hdr = hdr.child(
            div()
                .w(px(cell_sz))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(header_fs))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(if i >= 5 { fg_muted } else { fg_main }))
                .child(*lbl),
        );
    }
    grid = grid.child(hdr);

    let mut day_num: i32 = 1 - first_offset as i32;
    for _row in 0..6 {
        if day_num > total as i32 {
            break;
        }
        let mut row_el = div().flex().items_center().justify_between();
        for col in 0..7 {
            let is_valid = day_num >= 1 && day_num <= total as i32;
            let is_today = is_valid && day_num as u32 == today;
            let is_weekend = col >= 5;
            row_el = row_el.child(
                div()
                    .size(px(cell_sz))
                    .rounded_full()
                    .bg(if is_today {
                        today_bg
                    } else {
                        hsla(0.0, 0.0, 0.0, 0.0)
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(day_fs))
                    .font_weight(if is_today {
                        FontWeight::BOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .text_color(rgb(if is_today {
                        today_fg
                    } else if is_weekend {
                        fg_muted
                    } else {
                        fg_main
                    }))
                    .child(if is_valid {
                        day_num.to_string()
                    } else {
                        String::new()
                    }),
            );
            day_num += 1;
        }
        grid = grid.child(row_el);
    }

    grid
}

fn render_week_strip_body(theme: WidgetTheme) -> impl IntoElement {
    let dark = theme == WidgetTheme::Dark;
    let now = Local::now();
    let month_name = now.format("%B").to_string();
    let today = now.date_naive();
    let offset = today.weekday().num_days_from_monday() as i64;
    let monday = today - chrono::Duration::days(offset);
    let fg_main = if dark { 0xfafafa } else { 0x111827 };
    let fg_muted = if dark { 0x71717a } else { 0x9ca3af };
    let today_bg = if dark {
        hsla(0.0, 0.0, 0.96, 1.0)
    } else {
        hsla(0.0, 0.0, 0.04, 1.0)
    };
    let today_fg = if dark { 0x0a0a0a } else { 0xffffff };

    let mut days_row = div().flex().items_center().justify_between().w_full();
    for (i, lbl) in ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"].iter().enumerate() {
        let d = monday + chrono::Duration::days(i as i64);
        let is_today = d == today;
        let is_weekend = i >= 5;

        days_row = days_row.child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(if is_weekend { fg_muted } else { fg_main }))
                        .child(*lbl),
                )
                .child(
                    div()
                        .size(px(30.0))
                        .rounded_full()
                        .bg(if is_today {
                            today_bg
                        } else {
                            hsla(0.0, 0.0, 0.0, 0.0)
                        })
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(14.0))
                        .font_weight(if is_today {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(rgb(if is_today {
                            today_fg
                        } else if is_weekend {
                            fg_muted
                        } else {
                            fg_main
                        }))
                        .child(d.day().to_string()),
                ),
        );
    }

    div()
        .size_full()
        .p(px(18.0))
        .flex()
        .flex_col()
        .justify_between()
        .child(
            div()
                .text_size(px(17.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(fg_main))
                .child(month_name),
        )
        .child(days_row)
}

impl DesktopCanvasView {
    /// Returns the live `(width, height)` for a widget (using the loaded theme's `ResolvedSize` for custom widgets).
    fn effective_widget_size(&self, cfg: &WidgetConfig) -> (f32, f32) {
        if cfg.kind == WidgetKind::Custom
            && let (Some(tpath), Some(wid)) = (
                cfg.custom_theme_path.as_deref(),
                cfg.custom_widget_id.as_deref(),
            )
            && let Some((_, pkg)) = self.theme_cache.get(tpath)
            && let Some(wp) = pkg.widgets.iter().find(|w| w.config.id == wid)
        {
            return (wp.config.size.width_px, wp.config.size.height_px);
        }
        cfg.logical_size()
    }

    fn render_custom_or_builtin(
        &mut self,
        cfg: &WidgetConfig,
        cx: &Context<Self>,
    ) -> gpui::AnyElement {
        if cfg.kind != WidgetKind::Custom {
            return render_widget_body(cfg).into_any_element();
        }

        let (Some(theme_path), Some(widget_id)) = (
            cfg.custom_theme_path.as_deref(),
            cfg.custom_widget_id.as_deref(),
        ) else {
            return render_custom_error(cfg, "Missing theme path or widget id");
        };

        let cache_expired_for_mtime = self
            .resolved_cache
            .get(&cfg.id)
            .is_none_or(|(at, _)| at.elapsed() >= Duration::from_secs(1));

        let needs_reload = match self.theme_cache.get(theme_path) {
            None => true,
            Some((cached_mtime, _)) if cache_expired_for_mtime => {
                alaat_engine::theme_last_modified(theme_path) != *cached_mtime
            }
            Some(_) => false,
        };

        if needs_reload {
            match alaat_engine::load_theme(theme_path) {
                Ok(pkg) => {
                    if !pkg.manifest.font_files.is_empty() {
                        let mut font_blobs: Vec<std::borrow::Cow<'static, [u8]>> = Vec::new();
                        for font_path in &pkg.manifest.font_files {
                            if self.loaded_font_paths.insert(font_path.clone())
                                && let Ok(bytes) = std::fs::read(font_path)
                            {
                                let leaked: &'static [u8] =
                                    Box::leak(bytes.into_boxed_slice());
                                font_blobs.push(std::borrow::Cow::Borrowed(leaked));
                            }
                        }
                        if !font_blobs.is_empty() {
                            let _ = cx.text_system().add_fonts(font_blobs);
                        }
                    }
                    let mtime = alaat_engine::theme_last_modified(theme_path);
                    self.theme_cache.insert(theme_path.to_string(), (mtime, pkg));
                    self.resolved_cache.remove(&cfg.id);
                }
                Err(err) => {
                    return render_custom_error(cfg, &err.to_string());
                }
            }
        }

        let Some((_, theme_pkg)) = self.theme_cache.get(theme_path) else {
            return render_custom_error(cfg, "Theme not loaded");
        };

        let Some(widget_pkg) = theme_pkg.widgets.iter().find(|w| w.config.id == widget_id) else {
            return render_custom_error(cfg, "Widget not found in theme folder");
        };

        let refresh_interval = Duration::from_secs(widget_pkg.config.refresh_secs.max(1));
        let cache_fresh = self
            .resolved_cache
            .get(&cfg.id)
            .is_some_and(|(at, _)| at.elapsed() < refresh_interval);

        if !cache_fresh {
            let data = self.data_runtime.collect(&widget_pkg.config, None);
            match alaat_engine::resolve_widget(theme_pkg, widget_pkg, &data) {
                Ok(resolved) => {
                    self.resolved_cache
                        .insert(cfg.id.clone(), (Instant::now(), resolved));
                }
                Err(err) => {
                    return render_custom_error(cfg, &err.to_string());
                }
            }
        }

        if let Some((_, resolved)) = self.resolved_cache.get(&cfg.id) {
            alaat_engine::gpui_renderer::render_widget(resolved)
        } else {
            render_custom_error(cfg, "Widget failed to resolve")
        }
    }
}

fn render_custom_error(cfg: &WidgetConfig, message: &str) -> gpui::AnyElement {
    let (w, h) = cfg.logical_size();
    div()
        .w(px(w))
        .h(px(h))
        .p(px(12.0))
        .rounded(px(WIDGET_CORNER_RADIUS))
        .bg(rgb(0x18181b))
        .border_1()
        .border_color(rgb(0xdc2626))
        .flex()
        .flex_col()
        .justify_center()
        .gap(px(4.0))
        .child(
            div()
                .text_size(px(12.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(0xfca5a5))
                .child(cfg.display_label()),
        )
        .child(
            div()
                .text_size(px(11.0))
                .text_color(rgb(0xe4e4e7))
                .child(message.to_string()),
        )
        .into_any_element()
}

pub(crate) fn render_widget_body(cfg: &WidgetConfig) -> impl IntoElement {
    let theme = cfg.theme;
    let dark = theme == WidgetTheme::Dark;
    let card_bg = if dark { 0x111113 } else { 0xffffff };
    let fg_main = if dark { 0xfafafa } else { 0x0a0a0a };
    let fg_sub = if dark { 0xa1a1aa } else { 0x4b5563 };
    let fg_muted = if dark { 0x71717a } else { 0x9ca3af };

    match cfg.kind {
        WidgetKind::DigitalClock => {
            let text_color = hsla(0.0, 0.0, 1.0, cfg.text_opacity);
            let subtle_color = hsla(0.0, 0.0, 1.0, (cfg.text_opacity * 0.78).min(0.88));
            let font_size = cfg.font_size;
            let period_size = (font_size * 0.26).max(16.0);
            let date_size = (font_size * 0.16).max(13.0);

            div()
                .size_full()
                .when(dark, |el| el.rounded(px(WIDGET_CORNER_RADIUS)).bg(rgb(card_bg)))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .justify_center()
                        .gap(px((font_size * 0.08).max(4.0)))
                        .child(
                            div()
                                .relative()
                                .child(
                                    div()
                                        .absolute()
                                        .top(px(3.0))
                                        .left(px(0.0))
                                        .text_size(px(font_size))
                                        .line_height(px(font_size * 1.02))
                                        .font_weight(FontWeight::LIGHT)
                                        .text_color(hsla(0.0, 0.0, 0.0, 0.35))
                                        .child(cfg.format_time()),
                                )
                                .child(
                                    div()
                                        .relative()
                                        .text_size(px(font_size))
                                        .line_height(px(font_size * 1.02))
                                        .font_weight(FontWeight::LIGHT)
                                        .text_color(text_color)
                                        .child(cfg.format_time()),
                                ),
                        )
                        .when_some(cfg.format_period(), |el, period| {
                            el.child(
                                div()
                                    .text_size(px(period_size))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(subtle_color)
                                    .child(period),
                            )
                        }),
                )
                .when(cfg.show_date, |el| {
                    el.child(
                        div()
                            .mt(px(4.0))
                            .text_size(px(date_size))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(subtle_color)
                            .child(cfg.format_date()),
                    )
                })
                .into_any_element()
        }
        WidgetKind::AnalogClock => div()
            .size_full()
            .rounded(px(WIDGET_CORNER_RADIUS))
            .bg(rgb(card_bg))
            .child(render_analog_clock_canvas(theme))
            .into_any_element(),
        WidgetKind::Date => div()
            .size_full()
            .rounded(px(WIDGET_CORNER_RADIUS))
            .bg(rgb(card_bg))
            .px(px(16.0))
            .py(px(14.0))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(2.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(22.0))
                            .line_height(px(24.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(fg_main))
                            .child(cfg.format_weekday_short()),
                    )
                    .child(
                        div()
                            .text_size(px(22.0))
                            .line_height(px(24.0))
                            .font_weight(FontWeight::NORMAL)
                            .text_color(rgb(fg_muted))
                            .child(cfg.format_month_short()),
                    ),
            )
            .child(
                div()
                    .text_size(px(86.0))
                    .line_height(px(82.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(fg_main))
                    .child(cfg.format_day_num()),
            )
            .into_any_element(),
        WidgetKind::DayProgress => {
            let pct = day_progress_pct();
            div()
                .size_full()
                .rounded(px(WIDGET_CORNER_RADIUS))
                .bg(rgb(card_bg))
                .p(px(14.0))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(16.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(fg_main))
                                .child("Day"),
                        )
                        .child(
                            div()
                                .text_size(px(15.0))
                                .text_color(rgb(fg_sub))
                                .child(format!("{}%", (pct * 100.0).round() as i32)),
                        ),
                )
                .child(div().flex_1().w_full().child(render_dot_matrix(6, 4, pct, theme)))
                .into_any_element()
        }
        WidgetKind::YearProgress => {
            let pct = year_progress_pct();
            div()
                .size_full()
                .rounded(px(WIDGET_CORNER_RADIUS))
                .bg(rgb(card_bg))
                .p(px(20.0))
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(20.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(fg_main))
                                .child("Year"),
                        )
                        .child(
                            div()
                                .text_size(px(19.0))
                                .text_color(rgb(fg_sub))
                                .child(format!("{}%", (pct * 100.0).round() as i32)),
                        ),
                )
                .child(div().flex_1().w_full().child(render_dot_matrix(14, 10, pct, theme)))
                .into_any_element()
        }
        WidgetKind::MonthCalendar => {
            let month = Local::now().format("%B").to_string();
            div()
                .size_full()
                .rounded(px(WIDGET_CORNER_RADIUS))
                .bg(rgb(card_bg))
                .p(px(12.0))
                .flex()
                .flex_col()
                .justify_between()
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(fg_main))
                        .child(month),
                )
                .child(render_mini_month_grid(true, theme))
                .into_any_element()
        }
        WidgetKind::WeekStrip => div()
            .size_full()
            .rounded(px(WIDGET_CORNER_RADIUS))
            .bg(rgb(card_bg))
            .child(render_week_strip_body(theme))
            .into_any_element(),
        WidgetKind::CalendarSplit => {
            let now = Local::now();
            let month = now.format("%B").to_string();
            let weekday = now.format("%A").to_string();
            let day_str = now.format("%d").to_string();
            div()
                .size_full()
                .rounded(px(WIDGET_CORNER_RADIUS))
                .bg(rgb(card_bg))
                .p(px(16.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .justify_between()
                        .h_full()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .text_color(rgb(fg_muted))
                                        .child(month),
                                )
                                .child(
                                    div()
                                        .text_size(px(15.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(fg_main))
                                        .child(weekday),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(62.0))
                                .line_height(px(60.0))
                                .font_weight(FontWeight::NORMAL)
                                .text_color(rgb(fg_main))
                                .child(day_str),
                        ),
                )
                .child(div().w(px(136.0)).child(render_mini_month_grid(false, theme)))
                .into_any_element()
        }
        WidgetKind::Custom => div().into_any_element(),
    }
}

fn render_grid_dots_layer(
    canvas_w: f32,
    canvas_h: f32,
    target_slot: Option<(f32, f32, f32, f32)>,
) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let ox: f32 = bounds.origin.x.into();
            let oy: f32 = bounds.origin.y.into();
            let bw: f32 = bounds.size.width.into();
            let bh: f32 = bounds.size.height.into();
            let width = bw.max(canvas_w);
            let height = bh.max(canvas_h);

            let safe_x = ox + EDGE_PADDING;
            let safe_y = oy + EDGE_PADDING;
            let safe_w = (width - EDGE_PADDING * 2.0).max(0.0);
            let safe_h = (height - EDGE_PADDING * 2.0).max(0.0);

            // Subtle dark backdrop so grid dots stand out on any wallpaper.
            let mut backdrop = fill(
                Bounds::new(point(px(ox), px(oy)), size(px(width), px(height))),
                hsla(0.0, 0.0, 0.0, 0.14),
            );
            backdrop.corner_radii = px(0.0).into();
            window.paint_quad(backdrop);

            // Draw grid dots across the full work area right down to the taskbar edge.
            let dot_color = hsla(0.0, 0.0, 1.0, 0.44);
            let accent_dot_color = hsla(0.58, 0.90, 0.76, 0.65);

            let start_x = safe_x - ((safe_x - ox) / GRID_STEP).floor() * GRID_STEP;
            let start_y = safe_y - ((safe_y - oy) / GRID_STEP).floor() * GRID_STEP;

            let mut y = start_y;
            let mut row = 0i32;
            while y <= oy + height {
                let mut x = start_x;
                let mut col = 0i32;
                while x <= ox + width {
                    let is_major = row.rem_euclid(8) == 0 && col.rem_euclid(8) == 0;
                    let d = if is_major { DOT_SIZE + 1.5 } else { DOT_SIZE };
                    let db = Bounds::new(
                        point(px(x - d / 2.0), px(y - d / 2.0)),
                        size(px(d), px(d)),
                    );
                    let mut q = fill(db, if is_major { accent_dot_color } else { dot_color });
                    q.corner_radii = px(d / 2.0).into();
                    window.paint_quad(q);
                    x += GRID_STEP;
                    col += 1;
                }
                y += GRID_STEP;
                row += 1;
            }

            // 20px safe area border (excluding taskbar).
            let mut frame = outline(
                Bounds::new(point(px(safe_x), px(safe_y)), size(px(safe_w), px(safe_h))),
                hsla(0.0, 0.0, 0.0, 0.45),
                BorderStyle::Solid,
            );
            frame.corner_radii = px(WIDGET_CORNER_RADIUS).into();
            window.paint_quad(frame);

            // Highlighted Android-style snapped target slot.
            if let Some((sx, sy, sw, sh)) = target_slot {
                let sb = Bounds::new(point(px(ox + sx), px(oy + sy)), size(px(sw), px(sh)));
                let mut sfill = fill(sb, hsla(0.58, 0.85, 0.60, 0.14));
                sfill.corner_radii = px(WIDGET_CORNER_RADIUS).into();
                window.paint_quad(sfill);

                let mut sborder = outline(sb, hsla(0.58, 0.90, 0.70, 0.85), BorderStyle::Solid);
                sborder.corner_radii = px(WIDGET_CORNER_RADIUS).into();
                sborder.border_widths = px(2.0).into();
                window.paint_quad(sborder);
            }
        },
    )
    .size_full()
}

impl Render for DesktopCanvasView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.ensure_hwnd_setup(window, cx);

        let (
            visible,
            canvas_size,
            menu_id,
            positioning_id,
            widgets,
        ) = {
            let state = cx.global::<AppRuntimeState>();
            let active: Vec<WidgetConfig> = state
                .persisted
                .widgets
                .iter()
                .filter(|w| w.enabled || self.widget_opacity.contains_key(&w.id))
                .cloned()
                .collect();
            (
                state.persisted.widgets_visible,
                state.canvas_size,
                state.menu_widget_id.clone(),
                state.positioning_widget_id.clone(),
                active,
            )
        };

        let target_slot = positioning_id.as_ref().and_then(|pid| {
            widgets.iter().find(|w| &w.id == pid).map(|w| {
                let (ww, wh) = w.logical_size();
                (w.x as f32, w.y as f32, ww, wh)
            })
        });

        let has_geist = self.has_geist;

        let mut root = div()
            .id("rainmeter-desktop-canvas")
            .relative()
            .w(px(canvas_size.0))
            .h(px(canvas_size.1))
            .when(has_geist, |el| el.font_family("Geist"))
            .bg(hsla(0.0, 0.0, 0.0, 0.0))
            .on_mouse_move(cx.listener(Self::on_canvas_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_canvas_mouse_up))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                // Clicking empty space in normal mode closes any open widget menu.
                if this.dragging_id.is_none() {
                    let state = cx.global_mut::<AppRuntimeState>();
                    if state.menu_widget_id.is_some() {
                        state.menu_widget_id = None;
                        cx.notify();
                    }
                }
            }));

        // Grid dots render right inside the same canvas behind all widgets when positioning.
        if positioning_id.is_some() {
            root = root.child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .child(render_grid_dots_layer(
                        canvas_size.0,
                        canvas_size.1,
                        target_slot,
                    )),
            );
        }

        if visible {
            for cfg in widgets {
                let body = self.render_custom_or_builtin(&cfg, cx);
                let (ww, wh) = self.effective_widget_size(&cfg);
                let wid = cfg.id.clone();
                let wid_down = cfg.id.clone();
                let wid_pos = cfg.id.clone();
                let wid_close = cfg.id.clone();
                let is_edit_mode = positioning_id.is_some();
                let is_menu = menu_id.as_deref() == Some(wid.as_str());
                let is_pos = is_edit_mode;
                let is_dragging = self.dragging_id.as_deref() == Some(wid.as_str());

                let border = if is_pos {
                    hsla(0.58, 0.90, 0.68, 0.90)
                } else {
                    hsla(0.0, 0.0, 0.0, 0.0)
                };

                let (vx, vy) = self
                    .visual_pos
                    .get(&wid)
                    .copied()
                    .unwrap_or((cfg.x as f32, cfg.y as f32));
                let opacity = self.widget_opacity.get(&wid).copied().unwrap_or(0.0);

                root = root.child(
                    div()
                        .id(SharedString::from(format!("rm-widget-{}", wid)))
                        .absolute()
                        .left(px(vx))
                        .top(px(vy))
                        .w(px(ww))
                        .h(px(wh))
                        .opacity(opacity)
                        .rounded(px(WIDGET_CORNER_RADIUS))
                        .cursor(if is_pos {
                            if is_dragging {
                                CursorStyle::ClosedHand
                            } else {
                                CursorStyle::OpenHand
                            }
                        } else {
                            CursorStyle::PointingHand
                        })
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, event, _, cx| {
                                cx.stop_propagation();
                                this.on_widget_mouse_down(wid_down.clone(), event, cx);
                            }),
                        )
                        .child(
                            div()
                                .size_full()
                                .rounded(px(WIDGET_CORNER_RADIUS))
                                .overflow_hidden()
                                .child(body),
                        )
                        .when(is_pos, |el| {
                            el.child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .left_0()
                                    .size_full()
                                    .rounded(px(WIDGET_CORNER_RADIUS))
                                    .border_2()
                                    .border_color(border),
                            )
                        })
                        // Top-left Position icon shown when widget is clicked (outside Position Mode).
                        .when(is_menu && !is_pos, |el| {
                            el.child(
                                div()
                                    .id(SharedString::from(format!("pos-{}", wid)))
                                    .absolute()
                                    .top(px(-10.0))
                                    .left(px(-10.0))
                                    .size(px(26.0))
                                    .rounded_full()
                                    .bg(rgb(0x18181b))
                                    .border_1()
                                    .border_color(hsla(0.0, 0.0, 1.0, 0.22))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .hover(|st| st.bg(rgb(0x2563eb)))
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.enter_position_mode(wid_pos.clone(), window, cx);
                                    }))
                                    .child(
                                        svg()
                                            .data(ICON_MOVE_SVG)
                                            .size(px(13.0))
                                            .text_color(rgb(0xffffff)),
                                    ),
                            )
                        })
                        // Top-right Minus/Remove icon shown on clicked widget OR on ALL widgets in Position Mode.
                        .when(is_menu || is_pos, |el| {
                            el.child(
                                div()
                                    .id(SharedString::from(format!("close-{}", wid)))
                                    .absolute()
                                    .top(px(-10.0))
                                    .right(px(-10.0))
                                    .size(px(26.0))
                                    .rounded_full()
                                    .bg(rgb(0x18181b))
                                    .border_1()
                                    .border_color(hsla(0.0, 0.0, 1.0, 0.22))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .hover(|st| st.bg(rgb(0xdc2626)))
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.remove_widget(wid_close.clone(), cx);
                                    }))
                                    .child(
                                        svg()
                                            .data(ICON_MINUS_SVG)
                                            .size(px(13.0))
                                            .text_color(rgb(0xffffff)),
                                    ),
                            )
                        }),
                );
            }
        }

        // Bottom-center Save & Discard action bar while in Position Mode
        if positioning_id.is_some() {
            root = root.child(
                div()
                    .absolute()
                    .bottom(px(28.0))
                    .left_0()
                    .right_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .p(px(6.0))
                            .rounded_full()
                            .bg(hsla(0.0, 0.0, 0.09, 0.94))
                            .border_1()
                            .border_color(hsla(0.0, 0.0, 1.0, 0.14))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation();
                            })
                            .child(
                                div()
                                    .id("canvas-pos-discard-btn")
                                    .h(px(36.0))
                                    .px(px(14.0))
                                    .rounded_full()
                                    .bg(rgb(0x27272a))
                                    .hover(|st| st.bg(rgb(0x3f3f46)))
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.discard_position_mode(window, cx);
                                    }))
                                    .child(
                                        svg()
                                            .data(ICON_CLOSE_SVG)
                                            .size(px(14.0))
                                            .text_color(rgb(0xfafafa)),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(0xfafafa))
                                            .child("Discard"),
                                    ),
                            )
                            .child(
                                div()
                                    .id("canvas-pos-save-btn")
                                    .h(px(36.0))
                                    .px(px(16.0))
                                    .rounded_full()
                                    .bg(rgb(0xfafafa))
                                    .hover(|st| st.bg(rgb(0xe4e4e7)))
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.save_position_mode(window, cx);
                                    }))
                                    .child(
                                        svg()
                                            .data(ICON_CHECK_SVG)
                                            .size(px(14.0))
                                            .text_color(rgb(0x09090b)),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(0x09090b))
                                            .child("Save"),
                                    ),
                            ),
                    ),
            );
        }

        root
    }
}
