use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::ir::{RenderNode, RenderNodeKind, ResolvedWidget};
use crate::kdl::KdlNode;
use crate::style::{FlexDirection, ResolvedStyle};
use crate::theme::{ThemePackage, WidgetPackage};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DataContext {
    pub values: HashMap<String, String>,
}

impl DataContext {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.values.insert(key.into(), value.into());
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(String::as_str)
    }

    pub fn interpolate(&self, template: &str) -> String {
        let mut out = String::with_capacity(template.len());
        let mut rest = template;
        while let Some(start) = rest.find('{') {
            out.push_str(&rest[..start]);
            let after_start = &rest[start + 1..];
            if let Some(end) = after_start.find('}') {
                let key = after_start[..end].trim();
                if let Some(val) = self.get(key) {
                    out.push_str(val);
                } else {
                    out.push('{');
                    out.push_str(key);
                    out.push('}');
                }
                rest = &after_start[end + 1..];
            } else {
                out.push('{');
                out.push_str(after_start);
                rest = "";
            }
        }
        out.push_str(rest);
        out
    }

    pub fn eval_condition(&self, expr: &str) -> bool {
        let expr = expr.trim();
        if expr.is_empty() {
            return false;
        }

        if let Some((lhs, rhs)) = split_logical(expr, "||") {
            return self.eval_condition(lhs) || self.eval_condition(rhs);
        }
        if let Some((lhs, rhs)) = split_logical(expr, "&&") {
            return self.eval_condition(lhs) && self.eval_condition(rhs);
        }
        if let Some(inner) = expr.strip_prefix('!') {
            return !self.eval_condition(inner);
        }

        for op in ["==", "!=", ">=", "<=", ">", "<"] {
            if let Some((lhs, rhs)) = expr.split_once(op) {
                let l_val = self.resolve_atom(lhs.trim());
                let r_val = self.resolve_atom(rhs.trim());
                return compare(&l_val, &r_val, op);
            }
        }

        let val = self.resolve_atom(expr);
        is_truthy(&val)
    }

    fn resolve_atom(&self, raw: &str) -> String {
        let trimmed = raw.trim();
        if (trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() >= 2)
            || (trimmed.starts_with('\'') && trimmed.ends_with('\'') && trimmed.len() >= 2)
        {
            return trimmed[1..trimmed.len() - 1].to_string();
        }
        if let Some(v) = self.get(trimmed) {
            return v.to_string();
        }
        trimmed.to_string()
    }
}

fn split_logical<'a>(expr: &'a str, op: &str) -> Option<(&'a str, &'a str)> {
    let mut in_quotes = false;
    let bytes = expr.as_bytes();
    let op_bytes = op.as_bytes();
    let mut i = 0;
    while i + op_bytes.len() <= bytes.len() {
        if bytes[i] == b'"' || bytes[i] == b'\'' {
            in_quotes = !in_quotes;
        } else if !in_quotes && &bytes[i..i + op_bytes.len()] == op_bytes {
            return Some((&expr[..i], &expr[i + op_bytes.len()..]));
        }
        i += 1;
    }
    None
}

fn compare(l: &str, r: &str, op: &str) -> bool {
    if let (Ok(ln), Ok(rn)) = (l.parse::<f64>(), r.parse::<f64>()) {
        return match op {
            "==" => (ln - rn).abs() < f64::EPSILON,
            "!=" => (ln - rn).abs() >= f64::EPSILON,
            ">" => ln > rn,
            "<" => ln < rn,
            ">=" => ln >= rn,
            "<=" => ln <= rn,
            _ => false,
        };
    }

    match op {
        "==" => l.eq_ignore_ascii_case(r),
        "!=" => !l.eq_ignore_ascii_case(r),
        ">" => l > r,
        "<" => l < r,
        ">=" => l >= r,
        "<=" => l <= r,
        _ => false,
    }
}

fn is_truthy(val: &str) -> bool {
    let v = val.trim().to_ascii_lowercase();
    if v.is_empty() || v == "false" || v == "0" || v == "null" || v == "none" {
        return false;
    }
    true
}

pub fn resolve_widget(
    theme: &ThemePackage,
    widget: &WidgetPackage,
    data: &DataContext,
) -> Result<ResolvedWidget> {
    let scope = ScopedData {
        data,
        theme_vars: &theme.manifest.vars,
        widget_vars: &widget.config.vars,
        font_families: &theme.manifest.font_families,
    };

    let root = resolve_node(&widget.layout, widget, &scope, true)?;
    Ok(ResolvedWidget {
        id: widget.config.id.clone(),
        name: widget.config.name.clone(),
        size: widget.config.size,
        variant: theme.manifest.variant,
        root,
    })
}

struct ScopedData<'a> {
    data: &'a DataContext,
    theme_vars: &'a HashMap<String, String>,
    widget_vars: &'a HashMap<String, String>,
    font_families: &'a HashMap<String, String>,
}

impl<'a> ScopedData<'a> {
    fn resolve_font_family(&self, raw: &str) -> String {
        let key = raw.trim().replace('\\', "/").to_ascii_lowercase();
        if let Some(fam) = self.font_families.get(&key) {
            return fam.clone();
        }
        if let Some(fname) = std::path::Path::new(raw.trim())
            .file_name()
            .and_then(|n| n.to_str())
        {
            let fkey = fname.to_ascii_lowercase();
            if let Some(fam) = self.font_families.get(&fkey) {
                return fam.clone();
            }
        }
        raw.trim().to_string()
    }
    fn get(&self, key: &str) -> Option<&str> {
        if let Some(k) = key.strip_prefix("var.") {
            if let Some(v) = self.widget_vars.get(k) {
                return Some(v.as_str());
            }
        }
        if let Some(k) = key.strip_prefix("theme.") {
            if let Some(v) = self.theme_vars.get(k) {
                return Some(v.as_str());
            }
        }
        if let Some(v) = self.data.get(key) {
            return Some(v);
        }
        if let Some(v) = self.widget_vars.get(key) {
            return Some(v.as_str());
        }
        if let Some(v) = self.theme_vars.get(key) {
            return Some(v.as_str());
        }
        None
    }

    fn interpolate(&self, template: &str) -> String {
        if !template.contains('{') {
            return template.to_string();
        }
        let mut out = String::with_capacity(template.len());
        let mut rest = template;
        while let Some(start) = rest.find('{') {
            out.push_str(&rest[..start]);
            let after_start = &rest[start + 1..];
            if let Some(end) = after_start.find('}') {
                let key = after_start[..end].trim();
                if let Some(val) = self.get(key) {
                    out.push_str(val);
                } else {
                    out.push('{');
                    out.push_str(key);
                    out.push('}');
                }
                rest = &after_start[end + 1..];
            } else {
                out.push('{');
                out.push_str(after_start);
                rest = "";
            }
        }
        out.push_str(rest);
        out
    }

    fn eval_condition(&self, expr: &str) -> bool {
        let expr = expr.trim();
        if expr.is_empty() {
            return false;
        }
        if let Some((lhs, rhs)) = split_logical(expr, "||") {
            return self.eval_condition(lhs) || self.eval_condition(rhs);
        }
        if let Some((lhs, rhs)) = split_logical(expr, "&&") {
            return self.eval_condition(lhs) && self.eval_condition(rhs);
        }
        if let Some(inner) = expr.strip_prefix('!') {
            return !self.eval_condition(inner);
        }
        for op in ["==", "!=", ">=", "<=", ">", "<"] {
            if let Some((lhs, rhs)) = expr.split_once(op) {
                let l_val = self.resolve_atom(lhs.trim());
                let r_val = self.resolve_atom(rhs.trim());
                return compare(&l_val, &r_val, op);
            }
        }
        is_truthy(self.resolve_atom(expr))
    }

    fn resolve_atom<'b>(&'b self, raw: &'b str) -> &'b str {
        let trimmed = raw.trim();
        if (trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() >= 2)
            || (trimmed.starts_with('\'') && trimmed.ends_with('\'') && trimmed.len() >= 2)
        {
            return &trimmed[1..trimmed.len() - 1];
        }
        self.get(trimmed).unwrap_or(trimmed)
    }
}

fn resolve_node(
    node: &KdlNode,
    widget: &WidgetPackage,
    data: &ScopedData<'_>,
    is_root: bool,
) -> Result<RenderNode> {
    let mut style = ResolvedStyle::default();

    match node.name.as_str() {
        "row" => style.flex_direction = Some(FlexDirection::Row),
        "column" | "col" => style.flex_direction = Some(FlexDirection::Column),
        _ => {}
    }

    for (k, v) in &node.props {
        let interpolated = data.interpolate(v);
        style.apply_property(k, &interpolated, is_root)?;
    }
    if let Some(raw_font) = style.font_family.take() {
        style.font_family = Some(data.resolve_font_family(&raw_font));
    }

    if is_root {
        style.width = Some(widget.config.size.width_px);
        style.height = Some(widget.config.size.height_px);
    }

    let mut children = Vec::new();
    resolve_children(&node.children, widget, data, is_root, &mut style, &mut children)?;

    let kind = match node.name.as_str() {
        "text" => {
            let raw = node.args.first().map(String::as_str).unwrap_or("");
            RenderNodeKind::Text(data.interpolate(raw))
        }
        "image" | "img" => {
            let raw = node.args.first().map(String::as_str).unwrap_or("");
            let path = widget.config.dir.join(data.interpolate(raw));
            RenderNodeKind::Image(path)
        }
        "svg" | "icon" => {
            let raw = node.args.first().map(String::as_str).unwrap_or("");
            let path = widget.config.dir.join(data.interpolate(raw));
            RenderNodeKind::Svg(path)
        }
        _ => RenderNodeKind::Container,
    };

    Ok(RenderNode {
        kind,
        style,
        children,
    })
}

fn resolve_children(
    nodes: &[KdlNode],
    widget: &WidgetPackage,
    data: &ScopedData<'_>,
    is_root: bool,
    style: &mut ResolvedStyle,
    out: &mut Vec<RenderNode>,
) -> Result<()> {
    let mut i = 0;
    while i < nodes.len() {
        let child = &nodes[i];
        match child.name.as_str() {
            "when" => {
                if let Some(expr) = child.args.first() {
                    if data.eval_condition(expr) {
                        for (k, v) in &child.props {
                            let interpolated = data.interpolate(v);
                            style.apply_property(k, &interpolated, is_root)?;
                        }
                        if let Some(raw_font) = style.font_family.take() {
                            style.font_family = Some(data.resolve_font_family(&raw_font));
                        }
                    }
                }
            }
            "if" => {
                let cond_met = child
                    .args
                    .first()
                    .map(|e| data.eval_condition(e))
                    .unwrap_or(false);
                if cond_met {
                    resolve_children(&child.children, widget, data, false, style, out)?;
                    if let Some(next) = nodes.get(i + 1) {
                        if next.name == "else" {
                            i += 1;
                        }
                    }
                } else if let Some(next) = nodes.get(i + 1) {
                    if next.name == "else" {
                        resolve_children(&next.children, widget, data, false, style, out)?;
                        i += 1;
                    }
                }
            }
            "else" => {}
            _ => {
                out.push(resolve_node(child, widget, data, false)?);
            }
        }
        i += 1;
    }
    Ok(())
}
