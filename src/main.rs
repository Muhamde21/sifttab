mod app;
mod ipc;
mod memory_monitor;
mod tab;
mod tab_manager;

use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::WindowBuilder,
};

use crate::app::{App, UserEvent};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = WindowBuilder::new()
        .with_title("Lite")
        .with_inner_size(LogicalSize::new(1280.0, 820.0))
        .with_min_inner_size(LogicalSize::new(520.0, 360.0))
        .build(&event_loop)?;

    let mut app = App::new(window, proxy)?;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                *control_flow = ControlFlow::Exit;
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(_),
                ..
            } => {
                app.resize();
            }
            Event::UserEvent(user_event) => match user_event {
                UserEvent::UiMessage(msg) => app.handle_ui_message(msg),
                UserEvent::PageMessage(msg) => app.handle_page_message(msg),
                UserEvent::OpenNewTab(url) => {
                    let _ = app.create_tab(Some(url), true);
                }
                UserEvent::MemorySnapshot(report) => {
                    app.handle_memory_snapshot(report);
                }
            },
            _ => {}
        }
    });
}
