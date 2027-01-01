use serde::{Deserialize, Serialize};

use crate::error::{EngineError, Result};

pub const DOT_PX: f32 = 20.0;
pub const BOX_DOTS: u32 = 8;
pub const BOX_PX: f32 = BOX_DOTS as f32 * DOT_PX;
pub const BOX_GAP_PX: f32 = DOT_PX;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Row,
    Column,
}

impl Direction {
    pub fn parse(raw: &str) -> Result<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "row" | "horizontal" => Ok(Direction::Row),
            "column" | "col" | "vertical" => Ok(Direction::Column),
            other => Err(EngineError::Validation(format!(
                "Invalid direction '{}'; expected 'row' or 'column'",
                other
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GridSizeSpec {
    Boxes(u32),
    BoxGrid { cols: u32, rows: u32 },
    Dots { width: u32, height: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ResolvedSize {
    pub width_px: f32,
    pub height_px: f32,
    pub width_dots: u32,
    pub height_dots: u32,
    pub direction: Option<Direction>,
}

impl GridSizeSpec {
    pub fn parse(raw: &str) -> Result<Self> {
        let s = raw.trim().to_ascii_lowercase();
        if s.is_empty() {
            return Err(EngineError::InvalidGridSize("empty size".into()));
        }
        if s.contains("px") {
            return Err(EngineError::InvalidGridSize(format!(
                "'{}' uses raw pixels; root container must use dots, box, or [N] boxes",
                raw.trim()
            )));
        }

        if let Some(stripped) = s.strip_suffix("dots").or_else(|| s.strip_suffix("dot")) {
            let dims = stripped.trim();
            let (w, h) = parse_pair_x(dims).ok_or_else(|| {
                EngineError::InvalidGridSize(format!(
                    "expected '<W>x<H> dots', got '{}'",
                    raw.trim()
                ))
            })?;
            validate_positive(w, h, raw)?;
            return Ok(GridSizeSpec::Dots { width: w, height: h });
        }

        if let Some(stripped) = s.strip_suffix("boxes").or_else(|| s.strip_suffix("box")) {
            let part = stripped.trim();
            if part.is_empty() || part == "1" {
                return Ok(GridSizeSpec::Boxes(1));
            }
            if let Some((cols, rows)) = parse_pair_x(part) {
                validate_positive(cols, rows, raw)?;
                return Ok(GridSizeSpec::BoxGrid { cols, rows });
            }
            let n: u32 = part.parse().map_err(|_| {
                EngineError::InvalidGridSize(format!(
                    "expected '<N> box(es)' or '<C>x<R> boxes', got '{}'",
                    raw.trim()
                ))
            })?;
            if n == 0 {
                return Err(EngineError::InvalidGridSize("box count must be >= 1".into()));
            }
            return Ok(GridSizeSpec::Boxes(n));
        }

        Err(EngineError::InvalidGridSize(format!(
            "unsupported unit in '{}'; use dots, box, or [N] boxes",
            raw.trim()
        )))
    }

    pub fn resolve(&self, direction: Option<Direction>) -> Result<ResolvedSize> {
        match *self {
            GridSizeSpec::Boxes(n) => {
                if n == 1 {
                    return Ok(ResolvedSize {
                        width_px: BOX_PX,
                        height_px: BOX_PX,
                        width_dots: BOX_DOTS,
                        height_dots: BOX_DOTS,
                        direction,
                    });
                }

                let sq = (n as f64).sqrt().round() as u32;
                if sq * sq == n {
                    let span_px = sq as f32 * BOX_PX + (sq - 1) as f32 * BOX_GAP_PX;
                    let span_dots = sq * BOX_DOTS + (sq - 1);
                    return Ok(ResolvedSize {
                        width_px: span_px,
                        height_px: span_px,
                        width_dots: span_dots,
                        height_dots: span_dots,
                        direction,
                    });
                }

                let dir = direction.ok_or_else(|| EngineError::MissingDirection {
                    size: format!("{} boxes", n),
                })?;
                let long_px = n as f32 * BOX_PX + (n - 1) as f32 * BOX_GAP_PX;
                let long_dots = n * BOX_DOTS + (n - 1);
                match dir {
                    Direction::Row => Ok(ResolvedSize {
                        width_px: long_px,
                        height_px: BOX_PX,
                        width_dots: long_dots,
                        height_dots: BOX_DOTS,
                        direction: Some(Direction::Row),
                    }),
                    Direction::Column => Ok(ResolvedSize {
                        width_px: BOX_PX,
                        height_px: long_px,
                        width_dots: BOX_DOTS,
                        height_dots: long_dots,
                        direction: Some(Direction::Column),
                    }),
                }
            }
            GridSizeSpec::BoxGrid { cols, rows } => {
                let width_px = cols as f32 * BOX_PX + (cols - 1) as f32 * BOX_GAP_PX;
                let height_px = rows as f32 * BOX_PX + (rows - 1) as f32 * BOX_GAP_PX;
                let width_dots = cols * BOX_DOTS + (cols - 1);
                let height_dots = rows * BOX_DOTS + (rows - 1);
                if cols != rows && direction.is_none() {
                    return Err(EngineError::MissingDirection {
                        size: format!("{}x{} boxes", cols, rows),
                    });
                }
                Ok(ResolvedSize {
                    width_px,
                    height_px,
                    width_dots,
                    height_dots,
                    direction,
                })
            }
            GridSizeSpec::Dots { width, height } => {
                if width != height && direction.is_none() {
                    return Err(EngineError::MissingDirection {
                        size: format!("{}x{} dots", width, height),
                    });
                }
                Ok(ResolvedSize {
                    width_px: width as f32 * DOT_PX,
                    height_px: height as f32 * DOT_PX,
                    width_dots: width,
                    height_dots: height,
                    direction,
                })
            }
        }
    }
}

fn parse_pair_x(s: &str) -> Option<(u32, u32)> {
    let mut parts = s.split('x');
    let a = parts.next()?.trim().parse::<u32>().ok()?;
    let b = parts.next()?.trim().parse::<u32>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((a, b))
}

fn validate_positive(w: u32, h: u32, raw: &str) -> Result<()> {
    if w == 0 || h == 0 {
        return Err(EngineError::InvalidGridSize(format!(
            "dimensions must be >= 1 in '{}'",
            raw.trim()
        )));
    }
    Ok(())
}
