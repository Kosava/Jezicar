//! Stranica Više fajlova.

use crate::{app::*, *};
use jezicar_core::batch::convert_file;
use slint::{ComponentHandle, Model};
use std::{path::PathBuf, sync::{atomic::{AtomicBool, Ordering}, Arc}};

#[derive(Default)]
pub struct State {
    files: Vec<PathBuf>,
    out_dir: Option<PathBuf>,
    stop: Arc<AtomicBool>,
}

pub fn connect(window: &AppWindow) {
    let b = window.global::<Batch>();
    b.on_add(|| {
        let dialog = dialog().set_title("Dodaj fajlove").add_filter("Tekst i titlovi", &text_extensions());
        let _ = slint::spawn_local(async move {
            if let Some(files) = dialog.pick_files().await {
                add(files.iter().map(|f| f.path().into()).collect());
            }
        });
    });
    b.on_clear(|| {
        with(|a| a.batch.files.clear());
        show();
    });
    b.on_remove(|i| {
        with(|a| {
            if (i as usize) < a.batch.files.len() {
                a.batch.files.remove(i as usize);
            }
        });
        show();
    });
    b.on_choose_dir(|| {
        let dialog = dialog().set_title("Izlazni folder");
        let _ = slint::spawn_local(async move {
            if let Some(d) = dialog.pick_folder().await {
                set_dir(Some(d.path().into()));
            }
        });
    });
    b.on_reset_dir(|| set_dir(None));
    b.on_run(run);
    b.on_stop(|| with(|a| a.batch.stop.store(true, Ordering::Relaxed)));
}

fn set_dir(dir: Option<PathBuf>) {
    let text = dir.as_ref().map(|d| d.display().to_string()).unwrap_or_default();
    with(|a| a.batch.out_dir = dir);
    ui().global::<Batch>().set_output_dir(text.into());
}

/// Dodaje fajlove podržanih formata; iz foldera uzima samo one na prvom nivou.
pub fn add(paths: Vec<PathBuf>) {
    if ui().global::<Batch>().get_busy() {
        return status(Tone::Warning, "Sačekaj da se tekuća obrada završi.");
    }
    let known = text_extensions();
    let supported = |p: &PathBuf| {
        p.extension().is_some_and(|e| known.contains(&e.to_string_lossy().to_lowercase()))
    };
    let mut skipped = 0;
    let mut files = Vec::new();
    for p in paths {
        if p.is_dir() {
            let inside = std::fs::read_dir(&p).into_iter().flatten().flatten().map(|e| e.path());
            files.extend(inside.filter(|f| f.is_file() && supported(f)));
        } else if supported(&p) {
            files.push(p);
        } else {
            skipped += 1;
        }
    }
    files.sort();
    with(|a| {
        for f in files {
            if !a.batch.files.contains(&f) {
                a.batch.files.push(f);
            }
        }
    });
    show();
    if skipped > 0 {
        status(Tone::Warning, format!("Preskočeno fajlova nepodržanog formata: {skipped}"));
    }
}

fn show() {
    let rows: Vec<BatchFile> = with(|a| {
        a.batch
            .files
            .iter()
            .map(|f| BatchFile {
                name: file_name(f).into(),
                folder: f.parent().map(|p| p.display().to_string()).unwrap_or_default().into(),
                message: "Čeka".into(),
                state: 0,
            })
            .collect()
    });
    ui().global::<Batch>().set_files(model(rows));
}

fn set_row(i: usize, message: String, state: i32) {
    let files = ui().global::<Batch>().get_files();
    if let Some(mut row) = files.row_data(i) {
        row.message = message.into();
        row.state = state;
        files.set_row_data(i, row);
    }
}

fn run() {
    let (engine, settings, files, dir, stop) = with(|a| {
        a.batch.stop = Default::default();
        (a.engine.clone(), a.settings.clone(), a.batch.files.clone(), a.batch.out_dir.clone(), a.batch.stop.clone())
    });
    if settings.active_steps().is_empty() {
        return status(Tone::Warning, "Izaberi transformacije na stranici Konverzija.");
    }
    show();
    let window = ui();
    window.global::<Batch>().set_busy(true);
    window.global::<Batch>().set_progress(0.0);

    std::thread::spawn(move || {
        let (mut done, mut failed) = (0, 0);
        let total = files.len();
        for (i, file) in files.iter().enumerate() {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            let (message, state) = match convert_file(&engine, &settings, file, dir.as_deref()) {
                Ok(r) => {
                    done += 1;
                    let name = file_name(&r.target);
                    let unsure = r.stats.ambiguous().len();
                    if r.fell_back {
                        (format!("{name} (snimljeno kao UTF-8)"), 2)
                    } else if unsure > 0 {
                        (format!("{name}, zamena: {}, nesigurnih reči: {unsure}", r.stats.replaced), 1)
                    } else {
                        (format!("{name}, zamena: {}", r.stats.replaced), 1)
                    }
                }
                Err(e) => {
                    failed += 1;
                    (e, 3)
                }
            };
            let _ = slint::invoke_from_event_loop(move || {
                set_row(i, message, state);
                ui().global::<Batch>().set_progress((i + 1) as f32 / total as f32);
            });
        }
        let _ = slint::invoke_from_event_loop(move || {
            ui().global::<Batch>().set_busy(false);
            let left = total - done - failed;
            let mut text = format!("Obrađeno: {done} od {total}");
            if failed > 0 {
                text += &format!(", grešaka: {failed}");
            }
            if left > 0 {
                text += &format!(", zaustavljeno pre kraja: {left}");
            }
            status(if failed + left > 0 { Tone::Warning } else { Tone::Good }, text);
        });
    });
}
