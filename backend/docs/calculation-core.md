# Energetsko računsko jedro

Odsek 2 uporablja pravila iz `measurement-contract.md`. Knjižnica `backend::calculations::energy` v `src/calculations/energy.rs` je ločena od HTTP usmerjanja in SQLx. Adapter v `src/measurement_api/measurements.rs` dodaja odčitke v izračun sproti, ko jih bere iz rezultata poizvedbe za izbrani dan. Baza in izvorni odčitki se ne spreminjajo.

## Čas in uporabnost

`CalculationWindow` ima začetek in konec UTC ter dolžino intervala v sekundah. Odčitki so označeni s koncem intervala in morajo biti na pričakovani mreži znotraj `(začetek, konec]`. Trajanje izhaja iz pogodbe vira, ne iz razmika do naslednjega zapisa. Upošteva se dejansko trajanje dneva ob premiku ure.

Računski zbiralnik sprejema poljuben vrstni red odčitkov. Pri podvojenem času izloči vse odčitke tega intervala. Negativne vrednosti trenutnih smernih registrov in neveljavne časovne oznake ne vstopajo v izračune; v bazi ostanejo nespremenjene. Negativna izvorna vrednost ostane razvidna v izvorni tabeli; frontend časovno neustrezno oblikovan odgovor zavrne. Neznana vrsta meritve nima računskega povzetka. Kumulativni in podpisani neto registri zahtevajo drug model.

## Rezultati po serijah

Dnevni API ohrani `summary` za osnovni pregled izvornih odčitkov in doda `analysis` znanim vrstam. Pri neznanih vrstah je `analysis: null`.

| Polje | Pomen |
| --- | --- |
| `available.intervalCount` | Število časovno uporabnih, enoličnih, nenegativnih intervalov |
| `available.energyKwh` | Vsota energije; pri seriji moči je polje `null` |
| `available.averagePowerKw` | Energija / pokrito trajanje ali povprečje intervalnih moči pri enako dolgih intervalih |
| `available.maximumPowerKw` | Največja intervalna moč; pri energiji izračunana iz energije in trajanja |
| `available.peakIntervalEndUtc` | Konec intervala konice; pri izenačenih konicah najzgodnejši UTC interval |
| `unannotated` | Enaki izračuni za podmnožico brez oznak kakovosti |

Prazna podmnožica ima `null` vrednosti. Dejanske ničle imajo vrednost `"0"` in znan interval konice. Moči ne seštevamo in ne predstavljamo kot energije.

`available` vključuje tudi uporabne meritve z oznakami kakovosti. Njihov pomen ostaja nepotrjen do pridobitve ponudnikovega šifranta. `unannotated` ni poimenovan »potrjene meritve« in ne pomeni, da so označene meritve napačne. `qualityStatus: annotationsUnclassified` to izrecno označi. Noben povzetek še ne predstavlja obračuna.

Vsote in razlike uporabljajo `BigDecimal` ter se v JSON prenesejo kot decimalni nizi. Deljenja za povprečja in odstotke se za izhod zaokrožijo na 12 decimalnih mest s pravilom half-even; to označuje `divisionDecimalPlaces: 12`. Pri pretvorbi četrturne energije v največjo moč ostane natančno množenje s štiri brez zmanjšanja izvorne natančnosti. Splošna pretvorba pri drugem trajanju lahko potrebuje zaokroženo deljenje. Prikaz povzetkov uporablja največ tri decimalna mesta, pokritost dve. Izvorna tabela in CSV ohranita izvorne decimalke. Nezaokrožena izhodna vrednost povzetka je tudi v atributu `title`.

## Pokritost

- `expectedIntervals`: vsi pričakovani intervali zahtevanega okna.
- `receivedIntervals`: različni prejeti časovni položaji na pravilni mreži, tudi če so vrednosti neuporabne ali podvojene.
- `usableIntervals`: časovni položaji z eno uporabno vrednostjo.
- `missingIntervals`: pričakovani položaji brez prejetega zapisa.
- `duplicateIntervals`: časovni položaji z več kot enim zapisom; vsi njihovi zapisi so izločeni.
- `invalidReadings`: negativni zapisi ali zapisi z neustreznim časom; podvojeni položaji so opisani ločeno.
- `annotatedIntervals` in `unannotatedIntervals`: razdelitev uporabnih intervalov glede na prisotnost oznak.
- `coveredSeconds`: uporabni intervali × trajanje intervala.
- `receivedPercent` in `usablePercent`: ločena odstotka prejetosti in uporabnosti.

Status `empty` pomeni nič uporabnih intervalov, `complete` vse uporabne pričakovane intervale brez dodatnih neveljavnih odčitkov, sicer `partial`. Popolnost in kakovost sta ločeni lastnosti: popolna serija lahko vsebuje neklasificirane oznake.

Pri delnih podatkih povprečje velja za pokrito trajanje. Vrzeli se ne interpolirajo in povzetki se ne preračunajo na poln dan.

## Razlika odjem–oddaja

Odgovor API-ja doda `energyBalance`. Osnova je izrecno `matchedIntervals`: samo časi, kjer sta uporabna tako odjem kot oddaja. Rezultat vsebuje število skupnih in pričakovanih intervalov, njuno popolnost in ločeni podmnožici `available` ter `unannotated`.

`netImportKwh = importEnergyKwh − exportEnergyKwh`. Pozitivno pomeni presežek odjema (`netImport`), negativno presežek oddaje (`netExport`), ničla izenačeno stanje (`balanced`). Brez skupnih uporabnih intervalov je vrednost `null` in smer `unavailable`.

Seštevka posameznih smeri in seštevka v bilanci lahko pri delni pokritosti zajemajo različne intervale. Vmesnik pri delni bilanci zato pokaže tudi število skupnih intervalov. Izid ni celotna poraba objekta ali finančni saldo.

## Primerjava vrednosti

Knjižnična funkcija `compare_values` vrne absolutno razliko in odstotno spremembo. Za ničelno ali negativno primerjalno osnovo odstotka ne vrne (`nonPositiveBaseline`). Preverjanje primerljivosti enot, obdobij in pokritosti je naloga klicatelja. Odsek 4 izpostavi primerjavo dveh obdobij prek `/api/meters/{id}/comparison`; dnevni odgovor samodejno ne primerja različnih dni.

## Vmesnik in preverjanje

Pregled prikazuje skupni odjem, skupno oddajo, razliko, povprečno moč odjema, najvišjo intervalno moč in pokritost izbrane serije. Povprečna in najvišja prikazana moč sta izračunani iz energije odjema in sta tako označeni. Izvorna serija P+ ostane na voljo v grafu in tabeli. S tem prvi dan brez izvorne P+ še vedno omogoča izračun iz razpoložljive energije; izvornih odčitkov P+ ne dopolnjujemo.

Testi preverjajo zelo natančne decimalke, nepopolno pokritost, ničle, podvojitve, negativne vrednosti, nepravilne čase, podmnožice kakovosti, skupne intervale, izenačene konice, različna trajanja in dneve z 92/96/100 intervali. Frontend preveri obliko računskih podatkov in pretvori številke samo za risanje grafa; povzetkov ne računa ponovno.

Ročni kontrolni primer iz odseka 1, mesto 1 dne 27. 11. 2026: odjem 105,053 kWh, oddaja 0 kWh, razlika 105,053 kWh, povprečna moč 4,377208333333 kW in najvišja intervalna moč 8,064 kW. Pri mestu 4 je razlika 0,302 − 0,009 = 0,293 kWh. Pri obeh je pričakovanih 96 intervalov. Poročilo pregleda baze ostaja ločen zgodovinski posnetek.
