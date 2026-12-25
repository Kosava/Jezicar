//! Stranica Konverzija.

use crate::{app::*, *};
use jezicar_core::{batch, encoding, storage, Document, Encoding, Format, Output};
use slint::ComponentHandle;
use std::path::PathBuf;

/// Veći tekst se ne prebacuje u polje za uređivanje, jer bi kucanje postalo sporo.
const MAX_EDITABLE: usize = 300_000;

struct OpenFile {
    path: PathBuf,
    doc: Document,
}

#[derive(Default)]
pub struct State {
    file: Option<OpenFile>,
    result: Option<String>,
    /// Povećava se kad se ulaz promeni. Rezultat stare konverzije se tada odbacuje.
    generation: u64,
}

fn page<R>(f: impl FnOnce(Convert) -> R) -> R {
    f(ui().global::<Convert>())
}

pub fn connect(window: &AppWindow) {
    review::connect(window);
    let c = window.global::<Convert>();
    c.set_encodings(model(Encoding::ALL.iter().map(|e| e.name().into())));
    c.on_mark(crate::highlight::pair);
    c.on_unknown_words(unknown_words);
    c.on_open(open);
    c.on_save(save);
    c.on_run(run);
    c.on_input_edited(invalidate_result);
    c.on_repair(repair);
    c.on_update_lines(show_lines);
    c.on_find_next(find_next);
    c.on_replace_all(replace_all);
    c.on_clear(|| {
        let has_text = page(|c| c.get_file_mode() || !c.get_input().is_empty());
        if has_text && with(|a| a.settings.confirm_clear) {
            ask("Obrisati učitani tekst i rezultat?", clear);
        } else {
            clear();
        }
    });
    c.on_copy(|| {
        if let Some(text) = with(|a| a.convert.result.clone()) {
            page(|c| {
                c.set_clip_text(text.into());
                c.set_clip_count(c.get_clip_count() + 1);
            });
            status(Tone::Good, "Rezultat je kopiran.");
        }
    });
    c.on_reopen_with(|i| {
        let path = with(|a| a.convert.file.as_ref().map(|f| f.path.clone()));
        if let (Some(path), Some(&enc)) = (path, Encoding::ALL.get(i as usize)) {
            load(path, Some(enc));
        }
    });
    c.on_edit_as_text(|| {
        let text = with(|a| a.convert.file.as_ref().map(|f| f.doc.text.replace("\r\n", "\n")));
        match text {
            Some(t) if t.len() > MAX_EDITABLE => status(Tone::Warning, "Fajl je prevelik za uređivanje u programu."),
            Some(t) => {
                clear();
                page(|c| c.set_input(t.into()));
                status(Tone::Info, "Tekst je prebačen u uređivač. Pri snimanju se koristi UTF-8.");
            }
            None => {}
        }
    });
    c.on_toggle_step(|id, on| {
        with(|a| a.settings.set_step(&a.engine.clone(), &id, on));
        invalidate_result();
        save_settings();
        show_steps();
    });
    c.on_move_step(|i, up| {
        with(|a| a.settings.move_step(i as usize, up));
        invalidate_result();
        save_settings();
        show_steps();
    });
}

pub fn show_steps() {
    let steps: Vec<Step> = with(|a| {
        let name = |id: &str| a.engine.transforms().find(|t| t.id == id).map(|t| t.name.clone()).unwrap_or_default();
        a.settings
            .pipeline
            .iter()
            .map(|s| Step { id: (&s.id).into(), name: name(&s.id).into(), enabled: s.enabled })
            .collect()
    });
    let active: Vec<&str> = steps.iter().filter(|s| s.enabled).map(|s| s.name.as_str()).collect();
    let text = if active.is_empty() { "nijedna (izaberi ih na stranici Konverzija)".into() } else { active.join(", zatim ") };
    ui().global::<Batch>().set_steps(text.into());
    page(|c| c.set_steps(model(steps)));
}

fn invalidate_result() {
    if page(|c| c.get_has_result() || c.get_busy()) {
        reset_result();
        if page(|c| c.get_file_mode()) {
            page(|c| c.set_only_changed(false));
            show_lines();
        }
        status(Tone::Warning, "Ulaz ili transformacije su promenjeni. Ponovi konverziju.");
    }
}

fn reset_result() {
    review::close();
    with(|a| {
        a.convert.result = None;
        a.convert.generation += 1;
    });
    page(|c| {
        c.set_busy(false);
        c.set_compare(false);
        c.set_lines(model([]));
        c.set_has_result(false);
        c.set_output("".into());
        c.set_summary("".into());
        c.set_uncertain(model([]));
    });
}

fn clear() {
    with(|a| a.convert.file = None);
    reset_result();
    page(|c| {
        c.set_file_mode(false);
        c.set_input("".into());
        c.set_filter("".into());
        c.set_only_changed(false);
    });
    status(Tone::Info, "Obrisano.");
}

fn open() {
    let extensions = text_extensions();
    let dialog = dialog().set_title("Otvori fajl").add_filter("Tekst, titlovi i arhive", &extensions).add_filter("Svi fajlovi", &["*"]);
    let _ = slint::spawn_local(async move {
        if let Some(f) = dialog.pick_file().await {
            open_paths(vec![f.path().into()]);
        }
    });
}

pub fn load(path: PathBuf, forced: Option<Encoding>) {
    let doc = match Document::read(&path, forced) {
        Ok(d) => d,
        Err(e) => return status(Tone::Error, format!("{}: {e}", file_name(&path))),
    };
    remember_dir(&path);
    let name = file_name(&path);
    let encoding = doc.encoding;
    with(|a| a.convert.file = Some(OpenFile { path, doc }));
    reset_result();
    page(|c| {
        c.set_file_name(name.as_str().into());
        c.set_encoding_index(Encoding::ALL.iter().position(|e| *e == encoding).unwrap_or(0) as i32);
        c.set_filter("".into());
        c.set_only_changed(false);
        c.set_file_mode(true);
    });
    show_lines();
    status(Tone::Info, format!("Otvoren je {name} ({encoding})."));
}

fn run() {
    let (ids, engine) = with(|a| (a.settings.active_steps(), a.engine.clone()));
    if ids.is_empty() {
        return status(Tone::Warning, "Izaberi bar jednu transformaciju.");
    }
    let typed = page(|c| c.get_input().to_string());
    let (text, format) = with(|a| match &a.convert.file {
        Some(f) => (f.doc.text.clone(), a.engine.format_of(&f.path)),
        // I nalepljeni titlovi moraju da sačuvaju vremena.
        None if jezicar_core::subtitles::count(&typed) > 0 => (typed, Format::Subtitles),
        None => (typed, Format::Text),
    });
    if text.trim().is_empty() {
        return status(Tone::Warning, "Nema teksta za konverziju.");
    }
    let generation = with(|a| {
        a.convert.generation += 1;
        a.convert.generation
    });
    page(|c| c.set_busy(true));
    std::thread::spawn(move || {
        let result = engine.run(&text, format, &ids);
        let _ = slint::invoke_from_event_loop(move || finished(generation, result));
    });
}

/// Šalje izvorni tekst u pregled nepoznatih reči.
fn unknown_words() {
    let typed = page(|c| c.get_input().to_string());
    let (text, format, name) = with(|a| match &a.convert.file {
        Some(f) => (f.doc.text.clone(), a.engine.format_of(&f.path), file_name(&f.path)),
        None if jezicar_core::subtitles::count(&typed) > 0 => (typed, Format::Subtitles, "Uneti tekst".into()),
        None => (typed, Format::Text, "Uneti tekst".into()),
    });
    crate::batch::review_text(text, format, name);
}

fn finished(generation: u64, result: Result<Output, String>) {
    if with(|a| a.convert.generation) != generation {
        return;
    }
    page(|c| c.set_busy(false));
    let out = match result {
        Ok(o) => o,
        Err(e) => return status(Tone::Error, e),
    };
    let uncertain = out.stats.ambiguous();
    let mut summary = format!("Zamena: {}", out.stats.replaced);
    if out.stats.blacklisted > 0 {
        summary += &format!("\nSačuvano zbog blackliste: {}", out.stats.blacklisted);
    }
    if !uncertain.is_empty() {
        summary += &format!("\nNesigurnih reči: {}", uncertain.len());
    }
    let rows: Vec<Uncertain> = uncertain
        .iter()
        .map(|u| Uncertain {
            word: (&u.word).into(),
            used: (&u.used).into(),
            others: u.options.iter().filter(|o| **o != u.used).cloned().collect::<Vec<_>>().join(", ").into(),
            count: u.count as i32,
        })
        .collect();
    page(|c| {
        c.set_summary(summary.into());
        c.set_uncertain(model(rows));
        c.set_has_result(true);
        if !c.get_file_mode() {
            c.set_compare(true);
            c.set_output(out.text.as_str().into());
        }
    });
    let message = if out.stats.replaced == 0 {
        "Gotovo, ali nijedna reč nije promenjena."
    } else {
        "Konverzija je gotova."
    };
    with(|a| a.convert.result = Some(out.text));
    show_lines();
    status(if out.stats.replaced == 0 { Tone::Warning } else { Tone::Good }, message);
}

/// Redovi za uporedni prikaz fajla, uz filter i „samo izmenjeni”.
fn show_lines() {
    review::close();
    let (only_changed, filter) = page(|c| (c.get_only_changed(), c.get_filter().to_lowercase()));
    let input = page(|c| c.get_compare().then(|| c.get_input()));
    let Some((rows, info)) = with(|a| {
        let before = a.convert.file.as_ref().map(|f| f.doc.text.as_str()).or(input.as_deref())?;
        let after = a.convert.result.as_deref();
        let mut after_lines = after.unwrap_or("").lines();
        let (mut total, mut changed) = (0, 0);
        let mut rows = Vec::new();
        for (i, line) in before.lines().enumerate() {
            let new = after_lines.next().unwrap_or("");
            let differs = after.is_some() && new != line;
            total += 1;
            changed += differs as usize;
            let hit = filter.is_empty() || line.to_lowercase().contains(&filter) || new.to_lowercase().contains(&filter);
            if hit && (differs || !only_changed) {
                rows.push(LineRow {
                    number: (i + 1).to_string().into(), before: line.into(), after: new.into(), changed: differs,
                });
            }
        }
        let mut info = format!("Redova: {total}");
        if after.is_some() {
            info += &format!(", izmenjenih: {changed}");
        }
        if rows.len() != total {
            info += &format!(", prikazano: {}", rows.len());
        }
        Some((rows, info))
    }) else {
        return;
    };
    page(|c| {
        c.set_lines(model(rows));
        c.set_lines_info(info.into());
    });
}

fn save() {
    let Some(text) = with(|a| a.convert.result.clone()) else { return };
    let (name, original) = with(|a| match &a.convert.file {
        Some(f) => (file_name(&batch::target_path(&f.path, None, &a.settings.batch_suffix)), f.doc.encoding),
        None => ("rezultat.txt".into(), Encoding::Utf8),
    });
    let dialog = dialog().set_title("Sačuvaj rezultat").set_file_name(name);
    let _ = slint::spawn_local(async move {
        let Some(target) = dialog.save_file().await else { return };
        save_to(target.path().into(), &text, original);
    });
}

fn save_to(path: PathBuf, text: &str, original: Encoding) {
    let encoded = with(|a| batch::encode_for_saving(text, original, &a.settings));
    let (bytes, encoding, fell_back) = match encoded {
        Ok(v) => v,
        Err(e) => return status(Tone::Error, format!("Nije sačuvano: {e}")),
    };
    if let Err(e) = storage::write_atomic(&path, &bytes) {
        return status(Tone::Error, format!("Nije sačuvano: {e}"));
    }
    remember_dir(&path);
    if fell_back {
        status(Tone::Warning, format!("Sačuvano kao UTF-8, jer tekst ne staje u traženi enkoding: {}", path.display()));
    } else {
        status(Tone::Good, format!("Sačuvano ({encoding}): {}", path.display()));
    }
}

fn repair() {
    let typed = page(|c| c.get_input().to_string());
    let fixed = with(|a| match &mut a.convert.file {
        Some(f) => encoding::repair(&f.doc.text).map(|t| f.doc.text = t).map(|_| None),
        None => encoding::repair(&typed).map(Some),
    });
    match fixed {
        None => status(Tone::Info, "Tekst izgleda ispravno, nema šta da se popravi."),
        Some(text) => {
            reset_result();
            if let Some(t) = text {
                page(|c| c.set_input(t.into()));
            }
            show_lines();
            status(Tone::Good, "Kvačice su popravljene. Proveri tekst pre konverzije.");
        }
    }
}

/// Pozicije pogodaka u bajtovima, bez razlike između malih i velikih slova.
fn matches(text: &str, query: &str) -> Vec<(usize, usize)> {
    let fold = |c: char| c.to_lowercase().next().unwrap_or(c);
    let q: Vec<char> = query.chars().map(fold).collect();
    let chars: Vec<(usize, char)> = text.char_indices().map(|(i, c)| (i, fold(c))).collect();
    let mut out = Vec::new();
    let mut i = 0;
    while !q.is_empty() && i + q.len() <= chars.len() {
        if chars[i..i + q.len()].iter().map(|c| c.1).eq(q.iter().copied()) {
            let end = chars.get(i + q.len()).map(|c| c.0).unwrap_or(text.len());
            out.push((chars[i].0, end));
            i += q.len();
        } else {
            i += 1;
        }
    }
    out
}

fn find_next() {
    let (text, query, from) = page(|c| (c.get_input(), c.get_filter(), c.get_selection_end() as usize));
    let found = matches(&text, &query);
    let Some(at) = found.iter().position(|m| m.0 >= from).or(if found.is_empty() { None } else { Some(0) }) else {
        return status(Tone::Info, "Nije pronađeno.");
    };
    page(|c| {
        c.set_selection_start(found[at].0 as i32);
        c.set_selection_end(found[at].1 as i32);
        c.set_selection_count(c.get_selection_count() + 1);
    });
    status(Tone::Info, format!("Pogodak {} od {}.", at + 1, found.len()));
}

fn replace_all() {
    let (text, query, with_text) = page(|c| (c.get_input(), c.get_filter(), c.get_replace_with()));
    let found = matches(&text, &query);
    if found.is_empty() {
        return status(Tone::Info, "Nije pronađeno.");
    }
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for (a, b) in &found {
        out.push_str(&text[last..*a]);
        out.push_str(&with_text);
        last = *b;
    }
    out.push_str(&text[last..]);
    invalidate_result();
    page(|c| c.set_input(out.into()));
    status(Tone::Good, format!("Zamenjeno: {}.", found.len()));
}

#[cfg(test)]
mod tests {
    use super::matches;

    #[test]
    fn finds_without_case_and_handles_multibyte() {
        assert_eq!(matches("Čaša čaša", "ČA"), [(0, 3), (7, 10)]);
        assert_eq!(matches("aaa", "aa"), [(0, 2)]);
        assert!(matches("abc", "").is_empty());
    }
}
