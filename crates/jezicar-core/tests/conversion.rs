use jezicar_core::{batch, encoding, settings::Settings, storage::Paths, Document, Encoding, Engine, Format};
use std::fs;

/// Jedno učitavanje baza za sve testove.
fn engine() -> &'static Engine {
    static ENGINE: std::sync::OnceLock<Engine> = std::sync::OnceLock::new();
    ENGINE.get_or_init(Engine::builtin)
}

fn run(text: &str, ids: &[&str]) -> String {
    let ids: Vec<String> = ids.iter().map(|s| s.to_string()).collect();
    engine().run(text, Format::Text, &ids).unwrap().text
}

fn srt(text: &str, ids: &[&str]) -> String {
    let ids: Vec<String> = ids.iter().map(|s| s.to_string()).collect();
    engine().run(text, Format::Subtitles, &ids).unwrap().text
}

#[test]
fn everyday_ijekavian_to_ekavian() {
    for (from, to) in [
        ("Dijete i djeca su u nedjelju jeli hljeb.", "Dete i deca su u nedelju jeli hleb."),
        ("Djevojčica je lijepa, cijena je visoka.", "Devojčica je lepa, cena je visoka."),
        ("Prije mnogo vremena, u ponedjeljak, umrijeti.", "Pre mnogo vremena, u ponedeljak, umreti."),
        ("Vidio sam čovjeka gdje sjedi i pjeva.", "Video sam čoveka gde sedi i peva."),
        ("Htio je razumjeti svijet, ali nije uspio.", "Hteo je razumeti svet, ali nije uspeo."),
        ("Najljepše mjesto na svijetu je ovdje!", "Najlepše mesto na svetu je ovde!"),
        ("Ne smije ući. On se smije.", "Ne sme ući. On se smeje."),
        ("Vjerujem da ćemo riješiti ovaj slučaj.", "Verujem da ćemo rešiti ovaj slučaj."),
        ("Predsjednik je donio rješenje prije sjednice.", "Predsednik je doneo rešenje pre sednice."),
        ("Voljela bih mlijeko i svježe cvijeće.", "Volela bih mleko i sveže cveće."),
        ("Živjeli su dvije godine na sjeveru Njemačke.", "Živeli su dve godine na severu Nemačke."),
        ("Osjećam se loše, trebam savjet liječnika.", "Osećam se loše, trebam savet liječnika."),
    ] {
        assert_eq!(run(from, &["ije_eka"]), to);
    }
}

#[test]
fn everyday_ekavian_to_ijekavian() {
    for (from, to) in [
        ("Deca i dete su lepi u nedelju.", "Djeca i dijete su lijepi u nedjelju."),
        ("Cena hleba je visoka.", "Cijena hljeba je visoka."),
        ("Prvo treba kupiti mleko u septembru.", "Prvo treba kupiti mlijeko u septembru."),
        ("Delovao je umorno.", "Djelovao je umorno."),
        ("Avion je sleteo u aprilu.", "Avion je sletio u aprilu."),
        ("Moram baciti smeće.", "Moram baciti smeće."),
    ] {
        assert_eq!(run(from, &["eka_ije"]), to);
    }
}

#[test]
fn words_without_yat_never_change() {
    let text = "Baterije, genije, nije, prijatelj, Marija, linije, pije, bije, partije, njega, dobije, historija, \
                Azije, kopije, serije, objekat, objava, injekcija, subjekat, zanimanje, imanje, jesen, jezero.";
    assert_eq!(run(text, &["ije_eka"]), text);
    let text = "Greška, sreća, potreba, vremena, meso, ime, sebe, treba, veče, pesnica, led, red, rečenica, sve, dobre.";
    assert_eq!(run(text, &["eka_ije"]), text);
}

#[test]
fn script_change_does_not_touch_words() {
    // Stari normalizer je ovde menjao posle → poslije i pasoš → putovnica.
    assert_eq!(run("Posle posla sam uzeo pasoš.", &["lat_cyr"]), "После посла сам узео пасош.");
    assert_eq!(run("Trup aviona", &["lat_cyr"]), "Труп авиона");
}

#[test]
fn cyrillic_text_is_converted_in_place() {
    assert_eq!(run("Лијепо вријеме, ЂАЦИ!", &["ije_eka"]), "Лепо време, ЂАЦИ!");
    assert_eq!(run("Лијепо вријеме", &["ije_eka", "cyr_lat"]), "Lepo vreme");
    assert_eq!(run("Лијепо вријеме", &["cyr_lat", "ije_eka"]), "Lepo vreme");
}

#[test]
fn croatian_words_only_when_asked() {
    let text = "U travnju prije tjedan dana je kasnio vlak.";
    assert_eq!(run(text, &["ije_eka"]), "U travnju pre tjedan dana je kasnio vlak.");
    assert_eq!(run(text, &["hr_sr", "ije_eka"]), "U aprilu pre nedelju dana je kasnio voz.");
    assert_eq!(run("ZRAK i Zrak", &["hr_sr"]), "VAZDUH i Vazduh");
}

#[test]
fn case_is_kept() {
    assert_eq!(run("LIJEPO Lijepo lijepo", &["ije_eka"]), "LEPO Lepo lepo");
}

#[test]
fn opposite_directions_are_refused() {
    let e = Engine::builtin();
    assert!(e.run("x", Format::Text, &["ije_eka".into(), "eka_ije".into()]).is_err());
    assert!(e.run("x", Format::Text, &["nepoznato".into()]).is_err());
}

#[test]
fn blacklist_has_absolute_priority() {
    let mut e = Engine::builtin();
    e.database_mut("dijalekat").unwrap().blacklist_add("lijepo").unwrap();
    e.database_mut("pismo").unwrap().blacklist_add("online").unwrap();
    let out = e.run("Lijepo vrijeme, лијепо", Format::Text, &["ije_eka".into()]).unwrap();
    assert_eq!(out.text, "Lijepo vreme, лијепо");
    assert_eq!(out.stats.blacklisted, 2);
    assert_eq!(e.run("Online kurs", Format::Text, &["lat_cyr".into()]).unwrap().text, "Online курс");
}

#[test]
fn uncertain_words_are_reported() {
    let out = Engine::builtin().run("Ceo svet i svet.", Format::Text, &["eka_ije".into()]).unwrap();
    assert_eq!(out.text, "Cio svijet i svijet.");
    let a = out.stats.ambiguous();
    let svet = a.iter().find(|a| a.word == "svet").unwrap();
    assert_eq!((svet.count, svet.used.as_str()), (2, "svijet"));
}

#[test]
fn subtitles_lose_nothing() {
    let input = "\u{feff}1\r\n00:00:01.000 --> 00:00:02.000\r\n<i>Lijepo</i>\r\n\r\n2\r\n00:00:03,000 --> 00:00:04,000 X1:10 X2:20\r\n\
                 {\\an8}Prije\r\n\r\ndio poslije praznog reda\r\n\r\n3\r\n0:00:05,000 --> 0:00:06,000\r\n1984\r\n\r\n\r\nGdje?";
    let expected = input.replace("Lijepo", "Lepo").replace("Prije", "Pre").replace("dio poslije", "deo posle").replace("Gdje", "Gde");
    assert_eq!(srt(input, &["ije_eka"]), expected);
}

#[test]
fn markup_survives_script_change() {
    assert_eq!(
        srt("1\n00:00:01,000 --> 00:00:02,000\n<i>Zdravo</i> {\\an8}http://a.rs\n", &["lat_cyr"]),
        "1\n00:00:01,000 --> 00:00:02,000\n<i>Здраво</i> {\\an8}http://a.rs\n"
    );
}

#[test]
fn files_keep_encoding_and_original_is_safe() {
    let dir = std::env::temp_dir().join(format!("jezicar-batch-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let src = dir.join("film.srt");
    let text = "1\r\n00:00:01,000 --> 00:00:02,000\r\nČeka đake, lijepo šuti žaba.\r\n";
    fs::write(&src, encoding::encode(text, Encoding::Windows1250).unwrap()).unwrap();
    let before = fs::read(&src).unwrap();

    let engine = Engine::builtin();
    let mut s = Settings::default();
    s.sync_pipeline(&engine);
    let r = batch::convert_file(&engine, &s, &src, None).unwrap();
    assert_eq!(r.encoding, Encoding::Windows1250);
    assert_eq!(r.target, dir.join("film_konvertovano.srt"));
    assert_eq!(Document::read(&r.target, None).unwrap().text, text.replace("lijepo", "lepo"));

    // Ćirilica ne staje u Windows-1250.
    s.set_step(&engine, "lat_cyr", true);
    let r = batch::convert_file(&engine, &s, &src, None).unwrap();
    assert!(r.fell_back);
    assert_eq!(r.target, dir.join("film_konvertovano_2.srt"));
    s.fallback_utf8 = false;
    assert!(batch::convert_file(&engine, &s, &src, None).is_err());
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 3, "neuspeh ne sme da ostavi nov fajl");
    assert_eq!(fs::read(&src).unwrap(), before);
    assert!(batch::convert_file(&engine, &s, &dir, None).is_err(), "folder nije fajl");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn plugins_add_transforms_and_extensions() {
    let root = std::env::temp_dir().join(format!("jezicar-plug-{}", std::process::id()));
    let paths = Paths::at(&root);
    let example = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dodaci/sr-en");
    let dir = jezicar_core::plugins::dir(&paths);
    jezicar_core::plugins::install(&example, &dir).unwrap();
    assert!(jezicar_core::plugins::install(&example, &dir).is_err());

    let (e, w) = Engine::load(&paths, &[]);
    assert!(w.is_empty(), "{w:?}");
    assert_eq!(e.run("Dobro jutro", Format::Text, &["sr-en:napred".into()]).unwrap().text, "Good morning");
    let mut s = Settings::default();
    s.sync_pipeline(&e);
    assert!(s.pipeline.iter().any(|p| p.id == "sr-en:nazad"));
    let (e, _) = Engine::load(&paths, &["sr-en".into()]);
    s.sync_pipeline(&e);
    assert!(!s.pipeline.iter().any(|p| p.id.starts_with("sr-en")));
    jezicar_core::plugins::uninstall("sr-en", &dir).unwrap();
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn thousands_of_subtitles_are_fast() {
    let text: String =
        (1..=5000).map(|i| format!("{i}\n00:00:01,000 --> 00:00:02,000\nLijepo vrijeme danas, zar ne {i}?\n\n")).collect();
    let e = Engine::builtin();
    let t = std::time::Instant::now();
    e.run(&text, Format::Subtitles, &["ije_eka".into(), "lat_cyr".into()]).unwrap();
    assert!(t.elapsed().as_secs() < 2, "{:?}", t.elapsed());
}

#[test]
fn phrase_spacing_and_context() {
    assert_eq!(run("On se  smije. Ne smije se smijati.", &["ije_eka"]), "On se  smeje. Ne sme se smejati.");
    assert_eq!(run("Novi tjedan počinje.", &["hr_sr"]), "Nova nedelja počinje.");
    assert_eq!(run("Он се\tсмије.", &["ije_eka"]), "Он се\tсмеје.");
}

#[test]
fn phrases_stay_inside_subtitle_cues() {
    let input = "1\r\n00:00:01,000 --> 00:00:02,000\r\nOn se\r\n  smije.\r\n";
    assert_eq!(srt(input, &["ije_eka"]), input.replace("smije", "smeje"));
    assert_eq!(srt("On se\n\nsmije.", &["ije_eka"]), "On se\n\nsme.");
    assert_eq!(run("On se\nsmije.", &["ije_eka"]), "On se\nsme.");
}

#[test]
fn film_vocabulary_in_both_step_orders() {
    let input = "Žuti tisak, zlonamjerni, ispovijed, u omjeru 2:1.\nPretjerivala je. Ispovjedaonica, rublje, uspješnicom.";
    let expected = "Žuta štampa, zlonamerni, ispovest, u odnosu 2:1.\nPreterivala je. Ispovedaonica, veš, hitom.";
    for steps in [["hr_sr", "ije_eka"], ["ije_eka", "hr_sr"]] {
        assert_eq!(srt(input, &steps), expected);
        assert_eq!(srt("Reci Omeru. Donje rublje.", &steps), "Reci Omeru. Donji veš.");
    }
    assert_eq!(run("U žutom tisku, filmskom uspješnicom.", &["hr_sr"]), "U žutoj štampi, filmskim hitom.");
    assert_eq!(run("Odnos prema ljudima.", &["sr_hr"]), "Odnos prema ljudima.");
}

#[test]
fn keep_relative_sto_and_convert_questions() {
    let text = "Što radiš? Zato što znam sve što i ti. Kao što vidiš, pre nego što odeš.";
    assert_eq!(run(text, &["hr_sr"]), text.replacen("Što", "Šta", 1));
    let protected = "Све  што знам. ONO\r\nšto znam. Nakon što odeš.";
    let out = Engine::builtin().run(protected, Format::Subtitles, &["hr_sr".into()]).unwrap();
    assert_eq!(out.text, protected);
    assert_eq!(out.stats.replaced, 0);
    assert_eq!(srt("Sve\n\nŠto želiš?", &["hr_sr"]), "Sve\n\nŠta želiš?");
}

#[test]
fn subtitle_vocabulary_preserves_source_typos() {
    let text = "Zlonamjeri softveri. Zlonamjerni ljudi. Ubojica, ubojstvo, nasljeđe.\nVelika uspješnica. Njihovo prljavo rublje. Za\nžuti tisak.";
    let expected = "Zlonamjeri softveri. Zlonamerni ljudi. Ubica, ubistvo, nasleđe.\nVeliki hit. Njihov prljav veš. Za\nžutu štampu.";
    for steps in [["ije_eka", "hr_sr"], ["hr_sr", "ije_eka"]] {
        assert_eq!(srt(text, &steps), expected);
    }
}

#[test]
fn second_season_phrases_in_both_orders() {
    let input = "Ovog tjedna sudjelovala je u snimanju. Idući bi tjedan moglo sniježiti.\nRedatelj će ući u povijest. Primjerice, svakog tjedna. Hvala lijepa.";
    let expected = "Ove nedelje učestvovala je u snimanju. Sledeće bi nedelje moglo snežiti.\nReditelj će ući u istoriju. Na primer, svake nedelje. Hvala lepo.";
    for steps in [["ije_eka", "hr_sr"], ["hr_sr", "ije_eka"]] {
        assert_eq!(srt(input, &steps), expected);
        assert_eq!(srt("<i>Dosjei X</i> i dosjei.", &steps), "<i>Dosije X</i> i dosijei.");
    }
    assert_eq!(run("Pripovjedačica, pjenušac, prijedlogu.", &["ije_eka"]), "Pripovedačica, penušac, predlogu.");
}

#[test]
fn future_uses_known_verbs_only() {
    for steps in [["ije_eka", "hr_sr"], ["hr_sr", "ije_eka"]] {
        assert_eq!(srt("Bit ćemo tu. Sletjet ćete. Vidjet ćeš. Umrijet će. Poštedjet ću vas. Riješit ćemo.", &steps),
                   "Bićemo tu. Sletećete. Videćeš. Umreće. Poštedeću vas. Rešićemo.");
    }
    let keep = "Rezultat će biti dobar. Doći ću. Ući ćemo. Bit\r\nće.";
    assert_eq!(srt(keep, &["hr_sr"]), keep);
    assert_eq!(run("Говорит ћемо. УБИТ ЋЕ.", &["hr_sr"]), "Говорићемо. УБИЋЕ.");
    assert_eq!(run("Bit ćemo tu.", &["ije_eka"]), "Bit ćemo tu.");
}

#[test]
fn regional_dialect_and_lexical_steps_are_independent() {
    let text = "Bezbjednost, prijenos, smjesu, uvjetno.";
    assert_eq!(run(text, &["ije_eka"]), "Bezbednost, prenos, smesu, uvjetno.");
    assert_eq!(run(text, &["hr_sr"]), "Bezbjednost, prijenos, smjesu, uslovno.");
    let text = "Što duže čekaju, to je bolje. Drago mi je što si tu.";
    assert_eq!(run(text, &["hr_sr"]), text);
}

#[test]
fn preserve_relative_clause_across_comma() {
    let text = "Ono,\r\nšto su želeli. Bit, će. Što duže, to bolje.";
    assert_eq!(srt(text, &["hr_sr"]), text);
}

#[test]
fn police_dialogue_and_future_forms() {
    let text = "Odvest ću te. Privest ćemo ga. Ukrast ću malo vremena. Drugi put ću doći.\nOdnijet ćemo mobitel. Poludjet ću. Skuhat ću kavu. Taj uvjet. Hvala što si došao.";
    let expected = "Odvešću te. Privešćemo ga. Ukrašću malo vremena. Drugi put ću doći.\nOdnećemo mobilni. Poludeću. Skuvaću kafu. Taj uslov. Hvala što si došao.";
    for steps in [["ije_eka", "hr_sr"], ["hr_sr", "ije_eka"]] {
        assert_eq!(srt(text, &steps), expected);
    }
    assert_eq!(run("Тјералица. Довест ћу га.", &["hr_sr"]), "Потерница. Довешћу га.");
    assert_eq!(run("Odvest ću te.", &["ije_eka"]), "Odvest ću te.");
}

#[test]
fn recording_agreement_depends_on_context() {
    let text = "Pogledajte tu snimku. Video sam onu viralnu snimku. Na snimku se vidi odeljenje.";
    assert_eq!(run(text, &["hr_sr"]), "Pogledajte taj snimak. Video sam onaj viralni snimak. Na snimku se vidi odeljenje.");
}

#[test]
fn rabbit_hole_dialogue() {
    let input = "Ministarstvo financija. Financiraju sustav. Jedan uvjet. Nečiju povijest kupovine.\nU ovom desetljeću. Surađivat ću. Posjest ću te. Promijenit će se.";
    let expected = "Ministarstvo finansija. Finansiraju sistem. Jedan uslov. Nečiju istoriju kupovine.\nU ovoj deceniji. Sarađivaću. Posešću te. Promeniće se.";
    for steps in [["ije_eka", "hr_sr"], ["hr_sr", "ije_eka"]] {
        assert_eq!(srt(input, &steps), expected);
    }
    assert_eq!(run("Finansiranje", &["sr_hr"]), "Financiranje");
    assert_eq!(run("Fentanil slijeva", &["ije_eka"]), "Fentanil sliva");
}

#[test]
fn cooking_vocabulary_and_agreement() {
    let text = "Odvojit ću žumanjak od bjelanjka. Treba mi jedan bjelanjak.\nUlijte slatko vrhnje. Malo gustog slatkog vrhnja. S umakom od rajčice.\nOcat će pomoći. Nasjeckat ću luk. Promiješat ću pjenjačom.";
    let expected = "Odvojiću žumance od belanca. Treba mi jedno belance.\nSipajte slatku pavlaku. Malo guste slatke pavlake. Sa sosom od paradajza.\nSirće će pomoći. Naseckaću luk. Promešaću žicom za mućenje.";
    for steps in [["hr_sr", "ije_eka"], ["ije_eka", "hr_sr"]] {
        assert_eq!(srt(text, &steps), expected);
        assert_eq!(srt("Jednak omjer soli i šećera. Omer je tu.", &steps), "Jednak odnos soli i šećera. Omer je tu.");
    }
}

#[test]
fn sauce_plural_and_cream_agreement() {
    let text = "Volim umake. Jedan od mojih umaka. Malo umaka. Vrhnje je besplatno.";
    assert_eq!(run(text, &["hr_sr"]), "Volim sosove. Jedan od mojih sosova. Malo sosa. Pavlaka je besplatna.");
}

#[test]
fn industrial_history_preserves_agreement_and_line_breaks() {
    let input = "Parni stroj, teški strojevi, tona ugljena. Ugljena prašina.\r\nZbog takvih\r\nuvjeta. U političkoj povijesti. Zaputit ću se željeznicom.";
    let expected = "Parna mašina, teške mašine, tona uglja. Ugljena prašina.\r\nZbog takvih\r\nuslova. U političkoj istoriji. Zaputiću se železnicom.";
    for steps in [["hr_sr", "ije_eka"], ["ije_eka", "hr_sr"]] {
        assert_eq!(srt(input, &steps), expected);
    }
    assert_eq!(run("Ugljen i plaće na sjeveru.", &["ije_eka"]), "Ugljen i plaće na severu.");
    assert_eq!(run("Крајобразом и угљеном.", &["hr_sr"]), "Пејзажем и угљем.");
}

#[test]
fn documentary_rays_air_and_homonyms() {
    let input = "X-zrake, UV zrake i snop X-zraka. Otpor zraka. Tople zrake.\nPre nego se opet sretnu. Što je 5 puta veće. Sretnu Novu godinu!";
    let expected = "X-zrake, UV zrake i snop X-zraka. Otpor vazduha. Tople zrake.\nPre nego se opet sretnu. Što je 5 puta veće. Srećnu Novu godinu!";
    for steps in [["hr_sr", "ije_eka"], ["ije_eka", "hr_sr"]] {
        assert_eq!(srt(input, &steps), expected);
    }
}

#[test]
fn documentary_history_and_future() {
    let input = "U rimskoj povijesti. Stiglo prvo izvješće. Postrojbe i pješaštvo.\nJest ćemo. Rat će završiti. Brat će doći. Zapovijedat će.";
    let expected = "U rimskoj istoriji. Stigao prvi izveštaj. Jedinice i pešadija.\nJešćemo. Rat će završiti. Brat će doći. Zapovedaće.";
    for steps in [["hr_sr", "ije_eka"], ["ije_eka", "hr_sr"]] {
        assert_eq!(srt(input, &steps), expected);
    }
}

#[test]
fn family_dialogue_and_possessive_cases() {
    let input = "Njezina soba. Vidim njezina sina. U njezinu životu. U njezinu sobu.\r\nNjezina zaručnica. Skrbništvo. Ponijet ću torbu. Vjenčat ćemo se.";
    let expected = "Njena soba. Vidim njenog sina. U njenom životu. U njenu sobu.\r\nNjena verenica. Starateljstvo. Poneću torbu. Venčaćemo se.";
    for steps in [["hr_sr", "ije_eka"], ["ije_eka", "hr_sr"]] {
        assert_eq!(srt(input, &steps), expected);
        assert_eq!(run("Hvala ti što si došao. Svet će čekati. Opet ću doći.", &steps),
                   "Hvala ti što si došao. Svet će čekati. Opet ću doći.");
    }
}

#[test]
fn reports_and_week_change_gender_in_context() {
    let text = "Naša financijska izvješća. Gledala je naša financijska izvješća. Imala sam težak tjedan.";
    for steps in [["hr_sr", "ije_eka"], ["ije_eka", "hr_sr"]] {
        assert_eq!(run(text, &steps), "Naši finansijski izveštaji. Gledala je naše finansijske izveštaje. Imala sam tešku nedelju.");
    }
}

#[test]
fn visits_and_fixed_expressions() {
    for steps in [["hr_sr", "ije_eka"], ["ije_eka", "hr_sr"]] {
        let text = "Dva posjeta. Što prije, to bolje. Kamo sreće! Van sebe. Što se tiče posla, što želiš?";
        assert_eq!(run(text, &steps), "Dve posete. Što pre, to bolje. Kamo sreće! Van sebe. Što se tiče posla, šta želiš?");
    }
}

#[test]
fn upbringing_and_seat_context() {
    let input = "Odgojit ću dijete. Odgojila ga je u susjedstvu. Sretan sam što smo tu.\nSjedili smo na jeftinim sjedalima. Ustali smo sa sjedala. Ona je sedala.";
    let expected = "Vaspitaću dete. Vaspitala ga je u susedstvu. Srećan sam što smo tu.\nSedeli smo na jeftinim sedištima. Ustali smo sa sedišta. Ona je sedala.";
    for steps in [["hr_sr", "ije_eka"], ["ije_eka", "hr_sr"]] {
        assert_eq!(srt(input, &steps), expected);
    }
    assert_eq!(run("Vaspitati, vaspitao, vaspitala.", &["sr_hr"]), "Odgojiti, odgojio, odgojila.");
    assert_eq!(run("Ispričavam se. Ispričaj priču.", &["hr_sr"]), "Izvinjavam se. Ispričaj priču.");
}

#[test]
fn technical_materials() {
    let input = "Toplinska vodljivost slitine aluminija. Poluvodiči od silicija. Zagrijavanje tekućine. Primjese ugljika.";
    let expected = "Toplotna provodljivost legure aluminijuma. Poluprovodnici od silicijuma. Zagrevanje tečnosti. Primese ugljenika.";
    for steps in [["hr_sr", "ije_eka"], ["ije_eka", "hr_sr"]] {
        assert_eq!(run(input, &steps), expected);
    }
}

#[test]
fn literary_narration() {
    let input = "Sjedila je na stubištu. Vidje lijes prekriven sijenom. Zvjerad i usjevi. Svibanjski dan. Iz lijesa.";
    let expected = "Sedela je na stepeništu. Vide kovčeg prekriven senom. Zverad i usevi. Majski dan. Iz kovčega.";
    for steps in [["hr_sr", "ije_eka"], ["ije_eka", "hr_sr"]] {
        assert_eq!(run(input, &steps), expected);
    }
}

#[test]
fn nonfiction_and_competitions() {
    let input = "Historija demokracije. Glazbenica na natjecanju. Ponajprije je čuo primjedbu posjednika.";
    let expected = "Istorija demokratije. Muzičarka na takmičenju. Ponajpre je čuo primedbu posednika.";
    for steps in [["hr_sr", "ije_eka"], ["ije_eka", "hr_sr"]] {
        assert_eq!(run(input, &steps), expected);
        assert_eq!(run("Slijedeće što znam", &steps), "Sledeće što znam");
    }
}

#[test]
fn technical_terms_and_reading() {
    let input = "Čitatelji, obratite pozornost na učinkovitost. Učinkovit i učinkovita. Plinovi, plinoviti natrij, bakrene cijevi.";
    let expected = "Čitaoci, obratite pažnju na efikasnost. Efikasan i efikasna. Gasovi, gasoviti natrijum, bakarne cevi.";
    for steps in [["hr_sr", "ije_eka"], ["ije_eka", "hr_sr"]] {
        assert_eq!(run(input, &steps), expected);
    }
}

#[test]
fn dictionaries_and_cell_context() {
    let input = "Krvne stanice. Autobuska stanica. Kemoterapija. Zaljev i zviježđe. Zamjenice i smjernice.";
    let expected = "Krvne ćelije. Autobuska stanica. Hemoterapija. Zaliv i sazvežđe. Zamenice i smernice.";
    for steps in [["hr_sr", "ije_eka"], ["ije_eka", "hr_sr"]] {
        assert_eq!(run(input, &steps), expected);
        assert_eq!(run("Žičano glazbalo. Morski tjesnac. Vremenski tjesnac.", &steps), "Žičani instrument. Morski moreuz. Vremenski tesnac.");
    }
}

#[test]
fn dictionary_inflections() {
    let input = "Odvjetniče, posjedniče! Kruhovi, pijetlovi i stupnjevi. Dosljednija i sretnija. Viješću o neovisnosti.";
    let expected = "Advokate, posedniče! Hlebovi, petlovi i stepeni. Doslednija i srećnija. Vešću o nezavisnosti.";
    for steps in [["hr_sr", "ije_eka"], ["ije_eka", "hr_sr"]] {
        assert_eq!(run(input, &steps), expected);
        assert_eq!(run("Stropovi, stropove, kruhove, pijetlove.", &steps), "Plafoni, plafone, hlebove, petlove.");
    }
}

#[test]
fn hair_and_nail_care() {
    let input = "Njegovanje i bojadisanje kose. Duljina vlasulje. Na sljepočici. Nožice za nokte. Dve nožice.";
    let expected = "Negovanje i farbanje kose. Dužina perike. Na slepoočnici. Makazice za nokte. Dve nožice.";
    for steps in [["hr_sr", "ije_eka"], ["ije_eka", "hr_sr"]] {
        assert_eq!(run(input, &steps), expected);
        assert_eq!(run("Uvjet, jedan od glavnih uvjeta.", &steps), "Uslov, jedan od glavnih uslova.");
    }
}

#[test]
fn engineering_and_school_terms() {
    let input = "Istosmjerna struja. Polumjer i namjena. Elektronički uređaj. Vjerojatnost. O vjerojatnosti. Tinejdžerice i obveze.";
    let expected = "Jednosmerna struja. Poluprečnik i namena. Elektronski uređaj. Verovatnoća. O verovatnoći. Tinejdžerke i obaveze.";
    for steps in [["hr_sr", "ije_eka"], ["ije_eka", "hr_sr"]] {
        assert_eq!(run(input, &steps), expected);
    }
}

#[test]
fn railways_casting_and_chemistry() {
    let input = "Kolosijek i kolosijeci. Odljevci od lijevanog željeza. Grijač, izmjenjivač topline i klor. Kapljevina i kapljeviti gas.";
    let expected = "Kolosek i koloseci. Odlivci od livenog gvožđa. Grejač, izmenjivač toplote i hlor. Tečnost i tečni gas.";
    for steps in [["hr_sr", "ije_eka"], ["ije_eka", "hr_sr"]] {
        assert_eq!(run(input, &steps), expected);
    }
}

#[test]
fn investigative_dialogue() {
    let input = "U dosjeu je kopija izvješća. Šaljite sva izvješća. U izvješću je pisalo da je umirovljen. Izvešću psa.";
    let expected = "U dosijeu je kopija izveštaja. Šaljite sve izveštaje. U izveštaju je pisalo da je penzionisan. Izvešću psa.";
    for steps in [["hr_sr", "ije_eka"], ["ije_eka", "hr_sr"]] {
        assert_eq!(srt(input, &steps), expected);
        assert_eq!(srt("U lijesu. Reci Lesu.", &steps), "U kovčegu. Reci Lesu.");
    }
}

#[test]
fn lexical_priority_preserves_original_words() {
    let engine = Engine::builtin();
    let source = "Omer je video omjer. U lijesu. Reci Lesu. Lijesu?";
    for ids in [["hr_sr", "ije_eka"], ["ije_eka", "hr_sr"]] {
        let result = engine.run(source, Format::Text, &ids.map(String::from)).unwrap();
        assert_eq!(result.text, "Omer je video odnos. U kovčegu. Reci Lesu. Kovčegu?");
    }
    assert_eq!(run("U lijesu.", &["ije_eka"]), "U lesu.");
}

#[test]
fn agent_nouns_agree_with_quantity() {
    let input = "Jednog čitatelja, dva čitatelja i nekoliko čitatelja. S prevoditeljem. Tužitelji i slušatelji.";
    let expected = "Jednog čitaoca, dva čitaoca i nekoliko čitalaca. S prevodiocem. Tužioci i slušaoci.";
    assert_eq!(run(input, &["hr_sr"]), expected);
    assert_eq!(srt("Mnogo\r\nčitatelja.", &["hr_sr"]), "Mnogo\r\nčitalaca.");
    assert_eq!(run("Пет читатеља.", &["hr_sr"]), "Пет читалаца.");
}

#[test]
fn displayed_pipeline_matches_lexical_priority() {
    let engine = Engine::builtin();
    let mut settings = Settings::default();
    settings.pipeline.reverse();
    settings.sync_pipeline(&engine);
    settings.set_step(&engine, "hr_sr", true);
    assert_eq!(settings.active_steps(), ["hr_sr", "ije_eka"]);
    settings.move_step(1, true);
    assert_eq!(settings.active_steps(), ["hr_sr", "ije_eka"]);
    settings.pipeline.swap(0, 1);
    settings.sync_pipeline(&engine);
    assert_eq!(settings.active_steps(), ["hr_sr", "ije_eka"]);
}

#[test]
fn distinguish_address_from_dative() {
    assert_eq!(
        srt("<i>Dragi slušatelju,</i> javi tužitelju.", &["hr_sr"]),
        "<i>Dragi slušaoče,</i> javi tužiocu."
    );
}

#[test]
fn subtitle_vocabulary_and_gender() {
    let input = "Na koledžu tulumare. Diljem zemlje. Veliku napojnicu i dobre napojnice. Moram riskirati. Spremnik goriva i spremnik metaka. Jednog zaposlenika. Moja sućut. Flertate? Išuljala se u gostinsku kupaonicu.";
    let expected = "Na fakultetu partijaju. Širom zemlje. Veliki bakšiš i dobre bakšiše. Moram rizikovati. Rezervoar goriva i okvir metaka. Jednog zaposlenog. Moje saučešće. Flertujete? Iskrala se u gostinsko kupatilo.";
    for steps in [["hr_sr", "ije_eka"], ["ije_eka", "hr_sr"]] {
        assert_eq!(srt(input, &steps), expected);
    }
    assert_eq!(run("Riskiraš, riskirate, riskirali. Napojnica. U kupaonicu.", &["hr_sr"]),
               "Rizikuješ, rizikujete, rizikovali. Bakšiš. U kupatilo.");
}

#[test]
fn digits_select_genitive_plural() {
    let input = "2 čitatelja, 5 čitatelja, 11 slušatelja, 14 tužitelja, 22 prevoditelja, 115 počinitelja i 0 obožavatelja.";
    let expected = "2 čitaoca, 5 čitalaca, 11 slušalaca, 14 tužilaca, 22 prevodioca, 115 počinilaca i 0 obožavalaca.";
    assert_eq!(run(input, &["hr_sr"]), expected);
    assert_eq!(srt("12\r\nчитатеља", &["hr_sr"]), "12\r\nчиталаца");
    assert_eq!(run("2,5 čitatelja. 5. čitatelja.", &["hr_sr"]), "2,5 čitaoca. 5. čitaoca.");
}

#[test]
fn analysis_followup_terms() {
    let input = "U svaku kupaonicu. Uvjetna vjerojatnost. Tema uvjetne vjerojatnosti. Redoslijed događaja. Onesviještenog čovjeka.";
    let expected = "U svako kupatilo. Uslovna verovatnoća. Tema uslovne verovatnoće. Redosled događaja. Onesvešćenog čoveka.";
    assert_eq!(srt(input, &["hr_sr","ije_eka"]),expected);
}

#[test]
fn reviewed_vocabulary_and_greetings() {
    let input = "Glasovati. Skupine. Ispričavamo se. Stoga. Pogreška. Certificirane računovotkinje. Menadžerica. Samoubojstvo. Bok! Švicarskim. Posvojena sam. Usporedila. Život okrene naglavce.";
    let expected = "Glasati. Grupe. Izvinjavamo se. Stoga. Greška. Sertifikovane računovođe. Menadžerka. Samoubistvo. Ćao! Švajcarskim. Usvojena sam. Uporedila. Život okrene naglavačke.";
    for steps in [["hr_sr", "ije_eka"], ["ije_eka", "hr_sr"]] {
        assert_eq!(srt(input, &steps), expected);
    }
    for (from,to) in [
        ("Bok", "Ćao"),
        ("-<i>Bok, Ana!</i> -Bok.", "-<i>Ćao, Ana!</i> -Ćao."),
        ("Lezi na desni bok. Uz bok broda.", "Lezi na desni bok. Uz bok broda."),
        ("Okreni se na\r\nbok.", "Okreni se na\r\nbok."),
        ("Bok broda je oštećen.", "Bok broda je oštećen."),
        ("Бок, Ана!", "Ћао, Ана!"),
    ] {
        assert_eq!(srt(from, &["hr_sr"]),to);
    }
}

#[test]
fn immigration_and_chronology() {
    let s="Plovilo. Pravi misterij. Iz imigracijskog ureda. U imigracijskom uredu proveri kronologiju.";
    let want="Plovilo. Prava misterija. Iz imigracione kancelarije. U imigracionoj kancelariji proveri hronologiju.";
    assert_eq!(run(s,&["hr_sr"]),want);
    assert_eq!(srt("Iz imigracijskog\r\nureda.",&["hr_sr"]),"Iz imigracione\r\nkancelarije.");
}

#[test]
fn packaging_participles() {
    assert_eq!(
        srt("Upakiran poklon, upakirana kutija i upakirano pismo.\r\nBez upakiranih paketa.", &["hr_sr"]),
        "Upakovan poklon, upakovana kutija i upakovano pismo.\r\nBez upakovanih paketa."
    );
    assert_eq!(run("Spakirani, raspakirani, zapakirani i pakirani.", &["hr_sr"]),
               "Spakovani, raspakovani, zapakovani i pakovani.");
}

#[test]
fn diagnostic_forms() {
    assert_eq!(srt("Dijagnosticirano je. Dijagnosticirana bolest.\r\nDijagnosticiran slučaj.", &["hr_sr"]),
               "Dijagnostikovano je. Dijagnostikovana bolest.\r\nDijagnostikovan slučaj.");
    assert_eq!(run("Dijagnosticirati, dijagnosticiraju, dijagnosticiranje. Dijagnoza.", &["hr_sr"]),
               "Dijagnostikovati, dijagnostikuju, dijagnostikovanje. Dijagnoza.");
}

#[test]
fn deputy_declension() {
    let ije = "Zamjenik, zamjenika, zamjeniku, zamjeniče, zamjenikom, zamjenici, zamjenike, zamjenicima.";
    let eka = "Zamenik, zamenika, zameniku, zameniče, zamenikom, zamenici, zamenike, zamenicima.";
    assert_eq!(run(ije, &["ije_eka"]), eka);
    assert_eq!(run(eka, &["eka_ije"]), ije);
    assert_eq!(run("Zamjenik", &["hr_sr"]), "Zamjenik");
}

#[test]
fn scientific_terms_and_party_agreement() {
    for steps in [["hr_sr", "ije_eka"], ["ije_eka", "hr_sr"]] {
        assert_eq!(srt("Znanstvenica proučava biokemiju. Povjerljivost. Službeni prosvjed.", &steps),
                   "Naučnica proučava biohemiju. Poverljivost. Službeni prigovor.");
        assert_eq!(srt("Cijeloga tjedna. Na tome\r\ntulumu. Dobar tulum. Prije tuluma.", &steps),
                   "Cele nedelje. Na toj\r\nžurci. Dobra žurka. Pre žurke.");
    }
}

#[test]
fn science_and_time_expressions() {
    for steps in [["hr_sr", "ije_eka"], ["ije_eka", "hr_sr"]] {
        assert_eq!(srt("<i>Zvjezdane staze</i>. Svakoga\r\ntjedna. U istom tjednu.", &steps),
                   "<i>Zvezdane staze</i>. Svake\r\nnedelje. U istoj nedelji.");
        assert_eq!(srt("Znanost. Za znanost. O znanosti. Grane znanosti. Sjedit ćemo.", &steps),
                   "Nauka. Za nauku. O nauci. Grane nauke. Sedećemo.");
        assert_eq!(srt("Prošloga tjedna. Rabim njihovo superračunalo.", &steps),
                   "Prošle nedelje. Koristim njihov superračunar.");
    }
}

#[test]
fn user_words_in_cyrillic_work_for_both_scripts() {
    let dir = std::env::temp_dir().join(format!("jezicar-cirilica-{}", std::process::id()));
    let paths = Paths::at(&dir);
    let (mut engine, _) = Engine::load(&paths, &[]);
    let db = engine.database_mut("leksika").unwrap();
    db.add("бицикл", "точак").unwrap();
    db.add("брзи влак", "експрес").unwrap();
    let ids = ["hr_sr".to_string()];
    // Drugo učitavanje proverava i ranije sačuvane parove.
    for engine in [engine, Engine::load(&paths, &[]).0] {
        let out = engine.run("Мој бицикл. Moj bicikl. Брзи влак, brzi vlak.", Format::Text, &ids).unwrap();
        assert_eq!(out.text, "Мој точак. Moj točak. Експрес, ekspres.");
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn city_of_rijeka_is_not_a_river() {
    for (from, to) in [
        ("Lijep pozdrav iz Rijeke.", "Lep pozdrav iz Rijeke."),
        ("Živim u Rijeci, na obali rijeke.", "Živim u Rijeci, na obali reke."),
        ("Поздрав из Ријеке, лијепа ријека.", "Поздрав из Ријеке, лепа река."),
        ("DUBOKA RIJEKA", "DUBOKA REKA"),
        ("Stani. Rijeka je duboka.", "Stani. Reka je duboka."),
    ] {
        assert_eq!(run(from, &["ije_eka"]), to);
    }
    assert_eq!(srt("Putujemo do\r\nRijeke.", &["ije_eka"]), "Putujemo do\r\nRijeke.");
    assert_eq!(srt("Stani.\r\n<i>Rijeka je duboka.</i>", &["ije_eka"]), "Stani.\r\n<i>Reka je duboka.</i>");
    let out = Engine::builtin().run("Rijeka je lijepa.", Format::Text, &["ije_eka".to_string()]).unwrap();
    assert_eq!(out.text, "Reka je lepa.");
    assert_eq!(out.stats.ambiguous()[0].options, ["reka", "Rijeka"]);
}

#[test]
fn family_cases_and_island_gender() {
    for steps in [["hr_sr", "ije_eka"], ["ije_eka", "hr_sr"]] {
        for (from, to) in [
            ("Idem s obitelji. Iz moje obitelji.", "Idem s porodicom. Iz moje porodice."),
            ("Sa svojom obitelji, u njezinoj obitelji.", "Sa svojom porodicom, u njenoj porodici."),
            ("S cijelom obitelji.", "S celom porodicom."),
            ("Otok je lijep. Vidim ovaj mali otok.", "Ostrvo je lepo. Vidim ovo malo ostrvo."),
            ("Taj otok je opasan. Cijeli otok spava.", "To ostrvo je opasno. Celo ostrvo spava."),
            ("Obala otoka. Na otoku.", "Obala ostrva. Na ostrvu."),
        ] {
            assert_eq!(run(from, &steps), to);
        }
    }
}

#[test]
fn words_from_user_list() {
    for steps in [["hr_sr", "ije_eka"], ["ije_eka", "hr_sr"]] {
        for (from, to) in [
            ("Popravi ladicu. U ladici. U knjižnici.", "Popravi fioku. U fioci. U biblioteci."),
            ("Svećenici i duhan. Tipkovnica i zaslon.", "Sveštenici i duvan. Tastatura i ekran."),
            ("Francusko veleposlanstvo. Ministarstvo vanjskih poslova.", "Francuska ambasada. Ministarstvo spoljnih poslova."),
            ("Otišla sam u odvjetnički ured koji je dao oglas.", "Otišla sam u advokatsku kancelariju koja je dao oglas."),
            ("U malom općinskom uredu.", "U maloj opštinskoj kancelariji."),
            ("Moja susjeda i moj susjed. U susjedstvu.", "Moja komšinica i moj komšija. U susedstvu."),
            ("Ozlijedio je koljeno. Zamijetit ćeš.", "Povredio je koleno. Primetićeš."),
            ("Umjetna inteligencija i umjetnost.", "Veštačka inteligencija i umetnost."),
            ("Mama se želi ispričati za sve. Ispričat ću priču.", "Mama se želi izviniti za sve. Ispričaću priču."),
            ("Pokrij se dekom. Kod Cipra i Libanona. New York.", "Pokrij se ćebetom. Kod Kipra i Libana. Njujork."),
            ("Švicarska i Rumunjska.", "Švajcarska i Rumunija."),
            ("Njegovala ga je njegova majka. Osmjeh.", "Negovala ga je njegova majka. Osmeh."),
        ] {
            assert_eq!(run(from, &steps), to);
        }
    }
}

#[test]
fn new_words_leave_homographs_alone() {
    for (from, to) in [
        ("Putujem u Kinu. Film je u kinu.", "Putujem u Kinu. Film je u bioskopu."),
        ("Bio sam u Kopru. Malo kopra.", "Bio sam u Kopru. Malo mirođije."),
        ("Moram leći. Uredi sobu. Oni puše.", "Moram leći. Uredi sobu. Oni puše."),
        ("Na snimku se vidi. Imam snimku.", "Na snimku se vidi. Imam snimak."),
    ] {
        assert_eq!(run(from, &["hr_sr"]), to);
    }
}

#[test]
fn serbian_to_croatian_uses_real_forms() {
    for (from, to) in [
        ("Advokati i lekari čekaju.", "Odvjetnici i liječnici čekaju."),
        ("Rekao je lekarima i sekretarima.", "Rekao je liječnicima i tajnicima."),
        ("Kupio sam pasoš. Pasoš je nov.", "Kupio sam putovnicu. Putovnica je nov."),
        ("Sudije su ovde. Kod sudije.", "Suci su ovdje. Kod suca."),
        ("On vozi brzo.", "On vozi brzo."),
        ("Cvet cveta.", "Cvijet cvjeta."),
    ] {
        assert_eq!(run(from, &["sr_hr", "eka_ije"]), to);
    }
}

#[test]
fn stations_cards_and_missing_words() {
    for (from, to) in [
        ("Autobusni kolodvor. Na autobusnom kolodvoru.", "Autobuska stanica. Na autobuskoj stanici."),
        ("Pokaži osobnu iskaznicu.", "Pokaži ličnu kartu."),
        ("Liječniče, pomozite!", "Lekare, pomozite!"),
        ("Šalica riže. Proračun i promidžba.", "Šolja pirinča. Budžet i reklama."),
        ("Policijska postaja. Postaje hladno.", "Policijska stanica. Postaje hladno."),
        ("Kršćani i liječnici.", "Hrišćani i lekari."),
    ] {
        assert_eq!(run(from, &["hr_sr", "ije_eka"]), to);
    }
}

#[test]
fn approved_words_with_all_forms() {
    for steps in [["hr_sr", "ije_eka"], ["ije_eka", "hr_sr"]] {
        for (from, to) in [
            ("Stavi tanjure u perilicu posuđa.", "Stavi tanjire u mašinu za sudove."),
            ("Državni odvjetnik i zaposlenici.", "Javni tužilac i zaposleni."),
            ("Vidio sam osumnjičenika i morskog psa.", "Video sam osumnjičenog i ajkulu."),
            ("Vilica i bilježnica. Zapiši u bilježnicu.", "Viljuška i sveska. Zapiši u svesku."),
            ("Ljetnog dana. Jesenska kiša. Šišmiši.", "Letnjeg dana. Jesenja kiša. Slepi miševi."),
            ("Moja plaća je mala. Idem u vrt.", "Moja plata je mala. Idem u baštu."),
            ("Prva bojna. Naša momčad.", "Prvi bataljon. Naš tim."),
            ("Перилица је покварена.", "Веш-машина је покварена."),
        ] {
            assert_eq!(run(from, &steps), to);
        }
    }
}

#[test]
fn approved_words_respect_context() {
    for text in [
        "On plaća račun.", "Pusti tekuću vodu. Tekući račun.", "Čekaj pet minuta i deset sekundi.",
        "Bojni brod. Bojna glava.", "U zoološkom vrtu.", "Hrvatski sabor.", "Zavoj na ruci.",
        "Postaje hladno. Oni postaju ljuti.", "Uputi ga tamo. Rastavi pušku.",
    ] {
        assert_eq!(run(text, &["hr_sr"]), text);
    }
}

#[test]
fn gender_and_case_follow_the_replacement() {
    for (from, to) in [
        ("Pritisni taj gumb. Ovaj gumb!", "Pritisni to dugme. Ovo dugme!"),
        ("Dodaj mi čisti ubrus. Evo ti ubrus.", "Dodaj mi čistu salvetu. Evo ti salveta."),
        ("Luke, zalij vrt. Usred mog vrta.", "Luke, zalij baštu. Usred moje bašte."),
        ("Priredio sam tulum. Busterov tulum. Na Ronninom tulumu.", "Priredio sam žurku. Busterova žurka. Na Ronninoj žurci."),
        ("Uđem u tatin ured. Moj ured je gore.", "Uđem u tatinu kancelariju. Moja kancelarija je gore."),
        ("Razorila si obitelj. Volim svoju ludu obitelj.", "Razorila si porodicu. Volim svoju ludu porodicu."),
        ("U drugoj obitelji. Moja obitelj.", "U drugoj porodici. Moja porodica."),
        ("To je nikakva isprika. Do opasne razine.", "To je nikakvo izvinjenje. Do opasnog nivoa."),
        ("Nisam obraćala pozornost na tebe. Naša momčad.", "Nisam obraćala pažnju na tebe. Naš tim."),
        ("Ovo ljepilo. Novi odjel. Dobit ću i stolac.", "Ovaj lepak. Novo odeljenje. Dobiću i stolicu."),
        ("Притисни тај гумб. Залиј врт.", "Притисни то дугме. Залиј башту."),
        ("NAŠ VRT. Taj, gumb.", "NAŠA BAŠTA. Taj, dugme."),
    ] {
        assert_eq!(run(from, &["hr_sr", "ije_eka"]), to);
    }
}

#[test]
fn words_found_in_subtitles() {
    for (from, to) in [
        ("Tajna purica je u pećnici.", "Tajna ćurka je u rerni."),
        ("Rezerviraj stolac, inzistiram.", "Rezerviši stolicu, insistiram."),
        ("Kihnuo si na tortu. Odgajaju djecu.", "Kinuo si na tortu. Vaspitavaju decu."),
        ("Skupocjena letjelica cjelodnevnog kampa.", "Skupocena letelica celodnevnog kampa."),
        ("Imam kutu u ormaru. Sjedi u kutu.", "Imam mantil u ormanu. Sedi u uglu."),
    ] {
        assert_eq!(run(from, &["hr_sr", "ije_eka"]), to);
    }
}

#[test]
fn words_found_in_season_ten() {
    for (from, to) in [
        ("Golman druge momčadi. Viša razina.", "Golman drugog tima. Viši nivo."),
        ("Ide na državnu razinu. Donesi još jednu deku.", "Ide na državni nivo. Donesi još jedno ćebe."),
        ("Ugradio stolac. Otvorio je vrt.", "Ugradio stolicu. Otvorio je baštu."),
        ("Uzurpirali su moj teritorij.", "Uzurpirali su moju teritoriju."),
        ("Zašto je lutka u zavojima? Ruka u zavoju.", "Zašto je lutka u zavojima? Ruka u zavoju."),
        ("Imao je težak tjedan. Moja iskrena sućut.", "Imao je tešku nedelju. Moje iskreno saučešće."),
        ("Bjelkinju i djedov ladanjski klub.", "Belkinju i dedov ladanjski klub."),
        ("Ne moraš se ispričavati. Suhi laktovi.", "Ne moraš se izvinjavati. Suvi laktovi."),
        ("Baka je suha. Hakirali su nas.", "Baka je suva. Hakovali su nas."),
    ] {
        assert_eq!(run(from, &["hr_sr", "ije_eka"]), to);
    }
}

#[test]
fn words_after_the_noun_follow_its_new_gender() {
    for (from, to) in [
        ("Busterov tulum je bio super. Tulumi su bili super.", "Busterova žurka je bila super. Žurke su bile super."),
        ("Moj vrt je lijep. Ured nije otvoren.", "Moja bašta je lepa. Kancelarija nije otvorena."),
        ("Taj tjedan je bio dug i dosadan.", "Ta nedelja je bila duga i dosadna."),
        ("Kako ti je prošao prvi tjedan?", "Kako ti je prošla prva nedelja?"),
        ("Snimka na kojoj plešem. Snimka je dobra.", "Snimak na kojem plešem. Snimak je dobar."),
        ("Imam ured koji volim. Ured koji radi.", "Imam kancelariju koju volim. Kancelarija koja radi."),
        ("Naša momčad je pobijedila. Momčad je umorna.", "Naš tim je pobedio. Tim je umoran."),
        ("Računalo se pokvarilo. Moje računalo je sporo.", "Računar se pokvario. Moj računar je spor."),
        ("Otok koji je nestao. Gumb je crven.", "Ostrvo koje je nestalo. Dugme je crveno."),
        ("Moja putovnica je istekla.", "Moj pasoš je istekao."),
        ("Врт је био леп.", "Башта је била лепа."),
        // Ovo ne pripada imenici i mora ostati isto.
        ("Snimka je dobra ideja. Ured je dobar znak.", "Snimak je dobra ideja. Kancelarija je dobar znak."),
        ("Treba mu stroj da bi disao.", "Treba mu mašina da bi disao."),
        ("Vrt. Bio je umoran.", "Bašta. Bio je umoran."),
    ] {
        assert_eq!(run(from, &["hr_sr", "ije_eka"]), to);
    }
    let srt_text = "1\n00:00:01,000 --> 00:00:02,000\nTvoj tulum je bio\nodličan.\n-Bio sam umoran.\n";
    assert!(srt(srt_text, &["hr_sr", "ije_eka"]).ends_with("Tvoja žurka je bila\nodlična.\n-Bio sam umoran.\n"));
}

#[test]
fn words_found_in_films() {
    for (from, to) in [
        ("Maknimo putovnice. Gdje su putovnice i karte?", "Maknimo pasoše. Gde su pasoši i karte?"),
        ("Ceste su bile zatvorene. Snimke koje su nestale.", "Putevi su bili zatvoreni. Snimci koji su nestali."),
        ("Dva desetljeća kasnije. Pet desetljeća.", "Dve decenije kasnije. Pet decenija."),
        ("Svaka minuta koju ste potrošili.", "Svaki minut koji ste potrošili."),
        ("Kontaktirat ću taj odvjetnički ured.", "Kontaktiraću tu advokatsku kancelariju."),
        ("Je li se javio ured?", "Je li se javila kancelarija?"),
        ("Bio je u Španjolskoj. Živi u španjolskoj kući.", "Bio je u Španiji. Živi u španskoj kući."),
        ("Kate, jesi li tamo? Pet katova niže.", "Kate, jesi li tamo? Pet spratova niže."),
        ("Ostani u zračnoj luci. Idem u zračnu luku.", "Ostani na aerodromu. Idem na aerodrom."),
        ("Bojni čekić. Zec ne staje. Konj je u staji.", "Bojni čekić. Zec ne staje. Konj je u štali."),
        ("Tigar ne staje. Tigar je iza staje. Krov staje.", "Tigar ne staje. Tigar je iza štale. Krov štale."),
        ("Dvije staje. Čistim staje. Autobus staje ovdje.", "Dve štale. Čistim štale. Autobus staje ovde."),
        ("Svih 30 zaposlenika. Raznijet će nas. Sjest ćeš.", "Svih 30 zaposlenih. Razneće nas. Sešćeš."),
        ("Detektirali smo izvanzemaljce.", "Detektovali smo vanzemaljce."),
        ("Uvjek ću podjeliti sve. Slijedeći put.", "Uvek ću podeliti sve. Sledeći put."),
    ] {
        assert_eq!(run(from, &["hr_sr", "ije_eka"]), to);
    }
}

#[test]
fn words_found_in_benchmark_films() {
    for (from, to) in [
        ("Radim u tvornici, a ti u ljekarni. Bavi se glazbom, uživa u glazbi.", "Radim u fabrici, a ti u apoteci. Bavi se muzikom, uživa u muzici."),
        ("S onim što govoriš. Nečega što je naše.", "S onim što govoriš. Nečega što je naše."),
        ("Dobro što si tu. Dobro, što ćemo?", "Dobro što si tu. Dobro, šta ćemo?"),
        ("Kanarski otoci su lijepi. Ceste su bile skliske.", "Kanarska ostrva su lepa. Putevi su bili skliski."),
        ("Trebao mi je novi stroj. Htio je naš stolac.", "Trebala mi je nova mašina. Hteo je našu stolicu."),
        ("Bez zooloških vrtova. Iz rajskog vrta.", "Bez zooloških vrtova. Iz rajske bašte."),
        ("Oni ne smiju otići. Oni se smiju.", "Oni ne smeju otići. Oni se smeju."),
        ("Plakat će biti sjajan. Neka mi oproste.", "Plakat će biti sjajan. Neka mi oproste."),
        ("Ovisnik o nikotinu. Pao je u komu.", "Zavisnik o nikotinu. Pao je u komu."),
        ("Vratar će vam pomoći. Pitao sam vratara.", "Vratar će vam pomoći. Pitao sam vratara."),
        ("On je nogometni vratar. Vratar momčadi. Vratar je obranio.", "On je fudbalski golman. Golman tima. Golman je odbranio."),
        ("S devet će u školu. Pedeset ćemo dati.", "S devet će u školu. Pedeset ćemo dati."),
        ("Primit će kaznu. Opet ću ponovit. Pročitat ćemo, Svijet će znati.", "Primiće kaznu. Opet ću ponovit. Pročitaćemo, Svet će znati."),
        ("Financirat ću vas. Voljet ćeš ga. Prodrijet će unutra.", "Finansiraću vas. Volećeš ga. Prodreće unutra."),
        ("Zbog onoga</i> <i>što se dogodilo.", "Zbog onoga</i> <i>što se dogodilo."),
        ("Iznenadni posjet. Odvlače pozornost.", "Iznenadna poseta. Odvlače pažnju."),
        ("ПРИМИТ ЋЕ казну. Примит ћемо.", "ПРИМИЋЕ казну. Примићемо."),
        ("Paralizirana je. Moramo se obraniti.", "Paralizovana je. Moramo se odbraniti."),
    ] {
        assert_eq!(run(from, &["hr_sr", "ije_eka"]), to);
    }
}

#[test]
fn second_benchmark() {
    let steps = ["hr_sr", "ije_eka"];
    for (input, expected) in [
        // Prilozi na -put nisu skraćeni infinitivi, a „krenuti ću” jeste futur.
        ("Jedanput ćeš shvatiti. Usput ćemo jesti.", "Jedanput ćeš shvatiti. Usput ćemo jesti."),
        ("Krenuti ću sama. Ljeti ćeš plivati. Nakon smrti ćemo znati.", "Krenuću sama. Leti ćeš plivati. Nakon smrti ćemo znati."),
        ("Diskvalificirat će me. Hipnotizirat ću te.", "Diskvalifikovaće me. Hipnotisaću te."),
        // Zraka svetlosti nije vazduh.
        ("Laserska zraka. Lasersku zraku. Zraka svjetlosti. Kozmičkih zraka.", "Laserska zraka. Lasersku zraku. Zraka svetlosti. Kosmičkih zraka."),
        ("Nema zraka. Treba mi svježeg zraka.", "Nema vazduha. Treba mi svežeg vazduha."),
        ("Dođi što bliže. Što više želiš? Sretni smo što ste tu.", "Dođi što bliže. Šta više želiš? Srećni smo što ste tu."),
        ("Slika Van Gogha. Van našeg grada. Izađi van!", "Slika Van Gogha. Van našeg grada. Izađi napolje!"),
        ("Asteroid Vesta. Moja vesta je crvena.", "Asteroid Vesta. Moj džemper je crven."),
        ("Potiču iz Zagreba. Potiču mlade.", "Potiču iz Zagreba. Podstiču mlade."),
        ("Atomska jezgra je mala. Oko jezgra planete.", "Atomsko jezgro je malo. Oko jezgra planete."),
        ("Cjelokupnu znanost. Tamna tvar. Vidim tamnu tvar.", "Celokupnu nauku. Tamna supstanca. Vidim tamnu supstancu."),
        ("Organiziraj to. Kontroliraj se. Kritizirajući sve.", "Organizuj to. Kontroliši se. Kritikujući sve."),
        ("Translokacijski uređaj. Policijski auto. Generacijski jaz.", "Translokacioni uređaj. Policijski auto. Generacijski jaz."),
        ("Sviram u bandu. Steve Miller Band.", "Sviram u bendu. Steve Miller Band."),
        ("O njihovu okolišu. New York Times iz New Yorka.", "O njihovoj okolini. New York Times iz Njujorka."),
        ("Pretili su mu. Jeli smo prije predjela.", "Pretili su mu. Jeli smo pre predjela."),
        ("Planeti se gibaju. Usredotoči se. Bijelci. Obuhvaća sve.", "Planeti se kreću. Usredsredi se. Belci. Obuhvata sve."),
        ("Stanka je kratka. Vidio sam Stanku.", "Pauza je kratka. Video sam Stanku."),
        ("Gradska vijećnica. Ugljični dioksid. Napravio je složene proračune.", "Gradska kuća. Ugljen-dioksid. Napravio je složene proračune."),
    ] {
        assert_eq!(run(input, &steps), expected);
    }
}

#[test]
fn adjectives_agree_with_replaced_nouns() {
    for (input, expected) in [
        ("Imaš dobru izliku. To je dobra izlika.", "Imaš dobar izgovor. To je dobar izgovor."),
        ("Tvoja dobra izlika. Želim puno izvješće.", "Tvoj dobri izgovor. Želim puni izveštaj."),
        ("Imao je lijep sprovod.", "Imao je lepu sahranu."),
        ("Pritisnite narančasti gumb.", "Pritisnite narandžasto dugme."),
        ("Prođem kroz teško razdoblje.", "Prođem kroz težak period."),
        ("Prodajem žensko rublje. Božićni otok.", "Prodajem ženski veš. Božićno ostrvo."),
        ("Već je napustio ured.", "Već je napustio kancelariju."),
        // Prilog ispred imenice nije pridev; iza količine stoji genitiv množine.
        ("Vjerojatno razdoblje mira. Mnogo razina.", "Verovatno period mira. Mnogo nivoa."),
        ("Čitav tjedan. Novi put.", "Čitavu nedelju. Novi put."),
    ] {
        assert_eq!(run(input, &["hr_sr", "ije_eka"]), expected);
    }
    // Pridev i imenica u dva reda istog titla.
    let cue = |t: &str| format!("1\n00:00:01,000 --> 00:00:02,000\n{t}\n");
    let out = srt(&cue("Nova Gvineja je ogroman\notok i raj."), &["hr_sr", "ije_eka"]);
    assert!(out.contains("je ogromno\nostrvo i raj."), "{out}");
}

#[test]
fn third_benchmark() {
    for (input, expected) in [
        // Veznik i odnosna zamenica „što” ostaju, upitno „što” postaje „šta”.
        ("Drago mi je što si tu. Žalosno je što ga nije ubio.", "Drago mi je što si tu. Žalosno je što ga nije ubio."),
        ("Onaj što jede. Trčao sam što sam brže mogao.", "Onaj što jede. Trčao sam što sam brže mogao."),
        ("Što se mene tiče, idemo.", "Što se mene tiče, idemo."),
        ("Reci mi što si vidio. Nije me briga što kaže.", "Reci mi šta si video. Nije me briga šta kaže."),
        ("Susrest ćemo se sutra. Odrast ćeš.", "Susrešćemo se sutra. Odrašćeš."),
        ("Želim se ispričati. Moram ti ispričati priču.", "Želim se izviniti. Moram ti ispričati priču."),
        ("Temelji se moraju srušiti. Na tome se temelji sve.", "Temelji se moraju srušiti. Na tome se zasniva sve."),
        ("Imperij je preuzeo grad. Bojna postaja.", "Imperija je preuzela grad. Borbena stanica."),
        ("Bježe od Imperija. Osloboditi Imperija.", "Beže od Imperija. Osloboditi Imperije."),
        ("Imaju ograničene ovlasti. Mnogo organskih tvari.", "Imaju ograničena ovlašćenja. Mnogo organskih supstanci."),
        ("Koordinate su unijete. Zovite zaštitare.", "Koordinate su unete. Zovite čuvare."),
    ] {
        assert_eq!(run(input, &["hr_sr", "ije_eka"]), expected);
    }
}

#[test]
fn verb_before_noun_agrees() {
    for (input, expected) in [
        ("Ovo bi vam bio ured.", "Ovo bi vam bila kancelarija."),
        ("Sjeća se da je tamo bio vrt.", "Seća se da je tamo bila bašta."),
        ("Bio je to rajski otok.", "Bilo je to rajsko ostrvo."),
        ("Ovdje je bila kupaonica.", "Ovde je bilo kupatilo."),
        // Subjekat je neko drugi.
        ("Indija je tada bila otok.", "Indija je tada bila ostrvo."),
        ("Ja sam bila izlika.", "Ja sam bila izgovor."),
        ("Bilo kakvo jamstvo?", "Bilo kakva garancija?"),
        ("Drveni pod je suh.", "Drveni pod je suv."),
    ] {
        assert_eq!(run(input, &["hr_sr", "ije_eka"]), expected);
    }
}

#[test]
fn fourth_benchmark_phrases() {
    for (input, expected) in [
        // Prelom između glagola i „ću” prelazi iza spojene reči.
        ("Morat\nće doći.", "Moraće\ndoći."),
        ("Odvest\nću ga kući.", "Odvešću\nga kući."),
        ("Sutra ću pokazat\nću.", "Sutra ću pokazat\nću."),
        ("Odsjest ćete u vladinoj palati? -Hoću.", "Odsešćete u vladinoj palati? -Hoću."),
        ("Zasjest ćemo. Gdje odsjedate? Potrest će ih. Odnest ću to.", "Zasešćemo. Gde odsedate? Potrešće ih. Odneću to."),
        ("Dojmio me se. Film me se dojmio. Nije me se dojmio.", "Ostavio je utisak na mene. Film je ostavio utisak na mene. Nije ostavio utisak na mene."),
        ("Doimao se umorno. Doimate se sretnijom.", "Činio se umorno. Činite se srećnijom."),
        ("Ovdje je Zemljišni ured. Zovi Patentni ured.", "Ovde je Zemljišna kancelarija. Zovi Patentnu kancelariju."),
        ("On pobjesni kad to čuje. Pobješnjela je. Pobjesnit će.", "On pobesni kad to čuje. Pobesnela je. Pobesneće."),
        ("Evo, zadjeni ih za pojas. Zadjenula je cvijet. Kamo se djenuo?", "Evo, zadeni ih za pojas. Zadenula je cvet. Kuda se denuo?"),
        ("Kola mi dolaze po škrinju. To je očeva škrinja. Donesi mi moju škrinju.", "Kola mi dolaze po sanduk. To je očev sanduk. Donesi mi moj sanduk."),
        ("Ovo je Markova škrinja. Ovo je majčin ured. Bio sam u očevu uredu.", "Ovo je Markov sanduk. Ovo je majčina kancelarija. Bio sam u očevoj kancelariji."),
        ("Nadsvjetlosni pogon. Nadsvjetlosnom brzinom.", "Nadsvetlosni pogon. Nadsvetlosnom brzinom."),
        ("Vaš je ured zatvoren. Vaš ću ured zatvoriti. Vaš će stari ured čekati.", "Vaša je kancelarija zatvorena. Vašu ću kancelariju zatvoriti. Vaša će stara kancelarija čekati."),
        ("Vaš je planet osuđen na smrt. Vidim cijeli planet.", "Vaša je planeta osuđena na smrt. Vidim celu planetu."),
        ("Ova planeta je naša. Na ovom planetu. S našeg planeta.", "Ova planeta je naša. Na ovoj planeti. S naše planete."),
        ("Ne možeš napasti drugi planet, prekrivajući ovaj planet.", "Ne možeš napasti drugu planetu, prekrivajući ovu planetu."),
        ("Prvi planet koji je bio istražen raketom.", "Prva planeta koja je bila istražena raketom."),
        ("Kako bi planet postao lijep.", "Kako bi planeta postala lepa."),
        ("Pojeo je taj cijeli planet? Da poštedi tvoj planet.", "Pojeo je tu celu planetu? Da poštedi tvoju planetu."),
        ("To je računalo. Moje je računalo staro.", "To je računar. Moj je računar star."),
        ("Iznenađena sam što te vidim ovdje.", "Iznenađena sam što te vidim ovde."),
        ("Prijeteći? Vrijeme poroda. Cijeli svijet.", "Preteći? Vreme porođaja. Ceo svet."),
        ("1080p.WEB.h264 1080p.WEB-DL", "1080p.WEB.h264 1080p.WEB-DL"),
        ("Izbost ću te.", "Izbošću te."),
        ("Oženio sam ju. Vidio ju je. Nije ju našla.", "Oženio sam je. Video ju je. Nije ju našla."),
        ("Idemo doma. Vodi je doma. Stopirali smo do doma.", "Idemo kući. Vodi je kući. Stopirali smo do kuće."),
        ("Srećni smo što smo doma. Vidimo se doma. Izbačen je iz doma.", "Srećni smo što smo kod kuće. Vidimo se kod kuće. Izbačen je iz doma."),
        ("Lijepa večer. Svaku večer.", "Lepo veče. Svako veče."),
        ("Još 12 sekunda. Jedna sekunda.", "Još 12 sekundi. Jedan sekund."),
        ("Minuta i 12 sekundi. Šest minuta i 47 sekundi.", "Minut i 12 sekundi. Šest minuta i 47 sekundi."),
        ("Idem van bunkera. Odi van.", "Idem van bunkera. Odi napolje."),
        ("Na Španjolskom Grand Prixu. U Španjolskoj je toplo.", "Na Španskom Grand Prixu. U Španiji je toplo."),
        ("Dečki iz radničkih obitelji.", "Momci iz radničkih porodica."),
        ("Koji shvaća stroj.", "Koji shvata mašinu."),
        ("Oženio se prošle godine, što me jako čudi.", "Oženio se prošle godine, što me jako čudi."),
        ("Ne znam još uvijek, što je to bilo.", "Ne znam još uvek, šta je to bilo."),
        ("što nas je dodatno motiviralo.", "što nas je dodatno motivisalo."),
        ("Što je teže, to je bolje. Što je ovo?", "Što je teže, to je bolje. Šta je ovo?"),
        ("Ljubomorna je što ga vidim. Znaš što želim.", "Ljubomorna je što ga vidim. Znaš šta želim."),
        ("što se dogodilo sinoć.", "šta se dogodilo sinoć."),
        ("Dođite do moga ureda.", "Dođite do moje kancelarije."),
        ("U laboratoriju smo. Idem u laboratorij.", "U laboratoriji smo. Idem u laboratoriju."),
        ("Dođi što je moguće prije.", "Dođi što je moguće pre."),
    ] {
        assert_eq!(srt(input, &["hr_sr", "ije_eka"]), srt(expected, &[]), "{input}");
    }
}
