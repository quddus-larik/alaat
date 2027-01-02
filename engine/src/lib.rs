pub mod data;
pub mod error;
pub mod eval;
pub mod font;
pub mod gpui_renderer;
pub mod grid;
pub mod ini;
pub mod ir;
pub mod kdl;
pub mod style;
pub mod theme;

pub use data::{DataRuntime, FetchClient};
pub use error::{EngineError, Result};
pub use eval::{DataContext, resolve_widget};
pub use font::{extract_font_family_name, read_font_family_from_file};
pub use grid::{BOX_DOTS, BOX_GAP_PX, BOX_PX, DOT_PX, Direction, GridSizeSpec, ResolvedSize};
pub use ini::IniDocument;
pub use ir::{
    FetchSourceConfig, Permissions, RenderNode, RenderNodeKind, ResolvedWidget, ThemeManifest,
    ThemeVariant, WidgetConfig, WinApiSourceConfig,
};
pub use style::{
    AlignItems, Color, Edges, FlexDirection, JustifyContent, Overflow, ResolvedStyle, TextAlign,
};
pub use theme::{ThemePackage, WidgetPackage, load_theme, theme_last_modified};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_rejects_raw_pixels() {
        assert!(GridSizeSpec::parse("160px").is_err());
        assert!(GridSizeSpec::parse("340x160 px").is_err());
    }

    #[test]
    fn grid_resolves_boxes_and_requires_direction() {
        let one = GridSizeSpec::parse("1 box").unwrap().resolve(None).unwrap();
        assert_eq!(one.width_px, 160.0);
        assert_eq!(one.height_px, 160.0);

        let two = GridSizeSpec::parse("2 boxes").unwrap();
        assert!(two.resolve(None).is_err());
        let two_row = two.resolve(Some(Direction::Row)).unwrap();
        assert_eq!(two_row.width_px, 340.0);
        assert_eq!(two_row.height_px, 160.0);

        let two_col = two.resolve(Some(Direction::Column)).unwrap();
        assert_eq!(two_col.width_px, 160.0);
        assert_eq!(two_col.height_px, 340.0);

        let four = GridSizeSpec::parse("4 boxes").unwrap().resolve(None).unwrap();
        assert_eq!(four.width_px, 340.0);
        assert_eq!(four.height_px, 340.0);
    }

    #[test]
    fn root_margin_is_forbidden() {
        let mut style = ResolvedStyle::default();
        assert!(style.apply_property("margin", "10px", true).is_err());
        assert!(style.apply_property("margin-top", "4px", true).is_err());
        assert!(style.apply_property("margin", "10px", false).is_ok());
    }

    #[test]
    fn conditional_expression_and_interpolation() {
        let mut ctx = DataContext::new();
        ctx.set("battery.percent", "18");
        ctx.set("battery.charging", "true");
        assert!(ctx.eval_condition("battery.percent <= 20"));
        assert!(ctx.eval_condition("battery.charging == true"));
        assert!(!ctx.eval_condition("battery.percent > 50"));
        assert_eq!(ctx.interpolate("{battery.percent}%"), "18%");
    }

    #[test]
    fn ini_preserves_hex_colors() {
        let doc = IniDocument::parse(
            "[vars]\naccent = #0a0a0a ; comment\nprimary = #ff5500 # inline comment\n",
        )
        .unwrap();
        assert_eq!(doc.get("vars", "accent"), Some("#0a0a0a"));
        assert_eq!(doc.get("vars", "primary"), Some("#ff5500"));
    }

    #[test]
    fn parses_all_hex_color_formats() {
        assert_eq!(Color::parse("#fff").unwrap(), Color::rgba(255, 255, 255, 255));
        assert_eq!(Color::parse("#fff8").unwrap(), Color::rgba(255, 255, 255, 136));
        assert_eq!(Color::parse("#3B82F6").unwrap(), Color::rgba(59, 130, 246, 255));
        assert_eq!(Color::parse("#3B82F680").unwrap(), Color::rgba(59, 130, 246, 128));
        assert_eq!(Color::parse("3B82F6").unwrap(), Color::rgba(59, 130, 246, 255));
        assert_eq!(Color::parse("0x3B82F6").unwrap(), Color::rgba(59, 130, 246, 255));
    }

    #[test]
    fn kdl_parses_widget_tree() {
        let src = r##"
        widget background="#ffffff" border-radius="8px" padding="16px" {
            row gap="8px" {
                text "{battery.percent}%" font-size="32px" color="#0a0a0a" {
                    when "battery.percent <= 20" color="#dc2626"
                }
            }
        }
        "##;
        let nodes = kdl::parse_kdl(src).unwrap();
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].name, "widget");
        assert_eq!(nodes[0].children.len(), 1);
    }
}
