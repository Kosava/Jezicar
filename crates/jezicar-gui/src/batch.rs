//! Stranica Više fajlova.

use crate::{app::*, *};
use jezicar_core::{
    analysis::{self, Analysis, Candidate, Show},
    archive,
    dictionary::Database,
    batch::{convert_archive, convert_file},
    storage, Format,
};
use slint::{ComponentHandle, Model, SharedString, VecModel};
use std::{
    collections::BTreeSet,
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
    /// Reči koje je korisnik označio sa „U redu je”.
    accepted: BTreeSet<String>,
    last: Option<Decision>,
}

/// Poslednja odluka u pregledu, da može da se poništi.
struct Decision {
    index: usize,
    row: Candidate,
    /// Baza i zamena. Bez njih je reč označena sa „U redu je”.
    pair: Option<(&'static str, String)>,
}

impl State {
    pub fn new(accepted: BTreeSet<String>) -> Self {
        Self { accepted, ..Self::default() }
    }
}

/// Izabrani nivo prikaza.
fn shown(b: &Batch) -> Show {
    match b.get_show() {
        0 => Show::Suggested,
        1 => Show::WithoutNames,
        _ => Show::All,
    }
}

pub fn connect(window: &AppWindow) {
    let b = window.global::<Batch>();
    b.set_accepted(with(|a| a.batch.accepted.len()) as i32);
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
        let only = shown(&b);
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
    b.on_add_pair(add_pair);
    b.on_accept(accept);
    b.on_undo(undo);
    b.on_online(|word| crate::review::online(&word));
    b.on_forget(|| {
        ask("Vratiti u pregled sve reči označene sa „U redu je”? Lični rečnik se ne menja.", || {
            if save_accepted(BTreeSet::new()) {
                with(|a| a.batch.last = None);
                show_saved();
                status(Tone::Good, "Odobrene reči će se ponovo pojaviti pri sledećoj analizi.");
            }
        });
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
    let only = shown(&batch);
    // Obrađeni redovi su već uklonjeni, pa strana može biti kraća od PAGE.
    let visible = batch.get_words().row_count();
    let (rows, count, offset) = with(|a| {
        let offset = match delta {
            1 => a.batch.offset + visible,
            -1 => a.batch.offset.saturating_sub(PAGE),
            _ => 0,
        };
        a.batch.offset = offset;
        let matching = a.batch.words.iter().filter(|row| row.matches(query.trim(), only));
        let count = matching.clone().count();
        let rows = matching
            .skip(offset)
            .take(PAGE)
            .map(word_row)
            .collect::<Vec<_>>();
        (rows, count, offset)
    });
    show_count(&batch, offset, rows.len(), count);
    batch.set_words(model(rows));
}

fn word_row(row: &Candidate) -> WordRow {
    WordRow {
        word: row.word.as_str().into(),
        hits: row.count as i32,
        example: row.example.as_str().into(),
        source: row.source.as_str().into(),
        suggested: row.suggested,
        translation: row.guess.as_str().into(),
    }
}

fn show_count(batch: &Batch, offset: usize, visible: usize, count: usize) {
    batch.set_can_back(offset > 0);
    batch.set_can_next(offset + visible < count);
    batch.set_summary(if count == 0 {
        "Nema pogodaka".into()
    } else {
        format!("{}–{} od {count}", offset + 1, offset + visible).into()
    });
}

fn accepted_path() -> PathBuf {
    with(|a| a.paths.data.join("u-redu.json"))
}

fn save_accepted(words: BTreeSet<String>) -> bool {
    let saved = storage::save_json(&accepted_path(), &words).map_err(|e| format!("Spisak odobrenih reči nije sačuvan: {e}"));
    let ok = report(saved);
    if ok {
        with(|a| a.batch.accepted = words);
    }
    ok
}

fn show_saved() {
    let window = ui();
    let b = window.global::<Batch>();
    let (accepted, undo) = with(|a| (a.batch.accepted.len(), a.batch.last.is_some()));
    b.set_accepted(accepted as i32);
    b.set_can_undo(undo);
}

/// Menja lični rečnik i osvežava stranicu Rečnici.
fn edit_dictionary(id: &str, edit: impl FnOnce(&mut Database) -> Result<(), String>) -> bool {
    let result = with(|a| edit(Arc::make_mut(&mut a.engine).database_mut(id).ok_or("Baza nije pronađena.")?));
    let ok = report(result);
    if ok {
        ui().global::<Dictionary>().invoke_refresh();
    }
    ok
}

fn add_pair(row: i32, word: SharedString, translation: SharedString) {
    let translation = translation.trim().to_owned();
    if translation.is_empty() {
        return status(Tone::Warning, "Upiši zamenu ili klikni „U redu je”.");
    }
    if translation.to_lowercase() == word.as_str() {
        return accept(row, word);
    }
    let id = analysis::database_for(&word, &translation);
    if !edit_dictionary(id, |db| db.add(&word, &translation)) {
        return;
    }
    let name = with(|a| a.engine.database(id).map(|d| d.name.clone()).unwrap_or_default());
    decided(row, &word, Some((id, translation.clone())));
    // Podrazumevano je uključena samo ekavica, pa reč iz druge baze ne bi imala efekta.
    let steps = with(|a| a.settings.active_steps());
    let active = with(|a| a.engine.transforms().any(|t| t.database == id && steps.contains(&t.id)));
    let text = format!("Dodato u lični rečnik ({name}): {word} → {translation}.");
    if active {
        status(Tone::Good, format!("{text} Važi od sledeće konverzije."));
    } else {
        status(Tone::Warning, format!("{text} Da bi važilo, uključi tu transformaciju na stranici Konverzija."));
    }
}

fn accept(row: i32, word: SharedString) {
    let mut words = with(|a| a.batch.accepted.clone());
    words.insert(word.to_string());
    if save_accepted(words) {
        decided(row, &word, None);
        status(Tone::Good, format!("„{word}” ostaje isto i više se neće pojavljivati u pregledu."));
    }
}

/// Uklanja rešenu reč, a lista ostaje na istom mestu.
fn decided(row: i32, word: &str, pair: Option<(&'static str, String)>) {
    with(|a| {
        if let Some(index) = a.batch.words.iter().position(|c| c.word == word) {
            let row = a.batch.words.remove(index);
            a.batch.last = Some(Decision { index, row, pair });
        }
    });
    show_saved();
    let window = ui();
    let b = window.global::<Batch>();
    let rows = b.get_words();
    if let Some(list) = rows.as_any().downcast_ref::<VecModel<WordRow>>() {
        if list.row_data(row as usize).is_some_and(|r| r.word == word) {
            list.remove(row as usize);
        }
    }
    let left = rows.row_count();
    if left == 0 {
        filter(0);
        // Istaknute su završene, pa pregled nastavlja sa ostalim rečima.
        if b.get_words().row_count() == 0 && b.get_show() == 0 && b.get_query().is_empty() {
            b.set_show(1);
            filter(0);
        }
        return;
    }
    let (query, show) = (b.get_query().trim().to_lowercase(), shown(&b));
    let (offset, count) = with(|a| (a.batch.offset, a.batch.words.iter().filter(|r| r.matches(&query, show)).count()));
    show_count(&b, offset, left, count);
    b.set_focus_row(row.min(left as i32 - 1));
    b.set_focus_request(b.get_focus_request().wrapping_add(1));
}

fn undo() {
    let Some(last) = with(|a| a.batch.last.take()) else { return };
    let word = last.row.word.clone();
    let ok = match &last.pair {
        Some((id, translation)) => edit_dictionary(id, |db| db.remove(&word, translation)),
        None => {
            let mut words = with(|a| a.batch.accepted.clone());
            words.remove(&word);
            save_accepted(words)
        }
    };
    if !ok {
        with(|a| a.batch.last = Some(last));
        return;
    }
    let window = ui();
    let b = window.global::<Batch>();
    // Vraćena reč mora da se vidi i ako je u međuvremenu izabran drugi prikaz.
    if !last.row.matches(&b.get_query().trim().to_lowercase(), shown(&b)) {
        b.set_query("".into());
        b.set_show(if last.row.name { 2 } else { 1 });
    }
    with(|a| {
        let index = last.index.min(a.batch.words.len());
        a.batch.words.insert(index, last.row);
    });
    show_saved();
    filter(0);
    status(Tone::Info, format!("Poništeno: „{word}” je ponovo u pregledu."));
}

/// Pregled reči iz teksta sa stranice Konverzija.
pub fn review_text(text: String, format: Format, name: String) {
    if ui().global::<Batch>().get_busy() {
        return status(Tone::Warning, "Sačekaj da se tekuća obrada završi.");
    }
    let (engine, accepted) = with(|a| (a.engine.clone(), a.batch.accepted.clone()));
    ui().global::<Convert>().set_checking(true);
    std::thread::spawn(move || {
        let mut analysis = Analysis::new(accepted);
        let result = analysis.scan(&engine, &text, format, &name, &AtomicBool::new(false));
        let words = analysis.finish();
        let _ = slint::invoke_from_event_loop(move || {
            let window = ui();
            window.global::<Convert>().set_checking(false);
            if window.global::<Batch>().get_busy() || !report(result) {
                return;
            }
            show_words(words);
            window.set_page(2);
        });
    });
}

/// Prvo prikazuje verovatne zamene, a ako ih nema, sve reči osim imena.
fn show_words(words: Vec<Candidate>) {
    let window = ui();
    let b = window.global::<Batch>();
    let likely = words.iter().filter(|w| w.suggested).count();
    let other = words.iter().filter(|w| !w.suggested && !w.name).count();
    with(|a| {
        a.batch.words = words;
        a.batch.last = None;
    });
    show_saved();
    b.set_query("".into());
    b.set_show(if likely > 0 { 0 } else { 1 });
    filter(0);
    b.set_has_results(true);
    b.set_reviewing(true);
    status(Tone::Info, format!("Verovatno za zamenu: {likely}. Ostalih nepoznatih reči, bez imena: {other}."));
}

fn show() {
    let window = ui();
    let b = window.global::<Batch>();
    b.set_reviewing(false);
    b.set_has_results(false);
    b.set_query("".into());
    with(|a| {
        a.batch.words.clear();
        a.batch.last = None;
    });
    show_saved();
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
    let (engine, settings, files, dir, stop, accepted) = with(|a| {
        a.batch.stop = Default::default();
        (
            a.engine.clone(),
            a.settings.clone(),
            a.batch.files.clone(),
            a.batch.out_dir.clone(),
            a.batch.stop.clone(),
            a.batch.accepted.clone(),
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
        let mut analysis = Analysis::new(accepted);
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
                show_words(words);
            }
            // Broj pronađenih reči je korisniji od „Obrađeno” kad je sve prošlo.
            if analyze && done == total && !limited {
                return;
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
