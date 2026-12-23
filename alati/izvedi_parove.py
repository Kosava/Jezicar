#!/usr/bin/env python3
"""Izvodi parove ijekavica/ekavica koje potvrđuju dva nezavisna pravopisna rečnika.

Par ulazi u bazu samo ako:
  - ijekavski oblik postoji u hrvatskom, a ne postoji u srpskom rečniku, i
  - tačno jedna zamena ije/je → e daje reč iz srpskog rečnika.
Ako ekavski oblik postoji i u hrvatskom rečniku, reč nije sigurno jatovska,
pa par važi samo u smeru ijekavica → ekavica (oznaka > u trećoj koloni).

Upotreba (potrebni su npm paketi dictionary-hr i dictionary-sr-latn, i pip paket spylls):
  izvedi_parove.py HR/index SR-LATN/index > crates/jezicar-core/data/dijalekat.provereno.tsv
"""
import itertools
import re
import sys

from spylls.hunspell import Dictionary

# Nastavci u kojima je „je” deo nastavka, a ne jat (pisanje, zapaljen, polje, kopije).
NOT_YAT = re.compile(
    r"(?:nj|lj|[bvmpfčćšžđtdrzsckgh]j)e(?:m|g|ga|mu)?$"
    r"|ije(?:m|š|mo|te|g|ga|mu|r|ra|ri|re|ru|rom|rima)?$"
    r"|jen(?:|a|o|i|e|u|og|oga|om|ome|omu|oj|im|ima|ih|je|ja|ju|jem|jima)$"
)
# Slučajna poklapanja različitih reči.
DENY = re.compile(
    r"^(?:mjed|odjel(?!j)|tijek|tijel[ac]|tiječ|(?:is|pri|pre|pro|ras|s|u|po|na|za)tječ|stiječ|pijetala|prijebi"
    r"|sjeb[ei]$|njemoć|bijeno|bijen[ui]|niječem|mijelin|servijet|kopjejk|definijen)"
)


def forms(path):
    d = Dictionary.from_files(path)
    sfx = {}
    for flag, group in d.aff.SFX.items():
        sfx[flag] = group
    out = set()

    def expand(word, flags, depth):
        for flag in flags:
            for s in sfx.get(flag, ()):
                if word.endswith(s.strip) and s.cond_regexp.search(word):
                    new = word[: len(word) - len(s.strip)] + s.add
                    out.add(new)
                    if depth and s.flags:
                        expand(new, s.flags, depth - 1)

    for w in d.dic.words:
        out.add(w.stem)
        expand(w.stem, w.flags or (), 1)
    return {w for w in out if w.isalpha() and w.islower()}


def variants(word):
    """Sve zamene bar jednog ije ili je (posle suglasnika) sa e."""
    spots = [m.span() for m in re.finditer(r"ije|(?<=[bcčćdđfghklmnprsštvzž])je", word)]
    for n in range(1, len(spots) + 1):
        for chosen in itertools.combinations(spots, n):
            if any(NOT_YAT.search(word) and NOT_YAT.search(word).start() <= a for a, _ in chosen):
                continue
            new, last = "", 0
            for a, b in chosen:
                new += word[last:a] + "e"
                last = b
            yield new + word[last:]


def main():
    hr, sr = forms(sys.argv[1]), forms(sys.argv[2])
    for word in sorted(hr - sr):
        if "je" not in word or DENY.search(word):
            continue
        found = {v for v in variants(word) if v in sr}
        if len(found) == 1:
            ekav = found.pop()
            print(word, ekav, *([">"] if ekav in hr else []), sep="\t")


if __name__ == "__main__":
    main()
