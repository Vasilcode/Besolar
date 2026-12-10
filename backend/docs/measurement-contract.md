# Podatki in računska pravila elektrarna.si

V odseku 1 smo 1. decembra 2026 pregledali lokalno testno bazo ter opredelili pomen meritev, časovne meje in pravila za izvedbo računskega jedra v naslednjem odseku. Uporabnik je potrdil, da izvorna časovna značka označuje konec 15-minutnega intervala. Pregled baze je bil izveden v transakciji samo za branje; izvornih meritev in uporabljenih migracij ne spreminja.

## Dokazi in ponovitev pregleda

- `../audit/measurement-contract.json`: strojno berljiva definicija trenutnega vira.
- `measurement-audit.json`: agregirani rezultati pregleda testne baze, brez identifikatorjev naročnikov, žetonov ali prijavnih podatkov.
- `../audit/measurements.sql`: ponovljiv pregled brez pisanja v bazo. Iz korena projekta zaženemo `./dev audit`; izhod so zapisi JSON po vrsticah. SHA-256 pregledane javne OpenAPI specifikacije je shranjen v poročilu.
- Aktivno shemo določajo migracije: `vrednost` je `DECIMAL(40,20)`, tuji ključ varuje merilno mesto in enolični indeks varuje kombinacijo mesta, vrste in časa. Izvirni SQL dump ostane arhiv prvotne sheme.

## Potrjeni pomen meritev

| Vrsta | ReadingType | Enota | Pomen vrednosti |
| --- | --- | --- | --- |
| Odjem A+ | `32.0.2.4.1.2.12.0.0.0.0.0.0.0.0.3.72.0` | kWh | Energija, prevzeta iz omrežja v intervalu |
| Oddaja A− | `32.0.2.4.19.2.12.0.0.0.0.0.0.0.0.3.72.0` | kWh | Energija, oddana v omrežje v intervalu |
| Moč P+ | `32.0.2.4.1.2.37.0.0.0.0.0.0.0.0.3.38.0` | kW | Povprečna moč odjema v intervalu |

Gre za intervalne energijske količine, ne kumulativna števčna stanja. Teh podatkov ne diferenciramo ponovno. Identifikator CIM vsebuje množitelj `3` skupaj z enoto Wh (`72`) oziroma W (`38`); aplikacija količine obravnava v kWh oziroma kW, brez dodatnega množenja s 1000. Za trenutne pare v bazi se moč natančno ujema z energijo krat štiri. API Moj Elektro ločuje vrsti `KOLICINA` in `STANJE`; pred dodajanjem novih registrov pridobimo njihov uradni opis iz `/reading-type`.

Odjem ne pomeni celotne porabe objekta. Oddaja ne pomeni celotne proizvodnje elektrarne. Podatki trenutno ne vsebujejo celotne proizvodnje, tokov baterije, porabe posameznih naprav ali cen. Neznana vrsta meritve ostane ohranjena z nedoločeno enoto in se ne vključuje v pomenske izračune.

## Čas in pripadnost dnevu

`timestamp` in `cas_utc` pomenita konec intervala. Zapis ob 06:00 pokriva obdobje 05:45–06:00. Za izračun trajanja uporabimo UTC; lokalni dan, letni čas in prikaz določimo v `Europe/Ljubljana`.

Za lokalni dan z mejama `S` in `E`, pretvorjenima v UTC, velja:

- izbira odčitkov: `S < konec_intervala <= E`;
- začetek intervala: `konec_intervala − 900 sekund`;
- trajanje: 900 sekund oziroma 0,25 ure;
- polnoč na začetku dneva pripada prejšnjemu dnevu;
- polnoč na koncu dneva pripada izbranemu dnevu.

Število pričakovanih intervalov je `(E − S) / 900`: običajno 96, spomladi ob premiku ure 92, jeseni 100. Časovnemu razmiku do naslednje prejete meritve ne pripisujemo pomena trajanja trenutnega intervala. Tako vrzel ne poveča energije prejšnjega odčitka. Pri ponovljeni jesenski uri ohranimo oba odmika UTC.

Dnevni API zdaj vrne `timestampMeaning: "intervalEnd"` in uporablja zgornje meje. Graf postavi točko na začetek intervala; tabela in oblaček pokažeta celoten interval z odmiki. Izvorna časovna značka ostane nespremenjena. CSV vsebuje oba konca intervala v UTC.

## Rezultati pregleda baze

- Skupaj 428.352 meritev, dve merilni mesti, tri vrste.
- Energiji A+ in A−: po 71.424 odčitkov na mesto, 744 popolnih lokalnih dni od 14. 11. 2024 do 27. 11. 2026.
- Moč P+: po 71.328 odčitkov na mesto, 743 popolnih lokalnih dni od 15. 11. 2024 do 27. 11. 2026. Za 14. 11. 2024 manjka vseh 96 odčitkov moči na vsakem mestu.
- Vseh 142.656 razpoložljivih parov A+/P+ izpolnjuje `P = 4 × E` brez decimalnega odstopanja, tudi pri označenih meritvah. To potrjuje medsebojno skladnost, ne neodvisne točnosti števca.
- Ni podvojenih kombinacij, negativnih vrednosti ali odčitkov zunaj 15-minutne UTC mreže. Znotraj lastnega razpona posamezne serije ni vrzeli.
- Vse izvorne časovne oznake se ujemajo s shranjenim UTC in pravilnim lokalnim časom; neberljivih časov ni.
- 426.704 odčitkov ima prazen seznam kakovosti, 1.648 jih ima vsaj eno oznako.
- V 20.274 intervalih mesta 1 in 1.188 intervalih mesta 4 sta odjem in oddaja oba pozitivna. Oba podatka ohranimo: četrturni odčitki ne povedo, kako sta se smeri izmenjevali znotraj intervala. Iz njune razlike ne rekonstruiramo natančnih tokov naprav.

Popolnost posamezne serije v njenem lastnem razponu ni enaka popolnosti vseh serij za isto zahtevano obdobje. Manjkajoči prvi dan moči je konkreten primer te razlike.

## Kakovost in veljavnost

Uradna OpenAPI specifikacija prazen ali odsoten seznam statusov obravnava kot veljaven odčitek. Neprazen seznam ohranimo v celoti. Prisotnost oznake sama po sebi ne pomeni neveljavne meritve ali izpada elektrarne.

Opažene kode in število pojavitev:

| Koda | Pojavitve |
| --- | ---: |
| `1.2.32` | 81 |
| `1.4.9` | 9 |
| `1.5.259` | 1.341 |
| `2.0.0` | 120 |
| `3.7.3` | 192 |
| `3.8.0` | 1.503 |

En odčitek ima lahko več kod. Vsota pojavitev kod zato ni število označenih odčitkov.

Odprta je potrditev aktualnih opisov in dovoljenega vključevanja posameznih kod iz ponudnikovega `/reading-qualities`. Javni OpenAPI opisuje obliko šifranta, ne njegovih vrednosti. Klica `/reading-type` in `/reading-qualities` brez žetona sta vrnila HTTP 403. Poverilnic iz starih dokumentov nismo uporabili. Do pridobitve šifranta označenih meritev ne klasificiramo samodejno kot napake ali nadomeščene podatke.

Za odsek 2 ločimo surovi povzetek razpoložljivih meritev od povzetka po potrjenih pravilih kakovosti. Surovi rezultat pokaže število oznak in status nepopolnosti; ne predstavlja potrjenega obračuna. Podatkov z nepoznano oznako ne spreminjamo, ne zamenjujemo z ničlo in ne izločamo brez sledljivega pravila.

## Pravila za naslednji računski odsek

- Energijo seštevamo po smeri in časovno ustreznih intervalih. Moči ne seštevamo kot energije.
- Povprečna moč intervala je `E_kWh / 0,25 h`; energija iz povprečne moči je `P_kW × 0,25 h`.
- Povprečje obdobja temelji na pripadajoči energiji in pokritem trajanju. Pri nepopolnosti ne delimo s celim dnevom in ne prikazujemo rezultata kot popolnega dnevnega povprečja.
- Najvišja P+ je konica povprečne četrturne moči. Trenutna konica iz teh podatkov ni znana.
- Pokritost izračunamo za vsako vrsto posebej iz enoličnih odčitkov na pričakovani mreži. Pri primerjavi smeri preverimo tudi skupno časovno pokritost; ne odštevamo neprimerljivih popolnih in delnih obdobij brez oznake.
- Ničla je veljavna izmerjena vrednost. Manjkajoča vrednost ostane manjkajoča. Interpolacija in ekstrapolacija nista privzeti.
- Za trenutne nenegativne smerne registre bi negativna vrednost zahtevala opozorilo in preverjanje vira, ne absolutne vrednosti ali zamenjave z ničlo. Pri bodočem izrecno podpisanem neto registru lahko velja drugačna pogodba.
- Neveljaven čas, podvojen trenutek ali odčitek zunaj mreže zahteva izločitev iz standardnega izračuna in sledljivo opozorilo. Kumulativni registri bodo potrebovali ločena pravila za razlikovanje, reset in preliv.
- Razlika je `A+ − A−`: pozitivno presežek odjema, negativno presežek oddaje. To ni celotna poraba ali finančni saldo.
- Denarne pretvorbe, tarife in simulacije niso del tega odseka. Pri finančnem modelu se posebej določi zaokroževanje po obračunskih postavkah.

## Ročno preverjeni primeri

Mesto 1, interval 27. 11. 2026 od 00:00 do 00:15 CET: A+ = 1,216 kWh, A− = 0 kWh, P+ = 4,864 kW. Ročno: `1,216 / 0,25 = 4,864`. Izvorni konec je `2026-11-27T00:15:00+01:00`, shranjeni konec pa `2026-11-26T23:15:00Z`.

Mesto 1, celoten 27. 11. 2026: 96 odčitkov na vrsto; A+ = 105,053 kWh, A− = 0 kWh, največja P+ = 8,064 kW. Zadnji odčitek ob 00:00 naslednjega dne vsebuje 1,314 kWh odjema in pripada zadnjemu intervalu izbranega dne. Povprečna moč celotnega dne je `105,053 / 24` kW; decimalni razvoj zaokrožimo šele za prikaz.

Mesto 4, isti dan: A+ = 0,302 kWh, A− = 0,009 kWh. Razlika odjem–oddaja je 0,293 kWh presežka odjema. Najvišja P+ je 0,016 kW.

V poročilu `rawValueSum` pomeni diagnostično vsoto števil. Pri moči sama po sebi ni energija ali fizični povzetek moči; kontrola energije jo uteži z 0,25 ure. Datoteka je posnetek testne baze in ne univerzalen pričakovani rezultat za prihodnje podatke.

## Viri in odprte potrditve

- Metodologija, ki jo je uporabnik potrdil v tem pogovoru 1. 12. 2026: časovna značka je konec intervala, računamo v UTC, prikazujemo lokalno in preverjamo kakovost ter premik ure.
- [Uradna OpenAPI specifikacija Moj Elektro](https://docs.informatika.si/mojelektro/api/mojelektro-openapi.yaml): intervalne meritve, vrste KOLICINA/STANJE, struktura in veljavnost praznega seznama kakovosti.
- [Navodila Moj Elektro](https://mojelektro.si/navodila): četrturni prikaz energije in moči ter možna zakasnitev podatkov. Interval 15 minut ne pomeni osveževanja v živo.
- [Preslikava podatkovnih elementov PG&E](https://www.pge.com/assets/pge/docs/save-energy-and-money/energy-savings-programs/R24-Data-Element-API-XML-Mappings.pdf): razlaga CIM/ESPI množitelja, smeri in intervalnih količin; referenca ne nadomešča trenutnega šifranta Moj Elektro.
- Lokalni koncept in arhivna dokumentacija sta kontekst projekta; stare navedbe natančnih prihrankov ali alarmov se ne štejejo za potrjene računske lastnosti.

Odsek 1 daje preverjeno osnovo za intervale, enote in čas. Pred potrjenim filtriranjem označenih meritev potrebujemo še aktualni ponudnikov šifrant kakovosti; pred razširitvijo registrov pa tudi njihov aktualni katalog. Do takrat ta del ostane izrecno nepotrjen.


## Dopolnitev po odseku 9.1-G

Preverjanje 6. 12. 2026 uskladi popolnost razlike med vsemi pregledi: vsi pričakovani skupni uporabni intervali niso dovolj, če ima katera od smeri še neveljavne zapise. Tak primer ostane nepopoln, delni rezultat na uporabnih skupnih intervalih pa je še vedno na voljo. Izvorni dnevni odgovor in CSV ohranita izločene zapise, graf jih ne riše. Zapis zunaj mreže nima izmišljenega začetka intervala. Podrobnosti, ponovljivi kontrolni primeri in rezultati so v [analytics-validation.md](analytics-validation.md). Pomen časovnih značk, enot in neklasificiranih oznak ostaja nespremenjen.
