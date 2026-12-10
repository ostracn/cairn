use gpui_kit::component::TitleBar;
use gpui_kit::*;

mod model;
mod shell;
mod ui;

fn main() {
    gpui_kit::application()
        .with_assets(ui::assets::AppAssets)
        .run(|cx| {
            gpui_kit::init(cx);
            let (settings, mut problems) = model::settings::load();
            let backdrop = shell::appearance::backdrop(settings.transparency);
            ui::theme::apply(cx, backdrop);
            problems.extend(ui::keys::install(
                cx,
                &settings.shortcuts,
                model::settings::path(),
            ));
            // Mica here only means "not opaque", so the swap chain keeps alpha; apply_backdrop switches it to acrylic.
            let options = WindowOptions {
                window_background: if backdrop == shell::appearance::Backdrop::Solid {
                    WindowBackgroundAppearance::Opaque
                } else {
                    WindowBackgroundAppearance::MicaBackdrop
                },
                titlebar: Some(TitlebarOptions {
                    title: Some("cairn".into()),
                    ..TitleBar::title_bar_options()
                }),
                ..TitleBar::window_options()
            };
            gpui_kit::open_window(options, cx, move |window, cx| {
                shell::appearance::apply_backdrop(window, shell::appearance::read().dark, backdrop);
                cx.new(|cx| {
                    let mut explorer = ui::app::Explorer::new(window, cx);
                    explorer.set_problems(problems);
                    explorer
                })
            })
            .detach_and_log_err(cx);
        });
}
