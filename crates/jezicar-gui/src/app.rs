//! Zajedničko stanje programa i pomoćne funkcije za sve stranice.

use crate::*;
use jezicar_core::{learning::Course, settings::Settings, storage::Paths, Engine};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::{cell::RefCell, path::PathBuf, rc::Rc, sync::Arc};

pub struct App {
    pub ui: slint::Weak<AppWindow>,
    pub paths: Paths,
    pub settings: Settings,
    /// Deli se sa radnim nitima; izmena rečnika pravi kopiju ako konverzija još traje.
    pub engine: Arc<Engine>,
    pub convert: convert::State,
    pub batch: batch::State,
    pub learning: learning::State,
    question: Option<Box<dyn FnOnce()>>,
}

thread_local! {
    static APP: RefCell<Option<Rc<RefCell<App>>>> = const { RefCell::new(None) };
}

/// Izvršava `f` nad stanjem. Poziva se samo iz niti interfejsa i ne sme da se ugnezdi.
pub fn with<R>(f: impl FnOnce(&mut App) -> R) -> R {
    let app = APP.with_borrow(|a| a.clone()).expect("program je pokrenut");
    let mut app = app.borrow_mut();
    f(&mut app)
}

pub fn ui() -> AppWindow {
    with(|a| a.ui.upgrade()).expect("prozor postoji dok program radi")
}

#[derive(Clone, Copy)]
pub enum Tone {
    Info,
    Good,
    Warning,
    Error,
}

pub fn status(tone: Tone, text: impl AsRef<str>) {
    let ui = ui();
    ui.set_status(text.as_ref().into());
    ui.set_status_kind(tone as i32);
}

/// Prikazuje grešku ako je ima. Vraća da li je sve u redu.
pub fn report(result: Result<(), String>) -> bool {
    if let Err(e) = &result {
        status(Tone::Error, e);
    }
    result.is_ok()
}

pub fn ask(question: &str, on_yes: impl FnOnce() + 'static) {
    with(|a| a.question = Some(Box::new(on_yes)));
    ui().set_question(question.into());
}

pub fn save_settings() {
    let r = with(|a| a.settings.save(&a.paths.config.join("settings.json")));
    report(r.map_err(|e| format!("Podešavanja nisu sačuvana: {e}")));
}

pub fn model<T: Clone + 'static>(items: impl IntoIterator<Item = T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from_iter(items))
}

pub fn file_name(path: &std::path::Path) -> String {
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
}

/// Dijalog za izbor fajlova, sa poslednjim korišćenim folderom.
pub fn dialog() -> rfd::AsyncFileDialog {
    let mut d = rfd::AsyncFileDialog::new().set_parent(&ui().window().window_handle());
    if let Some(dir) = with(|a| a.settings.last_dir.clone()).filter(|d| d.is_dir()) {
        d = d.set_directory(dir);
    }
    d
}

pub fn remember_dir(path: &std::path::Path) {
    let dir = path.parent().map(PathBuf::from);
    if with(|a| std::mem::replace(&mut a.settings.last_dir, dir.clone()) != dir) {
        save_settings();
    }
}

pub fn text_extensions() -> Vec<String> {
    let mut all = vec!["txt".to_owned(), "srt".to_owned()];
    all.extend(with(|a| a.engine.extensions.iter().map(|e| e.0.clone()).collect::<Vec<_>>()));
    #[cfg(target_os = "linux")]
    all.extend(["zip".to_owned(), "rar".to_owned()]);
    all.dedup();
    all
}

pub fn open_paths(paths: Vec<PathBuf>) {
    if paths.len() == 1 && ui().get_page() != 2 && !paths[0].is_dir() && !jezicar_core::archive::supported(&paths[0]) {
        ui().set_page(0);
        convert::load(paths.into_iter().next().unwrap(), None);
    } else {
        ui().set_page(2);
        batch::add(paths);
    }
}

/// Ponovo učitava rečnike i dodatke i usklađuje sve stranice.
pub fn reload_engine() -> Vec<String> {
    let warnings = with(|a| {
        let (engine, warnings) = Engine::load(&a.paths, &a.settings.disabled_plugins);
        a.settings.sync_pipeline(&engine);
        a.engine = Arc::new(engine);
        warnings
    });
    convert::show_steps();
    dictionary::show_names();
    settings::show_plugins();
    warnings
}

pub fn start(ui: &AppWindow) {
    let paths = Paths::system();
    let (settings, w1) = Settings::load(&paths.config.join("settings.json"));
    let (course, w2) = Course::load(&paths.data.join("ucenje.json"));
    let (accepted, w3) = jezicar_core::analysis::load_accepted(&paths.data.join("u-redu.json"));
    let app = App {
        ui: ui.as_weak(),
        paths,
        settings,
        engine: Arc::new(Engine::default()),
        convert: Default::default(),
        batch: batch::State::new(accepted),
        learning: learning::State::new(course),
        question: None,
    };
    APP.set(Some(Rc::new(RefCell::new(app))));

    ui.on_confirmed(|| {
        crate::app::ui().set_question("".into());
        if let Some(action) = with(|a| a.question.take()) {
            action();
        }
    });
    ui.on_cancelled(|| {
        crate::app::ui().set_question("".into());
        with(|a| a.question = None);
    });

    convert::connect(ui);
    dictionary::connect(ui);
    batch::connect(ui);
    learning::connect(ui);
    settings::connect(ui);

    let warnings: Vec<String> = [w1, w2, w3].into_iter().flatten().chain(reload_engine()).collect();
    if warnings.is_empty() {
        let words = with(|a| a.engine.databases().iter().map(|d| d.len()).sum::<usize>());
        status(Tone::Info, format!("Spremno. Učitano je {words} oblika reči."));
    } else {
        status(Tone::Warning, warnings.join("  |  "));
    }
    debug_assert!(ui.global::<Convert>().get_steps().row_count() > 0);
}
