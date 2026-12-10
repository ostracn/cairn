use crate::shell::appearance::{self, Appearance, Backdrop};
use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;

const FONT: &str = "Segoe UI Variable Text";

fn rgb_alpha((r, g, b): (u8, u8, u8), alpha: f32) -> Hsla {
    let mut color = Hsla::from(rgba(
        u32::from(r) << 24 | u32::from(g) << 16 | u32::from(b) << 8 | 0xFF,
    ));
    color.a = alpha;
    color
}

/// Follows the Windows light or dark setting and accent colour. The window, title bar, sidebar and
/// tab strip are left see-through so the Mica backdrop shows; only the file list gets a layer.
pub fn apply(cx: &mut App, backdrop: Backdrop) {
    let Appearance { dark, accent } = appearance::read();
    Theme::change(
        if dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        },
        None,
        cx,
    );
    let font_installed = cx
        .text_system()
        .all_font_names()
        .iter()
        .any(|name| name == FONT);
    Theme::update(cx, |theme| {
        let base = if dark {
            (0x20, 0x20, 0x20)
        } else {
            (255, 255, 255)
        };
        // Plain see-through has no blur, so chrome gets its own tint; solid is fully opaque.
        let (chrome_alpha, layer_alpha) = match backdrop {
            Backdrop::Plain => (0.86, 0.94),
            Backdrop::Solid => (1., 1.),
            _ => (0., if dark { 0.75 } else { 0.65 }),
        };
        let clear = rgb_alpha(base, chrome_alpha);
        let layer = rgb_alpha(base, layer_alpha);
        let hover = if dark {
            rgb_alpha((255, 255, 255), 0.07)
        } else {
            rgb_alpha((0, 0, 0), 0.05)
        };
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
        // The header sits on the same layer as the rows so its text stays readable on a light backdrop.
        theme.table_head = layer;
        theme.table_head_foreground = theme.foreground;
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
    use gpui_kit::Hsla;
    use gpui_kit::Rgba;
    use gpui_kit::TestAppContext;
    use gpui_kit::component::ActiveTheme as _;

    fn luminance(c: [f32; 3]) -> f32 {
        let lin = |v: f32| {
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
    }

    fn over(top: Hsla, under: [f32; 3]) -> [f32; 3] {
        let t = Rgba::from(top);
        [
            t.r * t.a + under[0] * (1. - t.a),
            t.g * t.a + under[1] * (1. - t.a),
            t.b * t.a + under[2] * (1. - t.a),
        ]
    }

    fn contrast(text: Hsla, layer: Hsla, backdrop: f32) -> f32 {
        let under = over(layer, [backdrop; 3]);
        let t = Rgba::from(text);
        let (a, b) = (luminance([t.r, t.g, t.b]) + 0.05, luminance(under) + 0.05);
        a.max(b) / a.min(b)
    }

    #[gpui_kit::test]
    fn the_backdrop_shows_through_and_the_list_has_a_layer(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            apply(cx, crate::shell::appearance::Backdrop::Dwm);
            let theme = cx.theme();
            assert_eq!(theme.is_dark(), appearance::read().dark);
            assert_eq!(theme.title_bar.a, 0.);
            assert_eq!(
                theme.tokens.sidebar.color.a, 0.,
                "the sidebar token follows the colour"
            );
            assert!(theme.table.a > 0. && theme.table.a < 1.);
            assert!(theme.popover.a > 0.9, "popups must stay readable");
            assert_eq!(theme.table_head, theme.table);
            // Acrylic can be anything from black to white behind the layer; the worst case must still read.
            for backdrop in [0., 0.25, 0.5, 0.75, 1.] {
                for text in [theme.table_head_foreground, theme.foreground] {
                    let ratio = contrast(text, theme.table, backdrop);
                    assert!(ratio >= 4.5, "contrast {ratio} on a backdrop of {backdrop}");
                }
            }
        });
    }
}
