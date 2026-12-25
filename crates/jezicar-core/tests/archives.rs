use jezicar_core::{analysis::Analysis, Engine, Format};
use std::sync::atomic::AtomicBool;

#[test]
fn analysis_groups_scripts_and_skips_known_text_and_markup() {
    let engine = Engine::builtin();
    let mut a = Analysis::default();
    let sample="1\r\n00:00:01,000 --> 00:00:02,000\r\n<i>Trčkaralo</i> трчкарало. Dijete, www.primer.rs <font color=\"white\">mlijeko</font>";
    a.scan(&engine, sample, Format::Subtitles, "proba.srt", &AtomicBool::new(false))
        .unwrap();
    let rows = a.finish();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].word, "trčkaralo");
    assert_eq!(rows[0].count, 2);
    assert_eq!(rows[0].source, "proba.srt");
    assert!(!rows[0].example.contains("-->"));
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use jezicar_core::{archive, batch, settings::Settings, Document, Encoding};
    use std::{fs, path::PathBuf};

    #[test]
    fn reads_rar_and_stops_on_request() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sample.rar");
        let n = archive::visit(&path, &AtomicBool::new(false), &mut |name, doc| {
            assert_eq!(name, "proba.srt");
            assert!(doc.text.contains("mlijeko"));
            Ok(())
        })
        .unwrap();
        assert_eq!(n, 1);
        assert!(archive::visit(&path, &AtomicBool::new(true), &mut |_, _| panic!()).is_err());
    }

    #[test]
    fn nested_duplicate_names_stay_in_new_folder() {
        let dir = std::env::temp_dir().join(format!("jezicar-archives-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("proba.ZIP");
        let original = include_bytes!("fixtures/nested.zip");
        fs::write(&path, original).unwrap();
        let engine = Engine::builtin();
        let convert = || batch::convert_archive(&engine, &Settings::default(), &path, None, &AtomicBool::new(false));
        let report = convert().unwrap();
        assert_eq!(report.count, 3);
        assert_ne!(report.target, convert().unwrap().target);
        assert_eq!(fs::read(&path).unwrap(), original);
        assert!(!dir.join("proba.srt").exists());
        for i in 1..=2 {
            let s = fs::read_to_string(report.target.join(format!("{i:04}-proba.srt"))).unwrap();
            assert_eq!(s, "1\r\n00:00:01,000 --> 00:00:02,000\r\n<i>Dete</i> i mleko.\r\n");
        }
        let doc = Document::read(&report.target.join("0003-šuma.txt"), Some(Encoding::Windows1250)).unwrap();
        assert_eq!(doc.text, "Šuma, dete.");
        fs::write(&path, b"broken").unwrap();
        let before = fs::read_dir(&dir).unwrap().count();
        assert!(convert().is_err());
        assert_eq!(before, fs::read_dir(&dir).unwrap().count());
        fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn report_filters_and_keeps_examples_as_text() {
    use jezicar_core::analysis::{export_tsv, Candidate, Show};
    let item = Candidate {
        word: "redoslijed".into(),
        count: 3,
        suggested: true,
        name: false,
        guess: "redosled".into(),
        source: "a\tb.srt".into(),
        example: "=1+2\r\nHello".into(),
    };
    let other = Candidate {
        word: "prilog".into(),
        suggested: false,
        guess: String::new(),
        ..item.clone()
    };
    let rows = [item, other];
    let report = export_tsv(&rows, "", Show::Suggested);
    assert_eq!(report.lines().count(), 2);
    assert!(report.contains("redoslijed\tredosled\t3\tda\ta b.srt\t'=1+2  Hello"));
    assert_eq!(export_tsv(&rows, "log", Show::All).lines().count(), 2);
    assert_eq!(export_tsv(&rows, "log", Show::Suggested).lines().count(), 1);
}

#[test]
fn review_hides_common_and_accepted_words_and_separates_names() {
    use jezicar_core::analysis::{database_for, Show};
    let engine = Engine::builtin();
    let mut a = Analysis::new(["trčkaralo".to_owned()].into());
    let text = "Hvala, nije trčkaralo. Vidio sam Zoltgrafa. Prodrijeću. Grmoljupka i grmoljupka. To je pješačit.";
    a.scan(&engine, text, Format::Text, "proba.txt", &AtomicBool::new(false)).unwrap();
    let rows = a.finish();
    let words: Vec<_> = rows.iter().map(|r| r.word.as_str()).collect();
    assert_eq!(words, ["pješačit", "grmoljupka", "zoltgrafa"]);
    assert!(rows[0].suggested && !rows[1].name && rows[2].name);
    assert!(rows[2].matches("", Show::All) && !rows[2].matches("", Show::WithoutNames));
    assert_eq!(database_for("Ljepotica", "lepotica"), "dijalekat");
    assert_eq!(database_for("tiskar", "štampar"), "leksika");
}

/// Reč koja ima zamenu ne sme da bude na spisku običnih, jer bi se sakrila iz pregleda.
#[test]
fn common_words_have_no_replacement() {
    use jezicar_core::dictionary::Direction;
    let engine = Engine::builtin();
    let list = include_str!("../data/obicne.txt");
    for word in list.lines().filter(|l| !l.starts_with('#')) {
        for id in ["leksika", "dijalekat"] {
            let hit = engine.database(id).unwrap().lookup(word, Direction::LeftToRight);
            assert!(hit.is_none_or(|o| o[0] == word), "{word} ima zamenu {hit:?}");
        }
    }
}
