# Jezičke baze

| Fajl | Sadržaj |
| --- | --- |
| `dijalekat.lex` | Ručno pisan leksikon ijekavica ⇄ ekavica |
| `dijalekat.provereno.tsv` | Dopunski parovi koje potvrđuju srpski i hrvatski pravopisni rečnik |
| `dijalekat.dvosmisleno` | Ekavske reči sa više ijekavskih oblika; prvi se koristi |
| `leksika.lex` | Hrvatski ⇄ srpski (razlike u rečima) |
| `leksika.dvosmisleno` | Srpske reči sa više hrvatskih prevoda |

## Format `.lex`

```
# komentar
> fut bit radit govorit      bit ću → biću, radit će → radiće, govorit ćemo → govorićemo
> fut skuhat=skuvat          skuhat ću → skuvaću
= poslije | posle            tačan par, sme da ima razmake
f rijek rek                  ženski rod: rijeka/reka, rijeke/reke, rijeci/reci...
vi riješ reš +_,raz          riješiti/rešiti i razriješiti/razrešiti (_ je bez prefiksa)
> = vjerojatno | verovatno   važi samo sleva nadesno
> = zato što | zato što       čuva ceo izraz od pojedinačnih zamena u ovom smeru
```

Vrste reči: `adj adj0 adjm` (pridevi), `m ms mj ov ev` (muški rod), `f fi` (ženski),
`n nj` (srednji), `vi va vuj viv vat jeti pi pe` (glagoli). Tačni nastavci su u
`src/lexemes.rs`.

Posle izmene pokreni `cargo test -p jezicar-core`. Sve oblike ispisuje
`cargo run -p jezicar-core --example ispis dijalekat`.
