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
    use jezicar_core::analysis::{export_tsv, Candidate};
    let item = Candidate {
        word: "redoslijed".into(),
        count: 3,
        suggested: true,
        source: "a\tb.srt".into(),
        example: "=1+2\r\nHello".into(),
    };
    let other = Candidate {
        word: "prilog".into(),
        suggested: false,
        ..item.clone()
    };
    let rows = [item, other];
    let report = export_tsv(&rows, "", true);
    assert_eq!(report.lines().count(), 2);
    assert!(report.contains("redoslijed\t\t3\tda\ta b.srt\t'=1+2  Hello"));
    assert_eq!(export_tsv(&rows, "log", false).lines().count(), 2);
    assert_eq!(export_tsv(&rows, "log", true).lines().count(), 1);
}
