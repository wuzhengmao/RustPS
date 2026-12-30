use anyhow::Result;
use gpui::{AppContext as _, Bounds, KeyBinding, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use gpui_platform::application;

use rustps::app::{App, OpenImage};
use rustps::mcp::RustPsServer;

const WINDOW_TITLE: &str = "RustPS";
const WINDOW_WIDTH: f32 = 1400.0;
const WINDOW_HEIGHT: f32 = 900.0;

fn main() -> Result<()> {
    if std::env::args().any(|arg| arg == "--mcp") {
        return run_mcp_server();
    }

    run_gui();
    Ok(())
}

fn run_gui() {
    application().run(|cx| {
        cx.bind_keys([
            KeyBinding::new("ctrl-o", OpenImage, None),
            KeyBinding::new("cmd-o", OpenImage, None),
        ]);
        cx.on_window_closed(|cx, _window_id| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let bounds = Bounds::centered(None, size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some(WINDOW_TITLE.into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| {
                cx.new(|cx| {
                    let app = App::new(cx);
                    app.focus_handle().focus(window, cx);
                    app
                })
            },
        )
        .detach();
        cx.activate(true);
    });
}

fn run_mcp_server() -> Result<()> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async { RustPsServer::new(Default::default()).serve_stdio().await })
}
