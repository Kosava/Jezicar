//! Stranica Rečnici.

use crate::{app::*, *};
use jezicar_core::dictionary::Database;
use slint::ComponentHandle;
use std::sync::Arc;

const SHOWN: usize = 500;

pub fn connect(window: &AppWindow) {
    let d = window.global::<Dictionary>();
    d.on_refresh(refresh);
    d.on_add(|| {
        let ui = ui();
        let d = ui.global::<Dictionary>();
        let (left, right) = (d.get_new_left(), d.get_new_right());
        if change(|db| db.add(&left, &right)) {
            d.set_new_left("".into());
            d.set_new_right("".into());
            status(Tone::Good, format!("Dodato: {left} → {right}"));
        }
    });
    d.on_remove(|l, r| {
        if change(|db| db.remove(&l, &r)) {
            status(Tone::Info, format!("Uklonjeno: {l} → {r}"));
        }
    });
    d.on_block(|| {
        let ui = ui();
        let d = ui.global::<Dictionary>();
        let word = d.get_new_blocked();
        if change(|db| db.blacklist_add(&word)) {
            d.set_new_blocked("".into());
            status(Tone::Good, format!("„{word}” se više neće menjati u ovoj bazi."));
        }
    });
    d.on_unblock(|w| {
        if change(|db| db.blacklist_remove(&w)) {
            status(Tone::Info, format!("„{w}” više nije na blacklisti."));
        }
    });
}

fn change(edit: impl FnOnce(&mut Database) -> Result<(), String>) -> bool {
    let index = ui().global::<Dictionary>().get_current() as usize;
    let result = with(|a| {
        let id = a.engine.databases().get(index).map(|d| d.id.clone()).ok_or("Baza nije izabrana")?;
        edit(Arc::make_mut(&mut a.engine).database_mut(&id).ok_or("Baza nije izabrana")?)
    });
    let ok = report(result);
    refresh();
    ok
}

pub fn show_names() {
    let ui = ui();
    let d = ui.global::<Dictionary>();
    let names: Vec<slint::SharedString> = with(|a| a.engine.databases().iter().map(|d| (&d.name).into()).collect());
    if d.get_current() as usize >= names.len() {
        d.set_current(0);
    }
    d.set_names(model(names));
    refresh();
}

fn refresh() {
    let ui = ui();
    let d = ui.global::<Dictionary>();
    let (index, query) = (d.get_current() as usize, d.get_query());
    with(|a| {
        let Some(db) = a.engine.databases().get(index) else { return };
        let (rows, total) = db.search(&query, SHOWN);
        d.set_has_pairs(db.has_pairs());
        d.set_left_name((&db.left).into());
        d.set_right_name((&db.right).into());
        d.set_rows_info(if total > rows.len() {
            format!("Prikazano prvih {} od {total}. Upiši reč za pretragu.", rows.len()).into()
        } else {
            format!("Parova: {total}").into()
        });
        d.set_rows(model(rows.iter().map(|r| PairRow { left: (&r.left).into(), right: (&r.right).into(), user: r.user })));
        d.set_blacklist(model(db.blacklist().iter().map(|w| w.into())));
    });
}
