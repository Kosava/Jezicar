//! Stranica Podešavanja. Svaka promena se odmah primenjuje i čuva.

use crate::{app::*, *};
use jezicar_core::{plugins, settings::Theme, Encoding};
use slint::ComponentHandle;

pub fn connect(window: &AppWindow) {
    let p = window.global::<Prefs>();
    let names = std::iter::once("Kao original").chain(Encoding::ALL.iter().map(|e| e.name()));
    p.set_encodings(model(names.map(Into::into)));
    with(|a| {
        let s = &a.settings;
        p.set_theme(s.theme as i32);
        p.set_font_size(s.font_size as i32);
        p.set_confirm_clear(s.confirm_clear);
        p.set_encoding(s.output_encoding.and_then(|e| Encoding::ALL.iter().position(|x| *x == e)).map_or(0, |i| i as i32 + 1));
        p.set_fallback(s.fallback_utf8);
        p.set_suffix((&s.batch_suffix).into());
        p.set_data_dir(a.paths.data.display().to_string().into());
    });
    apply(window);

    p.on_changed(|| {
        let ui = ui();
        let p = ui.global::<Prefs>();
        with(|a| {
            let s = &mut a.settings;
            s.theme = [Theme::System, Theme::Light, Theme::Dark][p.get_theme().clamp(0, 2) as usize];
            s.font_size = p.get_font_size().clamp(9, 32) as u32;
            s.confirm_clear = p.get_confirm_clear();
            s.output_encoding = (p.get_encoding() as usize).checked_sub(1).and_then(|i| Encoding::ALL.get(i).copied());
            s.fallback_utf8 = p.get_fallback();
            s.batch_suffix = p.get_suffix().trim().into();
        });
        apply(&ui);
        save_settings();
    });
    p.on_open_dictionaries(|| ui().set_page(1));
    p.on_add_plugin(|| {
        let dialog = dialog().set_title("Izaberi folder dodatka");
        let _ = slint::spawn_local(async move {
            let Some(folder) = dialog.pick_folder().await else { return };
            let dir = with(|a| plugins::dir(&a.paths));
            match plugins::install(folder.path(), &dir) {
                Ok(p) => {
                    after_change();
                    status(Tone::Good, format!("Instaliran je dodatak „{}”.", p.manifest.name));
                }
                Err(e) => status(Tone::Error, format!("Dodatak nije instaliran: {e}")),
            }
        });
    });
    p.on_toggle_plugin(|id, on| {
        with(|a| {
            a.settings.disabled_plugins.retain(|p| *p != id.as_str());
            if !on {
                a.settings.disabled_plugins.push(id.into());
            }
        });
        after_change();
    });
    p.on_remove_plugin(|id| {
        ask(&format!("Ukloniti dodatak „{id}”? Tvoje reči i blacklista za njega ostaju sačuvane."), move || {
            if report(with(|a| plugins::uninstall(&id, &plugins::dir(&a.paths)))) {
                after_change();
                status(Tone::Info, "Dodatak je uklonjen.");
            }
        });
    });
}

fn apply(ui: &AppWindow) {
    let p = ui.global::<Prefs>();
    ui.invoke_apply_theme(p.get_theme());
    ui.global::<Look>().set_text_size(p.get_font_size() as f32);
}

fn after_change() {
    let warnings = reload_engine();
    save_settings();
    if !warnings.is_empty() {
        status(Tone::Warning, warnings.join("  |  "));
    }
}

pub fn show_plugins() {
    let rows: Vec<PluginRow> = with(|a| {
        let (found, _) = plugins::discover(&plugins::dir(&a.paths));
        found
            .iter()
            .map(|p| PluginRow {
                id: (&p.manifest.id).into(),
                name: (&p.manifest.name).into(),
                info: format!("{}  {}", p.manifest.version, p.manifest.description).trim().into(),
                enabled: !a.settings.disabled_plugins.contains(&p.manifest.id),
            })
            .collect()
    });
    ui().global::<Prefs>().set_plugins(model(rows));
}
