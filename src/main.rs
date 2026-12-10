use gpui_kit::component::TitleBar;
use gpui_kit::*;

mod model;
mod shell;
mod ui;

fn main() {
    gpui_kit::application().with_assets(gpui_kit::assets::Assets).run(|cx| {
        gpui_kit::init(cx);
        ui::theme::apply(cx);
        ui::app::bind_keys(cx);
        // Mica needs the window to start see-through, and the title bar draws itself over it.
        let options = WindowOptions {
            window_background: WindowBackgroundAppearance::MicaBackdrop,
            titlebar: Some(TitlebarOptions { title: Some("cairn".into()), ..TitleBar::title_bar_options() }),
            ..TitleBar::window_options()
        };
        gpui_kit::open_window(options, cx, |window, cx| cx.new(|cx| ui::app::Explorer::new(window, cx)))
            .detach_and_log_err(cx);
    });
}
