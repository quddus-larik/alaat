#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod desktop_canvas;
mod manager;
mod state;
mod tray;
mod win32;

use std::sync::atomic::Ordering;
use std::time::Duration;

use gpui::{
    App, Bounds, TitlebarOptions, WindowBackgroundAppearance, WindowBounds, WindowOptions,
    prelude::*, px, size,
};
use gpui_platform::application;

use crate::desktop_canvas::DesktopCanvasView;
use crate::manager::ManagerView;
use crate::state::{AppRuntimeState, load_state};
use crate::tray::TrayCommand;

fn open_desktop_canvas(cx: &mut App) {
    let wa = win32::get_primary_work_area();
    let w = (wa.right - wa.left).max(100) as f32;
    let h = (wa.bottom - wa.top).max(100) as f32;
    let bounds = Bounds::new(
        gpui::point(px(wa.left as f32), px(wa.top as f32)),
        size(px(w), px(h)),
    );

    let handle = cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: None,
            focus: false,
            show: true,
            is_movable: false,
            is_resizable: false,
            is_minimizable: false,
            window_background: WindowBackgroundAppearance::Transparent,
            ..Default::default()
        },
        |_, cx| cx.new(DesktopCanvasView::new),
    );

    cx.spawn(async move |cx| {
        if let Ok(handle) = handle.await {
            let _ = cx.update(|cx| {
                cx.global_mut::<AppRuntimeState>().canvas_handle = Some(handle.into());
            });
        }
    })
    .detach();
}

fn open_manager_window(cx: &mut App) {
    let bounds = Bounds::centered(None, size(px(860.0), px(560.0)), cx);
    let handle = cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("Alaat — Desktop Widgets".into()),
                ..Default::default()
            }),
            focus: true,
            show: true,
            is_movable: true,
            is_resizable: true,
            is_minimizable: true,
            ..Default::default()
        },
        |_, cx| cx.new(|_| ManagerView::new()),
    );

    cx.spawn(async move |cx| {
        if let Ok(handle) = handle.await {
            let _ = cx.update(|cx| {
                cx.global_mut::<AppRuntimeState>().manager_handle = Some(handle.into());
            });
        }
    })
    .detach();
}

fn main() {
    let persisted = load_state();
    let initial_visible = persisted.widgets_visible;
    let tray = tray::spawn_tray(initial_visible);

    application().run(move |cx: &mut App| {
        cx.set_global(AppRuntimeState::new(persisted));

        // Only 2 windows total: the single Rainmeter-style desktop canvas + manager.
        open_desktop_canvas(cx);
        open_manager_window(cx);
        cx.activate(true);

        let tray_rx = tray.rx;
        let visible_flag = tray.widgets_visible;
        cx.spawn(async move |cx| {
            let mut last_cursor = (-1, -1);
            loop {
                let is_visible = visible_flag.load(Ordering::Relaxed);
                let interval_ms = if is_visible { 80 } else { 250 };
                cx.background_executor()
                    .timer(Duration::from_millis(interval_ms))
                    .await;

                // 1) Dynamic click-through: only hit-test when cursor moved (or menu/position active).
                // 2) Initial on-top: only poll foreground HWND until first unfocus.
                let cursor_now = win32::get_cursor_pos();
                let cursor_moved = cursor_now != last_cursor;
                last_cursor = cursor_now;

                let _ = cx.update(|cx| {
                    let (canvas_hwnd, manager_hwnd, initial_top, saw_fore, positioning, menu_open, cursor_hit) = {
                        let state = cx.global::<AppRuntimeState>();
                        let positioning = state.positioning_widget_id.is_some();
                        let menu_open = state.menu_widget_id.is_some();
                        let hit = if cursor_moved || positioning || menu_open {
                            Some(state.hit_test_widget_phys(cursor_now.0, cursor_now.1))
                        } else {
                            None
                        };
                        (
                            state.canvas_hwnd(),
                            state.manager_hwnd,
                            state.initial_top_active,
                            state.saw_alaat_foreground,
                            positioning,
                            menu_open,
                            hit,
                        )
                    };
                    let _ = menu_open;

                    if let Some(chwnd) = canvas_hwnd {
                        if let Some(hit) = cursor_hit {
                            let want_click_through = !hit;
                            let changed = {
                                let state = cx.global_mut::<AppRuntimeState>();
                                if state.is_click_through != want_click_through {
                                    state.is_click_through = want_click_through;
                                    true
                                } else {
                                    false
                                }
                            };
                            if changed {
                                win32::set_click_through(chwnd, want_click_through);
                            }
                        }

                        // Always keep desktop canvas behind other apps whenever not in Position Mode.
                        let _ = (initial_top, saw_fore);
                        if !positioning {
                            if let Some(fore) = win32::get_foreground_hwnd() {
                                let fore_isize = fore.0 as isize;
                                let is_alaat_fore = manager_hwnd == Some(fore_isize)
                                    || fore_isize == chwnd.0 as isize;
                                if !is_alaat_fore {
                                    win32::set_canvas_zorder(chwnd, false);
                                }
                            }
                        }
                    }
                });

                while let Ok(cmd) = tray_rx.try_recv() {
                    match cmd {
                        TrayCommand::ShowManager => {
                            let _ = cx.update(|cx| {
                                if let Some(hwnd) = cx.global::<AppRuntimeState>().manager_hwnd() {
                                    win32::show_manager_window(hwnd);
                                }
                            });
                        }
                        TrayCommand::ToggleWidgets => {
                            let _ = cx.update(|cx| {
                                let (new_visible, canvas_handle, mgr_handle) = {
                                    let state = cx.global_mut::<AppRuntimeState>();
                                    state.persisted.widgets_visible =
                                        !state.persisted.widgets_visible;
                                    let vis = state.persisted.widgets_visible;
                                    if !vis {
                                        state.menu_widget_id = None;
                                        state.positioning_widget_id = None;
                                    }
                                    state.save();
                                    (vis, state.canvas_handle, state.manager_handle)
                                };
                                visible_flag.store(new_visible, Ordering::Relaxed);
                                if let Some(ch) = canvas_handle {
                                    let _ = ch.update(cx, |_, window, _| {
                                        window.refresh();
                                    });
                                }
                                if let Some(mh) = mgr_handle {
                                    let _ = mh.update(cx, |_, window, _| {
                                        window.refresh();
                                    });
                                }
                            });
                        }
                        TrayCommand::Quit => {
                            let _ = cx.update(|cx| {
                                cx.global_mut::<AppRuntimeState>().save();
                                cx.quit();
                            });
                            return;
                        }
                    }
                }
            }
        })
        .detach();
    });
}
