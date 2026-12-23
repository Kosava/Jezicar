# TODO

Redosled u svakoj grupi je po važnosti.

## Pre prve javne verzije

- [ ] Probati na pravom Archu: `makepkg -si`, X11 i Wayland (labwc), svetla i tamna tema
- [ ] Probati dijaloge za otvaranje i snimanje preko portala
- [ ] Probati prevlačenje fajlova na X11
- [ ] Propustiti 10 pravih titlova i zapisati reči koje fale ili su pogrešne
- [ ] Dodati fajl `LICENSE` sa punim tekstom GPL-3.0
- [x] Napraviti git repozitorijum i upisati `url` u `PKGBUILD`

## Jezička tačnost

- [ ] Izbor oblika za nesigurnu reč klikom, za jedno mesto ili za ceo tekst
- [ ] Prepoznavanje iz konteksta: „ne smije” (sme) i „smije se” (smeje se) rade, dodati slične parove
- [ ] Slaganje roda uz zamenjenu imenicu („novi tjedan” → „nova nedelja”)
- [ ] Dopuniti Hrvatski ⇄ Srpski: glagoli, zanimanja, hrana, saobraćaj
- [ ] Pregledati stari `arhiva/baza_eka_ije.json` i preuzeti ispravne parove
- [ ] „da + prezent” i infinitiv (hoću raditi / hoću da radim) kao posebna, opciona transformacija
- [ ] Futur: „radit ću” → „radiću”
- [ ] Još izuzetaka za nj i dž u konverziji pisma

## Rečnici

- [ ] Unos reči sa svim padežima ili licima odjednom (jezgro to već ume kroz `.lex`)
- [ ] Uvoz i izvoz korisničkih reči (TSV, JSON)
- [ ] Vraćanje obrisane ugrađene reči i poništavanje poslednje izmene
- [ ] Dodavanje u rečnik ili blacklistu desnim klikom na reč u rezultatu

## Titlovi i fajlovi

- [ ] Izmena pojedinačnog reda rezultata pre snimanja
- [ ] Ugrađeni formati .vtt i .ass
- [ ] Prevlačenje fajlova na Waylandu, kada ga winit ili Slint podrže
- [ ] Podfolderi u obradi više fajlova
- [ ] Skok na sledeću izmenu tastaturom

## Učenje

- [ ] Izmena postojeće kartice
- [ ] Vežba u oba smera i izbor između ponuđenih odgovora
- [ ] Uvoz reči iz TSV fajla (Anki)
- [ ] Pregled napretka po danima

## Interfejs

- [ ] Pamćenje veličine prozora
- [ ] Isticanje izmenjenih reči, a ne samo redova
- [ ] Interfejs na ćirilici i na engleskom
- [ ] Provera čitačem ekrana (Orca)

## Izdavanje

- [ ] Automatska izgradnja i testovi pri svakoj izmeni (CI)
- [ ] Paket na AUR-u, uz `.SRCINFO`
- [ ] Windows i macOS: kod je pripremljen, ali nije proban
- [ ] Komandna linija bez prozora: `jezicar --konvertuj ije_eka film.srt`

## Urađeno u verziji 2.0.0

- [x] Prelazak sa Pythona i PyQt6 na Rust i Slint
- [x] Konverzija pisma više ne menja reči
- [x] Titlovi ne mogu da nestanu, ni kada je format neispravan
- [x] CP1250 se pravilno prepoznaje, a enkoding originala se čuva
- [x] Neuspelo snimanje ne oštećuje postojeći fajl
- [x] Ćirilični tekst se konvertuje direktno
- [x] HTML oznake i linkovi ostaju netaknuti
- [x] Reči sa velikim slovom u rečniku ne prekidaju konverziju
- [x] Sva podešavanja, rečnici, blackliste i dodaci stvarno rade i čuvaju se
- [x] Nova jezička baza, proverena sa dva pravopisna rečnika
