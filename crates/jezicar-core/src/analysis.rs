//! Kandidati za ručnu proveru. Odsustvo iz baze zamena nije dokaz greške.
use crate::{
    dictionary::Direction,
    engine::latin_lower,
    script, subtitles,
    tokens::{tokenize, Kind},
    Engine, Format,
};
use std::{
    collections::HashMap,
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Debug)]
pub struct Candidate {
    pub word: String,
    pub count: usize,
    pub example: String,
    pub source: String,
    pub suggested: bool,
}

#[derive(Default)]
pub struct Analysis {
    words: HashMap<String, Candidate>,
    pub limited: bool,
}

fn possible_variant(word: &str) -> bool {
    [
        "vje", "bje", "pje", "mje", "rje", "tje", "djec", "sjec", "djel", "tjed", "ljep", "ljek", "uvjet", "zračno",
        "glazb", "izvješ", "sudjel", "računal", "iznim", "tisuć", "sveuč", "obitelj", "povij", "zaposlen", "predsjed",
        "vjero", "svjet", "odvjet",
    ]
    .iter()
    .any(|part| word.contains(part))
        || (word.contains("ije")
            && !word.ends_with("ije")
            && ![
                "nijed", "brijem", "vijetnam", "ubije", "pije", "dobije", "krije", "bije", "smiješ", "karijer",
                "klijen", "higijen", "pacijent",
            ]
            .iter()
            .any(|s| word.contains(s)))
}

impl Analysis {
    pub fn scan(
        &mut self,
        engine: &Engine,
        text: &str,
        format: Format,
        source: &str,
        stop: &AtomicBool,
    ) -> Result<(), String> {
        let dbs: Vec<_> = ["dijalekat", "leksika"]
            .iter()
            .filter_map(|id| engine.database(id))
            .collect();
        let normalized = script::compose(text);
        let lines: Vec<_> = normalized.split_inclusive('\n').collect();
        let flags = subtitles::text_lines(&lines, format);
        let mut i = 0;
        while i < lines.len() {
            if stop.load(Ordering::Relaxed) {
                return Err("Zaustavljeno.".into());
            }
            if !flags[i] || lines[i].trim().is_empty() {
                i += 1;
                continue;
            }
            let start = i;
            i += 1;
            while format == Format::Subtitles && i < lines.len() && flags[i] && !lines[i].trim().is_empty() {
                i += 1;
            }
            let block = lines[start..i].concat();
            let tokens = tokenize(&block);
            let mut covered = 0;
            for (j, t) in tokens.iter().enumerate() {
                if j < covered || t.kind != Kind::Word {
                    continue;
                }
                if stop.load(Ordering::Relaxed) {
                    return Err("Zaustavljeno.".into());
                }
                let word = latin_lower(t.text);
                if dbs.iter().any(|db| db.is_blacklisted(&word)) {
                    continue;
                }
                for db in &dbs {
                    let mut phrase = word.clone();
                    for (k, p) in tokens[j + 1..]
                        .chunks_exact(2)
                        .take(db.max_words(Direction::LeftToRight).saturating_sub(1))
                        .enumerate()
                    {
                        if !p[0].text.trim().is_empty() || p[1].kind != Kind::Word {
                            break;
                        }
                        phrase.push(' ');
                        phrase.push_str(&latin_lower(p[1].text));
                        if db.lookup(&phrase, Direction::LeftToRight).is_some() {
                            covered = covered.max(j + 3 + 2 * k);
                        }
                    }
                }
                if j < covered || !(4..=48).contains(&word.chars().count()) || t.text.chars().all(char::is_uppercase) {
                    continue;
                }
                if let Some(row) = self.words.get_mut(&word) {
                    row.count += 1;
                    continue;
                }
                if dbs.iter().any(|db| {
                    db.lookup(&word, Direction::LeftToRight).is_some()
                        || db.lookup(&word, Direction::RightToLeft).is_some()
                }) {
                    continue;
                }
                if self.words.len() >= 50000 {
                    self.limited = true;
                    continue;
                }
                let offset = t.text.as_ptr() as usize - block.as_ptr() as usize;
                let context = &block[..offset];
                let begin = context.char_indices().rev().nth(48).map_or(0, |(n, _)| n);
                let example = block[begin..]
                    .chars()
                    .take(140)
                    .collect::<String>()
                    .replace(['\r', '\n', '\t'], " ");
                let suggested = possible_variant(&word);
                self.words.insert(
                    word.clone(),
                    Candidate {
                        word,
                        count: 1,
                        example,
                        source: source.chars().take(130).collect(),
                        suggested,
                    },
                );
            }
        }
        Ok(())
    }

    pub fn finish(self) -> Vec<Candidate> {
        let mut words: Vec<_> = self.words.into_values().collect();
        words.sort_unstable_by(|a, b| {
            b.suggested
                .cmp(&a.suggested)
                .then(b.count.cmp(&a.count))
                .then(a.word.cmp(&b.word))
        });
        words
    }
}

impl Candidate {
    pub fn matches(&self, query: &str, only_suggested: bool) -> bool {
        (!only_suggested || self.suggested) && self.word.contains(query)
    }
}

/// Tabela se otvara u programima za rad sa tabelama. Primer iz titla je
/// običan tekst čak i ako počinje znakom formule.
pub fn export_tsv(rows: &[Candidate], query: &str, only_suggested: bool) -> String {
    use std::fmt::Write;
    fn cell(raw: &str) -> String {
        let mut value = raw.replace(char::is_control, " ").replace('"', "”");
        if value.trim_start().starts_with(['=', '+', '-', '@']) {
            value.insert(0, '\'');
        }
        value
    }
    let mut out = String::from("Reč\tPredložena zamena\tPojavljivanja\tIstaknuta\tFajl\tPrimer\n");
    for row in rows.iter().filter(|r| r.matches(query, only_suggested)) {
        let flag = if row.suggested { "da" } else { "ne" };
        writeln!(
            out,
            "{}\t\t{}\t{flag}\t{}\t{}",
            cell(&row.word),
            row.count,
            cell(&row.source),
            cell(&row.example)
        )
        .unwrap();
    }
    out
}
