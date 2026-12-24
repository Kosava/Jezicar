//! Stranica Više fajlova.

use crate::{app::*, *};
use jezicar_core::{
    analysis::{Analysis, Candidate},
    archive,
    batch::{convert_archive, convert_file},
};
use slint::{ComponentHandle, Model};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

#[derive(Default)]
pub struct State {
    files: Vec<PathBuf>,
    words: Vec<Candidate>,
    offset: usize,
    out_dir: Option<PathBuf>,
    stop: Arc<AtomicBool>,
}

pub fn connect(window: &AppWindow) {
    let b = window.global::<Batch>();
    b.on_add(|| {
        let dialog = dialog()
            .set_title("Dodaj fajlove")
            .add_filter("Tekst, titlovi i arhive", &text_extensions());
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
    b.on_run(|| run(false));
    b.on_analyze(|| run(true));
    b.on_filter(filter);
    b.on_export(|| {
        let window = ui();
        let b = window.global::<Batch>();
        let query = b.get_query().trim().to_lowercase();
        let only = b.get_only_suggested();
        let data = with(|a| jezicar_core::analysis::export_tsv(&a.batch.words, &query, only));
        let dialog = dialog()
            .set_title("Sačuvaj filtrirane rezultate")
            .add_filter("TSV tabela", &["tsv"])
            .set_file_name("jezicar-pregled.tsv");
        let _ = slint::spawn_local(async move {
            let Some(target) = dialog.save_file().await else { return };
            let mut path = target.path().to_owned();
            if !path.extension().is_some_and(|x| x.eq_ignore_ascii_case("tsv")) {
                path.as_mut_os_string().push(".tsv");
                if path.exists() {
                    return status(Tone::Warning, "Tabela sa tim imenom već postoji. Izaberi drugo ime.");
                }
            }
            std::thread::spawn(move || {
                let result = jezicar_core::storage::write_atomic(&path, data.as_bytes());
                let _ = slint::invoke_from_event_loop(move || match result {
                    Ok(()) => status(Tone::Good, format!("Sačuvana tabela {}", path.display())),
                    Err(e) => status(Tone::Error, format!("Tabela nije sačuvana. {e}")),
                });
            });
        });
    });
    b.on_review(|word| {
        let window = ui();
        let dict = window.global::<Dictionary>();
        let index = with(|a| {
            a.engine
                .databases()
                .iter()
                .position(|db| db.id == "leksika")
                .unwrap_or(0)
        });
        dict.set_current(index as i32);
        dict.set_query(word.clone());
        dict.set_new_left(word);
        dict.set_new_right("".into());
        dict.invoke_refresh();
        window.set_page(1);
        status(
            Tone::Info,
            "Izaberi bazu i upiši zamenu. Par se čuva tek kad klikneš na Dodaj par.",
        );
    });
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
        p.extension()
            .is_some_and(|e| known.contains(&e.to_string_lossy().to_lowercase()))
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
        status(
            Tone::Warning,
            format!("Preskočeno fajlova nepodržanog formata: {skipped}"),
        );
    }
}

fn filter(delta: i32) {
    const PAGE: usize = 200;
    let window = ui();
    let batch = window.global::<Batch>();
    let query = batch.get_query().to_lowercase();
    let only = batch.get_only_suggested();
    let (rows, count, offset) = with(|a| {
        let offset = match delta {
            1 => a.batch.offset + PAGE,
            -1 => a.batch.offset.saturating_sub(PAGE),
            _ => 0,
        };
        a.batch.offset = offset;
        let matching = a.batch.words.iter().filter(|row| row.matches(query.trim(), only));
        let count = matching.clone().count();
        let rows = matching
            .skip(offset)
            .take(PAGE)
            .map(|row| WordRow {
                word: row.word.as_str().into(),
                hits: row.count as i32,
                example: row.example.as_str().into(),
                source: row.source.as_str().into(),
                suggested: row.suggested,
            })
            .collect::<Vec<_>>();
        (rows, count, offset)
    });
    batch.set_can_back(offset > 0);
    batch.set_can_next(offset + rows.len() < count);
    batch.set_summary(if count == 0 {
        "Nema pogodaka".into()
    } else {
        format!("{}–{} od {count}", offset + 1, offset + rows.len()).into()
    });
    batch.set_words(model(rows));
}

fn show() {
    let window = ui();
    let b = window.global::<Batch>();
    b.set_reviewing(false);
    b.set_has_results(false);
    b.set_query("".into());
    with(|a| a.batch.words.clear());
    b.set_words(model(Vec::new()));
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

fn run(analyze: bool) {
    let (engine, settings, files, dir, stop) = with(|a| {
        a.batch.stop = Default::default();
        (
            a.engine.clone(),
            a.settings.clone(),
            a.batch.files.clone(),
            a.batch.out_dir.clone(),
            a.batch.stop.clone(),
        )
    });
    if !analyze && settings.active_steps().is_empty() {
        return status(Tone::Warning, "Izaberi transformacije na stranici Konverzija.");
    }
    show();
    let window = ui();
    window.global::<Batch>().set_busy(true);
    window.global::<Batch>().set_progress(0.0);

    std::thread::spawn(move || {
        let (mut done, mut failed) = (0, 0);
        let total = files.len();
        let mut analysis = Analysis::default();
        for (i, file) in files.iter().enumerate() {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            let (message, state) = if analyze {
                match archive::visit(file, &stop, &mut |name, doc| {
                    let format = engine.format_of(std::path::Path::new(name));
                    analysis.scan(&engine, &doc.text, format, name, &stop)
                }) {
                    Ok(n) => {
                        done += 1;
                        (format!("Analizirano fajlova: {n}"), 1)
                    }
                    Err(e) => {
                        failed += 1;
                        (e, 3)
                    }
                }
            } else if archive::supported(file) {
                match convert_archive(&engine, &settings, file, dir.as_deref(), &stop) {
                    Ok(r) => {
                        done += 1;
                        let mut msg = format!("{} fajlova, {} zamena · {}", r.count, r.replaced, file_name(&r.target));
                        if r.fallback > 0 {
                            msg += &format!(" · UTF-8: {}", r.fallback);
                        }
                        (msg, if r.fallback > 0 { 2 } else { 1 })
                    }
                    Err(e) => {
                        failed += 1;
                        (e, 3)
                    }
                }
            } else {
                match convert_file(&engine, &settings, file, dir.as_deref()) {
                    Ok(r) => {
                        done += 1;
                        let name = file_name(&r.target);
                        let unsure = r.stats.ambiguous().len();
                        if r.fell_back {
                            (format!("{name} (snimljeno kao UTF-8)"), 2)
                        } else if unsure > 0 {
                            (
                                format!("{name}, zamena: {}, nesigurnih reči: {unsure}", r.stats.replaced),
                                1,
                            )
                        } else {
                            (format!("{name}, zamena: {}", r.stats.replaced), 1)
                        }
                    }
                    Err(e) => {
                        failed += 1;
                        (e, 3)
                    }
                }
            };
            let _ = slint::invoke_from_event_loop(move || {
                set_row(i, message, state);
                ui().global::<Batch>().set_progress((i + 1) as f32 / total as f32);
            });
        }
        let limited = analysis.limited;
        let words = analysis.finish();
        let _ = slint::invoke_from_event_loop(move || {
            let window = ui();
            let b = window.global::<Batch>();
            b.set_busy(false);
            if analyze && done > 0 {
                with(|a| a.batch.words = words);
                filter(0);
                b.set_has_results(true);
                b.set_reviewing(true);
            }
            let left = total - done - failed;
            let mut text = format!("Obrađeno: {done} od {total}");
            if failed > 0 {
                text += &format!(", grešaka: {failed}");
            }
            if left > 0 {
                text += &format!(", zaustavljeno pre kraja: {left}");
            }
            if limited {
                text.push_str(" · Dostignut limit od 50.000 reči.");
            }
            status(
                if failed + left > 0 || limited {
                    Tone::Warning
                } else {
                    Tone::Good
                },
                text,
            );
        });
    });
}
