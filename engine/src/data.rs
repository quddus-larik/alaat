use std::collections::HashMap;
use std::time::{Duration, Instant};

use chrono::{Datelike, Local, Timelike};
use serde_json::Value;

use crate::error::Result;
use crate::eval::DataContext;
use crate::ir::WidgetConfig;

pub trait FetchClient {
    fn request(&self, method: &str, url: &str) -> Result<String>;
}

struct CachedResponse {
    fetched_at: Instant,
    body: String,
}

#[derive(Default)]
pub struct DataRuntime {
    cache: HashMap<String, CachedResponse>,
}

impl DataRuntime {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn collect(
        &mut self,
        widget: &WidgetConfig,
        fetcher: Option<&dyn FetchClient>,
    ) -> DataContext {
        let mut ctx = DataContext::new();

        // Always provide built-in time values
        populate_time(&mut ctx);

        for src in &widget.winapi_sources {
            match src.provider.to_ascii_lowercase().as_str() {
                "time" | "date" | "clock" => populate_time(&mut ctx),
                "battery" | "power" => populate_battery(&mut ctx),
                "system" | "memory" | "ram" => populate_system(&mut ctx),
                _ => {}
            }
        }

        if let Some(client) = fetcher {
            for src in &widget.fetch_sources {
                let cache_key = format!("{}:{}", src.method, src.url);
                let interval = Duration::from_secs(src.interval_secs.max(5));
                let body = match self.cache.get(&cache_key) {
                    Some(entry) if entry.fetched_at.elapsed() < interval => {
                        Some(entry.body.clone())
                    }
                    _ => match client.request(&src.method, &src.url) {
                        Ok(text) => {
                            self.cache.insert(
                                cache_key,
                                CachedResponse {
                                    fetched_at: Instant::now(),
                                    body: text.clone(),
                                },
                            );
                            Some(text)
                        }
                        Err(_) => None,
                    },
                };

                if let Some(text) = body {
                    ctx.set(format!("fetch.{}.raw", src.name), text.clone());
                    if let Ok(json) = serde_json::from_str::<Value>(&text) {
                        flatten_json(&format!("fetch.{}", src.name), &json, &mut ctx);
                    }
                }
            }
        }

        ctx
    }
}

fn flatten_json(prefix: &str, value: &Value, ctx: &mut DataContext) {
    match value {
        Value::Null => ctx.set(prefix, "null"),
        Value::Bool(b) => ctx.set(prefix, if *b { "true" } else { "false" }),
        Value::Number(n) => ctx.set(prefix, n.to_string()),
        Value::String(s) => ctx.set(prefix, s.clone()),
        Value::Array(arr) => {
            ctx.set(format!("{}.len", prefix), arr.len().to_string());
            for (idx, item) in arr.iter().enumerate() {
                flatten_json(&format!("{}.{}", prefix, idx), item, ctx);
            }
        }
        Value::Object(map) => {
            for (k, v) in map {
                flatten_json(&format!("{}.{}", prefix, k), v, ctx);
            }
        }
    }
}

fn populate_time(ctx: &mut DataContext) {
    let now = Local::now();
    ctx.set("time.hour_24", format!("{:02}", now.hour()));
    let hour12 = match now.hour() % 12 {
        0 => 12,
        h => h,
    };
    ctx.set("time.hour_12", format!("{:02}", hour12));
    ctx.set("time.minute", format!("{:02}", now.minute()));
    ctx.set("time.second", format!("{:02}", now.second()));
    ctx.set(
        "time.ampm",
        if now.hour() < 12 { "AM" } else { "PM" },
    );
    ctx.set("time.day", format!("{:02}", now.day()));
    ctx.set("time.day_short", now.format("%a").to_string());
    ctx.set("time.day_name", now.format("%A").to_string());
    ctx.set("time.month", format!("{:02}", now.month()));
    ctx.set("time.month_short", now.format("%b").to_string());
    ctx.set("time.month_name", now.format("%B").to_string());
    ctx.set("time.year", now.year().to_string());
    let secs_today = now.hour() * 3600 + now.minute() * 60 + now.second();
    let day_pct = ((secs_today as f32 / 86400.0) * 100.0).round() as u32;
    ctx.set("time.day_percent", day_pct.to_string());
}

#[cfg(all(feature = "winapi", target_os = "windows"))]
fn populate_battery(ctx: &mut DataContext) {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut status = SYSTEM_POWER_STATUS::default();
    unsafe {
        if GetSystemPowerStatus(&mut status).is_ok() {
            let pct = if status.BatteryLifePercent <= 100 {
                status.BatteryLifePercent
            } else {
                0
            };
            ctx.set("battery.percent", pct.to_string());
            ctx.set(
                "battery.charging",
                if status.ACLineStatus == 1 {
                    "true"
                } else {
                    "false"
                },
            );
            ctx.set(
                "battery.present",
                if status.BatteryFlag != 128 {
                    "true"
                } else {
                    "false"
                },
            );
        }
    }
}

#[cfg(not(all(feature = "winapi", target_os = "windows")))]
fn populate_battery(ctx: &mut DataContext) {
    ctx.set("battery.percent", "100");
    ctx.set("battery.charging", "false");
    ctx.set("battery.present", "true");
}

#[cfg(all(feature = "winapi", target_os = "windows"))]
fn populate_system(ctx: &mut DataContext) {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut mem = MEMORYSTATUSEX::default();
    mem.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    unsafe {
        if GlobalMemoryStatusEx(&mut mem).is_ok() {
            ctx.set("system.ram_percent", mem.dwMemoryLoad.to_string());
            let total_gb = mem.ullTotalPhys as f64 / (1024.0 * 1024.0 * 1024.0);
            let avail_gb = mem.ullAvailPhys as f64 / (1024.0 * 1024.0 * 1024.0);
            ctx.set("system.ram_total_gb", format!("{:.1}", total_gb));
            ctx.set("system.ram_used_gb", format!("{:.1}", total_gb - avail_gb));
        }
    }
}

#[cfg(not(all(feature = "winapi", target_os = "windows")))]
fn populate_system(ctx: &mut DataContext) {
    ctx.set("system.ram_percent", "0");
    ctx.set("system.ram_total_gb", "0.0");
    ctx.set("system.ram_used_gb", "0.0");
}
