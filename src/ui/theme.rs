use crate::shell::appearance::{self, Appearance, Backdrop};
use crate::ui::tokens::{self, Palette};
use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;

/// Preferred first. GPUI lists DirectWrite family names, so which of these exist is checked at start-up.
const FONTS: [&str; 3] = ["Segoe UI Variable Text", "Segoe UI Variable", "Segoe UI"];

/// The first preferred family the system has, if any.
pub fn pick_font(installed: &[String]) -> Option<&'static str> {
    FONTS
        .into_iter()
        .find(|want| installed.iter().any(|name| name == want))
}

/// Follows the Windows light or dark setting and accent colour. The window, title bar, sidebar and
/// tab strip are left see-through so the backdrop shows; only the file list gets a layer.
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
    let installed = cx.text_system().all_font_names();
    let font = pick_font(&installed);
    eprintln!(
        "cairn: font {} ({} families listed)",
        font.unwrap_or("system default"),
        installed.len()
    );
    let p = Palette::new(dark, accent, backdrop);
    Theme::update(cx, |theme| {
        theme.background = p.surface;
        theme.title_bar = p.surface;
        theme.title_bar_border = p.surface;
        theme.sidebar = p.surface;
        theme.sidebar_border = p.surface;
        theme.window_border = p.surface;
        theme.tab_bar = p.surface;
        theme.tab = p.surface;
        theme.tab_active = p.layer;
        theme.table = p.layer;
        theme.table_even = p.layer;
        theme.table_head = p.layer;
        theme.table_head_foreground = p.text_secondary;
        theme.table_hover = gpui_kit::transparent_black();
        theme.list_hover = p.hover;
        theme.table_active = gpui_kit::transparent_black();
        theme.list_active = p.selected;
        theme.sidebar_accent = p.selected;
        theme.muted_foreground = p.text_secondary;
        theme.border = p.stroke;
        theme.danger = p.danger;
        theme.primary = p.accent;
        theme.ring = p.focus;
        theme.selection = p.selected;
        theme.font_size = tokens::TEXT_BODY;
        if let Some(font) = font {
            theme.font_family = font.into();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::{apply, pick_font};
    use crate::shell::appearance;
    use crate::ui::tokens::contrast;
    use gpui_kit::TestAppContext;
    use gpui_kit::component::ActiveTheme as _;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn the_font_is_the_best_listed_segoe_family() {
        let all = names(&[
            "Arial",
            "Segoe UI",
            "Segoe UI Variable Text",
            "Segoe UI Variable",
        ]);
        assert_eq!(pick_font(&all), Some("Segoe UI Variable Text"));
        assert_eq!(
            pick_font(&names(&["Segoe UI Variable", "Segoe UI"])),
            Some("Segoe UI Variable")
        );
        assert_eq!(pick_font(&names(&["Arial", "Segoe UI"])), Some("Segoe UI"));
        assert_eq!(pick_font(&names(&["Arial"])), None);
        assert_eq!(pick_font(&[]), None);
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
                for text in [
                    theme.table_head_foreground,
                    theme.muted_foreground,
                    theme.foreground,
                ] {
                    let ratio = contrast(text, theme.table, backdrop);
                    assert!(ratio >= 4.5, "contrast {ratio} on a backdrop of {backdrop}");
                }
            }
        });
    }
}
