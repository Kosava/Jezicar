//! Pregled jednog reda. Tekst, rečnik i predlozi su tri odvojena sloja.
use crate::{app::*, *};
use jezicar_core::{dictionary::Direction, review as data, script, storage};
use slint::{ComponentHandle, Model};
use std::{
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
};

fn path() -> PathBuf {
    with(|a| a.paths.data.join("predlozi.tsv"))
}

pub fn close() {
    let window = ui();
    let r = window.global::<Review>();
    r.set_row(-1);
    r.set_current(-1);
    r.set_words(model([]));
    r.set_source("".into());
    r.set_replacement("".into());
}

fn inspect(index: i32) {
    if index < 0 {
        return close();
    }
    let window = ui();
    let c = window.global::<Convert>();
    let Some(line) = c.get_lines().row_data(index as usize) else {
        return;
    };
    let r = window.global::<Review>();
    let result = if c.get_has_result() {
        &line.after
    } else {
        &line.before
    };
    let engine = with(|a| a.engine.clone());
    let mut changes = data::changes(&line.before, result);
    if r.get_only_edits() {
        changes.retain(|x| x.before != x.after);
    }
    let words: Vec<_> = changes
        .into_iter()
        .map(|x| {
            let key = script::to_latin(&x.before)
                .unwrap_or_else(|| x.before.clone())
                .to_lowercase();
            let known = key.is_empty()
                || engine
                    .databases()
                    .iter()
                    .filter(|d| matches!(d.id.as_str(), "leksika" | "dijalekat"))
                    .any(|db| {
                        db.lookup(&key, Direction::LeftToRight).is_some()
                            || db.lookup(&key, Direction::RightToLeft).is_some()
                    });
            ReviewWord {
                changed: x.before != x.after,
                known,
                original: x.before.into(),
                result: x.after.into(),
            }
        })
        .collect();
    let first = words.iter().position(|w| w.changed).unwrap_or(0);
    r.set_number(line.number);
    r.set_row(index);
    r.set_words(model(words));
    choose(first as i32);
}

fn choose(index: i32) {
    let window = ui();
    let r = window.global::<Review>();
    if let Some(item) = r.get_words().row_data(index as usize) {
        let key = item.original.to_lowercase();
        let saved = data::proposals(&path()).unwrap_or_default().remove(&key);
        let value = saved.unwrap_or_else(|| {
            if item.changed {
                item.result.to_string()
            } else {
                String::new()
            }
        });
        r.set_current(index);
        r.set_source(item.original);
        r.set_replacement(value.into());
    } else if r.get_words().row_count() == 0 {
        r.set_current(-1);
        r.set_source("".into());
        r.set_replacement("".into());
    }
    r.set_focus_request(r.get_focus_request().wrapping_add(1));
}

/// Otvara reč na Hrvatskom jezičnom portalu.
pub fn online(input: &str) {
    let word = script::to_latin(input.trim())
        .unwrap_or_else(|| input.trim().to_owned())
        .to_lowercase();
    if word.is_empty() || word.chars().count() > 64 || !word.chars().all(char::is_alphabetic) {
        return status(Tone::Warning, "Za onlajn proveru izaberi jednu reč.");
    }
    // HJP prihvata POST. Lokalni obrazac sadrži samo proverenu reč bez ostatka reda.
    let html = format!(
        r#"<!doctype html><html lang="sr-Latn"><meta charset="utf-8">
<meta name="referrer" content="no-referrer"><title>Jezičar · Rečnik</title>
<form method="post" action="https://hjp.znanje.hr/index.php?show=search">
<input name="word" value="{word}"><input type="hidden" name="search" value="Pretraga">
<button>Potraži na Hrvatskom jezičnom portalu</button></form>
<script>document.forms[0].submit()</script></html>"#
    );
    std::thread::spawn(move || {
        let result = (|| -> std::io::Result<()> {
            let dir = tempfile::tempdir()?;
            let form = dir.path().join("recnik.html");
            std::fs::write(&form, html)?;
            let ok = Command::new("xdg-open").arg(&form).status()?.success();
            if !ok {
                return Err(std::io::Error::other("Pregledač nije pokrenut."));
            }
            std::thread::sleep(std::time::Duration::from_secs(45));
            drop(dir);
            Ok(())
        })();
        if let Err(e) = result {
            let _ = slint::invoke_from_event_loop(move || status(Tone::Error, e.to_string()));
        }
    });
}

fn export_file() {
    let entries = match data::proposals(&path()) {
        Ok(v) => v,
        Err(e) => return status(Tone::Error, e),
    };
    let table = data::table(&entries);
    let dialog = dialog()
        .set_title("Izvezi samo predloge")
        .add_filter("TSV", &["tsv"])
        .set_file_name("jezicar-predlozi.tsv");
    let _ = slint::spawn_local(async move {
        let Some(file) = dialog.save_file().await else {
            return;
        };
        let target = file.path();
        if !target
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("tsv"))
        {
            return status(Tone::Warning, "Za predloge koristi nastavak .tsv.");
        }
        match storage::write_atomic(target, table.as_bytes()) {
            Ok(()) => status(Tone::Good, format!("Sačuvano u {}", target.display())),
            Err(e) => status(Tone::Error, e.to_string()),
        }
    });
}

fn send(url: &str, body: &str) -> Result<(), String> {
    let mut child = Command::new("curl")
        .args([
            "--disable",
            "--silent",
            "--proto",
            "=https",
            "--max-time",
            "25",
            "--output",
            "/dev/null",
            "--write-out",
            "%{http_code}",
            "--header",
            "Content-Type: text/tab-separated-values; charset=utf-8",
            "--data-binary",
            "@-",
            "--globoff",
            "--url",
            url,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let sent = child.stdin.take().unwrap().write_all(body.as_bytes());
    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    if sent.is_ok()
        && output.status.success()
        && matches!(output.stdout.as_slice(), b"200" | b"201" | b"202" | b"204")
    {
        Ok(())
    } else {
        Err("Slanje nije potvrđeno. Predlozi su ostali na računaru.".into())
    }
}

fn upload() {
    let cfg = with(|a| a.paths.config.join("predlozi-url.txt"));
    let url = std::fs::read_to_string(&cfg)
        .unwrap_or_default()
        .trim()
        .to_string();
    if !url.starts_with("https://")
        || url.contains(['@', '?', '#'])
        || url.chars().any(char::is_whitespace)
    {
        return status(
            Tone::Warning,
            format!(
                "Server nije podešen. Izvezi TSV ili upiši HTTPS adresu u {}",
                cfg.display()
            ),
        );
    }
    let entries = match data::proposals(&path()) {
        Ok(v) => v,
        Err(e) => return status(Tone::Error, e),
    };
    let body = data::table(&entries);
    ask(
        &format!(
            "Poslati sve predloge ({}) na {}? Šalju se samo parovi reči, bez titlova i imena fajlova.",
            entries.len(),
            url
        ),
        move || {
            ui().global::<Review>().set_uploading(true);
            std::thread::spawn(move || {
                let sent = send(&url, &body);
                let _ = slint::invoke_from_event_loop(move || {
                    ui().global::<Review>().set_uploading(false);
                    match sent {
                        Ok(()) => status(Tone::Good, "Server je primio predloge."),
                        Err(e) => status(Tone::Error, e),
                    }
                });
            });
        },
    );
}

pub fn connect(window: &AppWindow) {
    let r = window.global::<Review>();
    r.set_saved(
        data::proposals(&path())
            .map(|m| m.len() as i32)
            .unwrap_or_default(),
    );
    r.on_inspect(inspect);
    r.on_choose(choose);
    r.on_online(|| online(&ui().global::<Review>().get_source()));
    r.on_export_file(export_file);
    r.on_upload(upload);
    r.on_propose(|save| {
        let window = ui();
        let r = window.global::<Review>();
        let key = r.get_source();
        let target = r.get_replacement();
        match data::update(&path(), &key, save.then_some(target.as_str())) {
            Ok(n) => {
                r.set_saved(n as i32);
                if !save {
                    r.set_replacement("".into());
                }
                status(
                    Tone::Good,
                    if save {
                        "Predlog je sačuvan samo na ovom računaru."
                    } else {
                        "Predlog je uklonjen."
                    },
                );
            }
            Err(e) => status(Tone::Error, e),
        }
    });
    r.on_personal(|| {
        let w = ui();
        let r = w.global::<Review>();
        let d = w.global::<Dictionary>();
        let index = with(|a| {
            a.engine
                .databases()
                .iter()
                .position(|db| db.id == "leksika")
                .unwrap_or(0)
        });
        d.set_current(index as i32);
        d.set_query(r.get_source());
        d.set_new_left(r.get_source());
        d.set_new_right(r.get_replacement());
        d.invoke_refresh();
        w.set_page(1);
    });
}
