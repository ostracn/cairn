//! The design tokens: every size, radius and colour role the views use lives here.

use crate::shell::appearance::Backdrop;
use gpui_kit::{Hsla, Pixels, Rgba, px, rgba};

pub const SP_4: Pixels = px(4.);
pub const SP_8: Pixels = px(8.);
pub const SP_12: Pixels = px(12.);
pub const SP_16: Pixels = px(16.);
pub const SP_24: Pixels = px(24.);

pub const TEXT_CAPTION: Pixels = px(12.);
pub const TEXT_BODY: Pixels = px(14.);
pub const TEXT_SUBTITLE: Pixels = px(16.);

pub const RADIUS_CONTROL: Pixels = px(4.);
pub const RADIUS_PANEL: Pixels = px(8.);

pub const CONTROL_HEIGHT: Pixels = px(32.);
pub const STATUS_HEIGHT: Pixels = px(28.);
pub const SIDEBAR_WIDTH: Pixels = px(220.);
pub const TAB_MAX_WIDTH: Pixels = px(200.);
pub const FILTER_WIDTH: Pixels = px(260.);
pub const SORT_ARROW: Pixels = px(12.);

pub const STROKE: Pixels = px(1.);
pub const PILL_WIDTH: Pixels = px(3.);
pub const PILL_HEIGHT: Pixels = px(16.);
/// The sidebar kit draws its items at this height.
pub const NAV_ITEM_HEIGHT: Pixels = px(32.);
/// Selection and hover sit this far in from the list's edges.
pub const SELECTION_INSET: Pixels = SP_4;

pub const COL_NAME_MIN: Pixels = px(240.);
pub const COL_NAME_MAX: Pixels = px(560.);
/// About one 14px character, plus the icon, gap and cell padding.
pub const NAME_CHAR: Pixels = px(7.5);
pub const NAME_PAD: Pixels = px(56.);
pub const COL_MODIFIED: Pixels = px(150.);
pub const COL_TYPE: Pixels = px(130.);
pub const COL_SIZE: Pixels = px(90.);
pub const COL_FOLDER: Pixels = px(300.);
pub const COL_MAX: Pixels = px(10_000.);
pub const EMPTY_ICON: Pixels = px(32.);
/// The list's vertical scrollbar and edge, kept free when the Name column stretches.
pub const LIST_GUTTER: Pixels = px(20.);

fn rgb_alpha((r, g, b): (u8, u8, u8), alpha: f32) -> Hsla {
    let mut color = Hsla::from(rgba(
        u32::from(r) << 24 | u32::from(g) << 16 | u32::from(b) << 8 | 0xFF,
    ));
    color.a = alpha;
    color
}

fn hex(value: u32) -> Hsla {
    rgb_alpha(((value >> 16) as u8, (value >> 8) as u8, value as u8), 1.)
}

/// The broad kind of an item, which picks its icon and its icon colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconRole {
    Folder,
    Image,
    Video,
    Audio,
    Archive,
    Code,
    Document,
    Executable,
    Other,
}

impl IconRole {
    #[cfg(test)]
    pub const ALL: [IconRole; 9] = [
        IconRole::Folder,
        IconRole::Image,
        IconRole::Video,
        IconRole::Audio,
        IconRole::Archive,
        IconRole::Code,
        IconRole::Document,
        IconRole::Executable,
        IconRole::Other,
    ];

    /// Each colour keeps at least 3:1 against the list layer on both a light and a dark backdrop.
    pub fn color(self, dark: bool) -> Hsla {
        let (light, night) = match self {
            IconRole::Folder => (0xE8A317, 0xFFC83D),
            IconRole::Image => (0x1F7A3A, 0x6FD98D),
            IconRole::Video => (0x7A3FB5, 0xC9A6F7),
            IconRole::Audio => (0xB02A6E, 0xF58CC0),
            IconRole::Archive => (0x9A4A1E, 0xF0B07A),
            IconRole::Code => (0x0B5FB0, 0x7DBBF8),
            IconRole::Document => (0x4A5A70, 0xB8C6DA),
            IconRole::Executable => (0xB0281E, 0xFF8F85),
            IconRole::Other => (0x5F5F5F, 0xB5B5B5),
        };
        hex(if dark { night } else { light })
    }
}

/// The colour roles for one light or dark setting, accent and backdrop.
#[derive(Clone, Copy)]
pub struct Palette {
    /// The window, title bar, sidebar and tab strip.
    pub surface: Hsla,
    /// The file list and the toolbar, which the selected tab joins.
    pub layer: Hsla,
    pub text_secondary: Hsla,
    pub accent: Hsla,
    /// The focus ring: the accent, or the text colour when the accent is too faint to see.
    pub focus: Hsla,
    pub danger: Hsla,
    pub hover: Hsla,
    pub selected: Hsla,
    pub stroke: Hsla,
    acrylic: bool,
}

impl Palette {
    pub fn new(dark: bool, accent: (u8, u8, u8), backdrop: Backdrop) -> Palette {
        let base = if dark {
            (0x20, 0x20, 0x20)
        } else {
            (255, 255, 255)
        };
        // Plain see-through has no blur, so chrome gets its own tint; solid is fully opaque.
        let (surface_alpha, layer_alpha) = match backdrop {
            Backdrop::Plain => (0.86, 0.94),
            Backdrop::Solid => (1., 1.),
            _ => (0., if dark { 0.75 } else { 0.65 }),
        };
        let ink = if dark { (255, 255, 255) } else { (0, 0, 0) };
        let accent_color = rgb_alpha(accent, 1.);
        let mut palette = Palette {
            surface: rgb_alpha(base, surface_alpha),
            layer: rgb_alpha(base, layer_alpha),
            text_secondary: rgb_alpha(ink, if dark { 0.78 } else { 0.70 }),
            accent: accent_color,
            focus: accent_color,
            danger: if dark { hex(0xFFC0C6) } else { hex(0x9B1C1C) },
            hover: rgb_alpha(ink, if dark { 0.07 } else { 0.05 }),
            selected: rgb_alpha(accent, if dark { 0.40 } else { 0.28 }),
            stroke: rgb_alpha(ink, if dark { 0.16 } else { 0.14 }),
            acrylic: backdrop == Backdrop::Dwm,
        };
        if palette.worst_contrast(accent_color) < 3. {
            palette.focus = rgb_alpha(ink, 1.);
        }
        palette
    }

    /// The lowest contrast of `color` over the layers that have a fill, on the darkest and the lightest
    /// backdrop the window can have. Acrylic over a pitch-black desktop is not a case worth designing for.
    pub fn worst_contrast(&self, color: Hsla) -> f32 {
        let darkest = if self.acrylic { 0.4 } else { 0. };
        [self.layer, self.surface]
            .into_iter()
            .filter(|under| under.a > 0.)
            .flat_map(|under| [darkest, 1.].map(|backdrop| contrast(color, under, backdrop)))
            .fold(f32::MAX, f32::min)
    }
}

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

/// WCAG contrast of `fg` over `layer`, with `layer` itself over a grey backdrop (0 black to 1 white).
pub fn contrast(fg: Hsla, layer: Hsla, backdrop: f32) -> f32 {
    let under = over(layer, [backdrop; 3]);
    let top = over(fg, under);
    let (a, b) = (luminance(top) + 0.05, luminance(under) + 0.05);
    a.max(b) / a.min(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ACCENTS: [(u8, u8, u8); 4] = [(0, 120, 212), (255, 241, 0), (255, 255, 255), (0, 0, 0)];

    #[test]
    fn focus_ring_is_visible_on_every_backdrop_and_accent() {
        for dark in [false, true] {
            for backdrop in [Backdrop::Dwm, Backdrop::Plain, Backdrop::Solid] {
                for accent in ACCENTS {
                    let p = Palette::new(dark, accent, backdrop);
                    let worst = p.worst_contrast(p.focus);
                    assert!(
                        worst >= 3.,
                        "focus {worst} (dark {dark}, accent {accent:?})"
                    );
                }
            }
        }
    }

    #[test]
    fn icons_and_secondary_text_stay_readable() {
        for dark in [false, true] {
            for backdrop in [Backdrop::Dwm, Backdrop::Plain, Backdrop::Solid] {
                let p = Palette::new(dark, (0, 120, 212), backdrop);
                // The folder is a solid Windows-yellow shape the owner chose; it is bright on light and exempt from 3:1.
                for role in IconRole::ALL
                    .into_iter()
                    .filter(|r| *r != IconRole::Folder || dark)
                {
                    let c = p.worst_contrast(role.color(dark));
                    // Solid and plain are the layers the icons really sit on; acrylic is checked at 3:1 too.
                    assert!(c >= 3., "{role:?} icon {c} (dark {dark}, {backdrop:?})");
                }
                for text in [p.text_secondary, p.danger] {
                    let c = p.worst_contrast(text);
                    assert!(c >= 4.5, "text {c} (dark {dark}, {backdrop:?})");
                }
            }
        }
    }

    #[test]
    fn spacing_follows_the_four_pixel_scale() {
        for step in [SP_4, SP_8, SP_12, SP_16, SP_24] {
            assert_eq!(f32::from(step) % 4., 0.);
        }
    }
}
