use jezicar_core::{batch, encoding, settings::Settings, storage::Paths, Document, Encoding, Engine, Format};
use std::fs;

fn run(text: &str, ids: &[&str]) -> String {
    let ids: Vec<String> = ids.iter().map(|s| s.to_string()).collect();
    Engine::builtin().run(text, Format::Text, &ids).unwrap().text
}

fn srt(text: &str, ids: &[&str]) -> String {
    let ids: Vec<String> = ids.iter().map(|s| s.to_string()).collect();
    Engine::builtin().run(text, Format::Subtitles, &ids).unwrap().text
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
    let expected = "U rimskoj istoriji. Stigao prvi izveštaj. Jedinice i pešaštvo.\nJešćemo. Rat će završiti. Brat će doći. Zapovedaće.";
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
