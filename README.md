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

Obrada dokumenata radi lokalno. Program nema telemetriju.

## Obeležavanje izmena u verziji 2.4.1

Posle konverzije crveno su podvučene izvorne reči, a zeleno njihove zamene.
Oznake su samo za prikaz. Za povratak na uređivanje nalepljenog teksta
isključi **Označi izmene u tekstu**.

## Pregled nepoznatih reči

Posle konverzije klikni **Nepoznate reči...**, ili na stranici **Više fajlova**
izaberi **Analiziraj reči** za više titlova odjednom. Za svaku reč vidiš primer
iz titla i broj pojavljivanja.

- **Verovatno za zamenu** prikazuje reči koje liče na hrvatske ili ijekavske.
  **Sve osim imena** i **Sve reči** proširuju spisak.
- Upiši zamenu i pritisni Enter ili **Dodaj**. Par se čuva u ličnom rečniku i
  važi od sledeće konverzije, a kursor prelazi na sledeću reč. Program sam bira
  bazu: „ljepotica → lepotica” ide u ijekavicu i ekavicu, a „tiskar → štampar”
  u hrvatski i srpski. Par važi samo kad je ta transformacija uključena.
- **U redu je** označava reč koja ostaje ista. Više se ne prikazuje u pregledu.
  Te reči su u `~/.local/share/jezicar/u-redu.json`, a **Vrati odobrene** ih vraća.
- **Poništi** vraća poslednju odluku. **HJP ↗** otvara reč na Hrvatskom jezičnom portalu.

Dodaje se samo upisani oblik, pa padeže i lica treba upisati posebno. Par važi u
oba smera.

## Pregled reči u verziji 2.4.0

U pregledu fajla klikni broj reda. Strelice ↑ ↓ biraju prikazani red, ← → biraju
reč u panelu, a Esc zatvara panel. Posle uređivanja polja klikni reč da vratiš
fokus na navigaciju. Uključi **Samo izmenjene reči** za pregled zamena.
Isključi filter za pregled svih reči. Znak **?** znači da oblik nije pronađen
u bazama leksike i dijalekta. I ispravne reči mogu imati ovu oznaku.

**Rečnik ↗** šalje izabranu reč latinicom Hrvatskom jezičnom portalu kroz
pregledač. **Lični rečnik** otvara uređivanje lokalne zamene.
**Sačuvaj predlog** čuva par u `~/.local/share/jezicar/predlozi.tsv`.
Predlozi se ne primenjuju automatski. Možeš ih izvesti kao TSV i pregledati
pre slanja.

Za slanje upiši HTTPS adresu prijemnika u `~/.config/jezicar/predlozi-url.txt`.
Putanje prate XDG podešavanja. Podrazumevano nema servera. **Pošalji** traži
potvrdu pa šalje sve sačuvane parove kao UTF-8 TSV putem POST zahteva.
Server prima zaglavlje `Izvor` i `Zamena` odvojeno tabulatorom i po jedan
par u redu. Prihvataju se odgovori 200, 201, 202 i 204. Administrator pregleda
predloge pre ručnog uključivanja u leksikon.

## Arhive i analiza u verziji 2.3.0

Na Linuxu su za čitanje ZIP i RAR arhiva potrebni biblioteka `libarchive` i lokalitet
`C.UTF-8`. Arch paket navodi biblioteku kao zavisnost. Arhivu otvori direktno ili
je dodaj na stranici **Više fajlova**.

- **Analiziraj reči** pregleda izvorne SRT i TXT fajlove bez snimanja. Primere,
  nazive fajlova i broj pojavljivanja vidiš u rezultatima. Pretraga obuhvata sve
  stranice.
- **Izvezi TSV…** čuva sve stranice koje odgovaraju pretrazi i filteru. Tabela sadrži primere iz privatnih fajlova i kolonu za zamenu. Izvoz ne menja bazu.
- **Obradi sve** snima konvertovane fajlove iz svake arhive u poseban novi folder
  uz podešeni sufiks. Broj ispred imena razdvaja istoimene fajlove. Arhiva se ne menja.

Analiza proverava do 50.000 različitih kandidata izvan baza za leksiku i dijalekat.
Preskače reči zajedničke za oba jezika (`data/obicne.txt`), oznake, tajming, linkove, velike skraćenice i reči kraće od četiri
ili duže od 48 slova. Među rezultatima mogu biti ispravne reči i imena.
Podržane su nešifrovane arhive do 128 MB sa najviše tri dodatna nivoa,
4.096 stavki i 256 MB ukupno pročitanog sadržaja. Pojedinačni fajl ili
unutrašnja arhiva mogu imati do 50 MB.

## Konverzija

Kad su uključeni hrvatski → srpski i ijekavica → ekavica, Jezičar prvo primenjuje
leksiku. Tako „omjer” postaje „odnos”, a ime „Omer” ostaje isto. Ostali koraci
zadržavaju svoja mesta. Svaki od ova dva koraka može da se koristi i zasebno.

Za odabrane imenice na *-telj* Jezičar prepoznaje izraze poput „jednog čitatelja”,
„nekoliko čitatelja” i „dragi čitatelju”. Rezultati su „jednog čitaoca”,
„nekoliko čitalaca” i „dragi čitaoče”. Pravila koriste okolne reči unutar jednog
titlovskog bloka. Za ove imenice podržani su i celi brojevi zapisani ciframa, npr. „2 čitaoca”, „12 čitalaca” i „22 čitaoca”.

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

### Opcioni prijemnik za administratora

Na serveru pokreni `python3 alati/prijem_predloga.py` kao običan korisnik.
Prijemnik sluša samo na `127.0.0.1:8765/predlozi`. Za udaljeni pristup postavi
HTTPS posrednik koji ograničava pristup, učestalost i veličinu zahteva (512 KiB).
Prijemnik nema sopstvenu autentifikaciju. Svaki prihvaćeni fajl čuva zasebno
u `~/.local/share/jezicar/primljeno/`. Ne objavljuj taj direktorijum.
