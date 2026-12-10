use gpui_kit::component::TitleBar;
use gpui_kit::*;

mod model;
mod shell;
mod ui;

fn main() {
    gpui_kit::application().with_assets(ui::assets::AppAssets).run(|cx| {
        gpui_kit::init(cx);
        ui::theme::apply(cx);
        ui::app::bind_keys(cx);
        // Blurred is DWM acrylic on Windows (gpui-pre-windows window.rs); Mica only tints with the wallpaper.
        let options = WindowOptions {
            window_background: WindowBackgroundAppearance::Blurred,
            titlebar: Some(TitlebarOptions { title: Some("cairn".into()), ..TitleBar::title_bar_options() }),
            ..TitleBar::window_options()
        };
        gpui_kit::open_window(options, cx, |window, cx| cx.new(|cx| ui::app::Explorer::new(window, cx)))
            .detach_and_log_err(cx);
    });
}
