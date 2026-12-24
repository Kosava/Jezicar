#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Grafički deo Jezicara. Sva jezička pravila su u biblioteci `jezicar-core`.

mod app;
mod batch;
mod convert;
mod highlight;
mod dictionary;
mod learning;
mod settings;
mod review;

slint::include_modules!();

use slint::winit_030::{winit::event::WindowEvent, EventResult, WinitWindowAccessor};
use std::path::PathBuf;

const HELP: &str = "Jezicar - offline alat za rad sa srpskim jezikom

Upotreba: jezicar [FAJL...]

  ZIP, RAR i grupe fajlova otvaraju se na stranici Više fajlova.

  -h, --help       ovo uputstvo
  -V, --version    verzija";

fn main() -> Result<(), slint::PlatformError> {
    let mut files = Vec::new();
    for arg in std::env::args_os().skip(1) {
        match arg.to_str() {
            Some("-h" | "--help") => {
                println!("{HELP}");
                return Ok(());
            }
            Some("-V" | "--version") => {
                println!("jezicar {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            _ => files.push(PathBuf::from(arg)),
        }
    }

    // Na Waylandu ovo povezuje prozor sa jezicar.desktop, zbog ikone i imena.
    slint::BackendSelector::new().backend_name("winit".into()).select()?;
    slint::set_xdg_app_id("jezicar")?;

    let ui = AppWindow::new()?;
    ui.set_version(env!("CARGO_PKG_VERSION").into());
    ui.on_quit(|| {
        let _ = slint::quit_event_loop();
    });
    app::start(&ui);

    ui.window().on_winit_window_event(|_, event| {
        if let WindowEvent::DroppedFile(path) = event {
            app::open_paths(vec![path.clone()]);
        }
        EventResult::Propagate
    });

    if !files.is_empty() {
        app::open_paths(files);
    }
    ui.run()
}
