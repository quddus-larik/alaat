use serde::{Deserialize, Serialize};

use crate::error::{EngineError, Result};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub fn to_rgba_u32(self) -> u32 {
        ((self.r as u32) << 24) | ((self.g as u32) << 16) | ((self.b as u32) << 8) | (self.a as u32)
    }

    pub fn parse(raw: &str) -> Result<Self> {
        let s = raw.trim().to_ascii_lowercase();
        match s.as_str() {
            "transparent" => return Ok(Self::rgba(0, 0, 0, 0)),
            "black" => return Ok(Self::rgba(0, 0, 0, 255)),
            "white" => return Ok(Self::rgba(255, 255, 255, 255)),
            "red" => return Ok(Self::rgba(220, 38, 38, 255)),
            "green" => return Ok(Self::rgba(22, 163, 74, 255)),
            "blue" => return Ok(Self::rgba(37, 99, 235, 255)),
            "gray" | "grey" => return Ok(Self::rgba(115, 115, 115, 255)),
            _ => {}
        }

        if let Some(hex) = s.strip_prefix('#') {
            return match hex.len() {
                3 => {
                    let r = u8::from_str_radix(&hex[0..1], 16).ok().map(|v| v * 17);
                    let g = u8::from_str_radix(&hex[1..2], 16).ok().map(|v| v * 17);
                    let b = u8::from_str_radix(&hex[2..3], 16).ok().map(|v| v * 17);
                    match (r, g, b) {
                        (Some(r), Some(g), Some(b)) => Ok(Self::rgba(r, g, b, 255)),
                        _ => Err(invalid_color(raw)),
                    }
                }
                6 => {
                    let r = u8::from_str_radix(&hex[0..2], 16).ok();
                    let g = u8::from_str_radix(&hex[2..4], 16).ok();
                    let b = u8::from_str_radix(&hex[4..6], 16).ok();
                    match (r, g, b) {
                        (Some(r), Some(g), Some(b)) => Ok(Self::rgba(r, g, b, 255)),
                        _ => Err(invalid_color(raw)),
                    }
                }
                8 => {
                    let r = u8::from_str_radix(&hex[0..2], 16).ok();
                    let g = u8::from_str_radix(&hex[2..4], 16).ok();
                    let b = u8::from_str_radix(&hex[4..6], 16).ok();
                    let a = u8::from_str_radix(&hex[6..8], 16).ok();
                    match (r, g, b, a) {
                        (Some(r), Some(g), Some(b), Some(a)) => Ok(Self::rgba(r, g, b, a)),
                        _ => Err(invalid_color(raw)),
                    }
                }
                _ => Err(invalid_color(raw)),
            };
        }

        if let Some(inner) = s.strip_prefix("rgba(").and_then(|v| v.strip_suffix(')')) {
            let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
            if parts.len() == 4 {
                let r = parts[0].parse::<u8>().map_err(|_| invalid_color(raw))?;
                let g = parts[1].parse::<u8>().map_err(|_| invalid_color(raw))?;
                let b = parts[2].parse::<u8>().map_err(|_| invalid_color(raw))?;
                let af = parts[3].parse::<f32>().map_err(|_| invalid_color(raw))?;
                let a = (af.clamp(0.0, 1.0) * 255.0).round() as u8;
                return Ok(Self::rgba(r, g, b, a));
            }
        }

        if let Some(inner) = s.strip_prefix("rgb(").and_then(|v| v.strip_suffix(')')) {
            let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
            if parts.len() == 3 {
                let r = parts[0].parse::<u8>().map_err(|_| invalid_color(raw))?;
                let g = parts[1].parse::<u8>().map_err(|_| invalid_color(raw))?;
                let b = parts[2].parse::<u8>().map_err(|_| invalid_color(raw))?;
                return Ok(Self::rgba(r, g, b, 255));
            }
        }

        Err(invalid_color(raw))
    }
}

fn invalid_color(raw: &str) -> EngineError {
    EngineError::InvalidStyle {
        property: "color".into(),
        value: raw.to_string(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Edges {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

impl Default for Edges {
    fn default() -> Self {
        Self::zero()
    }
}

impl Edges {
    pub const fn zero() -> Self {
        Self {
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        }
    }

    pub fn parse(raw: &str, property: &str) -> Result<Self> {
        let vals: Vec<f32> = raw
            .split_whitespace()
            .map(|p| parse_px(p, property))
            .collect::<Result<_>>()?;
        match vals.as_slice() {
            [all] => Ok(Self {
                top: *all,
                right: *all,
                bottom: *all,
                left: *all,
            }),
            [v, h] => Ok(Self {
                top: *v,
                right: *h,
                bottom: *v,
                left: *h,
            }),
            [t, h, b] => Ok(Self {
                top: *t,
                right: *h,
                bottom: *b,
                left: *h,
            }),
            [t, r, b, l] => Ok(Self {
                top: *t,
                right: *r,
                bottom: *b,
                left: *l,
            }),
            _ => Err(EngineError::InvalidStyle {
                property: property.into(),
                value: raw.into(),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum FlexDirection {
    #[default]
    Row,
    Column,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum JustifyContent {
    #[default]
    FlexStart,
    Center,
    FlexEnd,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum AlignItems {
    #[default]
    Stretch,
    FlexStart,
    Center,
    FlexEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Overflow {
    #[default]
    Visible,
    Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ResolvedStyle {
    pub flex_direction: Option<FlexDirection>,
    pub justify_content: Option<JustifyContent>,
    pub align_items: Option<AlignItems>,
    pub flex_grow: Option<f32>,
    pub flex_shrink: Option<f32>,
    pub gap: Option<f32>,
    pub padding: Option<Edges>,
    pub margin: Option<Edges>,
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub min_width: Option<f32>,
    pub min_height: Option<f32>,
    pub max_width: Option<f32>,
    pub max_height: Option<f32>,
    pub background: Option<Color>,
    pub color: Option<Color>,
    pub border_width: Option<f32>,
    pub border_color: Option<Color>,
    pub border_radius: Option<f32>,
    pub opacity: Option<f32>,
    pub overflow: Option<Overflow>,
    pub font_family: Option<String>,
    pub font_size: Option<f32>,
    pub font_weight: Option<u16>,
    pub line_height: Option<f32>,
    pub text_align: Option<TextAlign>,
}

impl ResolvedStyle {
    pub fn apply_property(&mut self, key: &str, value: &str, is_root: bool) -> Result<()> {
        let k = key.trim().to_ascii_lowercase();
        let v = value.trim();

        if is_root
            && matches!(
                k.as_str(),
                "margin" | "margin-top" | "margin-right" | "margin-bottom" | "margin-left"
            )
        {
            return Err(EngineError::RootMarginForbidden(k));
        }

        match k.as_str() {
            "display" => {
                if v != "flex" {
                    return Err(EngineError::InvalidStyle {
                        property: k,
                        value: v.into(),
                    });
                }
            }
            "flex-direction" | "direction" => {
                self.flex_direction = Some(match v.to_ascii_lowercase().as_str() {
                    "row" => FlexDirection::Row,
                    "column" | "col" => FlexDirection::Column,
                    _ => {
                        return Err(EngineError::InvalidStyle {
                            property: k,
                            value: v.into(),
                        });
                    }
                });
            }
            "justify-content" | "justify" => {
                self.justify_content = Some(match v.to_ascii_lowercase().as_str() {
                    "start" | "flex-start" => JustifyContent::FlexStart,
                    "center" => JustifyContent::Center,
                    "end" | "flex-end" => JustifyContent::FlexEnd,
                    "space-between" | "between" => JustifyContent::SpaceBetween,
                    "space-around" | "around" => JustifyContent::SpaceAround,
                    "space-evenly" | "evenly" => JustifyContent::SpaceEvenly,
                    _ => {
                        return Err(EngineError::InvalidStyle {
                            property: k,
                            value: v.into(),
                        });
                    }
                });
            }
            "align-items" | "align" => {
                self.align_items = Some(match v.to_ascii_lowercase().as_str() {
                    "stretch" => AlignItems::Stretch,
                    "start" | "flex-start" => AlignItems::FlexStart,
                    "center" => AlignItems::Center,
                    "end" | "flex-end" => AlignItems::FlexEnd,
                    _ => {
                        return Err(EngineError::InvalidStyle {
                            property: k,
                            value: v.into(),
                        });
                    }
                });
            }
            "flex-grow" => self.flex_grow = Some(parse_f32(v, &k)?),
            "flex-shrink" => self.flex_shrink = Some(parse_f32(v, &k)?),
            "gap" => self.gap = Some(parse_px(v, &k)?),
            "padding" => self.padding = Some(Edges::parse(v, &k)?),
            "padding-top" => {
                self.padding.get_or_insert_with(Edges::zero).top = parse_px(v, &k)?;
            }
            "padding-right" => {
                self.padding.get_or_insert_with(Edges::zero).right = parse_px(v, &k)?;
            }
            "padding-bottom" => {
                self.padding.get_or_insert_with(Edges::zero).bottom = parse_px(v, &k)?;
            }
            "padding-left" => {
                self.padding.get_or_insert_with(Edges::zero).left = parse_px(v, &k)?;
            }
            "margin" => self.margin = Some(Edges::parse(v, &k)?),
            "margin-top" => {
                self.margin.get_or_insert_with(Edges::zero).top = parse_px(v, &k)?;
            }
            "margin-right" => {
                self.margin.get_or_insert_with(Edges::zero).right = parse_px(v, &k)?;
            }
            "margin-bottom" => {
                self.margin.get_or_insert_with(Edges::zero).bottom = parse_px(v, &k)?;
            }
            "margin-left" => {
                self.margin.get_or_insert_with(Edges::zero).left = parse_px(v, &k)?;
            }
            "width" => {
                if !is_root {
                    self.width = Some(parse_px(v, &k)?);
                }
            }
            "height" => {
                if !is_root {
                    self.height = Some(parse_px(v, &k)?);
                }
            }
            "min-width" => self.min_width = Some(parse_px(v, &k)?),
            "min-height" => self.min_height = Some(parse_px(v, &k)?),
            "max-width" => self.max_width = Some(parse_px(v, &k)?),
            "max-height" => self.max_height = Some(parse_px(v, &k)?),
            "background" | "background-color" | "bg" => {
                self.background = Some(Color::parse(v)?);
            }
            "color" => self.color = Some(Color::parse(v)?),
            "border" => {
                let parts: Vec<&str> = v.split_whitespace().collect();
                for part in parts {
                    if part.eq_ignore_ascii_case("solid") || part.eq_ignore_ascii_case("none") {
                        if part.eq_ignore_ascii_case("none") {
                            self.border_width = Some(0.0);
                        }
                        continue;
                    }
                    if part.ends_with("px") || part.chars().next().is_some_and(|c| c.is_ascii_digit())
                    {
                        self.border_width = Some(parse_px(part, &k)?);
                    } else {
                        self.border_color = Some(Color::parse(part)?);
                    }
                }
            }
            "border-width" => self.border_width = Some(parse_px(v, &k)?),
            "border-color" => self.border_color = Some(Color::parse(v)?),
            "border-radius" | "radius" => self.border_radius = Some(parse_px(v, &k)?),
            "opacity" => self.opacity = Some(parse_f32(v, &k)?.clamp(0.0, 1.0)),
            "overflow" => {
                self.overflow = Some(match v.to_ascii_lowercase().as_str() {
                    "hidden" => Overflow::Hidden,
                    "visible" => Overflow::Visible,
                    _ => {
                        return Err(EngineError::InvalidStyle {
                            property: k,
                            value: v.into(),
                        });
                    }
                });
            }
            "font-family" => self.font_family = Some(v.to_string()),
            "font-size" => self.font_size = Some(parse_px(v, &k)?),
            "font-weight" => {
                self.font_weight = Some(match v.to_ascii_lowercase().as_str() {
                    "thin" => 100,
                    "light" => 300,
                    "normal" | "regular" => 400,
                    "medium" => 500,
                    "semibold" | "semi-bold" => 600,
                    "bold" => 700,
                    "extrabold" | "extra-bold" => 800,
                    "black" => 900,
                    other => other.parse::<u16>().map_err(|_| EngineError::InvalidStyle {
                        property: k,
                        value: v.into(),
                    })?,
                });
            }
            "line-height" => self.line_height = Some(parse_f32(v, &k)?),
            "text-align" => {
                self.text_align = Some(match v.to_ascii_lowercase().as_str() {
                    "left" => TextAlign::Left,
                    "center" => TextAlign::Center,
                    "right" => TextAlign::Right,
                    _ => {
                        return Err(EngineError::InvalidStyle {
                            property: k,
                            value: v.into(),
                        });
                    }
                });
            }
            _ => {}
        }
        Ok(())
    }
}

fn parse_px(raw: &str, property: &str) -> Result<f32> {
    let trimmed = raw.trim().to_ascii_lowercase();
    let num = trimmed.strip_suffix("px").unwrap_or(&trimmed);
    num.trim().parse::<f32>().map_err(|_| EngineError::InvalidStyle {
        property: property.into(),
        value: raw.into(),
    })
}

fn parse_f32(raw: &str, property: &str) -> Result<f32> {
    raw.trim().parse::<f32>().map_err(|_| EngineError::InvalidStyle {
        property: property.into(),
        value: raw.into(),
    })
}
