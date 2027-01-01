#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use anyhow::Result;
use gpui::{
    AppContext as _, Bounds, KeyBinding, TitlebarOptions, WindowBounds, WindowOptions, px, size,
};
use gpui_platform::application;

use rustps::app::{App, OpenImage, Redo, SaveImage, Undo, ZoomActual, ZoomFit, ZoomIn, ZoomOut};
use rustps::mcp::RustPsServer;
use rustps::ui::{app_icon, theme};

const WINDOW_TITLE: &str = "RustPS";
const WINDOW_WIDTH: f32 = 1400.0;
const WINDOW_HEIGHT: f32 = 900.0;
const WINDOW_MIN_WIDTH: f32 = 1024.0;
const WINDOW_MIN_HEIGHT: f32 = 768.0;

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
            KeyBinding::new("ctrl-s", SaveImage, None),
            KeyBinding::new("cmd-s", SaveImage, None),
            KeyBinding::new("ctrl-z", Undo, None),
            KeyBinding::new("cmd-z", Undo, None),
            KeyBinding::new("ctrl-shift-z", Redo, None),
            KeyBinding::new("cmd-shift-z", Redo, None),
            KeyBinding::new("ctrl-y", Redo, None),
            KeyBinding::new("cmd-y", Redo, None),
            KeyBinding::new("ctrl-=", ZoomIn, None),
            KeyBinding::new("cmd-=", ZoomIn, None),
            KeyBinding::new("ctrl-+", ZoomIn, None),
            KeyBinding::new("cmd-+", ZoomIn, None),
            KeyBinding::new("ctrl--", ZoomOut, None),
            KeyBinding::new("cmd--", ZoomOut, None),
            KeyBinding::new("ctrl-0", ZoomFit, None),
            KeyBinding::new("cmd-0", ZoomFit, None),
            KeyBinding::new("ctrl-1", ZoomActual, None),
            KeyBinding::new("cmd-1", ZoomActual, None),
        ]);
        cx.on_window_closed(|cx, _window_id| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let bounds = Bounds::centered(None, size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)), cx);
        #[cfg(target_os = "linux")]
        let window_decorations = Some(gpui::WindowDecorations::Client);
        #[cfg(not(target_os = "linux"))]
        let window_decorations = None;
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(WINDOW_MIN_WIDTH), px(WINDOW_MIN_HEIGHT))),
                window_decorations,
                app_id: Some("rustps".to_string()),
                icon: Some(app_icon::window_icon()),
                titlebar: Some(TitlebarOptions {
                    title: Some(WINDOW_TITLE.into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| {
                let system_dark = theme::is_dark_appearance(window.appearance());
                let app = cx.new(|cx| App::new(cx, system_dark));
                let _ = app.update(cx, |app, cx| {
                    app.watch_window_appearance(window, cx);
                    app.focus_handle().focus(window, cx);
                });
                app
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
