#[cfg(feature = "gpui")]
use gpui::{
    AnyElement, Div, FontWeight, IntoElement, ParentElement, Styled, div, img, px, rgba, svg,
};

#[cfg(feature = "gpui")]
use crate::ir::{RenderNode, RenderNodeKind, ResolvedWidget};
#[cfg(feature = "gpui")]
use crate::style::{
    AlignItems, Color, FlexDirection, JustifyContent, Overflow, ResolvedStyle, TextAlign,
};

#[cfg(feature = "gpui")]
pub fn render_widget(widget: &ResolvedWidget) -> AnyElement {
    render_node(&widget.root)
}

#[cfg(feature = "gpui")]
pub fn render_node(node: &RenderNode) -> AnyElement {
    match &node.kind {
        RenderNodeKind::Container => {
            let mut el = apply_style(div(), &node.style);
            for child in &node.children {
                el = el.child(render_node(child));
            }
            el.into_any_element()
        }
        RenderNodeKind::Text(text) => apply_style(div(), &node.style)
            .child(text.clone())
            .into_any_element(),
        RenderNodeKind::Image(path) => {
            let mut el = apply_style(div(), &node.style);
            el = el.child(img(path.clone()));
            el.into_any_element()
        }
        RenderNodeKind::Svg(path) => {
            let mut el = apply_style(div(), &node.style);
            el = el.child(svg().path(path.to_string_lossy().into_owned()));
            el.into_any_element()
        }
    }
}

#[cfg(feature = "gpui")]
fn apply_style(mut el: Div, s: &ResolvedStyle) -> Div {
    el = el.flex();

    if let Some(dir) = s.flex_direction {
        el = match dir {
            FlexDirection::Row => el.flex_row(),
            FlexDirection::Column => el.flex_col(),
        };
    }

    if let Some(justify) = s.justify_content {
        el = match justify {
            JustifyContent::FlexStart => el.justify_start(),
            JustifyContent::Center => el.justify_center(),
            JustifyContent::FlexEnd => el.justify_end(),
            JustifyContent::SpaceBetween => el.justify_between(),
            JustifyContent::SpaceAround => el.justify_around(),
            JustifyContent::SpaceEvenly => el.justify_evenly(),
        };
    }

    if let Some(align) = s.align_items {
        el = match align {
            AlignItems::Stretch => el.items_stretch(),
            AlignItems::FlexStart => el.items_start(),
            AlignItems::Center => el.items_center(),
            AlignItems::FlexEnd => el.items_end(),
        };
    }

    if let Some(grow) = s.flex_grow {
        if grow > 0.0 {
            el = el.flex_grow(grow);
        }
    }
    if let Some(shrink) = s.flex_shrink {
        if shrink <= 0.0 {
            el = el.flex_shrink_0();
        }
    }

    if let Some(gap) = s.gap {
        el = el.gap(px(gap));
    }

    if let Some(pad) = s.padding {
        el = el
            .pt(px(pad.top))
            .pr(px(pad.right))
            .pb(px(pad.bottom))
            .pl(px(pad.left));
    }

    if let Some(margin) = s.margin {
        el = el
            .mt(px(margin.top))
            .mr(px(margin.right))
            .mb(px(margin.bottom))
            .ml(px(margin.left));
    }

    if let Some(w) = s.width {
        el = el.w(px(w));
    }
    if let Some(h) = s.height {
        el = el.h(px(h));
    }
    if let Some(mw) = s.min_width {
        el = el.min_w(px(mw));
    }
    if let Some(mh) = s.min_height {
        el = el.min_h(px(mh));
    }
    if let Some(xw) = s.max_width {
        el = el.max_w(px(xw));
    }
    if let Some(xh) = s.max_height {
        el = el.max_h(px(xh));
    }

    if let Some(bg) = s.background {
        el = el.bg(to_gpui_color(bg));
    }
    if let Some(color) = s.color {
        el = el.text_color(to_gpui_color(color));
    }

    if let Some(bw) = s.border_width {
        if bw > 0.0 {
            el = el.border(px(bw));
        }
    }
    if let Some(bc) = s.border_color {
        el = el.border_color(to_gpui_color(bc));
    }
    if let Some(radius) = s.border_radius {
        el = el.rounded(px(radius));
    }

    if let Some(opacity) = s.opacity {
        el = el.opacity(opacity);
    }

    if let Some(Overflow::Hidden) = s.overflow {
        el = el.overflow_hidden();
    }

    if let Some(family) = &s.font_family {
        el = el.font_family(family.clone());
    }
    if let Some(size) = s.font_size {
        el = el.text_size(px(size));
    }
    if let Some(weight) = s.font_weight {
        el = el.font_weight(to_gpui_weight(weight));
    }
    if let Some(lh) = s.line_height {
        el = el.line_height(px(lh));
    }
    if let Some(align) = s.text_align {
        el = match align {
            TextAlign::Left => el.text_left(),
            TextAlign::Center => el.text_center(),
            TextAlign::Right => el.text_right(),
        };
    }

    el
}

#[cfg(feature = "gpui")]
fn to_gpui_color(c: Color) -> gpui::Rgba {
    rgba(c.to_rgba_u32())
}

#[cfg(feature = "gpui")]
fn to_gpui_weight(w: u16) -> FontWeight {
    match w {
        0..=150 => FontWeight::THIN,
        151..=250 => FontWeight::EXTRA_LIGHT,
        251..=350 => FontWeight::LIGHT,
        351..=450 => FontWeight::NORMAL,
        451..=550 => FontWeight::MEDIUM,
        551..=650 => FontWeight::SEMIBOLD,
        651..=750 => FontWeight::BOLD,
        751..=850 => FontWeight::EXTRA_BOLD,
        _ => FontWeight::BLACK,
    }
}
