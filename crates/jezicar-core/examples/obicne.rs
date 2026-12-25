//! Pravi spisak `data/obicne.txt` od pregledanih titlova. Reč ulazi u spisak ako je
//! van baza, nije ime i ne liči na hrvatski oblik, a pojavljuje se u bar tri fajla.
//! Pre pokretanja isprazni postojeći spisak, jer analiza preskače reči iz njega:
//! `cargo run --release -p jezicar-core --example obicne titlovi/*.zip > nove.txt`
use jezicar_core::{analysis::Analysis, archive, Engine};
use std::{collections::BTreeMap, path::Path, sync::atomic::AtomicBool};

const LETTERS: &str = "abcčćdđefghijklmnoprsštuvzž";

fn main() {
    let engine = Engine::builtin();
    let stop = AtomicBool::new(false);
    let mut files: BTreeMap<String, usize> = BTreeMap::new();
    for path in std::env::args().skip(1) {
        let visited = archive::visit(Path::new(&path), &stop, &mut |name, doc| {
            let mut analysis = Analysis::default();
            analysis.scan(&engine, &doc.text, engine.format_of(Path::new(name)), name, &stop)?;
            for row in analysis.finish().into_iter().filter(|r| !r.suggested && !r.name && r.word.chars().all(|c| LETTERS.contains(c))) {
                *files.entry(row.word).or_default() += 1;
            }
            Ok(())
        });
        if let Err(e) = visited {
            eprintln!("{path}: {e}");
        }
    }
    println!("# Reči iste u oba jezika. Pravi ih examples/obicne.rs od pregledanih titlova.");
    for (word, _) in files.iter().filter(|(_, n)| **n >= 3) {
        println!("{word}");
    }
}
