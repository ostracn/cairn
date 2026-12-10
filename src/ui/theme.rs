use crate::shell::appearance::{self, Appearance};
use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;

const FONT: &str = "Segoe UI Variable Text";

fn rgb_alpha((r, g, b): (u8, u8, u8), alpha: f32) -> Hsla {
    let mut color = Hsla::from(rgba(u32::from(r) << 24 | u32::from(g) << 16 | u32::from(b) << 8 | 0xFF));
    color.a = alpha;
    color
}

/// Follows the Windows light or dark setting and accent colour. The window, title bar, sidebar and
/// tab strip are left see-through so the Mica backdrop shows; only the file list gets a layer.
pub fn apply(cx: &mut App) {
    let Appearance { dark, accent } = appearance::read();
    Theme::change(if dark { ThemeMode::Dark } else { ThemeMode::Light }, None, cx);
    let font_installed = cx.text_system().all_font_names().iter().any(|name| name == FONT);
    Theme::update(cx, |theme| {
        let clear = rgb_alpha((0, 0, 0), 0.);
        let (layer, hover) = if dark { (rgb_alpha((0x20, 0x20, 0x20), 0.6), rgb_alpha((255, 255, 255), 0.07)) } else { (rgb_alpha((255, 255, 255), 0.65), rgb_alpha((0, 0, 0), 0.05)) };
        let selected = rgb_alpha(accent, if dark { 0.40 } else { 0.28 });
        theme.background = clear;
        theme.title_bar = clear;
        theme.title_bar_border = clear;
        theme.sidebar = clear;
        theme.sidebar_border = clear;
        theme.window_border = clear;
        theme.tab_bar = clear;
        theme.tab = clear;
        theme.tab_active = layer;
        theme.table = layer;
        theme.table_even = layer;
        theme.table_head = clear;
        theme.table_hover = hover;
        theme.list_hover = hover;
        theme.table_active = selected;
        theme.list_active = selected;
        theme.sidebar_accent = selected;
        theme.primary = rgb_alpha(accent, 1.);
        theme.ring = rgb_alpha(accent, 1.);
        theme.selection = selected;
        if font_installed {
            theme.font_family = FONT.into();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::apply;
    use crate::shell::appearance;
    use gpui_kit::TestAppContext;
    use gpui_kit::component::ActiveTheme as _;

    #[gpui_kit::test]
    fn the_backdrop_shows_through_and_the_list_has_a_layer(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            apply(cx);
            let theme = cx.theme();
            assert_eq!(theme.is_dark(), appearance::read().dark);
            assert_eq!(theme.title_bar.a, 0.);
            assert_eq!(theme.tokens.sidebar.color.a, 0., "the sidebar token follows the colour");
            assert!(theme.table.a > 0. && theme.table.a < 1.);
            assert!(theme.popover.a > 0.9, "popups must stay readable");
        });
    }
}
