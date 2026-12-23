//! Izvršavanje niza transformacija nad tekstom.

use crate::{
    dictionary::{Database, Direction},
    lexemes, plugins, script,
    storage::Paths,
    subtitles::{self, Format},
    tokens::{tokenize, Kind, Token},
};
use std::collections::{BTreeMap, HashSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransformInfo {
    pub id: String,
    pub name: String,
    /// Suprotan smer. Ne mogu biti uključeni istovremeno.
    pub opposite: String,
    pub database: String,
}

#[derive(Debug, Clone, Copy)]
enum Operation {
    Words(Direction),
    ToCyrillic,
    ToLatin,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ambiguous {
    pub word: String,
    pub used: String,
    pub options: Vec<String>,
    pub count: usize,
}

#[derive(Debug, Default, Clone)]
pub struct Stats {
    pub replaced: usize,
    pub blacklisted: usize,
    ambiguous: BTreeMap<String, Ambiguous>,
}

impl Stats {
    /// Reči kod kojih rečnik ne može sam da odluči, od najčešće.
    pub fn ambiguous(&self) -> Vec<&Ambiguous> {
        let mut all: Vec<_> = self.ambiguous.values().collect();
        all.sort_by_key(|a| std::cmp::Reverse(a.count));
        all
    }
}

#[derive(Debug, Default, Clone)]
pub struct Output {
    pub text: String,
    pub stats: Stats,
}

#[derive(Debug, Clone, Default)]
pub struct Engine {
    databases: Vec<Database>,
    transforms: Vec<(TransformInfo, Operation)>,
    /// Nastavci fajlova koje dodaju dodaci.
    pub extensions: Vec<(String, Format)>,
}

impl Engine {
    /// Samo ugrađene baze, bez korisničkih izmena i dodataka.
    pub fn builtin() -> Self {
        let read = |src| lexemes::expand(src).expect("ugrađeni leksikon mora biti ispravan");
        let mut e = Self::default();

        // Ručno pisan leksikon ima prednost; provereni spisak dopunjuje samo reči kojih u njemu nema.
        let mut dialect = read(include_str!("../data/dijalekat.lex"));
        let known: HashSet<String> = dialect.iter().map(|x| x.pair.0.clone()).collect();
        let verified = lexemes::read_tsv(include_str!("../data/dijalekat.provereno.tsv")).expect("ugrađeni spisak mora biti ispravan");
        dialect.extend(verified.into_iter().filter(|x| !known.contains(&x.pair.0)));

        e.add_dictionary(
            Database::new("leksika", "Hrvatski ⇄ Srpski", "Hrvatski", "Srpski", read(include_str!("../data/leksika.lex")))
                .with_preferred(include_str!("../data/leksika.dvosmisleno")),
            ("hr_sr", "sr_hr"),
        );
        e.add_dictionary(
            Database::new("dijalekat", "Ijekavica ⇄ Ekavica", "Ijekavica", "Ekavica", dialect)
                .with_preferred(include_str!("../data/dijalekat.dvosmisleno"))
                .with_blacklist(["baterije", "genije"]),
            ("ije_eka", "eka_ije"),
        );
        e.databases.push(Database::new("pismo", "Latinica ⇄ Ćirilica", "", "", vec![]));
        for (id, name, opposite, op) in [
            ("lat_cyr", "Latinica → Ćirilica", "cyr_lat", Operation::ToCyrillic),
            ("cyr_lat", "Ćirilica → Latinica", "lat_cyr", Operation::ToLatin),
        ] {
            let info = TransformInfo {
                id: id.into(), name: name.into(), opposite: opposite.into(), database: "pismo".into(),
            };
            e.transforms.push((info, op));
        }
        e
    }

    /// Ugrađene baze, uključeni dodaci i korisničke izmene. Vraća i upozorenja za prikaz.
    pub fn load(paths: &Paths, disabled_plugins: &[String]) -> (Self, Vec<String>) {
        let mut e = Self::builtin();
        let (found, mut warnings) = plugins::discover(&plugins::dir(paths));
        for p in found.into_iter().filter(|p| !disabled_plugins.contains(&p.manifest.id)) {
            match p.load() {
                Ok(db) => {
                    let id = db.id.clone();
                    e.extensions.extend(p.manifest.extensions.iter().map(|x| (x.to_lowercase(), p.manifest.format())));
                    e.add_dictionary(db, (&format!("{id}:napred"), &format!("{id}:nazad")));
                }
                Err(err) => warnings.push(format!("Dodatak {}: {err}", p.manifest.name)),
            }
        }
        for db in &mut e.databases {
            warnings.extend(db.load_user(&paths.data.join("recnici")));
        }
        (e, warnings)
    }

    fn add_dictionary(&mut self, db: Database, (forward, backward): (&str, &str)) {
        for (id, opposite, from, to, dir) in [
            (forward, backward, &db.left, &db.right, Direction::LeftToRight),
            (backward, forward, &db.right, &db.left, Direction::RightToLeft),
        ] {
            let info = TransformInfo {
                id: id.into(), name: format!("{from} → {to}"), opposite: opposite.into(), database: db.id.clone(),
            };
            self.transforms.push((info, Operation::Words(dir)));
        }
        self.databases.push(db);
    }

    pub fn transforms(&self) -> impl Iterator<Item = &TransformInfo> {
        self.transforms.iter().map(|t| &t.0)
    }

    pub fn databases(&self) -> &[Database] {
        &self.databases
    }

    pub fn database(&self, id: &str) -> Option<&Database> {
        self.databases.iter().find(|d| d.id == id)
    }

    pub fn database_mut(&mut self, id: &str) -> Option<&mut Database> {
        self.databases.iter_mut().find(|d| d.id == id)
    }

    pub fn format_of(&self, path: &std::path::Path) -> Format {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        self.extensions.iter().find(|e| e.0 == ext).map(|e| e.1).unwrap_or_else(|| Format::from_path(path))
    }

    /// Izvršava transformacije zadatim redosledom. Broj redova u izlazu je uvek isti kao u ulazu.
    pub fn run(&self, text: &str, format: Format, ids: &[String]) -> Result<Output, String> {
        let mut steps = Vec::new();
        for id in ids {
            let (info, op) = self.transforms.iter().find(|t| &t.0.id == id).ok_or_else(|| format!("Nepoznata transformacija: {id}"))?;
            if ids.contains(&info.opposite) {
                return Err(format!("„{}” i suprotan smer ne mogu zajedno.", info.name));
            }
            let db = self.database(&info.database).ok_or("Baza nije učitana")?;
            steps.push((db, *op));
        }

        let text = script::compose(text);
        let lines: Vec<&str> = text.split_inclusive('\n').collect();
        let mut out = Output { text: String::with_capacity(text.len() * 2), stats: Stats::default() };
        let editable = subtitles::text_lines(&lines, format);
        let mut i = 0;
        while i < lines.len() {
            let start = i;
            let line = lines[i];
            let is_text = editable[i];
            i += 1;
            if !is_text {
                out.text.push_str(line);
                continue;
            }
            // Više redova jednog titla može sadržati jedan izraz.
            if format == Format::Subtitles && !line.trim().is_empty() {
                while i < lines.len() && editable[i] && !lines[i].trim().is_empty() {
                    i += 1;
                }
            }
            let mut current = lines[start..i].concat();
            for (db, op) in &steps {
                current = apply(&current, db, *op, &mut out.stats);
            }
            out.text.push_str(&current);
        }
        Ok(out)
    }
}

fn apply(line: &str, db: &Database, op: Operation, stats: &mut Stats) -> String {
    let tokens = tokenize(line);
    let mut out = String::with_capacity(line.len() + 16);
    let mut i = 0;
    while i < tokens.len() {
        let t = tokens[i];
        if t.kind == Kind::Fixed {
            out.push_str(t.text);
            i += 1;
            continue;
        }
        // „X-zraka” označava zračenje, a „što je 5 puta” poređenje.
        if db.id == "leksika" && matches!(op, Operation::Words(Direction::LeftToRight)) {
            let radiation = t.text.eq_ignore_ascii_case("zraka") && i >= 2
                && matches!(tokens[i - 1].text, "-" | "‑" | "–")
                && tokens[i - 2].text.eq_ignore_ascii_case("x");
            let comparison = matches!(t.text, "što" | "Što" | "ŠTO")
                && tokens.get(i + 1).is_some_and(|t| t.text.trim().is_empty())
                && tokens.get(i + 2).is_some_and(|t| t.text.eq_ignore_ascii_case("je"))
                && tokens.get(i + 3).is_some_and(|t| t.text.trim().parse::<u32>().is_ok())
                && tokens.get(i + 4).is_some_and(|t| t.text.eq_ignore_ascii_case("puta"));
            if radiation || comparison {
                out.push_str(t.text);
                i += 1;
                continue;
            }
        }
        i += match op {
            Operation::Words(dir) => replace_words(&tokens[i..], db, dir, &mut out, stats),
            Operation::ToCyrillic | Operation::ToLatin => {
                let new = if matches!(op, Operation::ToCyrillic) { script::to_cyrillic(t.text) } else { script::to_latin(t.text) };
                match new.filter(|n| n != t.text) {
                    Some(_) if db.is_blacklisted(&latin_lower(t.text)) => {
                        stats.blacklisted += 1;
                        out.push_str(t.text);
                    }
                    Some(n) => {
                        stats.replaced += 1;
                        out.push_str(&n);
                    }
                    None => out.push_str(t.text),
                }
                1
            }
        };
    }
    out
}

fn latin_lower(word: &str) -> String {
    script::to_latin(word).unwrap_or_else(|| word.to_owned()).to_lowercase()
}

/// Traži najduži izraz iz rečnika koji počinje prvom rečju. Vraća broj potrošenih tokena.
fn replace_words(tokens: &[Token], db: &Database, dir: Direction, out: &mut String, stats: &mut Stats) -> usize {
    let first = tokens[0].text;
    let cyrillic = first.chars().next().is_some_and(script::is_cyrillic);

    // Normalizuj razmake samo za pretragu u rečniku.
    let mut keys = vec![latin_lower(first)];
    if db.is_blacklisted(&keys[0]) {
        stats.blacklisted += 1;
        out.push_str(first);
        return 1;
    }
    for pair in tokens[1..].chunks(2).take(db.max_words(dir) - 1) {
        let [space, word] = pair else { break };
        let lower = latin_lower(word.text);
        if word.kind != Kind::Word || db.is_blacklisted(&lower) {
            break;
        }
        // Zarez ispred „što” može razdvojiti zaštićen izraz („ono, što…”).
        // Preko njega se ne vrše zamene i ne spajaju se glagoli.
        if lower == "što" && space.text.trim() == "," {
            let key = format!("{} što", keys.last().unwrap());
            if db.lookup(&key, dir).is_some_and(|opts| opts.len() == 1 && opts[0] == key) {
                keys.push(key);
            }
            break;
        }
        if !space.text.chars().all(char::is_whitespace) {
            break;
        }
        keys.push(format!("{} {lower}", keys.last().unwrap()));
    }

    for (n, key) in keys.iter().enumerate().rev() {
        let Some(options) = db.lookup(key, dir) else { continue };
        let used = 2 * n + 1;
        let source: String = tokens[..used].iter().map(|t| t.text).collect();
        let chosen = &options[0];
        if n > 0 && chosen == key && options.len() == 1 {
            out.push_str(&source);
            return used;
        }
        let custom_spacing = tokens[..used].iter().skip(1).step_by(2).any(|t| t.text != " ");
        // Kod sažimanja izraza ne smemo izgubiti prelom ili posebne razmake.
        if custom_spacing && chosen.split(' ').count() != n + 1 {
            continue;
        }
        if options.len() > 1 {
            let entry = stats.ambiguous.entry(key.clone()).or_insert_with(|| Ambiguous {
                word: key.clone(), used: chosen.clone(), options: options.to_vec(), count: 0,
            });
            entry.count += 1;
        }
        let mut new = match_case(&source, chosen);
        if cyrillic {
            new = new
                .split(' ')
                .map(|w| script::to_cyrillic(w).unwrap_or_else(|| w.to_owned()))
                .collect::<Vec<_>>()
                .join(" ");
        }
        if custom_spacing {
            let mut spaced = String::with_capacity(source.len());
            for (j, word) in new.split(' ').enumerate() {
                if j > 0 {
                    spaced.push_str(tokens[2 * j - 1].text);
                }
                spaced.push_str(word);
            }
            new = spaced;
        }
        if new != source {
            stats.replaced += 1;
        }
        out.push_str(&new);
        return used;
    }
    out.push_str(first);
    1
}

/// Prenosi velika slova: VRIJEME → VREME, Vrijeme → Vreme, vrijeme → vreme.
fn match_case(source: &str, target: &str) -> String {
    let mut letters = source.chars().filter(|c| c.is_alphabetic());
    let first_upper = letters.next().is_some_and(char::is_uppercase);
    let mut rest = letters.peekable();
    if first_upper && rest.peek().is_some() && rest.all(char::is_uppercase) {
        return target.to_uppercase();
    }
    if !first_upper {
        return target.to_owned();
    }
    let mut chars = target.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}
