# Jezicar

Offline desktop alat za rad sa srpskim jezikom. Napisan je u Rustu, sa Slint interfejsom.

- **Ijekavica ⇄ Ekavica**, sa preko 20.000 parova oblika reči
- **Hrvatski ⇄ Srpski**: razlike u rečima (zrakoplov → avion, travanj → april)
- **Latinica ⇄ Ćirilica**, uz izuzetke kao što su „nadživeti” i „injekcija”
- **Titlovi (.srt)**: menja se samo tekst, a vremena, brojevi i oznake ostaju isti
- **Više fajlova odjednom**, bez diranja originala
- **Sopstveni rečnici i blackliste**, posebno za svaku bazu
- **Učenje jezika**: lekcije, vežbe i raspored ponavljanja
- **Dodaci** za nove jezike, rečnike i formate

Program ne koristi internet, naloge ni telemetriju.

## Instalacija na Arch Linuxu

```bash
git clone https://github.com/Kosava/Jezicar.git jezicar
cd jezicar
makepkg -si
jezicar
```

Prva izgradnja preuzima Rust biblioteke, pa joj treba internet i nekoliko minuta. Ako koristiš
`rustup` umesto paketa `rust`, prvo pokreni `rustup default stable`.

Uklanjanje: `sudo pacman -R jezicar`. Tvoji podaci pri tome ostaju.

### Bez paketa

```bash
cargo run --release -p jezicar
```

Treba ti Rust 1.95 ili noviji, `fontconfig` i `pkgconf`.

## Upotreba

1. Upiši ili nalepi tekst, ili otvori fajl (`Ctrl+O`).
2. Desno uključi transformacije. Izvršavaju se odozgo nadole.
3. Klikni **Konvertuj** (`Ctrl+Enter`).
4. Pregledaj rezultat. Kod fajlova su izmenjeni redovi obojeni.
5. Sačuvaj (`Ctrl+S`).

Spisak **Proveri ove reči** prikazuje reči kod kojih program ne može sam da odluči. Na primer,
„svet” može biti „svijet” ili „svet” (svetac).

**Hrvatski titl na srpski, ekavicu:** uključi `Hrvatski → Srpski` i `Ijekavica → Ekavica`.

| Prečica | Radnja |
| --- | --- |
| `Ctrl+O` | Otvori fajl |
| `Ctrl+Enter` | Konvertuj |
| `Ctrl+S` | Sačuvaj kao |
| `Ctrl+F` | Pronađi |
| `Ctrl+,` | Podešavanja |
| `Ctrl+Q` | Izlaz |

Fajlovi mogu i sa komandne linije: `jezicar film.srt` ili `jezicar *.srt`.

### Enkoding

Program prepoznaje UTF-8, UTF-16, Windows-1250, ISO-8859-2 i Windows-1251, i snima u istom
enkodingu. Ako rezultat u njega ne staje (ćirilica u Windows-1250), snima UTF-8 i to javlja.
Ako je pogodio pogrešno, izaberi drugi enkoding pored imena fajla. Dugme **Popravi kvačice**
ispravlja tekst koji je već pokvaren („èeka” → „čeka”).

### Rečnici i blacklista

Na stranici **Rečnici** izaberi bazu, pa dodaj ili ukloni reč. Izmene se čuvaju odmah.

- Tvoja reč ima prednost nad ugrađenom.
- Reč sa blackliste se u toj bazi nikad ne menja, ni latinicom ni ćirilicom.
- Unosi se tačan oblik. Za „mačka” i „mačke” potrebna su dva unosa.

## Gde su podaci

| Šta | Putanja |
| --- | --- |
| Podešavanja | `~/.config/jezicar/settings.json` |
| Tvoje reči i blackliste | `~/.local/share/jezicar/recnici/` |
| Lekcije | `~/.local/share/jezicar/ucenje.json` |
| Dodaci | `~/.local/share/jezicar/dodaci/` |

Za rezervnu kopiju sačuvaj ova dva foldera. Promenljiva `JEZICAR_HOME` ih premešta na drugo mesto.
Oštećen fajl se ne briše, nego dobija nastavak `.osteceno`.

## Pravljenje dodatka

Dodatak je folder sa dva fajla i ne izvršava nikakav kod. Primer je u `dodaci/sr-en`.

`plugin.json`:

```json
{
  "id": "sr-de",
  "name": "Srpski ⇄ Nemački",
  "version": "1.0.0",
  "description": "Moj rečnik",
  "left": "Srpski",
  "right": "Nemački",
  "words": "reci.tsv",
  "blacklist": ["Haus"],
  "extensions": ["vtt"],
  "input": "subtitles"
}
```

`reci.tsv` ima po jedan par u redu, razdvojen tabulatorom:

```
kuća	Haus
dobro jutro	guten Morgen
```

- `extensions` i `input` nisu obavezni. `input` je `text` ili `subtitles`.
- Instalacija: **Podešavanja → Dodaci → Dodaj dodatak**, pa izaberi folder.
- Oba smera se sama pojavljuju među transformacijama.

## Ograničenja

- Prevod ide reč po reč, bez gramatike. „Zrakoplovna tvrtka” postaje „Avionska firma”.
- Kada se rod razlikuje, pridev ostaje u starom rodu: „novi tjedan” postaje „novi nedelja”.
- Reč koje nema u bazi ostaje ista. Dodaj je u **Rečnicima**.
- Ekavica → ijekavica je teži smer. Proveri reči sa spiska.
- **Prevlačenje fajlova ne radi na Waylandu**, jer ga biblioteka winit 0.30 tu ne podržava. Koristi
  `Ctrl+O` ili pokreni `env -u WAYLAND_DISPLAY jezicar` (preko XWaylanda).

## Ako nešto ne radi

- **Dugme Otvori ne radi ništa:** nedostaje portal za tvoje okruženje. Za labwc i Sway instaliraj
  `xdg-desktop-portal-gtk`, za KDE `xdg-desktop-portal-kde`. Može i `zenity`.
- **Prozor je prazan ili se ne otvara:** probaj `SLINT_BACKEND=winit-software jezicar`.

## Struktura

```
crates/jezicar-core    jezgro: konverzije, titlovi, enkodinzi, rečnici, dodaci, učenje
  data/                jezičke baze i opis njihovog formata
  tests/               testovi konverzije
crates/jezicar-gui     prozor: src/ (Rust) i ui/ (Slint)
dodaci/sr-en           primer dodatka
alati/                 alat za izvođenje proverenih parova
paket/                 jezicar.desktop
arhiva/                stara baza iz Python verzije, nije u upotrebi
```

Jezgro ne zna za interfejs. Interfejs ne sadrži nijedno jezičko pravilo.

Testovi: `cargo test --workspace`. Provera koda: `cargo clippy --workspace --all-targets`.

## Licenca

GPL-3.0-or-later. Slint se koristi pod GPL-3.0. Fajl `dijalekat.provereno.tsv` izveden je iz
pravopisnih rečnika dict-sr (GPL/LGPL) i dict-hr (LGPL-2.1).
