# Analitični API in razpoložljivost meritev

V odseku 3 API za vsako merilno mesto vrne obdobje z razpoložljivimi meritvami in povzetke za daljša obdobja. Tako kot v odsekih 1 in 2 računamo v UTC, koledarske meje pa določimo po lokalnem času (Europe/Ljubljana). Čas odčitka označuje konec intervala. Izberemo odčitke v območju `(začetek, konec]`. Podprti so trenutni registri A+, A− in P+; neznani registri se ne vključijo v te povzetke.

## Razpoložljivost

`GET /api/meters/{id}/availability`

Odgovor vsebuje merilno mesto, časovni pas, ločljivost 15 minut, `timestampMeaning: intervalEnd`, skupna `firstDate` in `lastDate` ter začetno in končno razpoložljivost vsake podprte vrste posebej. Datumi označujejo lokalni dan intervala, zato polnočni zaključek pripada prejšnjemu dnevu. Pri mestu brez podprtih meritev sta skupna datuma `null` in seznam prazen. Razpon ne pomeni, da so vsi intervali znotraj njega prisotni ali kakovostno potrjeni.

Frontend po izbiri merilnega mesta pridobi ta odgovor. Začetni datum izbere iz dejanskih podatkov, prikaže razpoložljivo obdobje, ob menjavi mesta pa ohrani že izbrani datum, če je znotraj novega razpona. Napaka razpoložljivosti ima možnost ponovnega poskusa. Na izmišljeni datum ali demo datoteko ne preklopi.

Za razpoložljivost se uporabijo tri poizvedbe MIN/MAX, združene z UNION ALL in vezane na enako mesto ter posamezni register. Lokalni EXPLAIN za posamezno vejo je pokazal `Select tables optimized away`: MySQL uporabi robove obstoječega enoličnega indeksa. Celotne zgodovine ne štejemo ali prenašamo.

## Agregacije

`GET /api/meters/{id}/analytics?from=2026-01-01&to=2026-12-31&resolution=month`

`from` in `to` sta vključena lokalna koledarska datuma. `resolution` je `hour`, `day` ali `month`, privzeto `day`.

Primeri:

| Namen | Parametri |
| --- | --- |
| Urni prikaz dneva | `from=2026-11-27&to=2026-11-27&resolution=hour` |
| Dnevni prikaz tedna | `from=2026-11-21&to=2026-11-27&resolution=day` |
| Dnevni prikaz meseca | `from=2026-11-01&to=2026-11-30&resolution=day` |
| Mesečni prikaz leta | `from=2026-01-01&to=2026-12-31&resolution=month` |
| Zimsko obdobje | `from=2025-12-01&to=2026-02-28&resolution=month` |

Odgovor vsebuje meje UTC celotnega obdobja, izbrano združevanje, `summary` celotnega obdobja in seznam `buckets`. Vsaka skupina ima `label`, `startUtc`, `endUtc`, `calendarPartial`, tri serije s poljem `analysis` in `energyBalance`. Agregirani odgovor ne vsebuje vseh posameznih odčitkov. Oblika analiz in bilance je enaka odseku 2; frontend ima tipsko preverjen odjemalec `getPeriodAnalytics`.

Urne skupine potekajo po UTC in imajo lokalno oznako z odmikom. Jeseni sta tako obe ponovljeni uri ločeni. Dnevne skupine sledijo lokalnim polnočem: pomladni dan ima 92 in jesenski 100 četrturnih intervalov. Mesečne skupine sledijo koledarskim mesecem. Ob začetku ali koncu sredi meseca se skupina odreže na zahtevano obdobje in dobi `calendarPartial: true`.

`calendarPartial` govori o odrezanem koledarskem mesecu, pokritost v `analysis.coverage` pa o prisotnih in uporabnih meritvah. Tudi celoten koledarski mesec je lahko podatkovno nepopoln. Prazne skupine ostanejo v odgovoru z ničelno pokritostjo in `null` izračuni; niso ničelna energija.

## Natančnost in pomnilnik

Knjižnica `backend::periods` pripravi časovne skupine, `SeriesRollup` in `BalanceRollup` pa združita rezultate brez seštevanja že zaokroženih povprečij. Povprečna moč se ponovno izračuna iz natančne energije in dejanskega pokritega trajanja. Neto odjem ostane prevzeta minus oddana energija na skupnih uporabnih intervalih; pri delni pokritosti je to izrecno označeno. Podmnožica brez oznak kakovosti ostane ločena.

SQLx bere urejen tok po indeksu `idx_meritve_mesto_cas`. Izvorni odčitki se v pomnilniku hranijo samo za trenutno skupino; po zaključku skupine ostanejo njen povzetek in tekoči natančni seštevki. Celotne večletne zgodovine ne sestavimo v vektor surovih odčitkov. Največja skupina je koledarski mesec. Za trenutni dnevni endpoint ta sprememba ne razširja količine vrnjenih surovih podatkov.

MySQL je pri lokalnem preverjanju daljšega obdobja brez usmeritve indeksa izbral pregled tabele in filesort. Analitična poizvedba zato izrecno uporabi obstoječi indeks; EXPLAIN je potrdil range scan brez filesort. Ob bistveni spremembi sheme ali distribucije podatkov ponovno preverimo načrt. Dodajanje indeksa ali sprememba podatkov v tem odseku nista bila potrebna.

## Omejitve in napake

- Največ 1096 koledarskih dni na zahtevo.
- Največ 800 skupin; za daljša obdobja uporabimo mesečno združevanje.
- Datum mora biti kanoničen in veljaven; konec ne sme biti pred začetkom. Neznani in podvojeni parametri se zavrnejo.
- Rust vrne 400 za neveljavno zahtevo, 404 za neobstoječe mesto in varen 500 ob težavi baze ali računskega jedra. Posrednik neprepoznano pot, kot je ID 0, zavrne s 404.
- Veljajo obstoječi podpis HMAC, omejitev telesa odgovora in preverjanje odgovora v SvelteKit posredniku.

## Preverjanje in naslednji odseki

Testi preverjajo zaporednost in meje skupin, prestopno leto, delne mesece, pomladni in jesenski premik ure, omejitve, združevanje praznih delov, tehtano povprečje, natančne decimalke ter preprečevanje ujemanja odjema in oddaje iz različnih časov. Integracijski pregled primerja enodnevni analitični rezultat z dnevnim endpointom in večletne seštevke s posnetkom pregleda baze.

Odsek 4 uporablja agregacije v zavihku »Obdobja in primerjava«. Dnevni prikaz s posameznimi odčitki ostaja ločen in začetni datum uporablja razpoložljivost iz baze. Prenos z Moj Elektro je posebej zapisan v `planned-features.md` in še ni implementiran.


## Lokalni primer hitrosti

Posnetek `analytics-benchmark.json` vsebuje en lokalni razvojni preizkus na ogreti testni bazi, z Rust debug buildom in SvelteKit posrednikom. Mesečno združevanje 744 dni za mesto 1 je vrnilo 25 skupin, približno 82 kB razpakiranega JSON in trajalo približno 2 sekundi. Dnevno združevanje leta 2026 je vrnilo 365 skupin, približno 1,1 MB in trajalo približno 1,1 sekunde. Čas vključuje prenos, razčlenjevanje JSON in preverjanje odjemalca; to ni produkcijski benchmark ali meritev RAM-a. Rezultat je odvisen od podatkov, naprave in predpomnilnika.


## Odsek 4: grafi in primerjava obdobij

Zavihek »Obdobja in primerjava« omogoča zadnjih sedem dni, mesec do zadnje meritve, leto do zadnje meritve in poljubno obdobje. Datumska polja so osnutek: rezultati se osvežijo s »Prikaži obdobje«, pri spremenjenem osnutku pa ostane vidno opozorilo. Menjava merilnega mesta prekliče zahteve in odstrani rezultate prejšnjega mesta.

Grafi so: vzporedni stolpci odjema in oddaje v kWh, ločeni črti povprečne in najvišje 15-minutne moči odjema v kW ter predznačeni stolpci neto odjema v kWh. Prazne skupine ostanejo brez vrednosti in prekinejo črte. Ničla je resnična meritev. Moči ne seštevamo in ne mešamo z energijo na isti osi. Najvišja moč je intervalna, ne trenutna. Pod grafom je tabela z razpoložljivimi in pričakovanimi intervali, skupnimi intervali bilance ter oznakami kakovosti. Povzetki se prikazujejo zaokroženi; API ohrani decimalne nize. Dnevni graf dodatno omogoča skupni prikaz odjema in oddaje; tabela in CSV še vedno prikazujeta izbrano izvorno serijo.

`GET /api/meters/{id}/comparison?from=2026-11-27&to=2026-11-27&previousFrom=2026-11-26&previousTo=2026-11-26`

Primerjava zahteva vključene lokalne datume obeh obdobij, vsako največ 1096 dni. Neznani in podvojeni parametri se zavrnejo. V ozadju se ponovno uporabi isto računsko jedro in mesečno pretočno združevanje; endpoint vrne samo pet primerjalnih kazalnikov, ne surovih odčitkov ali vseh skupin. Obstoječa HMAC preverba velja tudi za novo pot.

Odgovor vsebuje `meterId`, zahtevane datume, `sameDuration` (enako dejansko trajanje v UTC) in `metrics`. Ključi so `importEnergy`, `exportEnergy`, `netImport`, `averagePower`, `maximumPower`. Vsak kazalnik ima `unit`, `current`, `previous`, `change`, `currentComplete`, `previousComplete`, `hasAnnotations`. V `change` sta decimalna niza `difference` in `percentChange` ter `percentUnavailableReason`.

Razlika je vrednost izbranega obdobja minus vrednost primerjalnega obdobja. Odstotek je razlika / primerjalna vrednost × 100. Pri povprečni moči Rust izračuna razliko in odstotek iz natančnih seštevkov energije ter trajanj uporabnih intervalov. Zaokroži šele rezultat na 12 decimalnih mest. Obe obdobji prebere iz istega posnetka baze. Če manjka katera vrednost, je `change: null`. Če je primerjalna osnova ničelna ali negativna, je odstotek odsoten z razlogom `nonPositiveBaseline`. To velja tudi pri negativnem neto odjemu. Delna pokritost in kakovost sta razkriti na ravni kazalnika. Podatki se ne nadomeščajo in razlike niso normalizirane na enako trajanje. Vmesnik pri različnem trajanju (vključno s premikom ure) izpiše opozorilo. To so energetske primerjave, brez sklepanja o finančnih prihrankih.

Privzeto primerjalno obdobje je neposredno predhodno z enakim številom koledarskih dni. Uporabnik ga lahko spremeni; rezultat vedno izpiše dejansko uporabljene datume. Primerjava se naloži na izrecen klik. Analitični prikaz in knjižnica grafov se naložita šele ob izbiri zavihka. V dnevnem načinu ne prenašamo večletnih agregacij, v obdobjih pa ne dnevnih surovih odčitkov.

Kontrolni primer: odjem mesta 1 dne 27. 11. 2026 je 105,053 kWh, 26. 11. 2026 pa 112,162 kWh. Razlika je −7,109 kWh oziroma −6,338153741909 %. Oba dneva imata popolno pokritost; oddaja je na obeh nič, zato njen odstotek ni določen.

Preverjeno lokalno: 51 Rust testov uspešnih (dva obstoječa testa z izolirano bazo ostajata namenoma preskočena), 33 frontend testov uspešnih, `svelte-check` brez napak in opozoril, Clippy brez opozoril ter uspešna produkcijska gradnja. Brskalniški pregled produkcijske gradnje je preveril vse tri periodne grafe, skupni dnevni črti, primerjavo na dejanskih meritvah, pomladni dan s 23 in jesenski s 25 urami, prazna obdobja, letno združevanje, menjavo mesta, omejitve API-ja, temni način in širini 320/390 px. Testni podatki in shema v odseku 4 niso bili spremenjeni.

## Odsek 5.1: prikaz urnih vzorcev

Toplotni zemljevid uporablja isti endpoint `/analytics` z `resolution=hour`, omejen na največ 31 lokalnih dni na zahtevo. Tudi okno z jesenskim premikom ure vsebuje največ 745 urnih skupin in ostane pod omejitvijo 800. Nov endpoint, migracija ali sprememba računskega jedra niso bili potrebni. Frontend ohrani `analysis.available.energyKwh` kot decimalni niz; pretvorba v plavajočo vejico je samo za izbiro barvnega odtenka. Manjkajoči intervali niso ničle in se ne dopolnjujejo.

Spomladanska neobstoječa ura ni manjkajoč podatek. Jesenska ponovljena ura ima dve celici z različnima UTC mejama in odmikoma GMT; vsot teh ur frontend ne združi. Vidna pokritost in oznake kakovosti veljajo za vsako smer posebej. Uporabnik ob izbiri celice vidi dejansko energijo, število prejetih in uporabnih četrturnih intervalov ter oznake kakovosti. Barvna lestvica se prilagodi trenutno prikazanemu oknu in smeri; za primerjavo različnih oken se uporabijo numerične vrednosti.

Preverjanje odseka 5.1: 37 frontend testov uspešnih, `svelte-check` brez napak ali opozoril in uspešna produkcijska gradnja. Brskalniški pregled produkcijske gradnje je preveril nalaganje šele ob odprtju, preklop smeri brez nove zahteve, natančne vrednosti in lokalne datume, upravljanje s tipkovnico, obe temi, širini 320/390 px, pomladni dan s 23 in jesenski s 25 urami, prazne podatke, 31-dnevno listanje z največ 745 urami, menjavo merilnega mesta in obstoječi periodni pregled. Ločen sintetični primer je preveril prikaz delne pokritosti, oznak kakovosti ter ponovno nalaganje po nedosegljivem viru. Podatki in shema baze ostajajo nespremenjeni.

## Odsek 5.2: tipičen dnevni profil

`GET /api/meters/{id}/profile?from=2026-11-21&to=2026-11-27`

Vključena lokalna datuma in omejitev 1096 dni sta enaka kot pri drugih analitičnih zahtevah. Endpoint zavrne neznane/podvojene parametre; ne sprejema `resolution`. Odgovor vsebuje `meter`, `from`, `to`, `timezone: Europe/Ljubljana`, `intervalMinutes: 15`, `valueBasis: coveredIntervals`, `divisionDecimalPlaces: 12` in dve skupini `groups` (`weekday`, `weekend`). Skupina vsebuje `dayCount` in 24 urejenih `hours`. Vsaka ura vsebuje `hour`, `expectedIntervals`, `import` ter `export`. V vsaki smeri so `usableIntervals`, `annotatedIntervals`, `contributingDays`, `energyKwh`, `averagePowerKw`, `coveragePercent`. Decimalne vrednosti so nizi; odsotne meritve so `null`. Če ni pričakovanih intervalov, je tudi odstotek pokritosti `null`, sicer je pri odsotnih meritvah nič.

Jedro v `backend::profile` združi natančno energijo in število uporabnih četrturnih intervalov za posamezno lokalno uro in skupino dni. Povprečna moč je vsota energije / (število uporabnih intervalov × 0,25 h). Ne povprečimo že zaokroženih dnevnih ali urnih povprečij in ne štejemo manjkajočih meritev kot ničle. Deljenje uporablja obstoječo politiko 12 decimalnih mest in HalfEven; vsota energije ostane natančna. Oznake kakovosti se ohranijo in razkrijejo; brez potrjenega šifranta jih ne interpretiramo kot napake.

`weekday` pomeni ponedeljek–petek, `weekend` soboto–nedeljo. Prazniki niso posebej klasificirani. Za uro ob jesenskem premiku ure se oba resnična intervala združita v isto lokalno uro z ustrezno večjo težo in pričakovanim številom intervalov. `contributingDays` ponovljeni dan šteje samo enkrat. Spomladanska neobstoječa ura ne doda pričakovanih intervalov. Če v obdobju ni dni neke skupine, ta ostane v odgovoru z nič pričakovanimi intervali ter `null` vrednostmi. Grafa v vmesniku uporabljata enako merilo in ločeni barvi odjema ter oddaje; to ni napoved, trenutna moč ali celotna poraba objekta.

Adapter bere urejen SQLx tok odjema/oddaje po obstoječem indeksu. Trenutna ura uporablja isto validacijo `SeriesCalculator` kot dnevni izračuni; med urami ostanejo samo natančni akumulatorji za 2 skupini × 24 ur × 2 smeri. V odgovor se ne prenašajo surovi odčitki ali vsi dnevi. Ni novih migracij ali sprememb testnih meritev. Nova pot uporablja obstoječe preverjanje podpisanih odgovorov HMAC.

Preverjanje odseka 5.2: 54 Rust testov uspešnih (dva obstoječa izolirana testa baze ostajata namenoma preskočena), Clippy brez opozoril, 39 frontend testov uspešnih, `svelte-check` brez napak ali opozoril in uspešna produkcijska gradnja. Neodvisni pregled z decimalno aritmetiko je primerjal vsote energije, intervale in oznake z obstoječim analitičnim API-jem za teden, oba premika ure, prazno obdobje in celotno 744-dnevno zgodovino. Preverjeni so uteženi izračun, štetje dni ter meje pričakovanih intervalov. Tipiziran frontend odjemalec je sprejel vse te dejanske odgovore in drugo merilno mesto.

Brskalniški pregled produkcijske gradnje je preveril oba profila z enakim merilom, barve v svetli in temni temi, dnevni graf posamezne oddaje brez podvojenih točk, skupni odjem/oddajo, toplotno lestvico, prikaz obeh skupin ali odsotne skupine pri enodnevni izbiri, manjkajoče podatke, jesensko pokritost 8/8 v ponovljeni uri, letno obdobje, menjavo merilnega mesta, širini 320/390 px ter ponovno nalaganje po nedosegljivem viru. Ločeno je uspel obstoječi pregled toplotnega zemljevida. Na lokalni ogreti testni bazi je profil celotne zgodovine vrnil približno 19 kB JSON v približno 1,7–2,6 sekunde prek posrednika z razvojnim Rust buildom; to ni produkcijski benchmark ali meritev RAM-a.

## Odsek 5.3: krivulja trajanja moči

`GET /api/meters/{id}/duration?from=2026-11-21&to=2026-11-27&thresholdKw=5`

Datuma sta vključena lokalna datuma z omejitvijo 1096 dni. `thresholdKw` je privzeto `5`; dovoljena je nenegativna decimalna vrednost z največ 22 celoštevilskimi in 20 decimalnimi števkami, brez znanstvenega zapisa. Neznani in podvojeni parametri se zavrnejo. Uporablja se obstoječi posrednik in podpis HMAC. Novih migracij ni.

Odgovor vsebuje metapodatke obdobja, meje UTC, `valueBasis: usableIntervals` ter dve `series` (`import`, `export`). Vsaka ima obstoječi `analysis`, `sourceLevelCount`, `sampled`, `points` in `threshold`. Točke vsebujejo decimalni `powerKw`, `atOrAboveIntervals`, `hours`, `percent`: dejanski kumulativni čas z močjo **vsaj** navedene vrednosti. Enake moči se združijo, zato se kumulativno štetje ob vezeh ne razdeli arbitrarno. `threshold` vsebuje `powerKw`, `aboveIntervals`, `aboveHours`, `abovePercent`; tu je primerjava strogo **nad** pragom. Pri prazni seriji so točke prazne in ure/odstotek nad pragom `null`, pri resničnih ničlah pa je rezultat praga 0 kW nič preseganj z veljavno pokritostjo.

Jedro `backend::duration` uporablja isti `SeriesCalculator` in `SeriesRollup` kot druge analize. Uporabna energija 15-minutnega intervala se pretvori v moč z natančnim množenjem s štiri. Izločanje podvojitev, negativnih smernih vrednosti in neveljavnih časov ostaja skupno. Akumulator hrani urejeni histogram natančnih moči `BigDecimal` s številom intervalov. SQL se bere pretočno; surovi zapisi ostanejo omejeni na trenutno uro. Pomnilnik histograma raste s številom različnih moči v omejenem obdobju, ne gre za akumulator s povsem konstantnim pomnilnikom.

Čas je število intervalov / 4 v urah, odstotek pa število intervalov / uporabni intervali × 100 z zaokroževanjem HalfEven na 12 decimalnih mest. Oznake kakovosti ostanejo vključene in razkrite brez interpretacije. UTC intervali pravilno upoštevajo oba premika ure. Odstotki so izračunani glede na pokriti čas posamezne smeri; pri nepopolnih podatkih niso delež celotnega zahtevanega koledarskega obdobja.

Če je različnih moči veliko, odgovor izbere največ 257 dejanskih kumulativnih točk, vključno z obema robovoma. Stopničasti prikaz med izbranimi točkami je takrat približen in ima opozorilo; ne uporablja se za določanje natančnega preseganja poljubnega praga. Tabela točk in prag ostaneta natančna; prag se vedno izračuna iz celotnega histograma. To ni finančni ali omrežninski obračun.

Preverjanje odseka 5.3: 57 Rust testov uspešnih (dva obstoječa izolirana testa baze ostajata namenoma preskočena), Clippy brez opozoril, 41 frontend testov uspešnih, `svelte-check` brez napak ali opozoril in uspešna produkcijska gradnja. Neodvisni pregled z decimalno aritmetiko je preveril natančno štetje intervalov nad pragom in pri kumulativnih vezeh na dnevnih surovih odčitkih, ujemanje celotnega `analysis` z obdobnim API-jem, premika ure z 92/100 intervali, prazna obdobja ter omejeno število točk za celotno 744-dnevno zgodovino. Knjižnični testi dodatno pokrivajo veliko decimalno natančnost, resnične ničle, manjkajoče/negativne/podvojene zapise, oznake kakovosti in natančen prag pri vzorčenem prikazu.

Brskalniški pregled produkcijske gradnje je preveril nalaganje ob odprtju, vnos decimalne vejice in potrditev praga, obe smeri ter njuni barvi, svetlo/temno temo, širini 320/390 px, obe spremembi ure, prazne podatke, letno vzorčenje, menjavo merilnega mesta in ponovno nalaganje po nedosegljivem viru. Ponovno je uspel tudi pregled dnevnih profilov in barv drugih grafov. Lokalni razvojni primer celotne zgodovine je vrnil približno 51 kB JSON v približno 1,5 sekunde na ogreti testni bazi; to ni produkcijski benchmark ali meritev RAM-a. Testna baza in shema v tem odseku nista bili spremenjeni.

## Odsek 6: primerjava po letnih časih

`GET /api/meters/{id}/seasons?from=2024-12-01&to=2025-11-30`

Vključena lokalna datuma, največ 1096 dni, strogo preverjanje parametrov in obstoječi HMAC posrednik ostanejo enaki. Koledarske sezone so pomlad marec–maj, poletje junij–avgust, jesen september–november in zima december–februar. `backend::seasons` pripravi neprekrivajoča se zaporedna okna v Europe/Ljubljana. Zima je označena z začetnim in končnim letom (`Zima 2024/2025`), prestopni februar se ohrani, pričakovani intervali pa upoštevajo oba premika ure. Zahteva lahko vrne največ 13 sezonskih oken; koledarske meje celotne sezone morajo biti znotraj podprtih let 1000–9999.

Odgovor vsebuje `meter`, `from`, `to`, `timezone`, `intervalMinutes` in `seasons`. Vsaka sezona ima `kind` (`spring`, `summer`, `autumn`, `winter`), `label`, `seasonFrom`, `seasonTo`, dejanska vključena `from`/`to`, meje izbranega dela `startUtc`/`endUtc`, `calendarPartial`, `selectedDays`, `seasonDays`, `expectedSeasonIntervals`, `complete`, obstoječi `summary` in `dailyAverage`. Povzetek vsebuje iste tri serije in bilanco kot obstoječi analitični API. Pričakovani intervali znotraj `analysis.coverage` veljajo za izbrani del, `expectedSeasonIntervals` pa za celotno koledarsko sezono.

`calendarPartial` označuje odrezano sezono zaradi uporabnikove izbire. `complete` je resničen samo za celotno sezono s popolno uporabno pokritostjo odjema, oddaje in skupne bilance. Ne potrjuje pomena oznak kakovosti ali obračunske veljavnosti. Manjkajoča surova serija P+ ne spremeni popolnosti energetskega pregleda: moč za povzetke je že izračunana iz energije. Prazne sezone ostanejo v odgovoru s pričakovanimi intervali, ničelno pokritostjo in `null` energijami, brez dopolnjevanja.

`dailyAverage` vsebuje `importKwh`, `exportKwh` in `netImportKwh`, izračunane kot natančna energija / izbrani koledarski dnevi, z deljenjem HalfEven na 12 decimalnih mest. Vsaka smer mora imeti popolno pokritost izbranega dela; neto povprečje zahteva popolno skupno bilanco. Pri nepopolnih podatkih je zadevno povprečje `null`, tudi če obstaja delni seštevek. Koledarsko odrezana sezona ima lahko veljavno dnevno povprečje svojega popolnoma pokritega izbranega dela; to ni ocena celotne sezone.

Adapter ponovno uporabi obstoječe indeksirano pretočno mesečno združevanje za vsako neprekrivajoče se sezonsko okno. Ne sešteva zaokroženih povprečij. Poizvedbe za posamezne sezone v istem odgovoru berejo isti posnetek baze tudi med sočasnim uvozom. Nobena migracija ali sprememba testnih odčitkov ni potrebna. Povzetki so energijski podatki v kWh; finančni plus/minus zahteva ločen cenovni in pogodbeni model.

Preverjanje odseka 6: 60 Rust testov uspešnih (dva obstoječa izolirana testa baze ostajata namenoma preskočena), Clippy brez opozoril, 43 frontend testov uspešnih, `svelte-check` brez napak ali opozoril in uspešna produkcijska gradnja. Neodvisni decimalni pregled je primerjal vsako sezonsko analizo z obstoječim agregacijskim API-jem ter preveril dnevna povprečja odjema, oddaje in skupnega neto odjema. Potrjeni so štiri popolne sezone leta 2025, nepopolna jesen 2026, devet oken celotne zgodovine z odrezanima robovoma, prestopna zima 2023/2024, prazna prihodnja obdobja in zavrnitev neveljavnih parametrov.

Brskalniški pregled produkcijske gradnje je preveril nalaganje ob odprtju, izbiro štirih sezon leta, zimo prek dveh let, vse tri prikaze kazalnikov, stanje popolne in nepopolne pokritosti, odsotne dnevne povprečne vrednosti pri manjkajočih meritvah, prazno leto 2030, vrnitev na glavno izbrano obdobje, barve v obeh temah, širini 320/390 px, menjavo merilnega mesta in ponovno nalaganje po nedosegljivem viru. Ponovno je uspel tudi pregled krivulj trajanja. Lokalni razvojni primer je celo 744-dnevno zgodovino združil v devet sezonskih oken v približno dveh sekundah na ogreti testni bazi; to ni produkcijski benchmark ali meritev RAM-a. Shema in podatki baze ostajajo nespremenjeni.

## Odsek 8: vrednotenje energije z enotnima cenama

`POST /api/meters/{id}/finance`

JSON telo vsebuje `from`, `to`, `model: separateEnergy`, `priceBasis: excludingVat`, decimalna niza `importPriceEurKwh` in `exportPriceEurKwh` ter `flatPricesConfirmed: true`. Datuma sta vključena lokalna datuma z omejitvijo 1096 dni. Ceni morata biti podani, nenegativni, brez eksponenta, z največ šestimi celoštevilskimi in šestimi decimalnimi mesti. Backend uporablja decimalno piko; vejico normalizira vmesnik. Noben model letnega netiranja, druga davčna osnova ali manjkajoča potrditev ni dovoljen. Neznana/podvojena JSON polja in neveljavne vrednosti se zavrnejo z varnim 400.

Ponovno se uporabi isto mesečno pretočno združevanje, brez surovih odčitkov v odgovoru. Odgovor vsebuje metapodatke obdobja, izbrani model/osnovo in normalizirani ceni, obstoječi `summary` ter `valuation`. Polja vrednotenja so `status` (`ready`/`incomplete`), `currency: EUR`, `rounding: lineItemsHalfEven2`, `importCostEur`, `exportValueEur`, `balanceEur`, `direction` (`positive`, `negative`, `balanced`, `unavailable`). Pri nepopolni energijski pokritosti ali bilanci so zneski `null` in smer `unavailable`. Manjkajoča surova serija P+ ne prepreči vrednotenja, če je energija popolna. Prisotne neklasificirane oznake kakovosti se razkrijejo; `ready` ne pomeni potrjenega obračuna.

Jedro `backend::finance` je neodvisno od SQL in HTTP. Strošek je odjem kWh × cena odjema, vrednost oddaje je oddaja kWh × cena oddaje. Vsako od dveh postavk za celotno obdobje zaokroži na dve decimalni mesti HalfEven; saldo je razlika teh prikazanih postavk. Tako vsota tabele ustreza saldu tudi pri polovicah centov. Npr. pri 100 kWh odjema in 100 kWh oddaje, cenah 0,15 in 0,05 EUR/kWh je saldo −10,00 EUR, čeprav je fizični neto odjem nič. Pri strošku 0,005 EUR in vrednosti oddaje 0,015 EUR se postavki zaokrožita na 0,00 in 0,02 EUR, saldo pa je 0,02 EUR. To je deklarirana politika informativnega modela, ne splošno pravilo dobaviteljev.

Posrednik dovoljuje samo POST za novo pot, zahteva isti Origin in JSON, omeji telo in preveri podpisan odgovor. HMAC podpis odziva je vezan tudi na točno telo zahteve, ki vsebuje ceni. Finance nimajo zapisovalnega opravila, shranjevanja cen ali sprememb avtorizacije merilnih mest. Odgovori ostajajo `no-store`; cene niso parametri URL-ja. Metoda POST je namenjena prenosu vhodnih cen, ne izvedbi finančne transakcije.

Model izrecno izključuje netiranje, več tarif, časovne spremembe/negativne cene, vse davke, omrežnino, prispevke, trošarino in druge pogodbene postavke. Teh vrednosti ne predpostavljamo kot ničelne; niso del izračuna. Uradna [obrazložitev računa Agencije za energijo](https://www.agen-rs.si/-/obrazlozitev-racu-2), pregledana 4. 12. 2026, loči energijo, omrežnino in dajatve. Spletni opis samooskrbe ni zadostna podlaga za samodejno izbiro uporabnikovega pogodbenega modela. Dejanski finančni obračun in primerjave po sezonah zahtevajo posebej potrjena vhodna pravila.

Preverjanje odseka 8: 63 Rust testov uspešnih (dva obstoječa izolirana testa baze ostajata namenoma preskočena), Clippy brez opozoril, 47 frontend testov uspešnih, `svelte-check` brez napak ali opozoril in uspešna produkcijska gradnja. Neodvisni decimalni pregled je preveril zaokroževanje postavk in razliko prikazanih centov, negativni/pozitivni/ničelni saldo, obe spremembi ure, celotno zgodovino, prazne in delno pokrite podatke ter prvi dan z manjkajočim surovim P+ in popolno energijo. Neveljavni, manjkajoči in nepodprti modeli, cene ter davčne osnove so zavrnjeni. Pri kontrolnem dnevu 27. 11. 2026 in izključno testnih cenah 0,15/0,05 EUR/kWh je strošek 15,76 EUR, vrednost oddaje 0,00 EUR in saldo −15,76 EUR; to ni dobaviteljeva cena ali dejanski račun.

Brskalniški pregled produkcijske gradnje je preveril nalaganje brez avtomatskega izračuna, prazni začetni ceni, izrecno potrditev modela, blokado nepodprtih pogodb, cene v POST telesu, decimalno vejico, normalizacijo cen brez lažnega opozorila o spremembi, osnutke vnosov, prikaz centov in vseh treh stolpcev, znane ničelne cene, ponastavitev potrditve pri menjavi modela, obe temi, širini 320/390 px, prazno pokritost brez denarnih zneskov, zavrnitev tujega izvora in odsotnost prikaza v osnovnem načinu. Ponovno je uspel tudi pregled osnovnega/Pro pogleda in profila. V testno bazo ni bilo zapisov ali migracij; cene niso bile shranjene.

## Odsek 9: finančni pregled po mesecih in sezonah

`POST /api/meters/{id}/finance-report`

Telo vsebuje `from`, `to`, `model` (`separateEnergy` ali `periodNetting`), `priceBasis: excludingVat`, `pricesConfirmed: true`, `billingPeriodConfirmed` in od 1 do 48 `pricePeriods`. Vsako cenovno obdobje ima vključena lokalna datuma `from`/`to` in decimalna niza `importPriceEurKwh`/`exportPriceEurKwh`. Cene imajo enake omejitve kot odsek 8. Obdobja morajo biti urejena ter brez vrzeli in prekrivanja pokriti celotno izbiro do 1096 dni. Napačen cenik, nepodprt model, neznana JSON polja in manjkajoče potrditve pomenijo 400. Koledarske meje sezon morajo ostati znotraj let 1000–9999.

Jedro `backend::finance_report` pripravi neprekrivajoče se dele na mejah cenikov in mesecev. Adapter pretočno prebere obstoječe analitične povzetke; izvornih odčitkov ne vrača ali spreminja. Vsi deli se berejo iz istega posnetka baze. Jedro pred izračunom preveri, ali prebrani deli ustrezajo načrtu cenovnih obdobij ter ali se neto energija pri popolni pokritosti ujema z razliko med prevzemom in oddajo.

Odgovor vsebuje `meter`, `from`, `to`, `timezone`, `intervalMinutes` in `report`. Poročilo vsebuje model, cenovno osnovo, uporabljeni cenik, politiko zaokroževanja, `coverage`, `energy`, `valuation`, `wholePeriodReference`, `roundingDifferenceEur`, `months` in `seasons`. Vsaka vrstica vsebuje `label`, `from`, `to`, `calendarPartial`, `coverage`, `energy` in `valuation`. Energijske količine so decimalni nizi ali `null`, denarni zneski so decimalni nizi z dvema mestoma ali `null`. Pokritost vsebuje `expectedIntervals`, `importIntervals`, `exportIntervals`, `matchedIntervals`, `importAnnotations`, `exportAnnotations` in skupni `invalidReadings` obeh energetskih serij. Denarni rezultat zahteva vse uporabne pričakovane intervale obeh smeri in bilance ter odsotnost neveljavnih odčitkov; neklasificirane oznake kakovosti ostanejo opozorjene. Manjkajoča surova P+ ne prepreči vrednotenja popolne energije.

### Ločeno vrednotenje

`separateEnergy` podpira časovne spremembe enotnih cen na lokalno koledarsko mejo dneva. Vsaka mesečna postavka je natančna vsota `kWh × pripadajoča cena` prek vseh delov meseca. Nato se strošek in vrednost oddaje vsakega meseca posebej zaokrožita HalfEven na cent. Mesečni saldo je razlika prikazanih postavk; sezone in celotni rezultat seštejejo iste mesečne cente. `rounding: monthlyLineItemsHalfEven2` je deklarirana politika informativnega modela, ne splošno pravilo dobavitelja.

`wholePeriodReference` pokaže enkratno zaokrožitev celotnih natančnih postavk, kakršno je uporabljal odsek 8. `roundingDifferenceEur` je saldo novega pregleda minus referenčni saldo. Primer: dva meseca s stroškom po 0,005 EUR imata vsak 0,00 EUR stroška; referenčni skupni strošek je 0,01 EUR. Razlika salda je +0,01 EUR. Razlika je izrecno razkrita. Pri nepopolnih podatkih celotnega zneska ni; posamezni popolno pokriti meseci ostanejo na voljo.

### Netiranje

`periodNetting` zahteva natanko eno enotno cenovno obdobje ter `billingPeriodConfirmed: true`. Uporabnik potrdi, da izbrana datuma zajemata celotno pogodbeno obračunsko obdobje ter pozna ceno neto primanjkljaja in pravilo plačila neto presežka. Če presežek ni plačan, mora izrecno vnesti ceno 0. Upravičenosti do netiranja ali plačila presežkov ne sklepamo iz lastništva elektrarne.

Za celotno obdobje je `neto = odjem − oddaja`; strošek je `max(neto, 0) × cena primanjkljaja`, vrednost presežka pa `max(−neto, 0) × cena presežka`. Obe postavki se zaokrožita enkrat za celotno obdobje (`billingPeriodLineItemsHalfEven2`). `months[].valuation` in `seasons[].valuation` sta vedno `null`: samostojno mesečno ali sezonsko netiranje ni porazdelitev skupnega obračuna. Vrstice prikazujejo samo energijske količine. `wholePeriodReference` ostane nedostopen, `roundingDifferenceEur` je `null`.

Oba modela sta informativna in obravnavata samo energijo brez DDV. Ne vključujeta omrežnine, prispevkov, trošarine, drugih dajatev, naložbe ali vzdrževanja. Več tarif v istem dnevu, negativne in dinamične cene niso podprte. Obstoječi `/finance` ostane združljiv z odsekom 8. Novi cenik potuje samo v POST telesu prek istega JSON/Origin/HMAC posrednika, brez shranjevanja cen ali sprememb baze in avtorizacije.

Preverjanje odseka 9: 68 Rust testov uspešnih in Clippy brez opozoril; dva obstoječa izolirana testa baze ostajata preskočena. Novi testi jedra pokrijejo mesečno zaokroževanje in referenčno razliko, spremembe cen, obvezno potrditev netiranja, neaditivnost njegovega mesečnega vrednotenja, nepopolno energijo ter dodatne neveljavne zapise kljub prisotnim pričakovanim intervalom. Neodvisni decimalni pregled dejanske testne baze potrdi mesečne in sezonske cente, spremembo cene sredi meseca, oba premika ure, prazno obdobje, celotno zgodovino in skupno netiranje. Preverjene so tudi varne zavrnitve neveljavnih vhodov in tujega izvora. Noben izračun ne zapisuje v bazo.

## Odsek 9.1-A: pokritost in kakovost meritev

`GET /api/meters/{id}/quality?from=2024-11-14&to=2026-11-27`

Vključena lokalna datuma, največ 1096 dni, UTC meje `(start, end]` in 15-minutni intervali ostanejo enaki. Neznani parametri in napačni datumi se zavrnejo z varnim 400; neobstoječe mesto vrne 404. Pot je vključena v obstoječi GET/HMAC posrednik in odgovori ostajajo `no-store`. Ni migracij, pisanja v meritve, ugibanja proizvodnje ali računskih sprememb obstoječih energetskih/finančnih odgovorov.

Odgovor vsebuje `meter`, `from`, `to`, `timezone: Europe/Ljubljana`, `intervalMinutes: 15`, `timestampMeaning: intervalEnd`, `startUtc`, `endUtc`, `rangeLimit: 100` in tri `series`. Serija ohrani `readingType`, `label`, `quantity`, `direction`, `unit` in obstoječi `analysis`. Dodana so polja:

- `zeroIntervals`: število uporabnih intervalov z dejansko vrednostjo 0, tudi če imajo neklasificirano oznako. Izločeni podvojeni/negativni zapisi niso veljavne ničle.
- `lastReceivedIntervalEndUtc`: zadnji pričakovani interval z vsaj enim zapisom v izboru, tudi če je zapis neuporaben; `null`, če ni prejetih pričakovanih intervalov.
- `lastUsableIntervalEndUtc`: zadnji uporabni interval v izboru oziroma `null`.
- `missing`, `duplicate`, `invalid`, `annotated`: skupine zaporednih obdobij s polji `intervalCount`, `totalRanges`, `truncated` in `items`. Vsak element ima vključeni začetek fizičnega časovnega obdobja `startUtc`, izključni konec `endUtc` in `intervals`. Gre za pokritost trajanja `[startUtc,endUtc)`, ne seznam izvornih končnih časovnih značk.

Obravnava pričakovanega intervala ima prednostni vrstni red: brez zapisa → `missing`; več zapisov → `duplicate`; en zapis z neveljavno vrednostjo → `invalid`; uporabna vrednost z oznako → `annotated`; ostalo je uporabno brez oznake. Oznaka sama ne izloči meritve. Negativna vrednost energetskih/povprečnih močnostnih registrov je po obstoječem računskem pravilu neuporabna. Število neveljavnih zapisov v `analysis.coverage.invalidReadings` lahko vključuje tudi neveljavne zapise znotraj podvojitev ali zunaj časovne mreže; zato ni isto kot število intervalov v seznamu `invalid`. Zapisi zunaj časovne mreže nimajo izmišljenega pričakovanega intervala v tabeli.

Sosednja obdobja iste vrste se združujejo tudi prek meja mesecev. Pri vsaki vrsti težave v posamezni seriji se shrani največ prvih 100 obdobij, skupno število intervalov in obdobij pa ostane natančno. `truncated` pove, da so za preostala obdobja potrebne krajše datumske izbire. Celoten odgovor ima zato omejen obseg; ne vrača vseh izvornih odčitkov. Pričakovano trajanje in razponi upoštevajo oba premika ure, brez predpostavke 96 intervalov na vsak dan.

`backend::quality::QualityRollup` je ločen od SQL/HTTP in ponovno uporabi `SeriesRollup` ter diagnostični pogled istih `SeriesCalculator` pravil. Adapter uporablja eno indeksirano pretočno poizvedbo in sproti obdeluje koledarske mesece, da v pomnilniku ne drži celotne zgodovine. Kakovost in obstoječi analitični povzetki zato uporabljajo iste definicije uporabnosti. Podrobno poročilo o kakovosti se pridobi samo ob odprtju pregleda.

Vmesnik podatek o zadnji razpoložljivi meritvi vrste v celotni zgodovini prebere iz obstoječe razpoložljivosti izbranega mesta. Ta podatek velja za zadnje preverjanje razpoložljivosti, ne za čas uvoza ali zagotovilo svežega živega vira. Zadnja prejetost/uporabnost v novem odgovoru pa veljata samo za izbrano obdobje. Izvorna moč P+ se v Pro prikaže posebej: njena odsotnost ne prepreči izračuna moči iz popolne energije A+.

## Odsek 9.1-B: nočni odjem in ocenjena osnovna obremenitev

`GET /api/meters/{id}/night?from=2026-11-20&to=2026-11-23&startHour=22&endHour=6`

`from` in `to` sta vključena lokalna koledarska datuma z običajno omejitvijo 1096 dni. `startHour` in `endHour` sta različni celi uri od 0 do 23, privzeto 22 in 6. Če je začetna ura večja, se okno konča naslednji dan. Neveljavni datumi, uri, predolga obdobja, podvojeni in neznani parametri pomenijo 400. Celotne meje noči morajo ostati v dovoljenih letih 1000–9999.

Izbor ostaja koledarsko obdobje; API ne bere podatkov zunaj njega. Noč, ki se začne pred `from`, ali konča po `to`, je odrezana z `calendarPartial: true`. Pri izboru enega dne 22:00–06:00 zato dobimo jutranji del prejšnje noči in večerni del nove noči, brez cele noči za oceno. Noč se poimenuje po lokalnem datumu svojega celotnega začetka (`date`), ki je pri prvem odrezanem oknu lahko dan pred izborom. Časovne značke so konci intervalov, članstvo je `(startUtc, endUtc]`.

Odgovor vsebuje merilno mesto, datuma, `timezone: Europe/Ljubljana`, `intervalMinutes: 15`, `timestampMeaning: intervalEnd`, `valueBasis: availableNightIntervals`, `divisionDecimalPlaces: 12`, `startUtc`/`endUtc` celotnega koledarskega izbora, uporabljeni uri, `summary` in največ 1097 `nights`. Vsaka noč ima `date`, celotni meji `fullStartUtc`/`fullEndUtc`, izbrani meji `startUtc`/`endUtc`, `calendarPartial`, `expectedFullIntervals`, `import`, `export` in `lowerDecileImportPowerKw`.

Vrednosti `import`/`export` v vrsticah in povzetku vsebujejo `expectedIntervals`, `receivedIntervals`, `usableIntervals`, `missingIntervals`, `duplicateIntervals`, `invalidReadings`, `annotatedIntervals`, `coveredSeconds`, `coveragePercent`, `energyKwh` in `averagePowerKw`. Energija je natančna decimalna vsota uporabnih intervalov; povprečna moč je energija × 3600 / dejanski pokriti čas. Povzetek ne povpreči že zaokroženih nočnih povprečij. Deljenja so HalfEven na 12 decimalnih mest. Odsotne uporabne meritve vrnejo `null`, veljavne ničle vrnejo `"0"`. Negativni odčitki in celotni podvojeni intervali so izločeni po obstoječih pravilih. Uporabne neklasificirane oznake so vključene in preštete.

Jesenska noč 22:00–06:00 ima 36 intervalov, spomladanska 28, običajna pa 32. Meja v ponovljeni uri uporabi prvo pojavitev; neobstoječa lokalna meja se pomakne do prve veljavne četrtine ure. Tako okno 02:00–03:00 spomladi nima trajanja in ostane izrecna vrstica z nič pričakovanimi intervali, `null` energijo/močjo/pokritostjo, brez izmišljene ničelne porabe; jeseni vsebuje obe ponovitvi te ure.

`summary` ima obe energijski smeri, števila celih (`wholeNights`), odrezanih (`partialNights`) in neobstoječih (`nonexistentWindows`) oken ter `baseline`. Celo okno pomeni koledarsko celo noč, ne avtomatsko popolne pokritosti. Metoda ocene je `medianNightP10NearestRank`: vsaka cela noč z vsaj 12 pričakovanimi in uporabnimi intervali odjema, brez neveljavnih odčitkov, prispeva P10 svojih intervalnih moči. Pri urejenih močeh vzamemo mesto `ceil(n/10)`, nato mediano nočnih P10. Pri sodem številu noči mediano delimo in zaokrožimo HalfEven na 12 mest. Oddaja ne pogojuje veljavnosti ocene odjema. Prave ničle so vključene. `lowerDecileImportPowerKw` je `null` za neprimerne noči.

`baseline` razkrije `method`, `minimumNights: 3`, `minimumIntervalsPerNight: 12`, `eligibleNights`, število uporabnih označenih intervalov primernih noči (`annotatedIntervals`), `estimateKw` in `unavailableReason`. Pri manj kot treh primernih nočeh vrne `estimateKw: null` in `insufficientCompleteNights`. Minimuma sta izrecni nastavitvi metode, ne trditev o statistični zanesljivosti. Rezultat je nizka raven odjema iz omrežja, ne izmerjena stalna poraba naprav ali celotna poraba objekta s PV/hranilnikom. V tem koraku ni finančne ocene.

Čisto jedro `backend::night` uporablja iste `SeriesCalculator` definicije uporabnosti. Indeksirana poizvedba pretočno vrača samo A+/A− v izbranem obdobju. Surove intervale hranimo samo za trenutno noč; zaključene noči postanejo majhni povzetki. Rezultat raste s številom noči, ne vrača izvornih odčitkov. Posrednik ohrani preverjanje HMAC in `no-store`; migracij ali sprememb meritev ni.

Preverjanje 6. 12. 2026: 79 Rust testov uspešnih, dva obstoječa izolirana testa baze preskočena, Clippy brez opozoril. Sedem novih testov pokriva robove, DST in neobstoječo uro, ničle, natančnost preko `f64`, P10/mediano, uteženo povprečje, vrzeli, podvojitve, neveljavne zapise in nezadostno osnovo. Frontend ima 57 uspešnih testov, Svelte brez napak/opozoril in uspešno produkcijsko gradnjo. Neodvisni decimalni pregled primerja okna in oceno z izvornimi odčitki obeh mest, oba premika ure, prvi dan zgodovine, prazno prihodnost in konec okna ob polnoči. Preverjeni so neveljavni parametri in celotni dovoljeni razpon. Lokalno je 744-dnevna zgodovina vrnila 745 oken v približno 1,6 s; to ni produkcijski benchmark ali meritev RAM-a. Brskalniški pregled potrdi Lite/Pro, nalaganje na zahtevo, nastavitev ur, vrste grafov, odrezana/prazna okna, datum, strani/tabele, ponovni poskus po napaki, temni način in širini 320/390 px.

## Odsek 9.1-C: primerjava z lastno zgodovino

`GET /api/meters/{id}/patterns?from=2026-11-21&to=2026-11-27`

Vključena lokalna datuma pokrivata največ 31 dni. Neveljavni, podvojeni ali neznani parametri vrnejo 400; neobstoječe merilno mesto 404. UTC meje `(start, end]`, 15-minutni končni časi, `Europe/Ljubljana`, GET/HMAC posrednik in `no-store` ostanejo enaki. Poleg izbranih dni preberemo 56 predhodnih koledarskih dni; njihove meje morajo biti veljavne. Zgodovina se konča dan pred `from`. Celotno izbrano obdobje uporablja isto osnovo in ni vključeno v lastno osnovo. Pri listanju 31-dnevnih delov vmesnik pokaže vsakokratno obdobje in pripadajočo zgodovino.

Odgovor vsebuje `meter`, `from`, `to`, `timezone`, `intervalMinutes`, `timestampMeaning`, `startUtc`, `endUtc`, `referenceFrom`, `referenceTo`, `referenceStartUtc`, `referenceEndUtc` ter:

| Polje | Pomen |
| --- | --- |
| `method`, `valueBasis`, `divisionDecimalPlaces` | `sameWeekdayHourMedianIqrV1`, `completeLocalHours`, 12. |
| `lookbackDays`, `minimumReferenceDays` | 56 koledarskih dni in najmanj 4 popolni zgodovinski dnevi za posamezno lokalno uro/dan tedna/smer. Največ 8 vzorcev. |
| `fenceMultiplier`, `minimumAbsoluteDeviationKw`, `minimumRelativeDeviationPercent` | Decimalni nizi `1.5`, `0.25`, `25`. |
| `persistentMinimumDays`, `persistentMinimumHoursPerDay` | 3 zaporedni dnevi in vsaj 3 odstopajoče ure na vsak dan. |
| `referenceProfiles` | Sedem profilov `weekday` 1–7 (ponedeljek–nedelja), vsak s 24 `hours`, ločeno `import`/`export`. |
| `days` | Vsak izbrani datum, `weekday`, dnevni `import`/`export` in vseh 24 lokalnih `hours`. |
| `summary` | Števci primerljivih, višjih/nižjih, nepopolnih, zgodovinsko nepodprtih in neobstoječih ur za vsako smer; `importRuns`/`exportRuns`. |
| `groups` | `weekday` in `weekend`, število izbranih dni ter ločeni popolni/primerljivi dnevi in povprečna dnevna energija obeh osnov. |

### Primerjalna osnova in pragovi

Za isto lokalno uro istega dneva tedna uporabimo le popolne ure brez neveljavnih zapisov. Povprečna moč je energija × 4 / število uporabnih 15-minutnih intervalov. Po urejanju moči je mediana srednja vrednost oziroma povprečje srednjih dveh. Primerjava s pragovi uporablja nezaokrožene vrednosti. Kvartila sta po najbližjem rangu na mestih `ceil(n/4)` in `ceil(3n/4)` (mesta štejejo od 1). Razpon metode je od `max(0, Q1 − 1,5 × IQR)` do `Q3 + 1,5 × IQR`, kjer je `IQR = Q3 − Q1`.

Ura je `above` ali `below` samo ob vrednosti strogo zunaj pripadajoče meje in absolutni razliki od mediane vsaj `max(0,25 kW, 25 % mediane)`. Sicer je popolna primerljiva ura `withinRange`. To je razložljivo pravilo analize, ne verjetnost napake, interval zaupanja ali potrjena napoved. Pri manj kot štirih popolnih vzorcih statistike niso izračunane.

Posamezna referenca vsebuje `sampleDays`, natančne `dates`, `annotatedIntervals`, `medianPowerKw`, `lowerQuartileKw`, `upperQuartileKw`, `lowerFenceKw`, `upperFenceKw` in `minimumDeviationKw`. Decimalna polja so nizi ali `null`. Datumi reference ostanejo kronološki in ne vsebujejo izbranega obdobja.

### Pokritost, dnevi in premika ure

Vsaka smer v urni/dnevni vrstici vsebuje `expectedIntervals`, `usableIntervals`, `annotatedIntervals`, `invalidReadings`, `energyKwh`, `averagePowerKw`, `referenceSampleDays`, `referenceEnergyKwh`, `referencePowerKw`, `differenceKwh`, `differencePowerKw`, `percentChange`, `percentUnavailableReason` in `status`.

Prave ničle ter uporabne neklasificirane oznake ostanejo vključene. Manjkajoče meritve niso ničle. Podvojitve in neveljavni zapisi preprečijo popolno primerjavo tudi, če so poleg njih prejeti vsi pričakovani uporabni intervali. Pri `incompleteCurrent` lahko ostaneta na voljo delni energijski seštevek in povprečje pokritega časa, razlike pa so `null`. `insufficientHistory` pomeni nezadostno osnovo. Pri popolnem dnevu s popolno osnovo je dnevni status `compared`. Pri ničelni osnovi je `percentChange: null` in razlog `zeroBaseline`, tudi če je trenutna vrednost prav tako nič. Manjkajoča primerjava nima izmišljenega odstotka.

Dan ima 92, 96 ali 100 pričakovanih intervalov. Spomladanska preskočena ura ima `nonexistentHour` in nič pričakovanih intervalov. Jesenski ponovitvi iste lokalne ure združimo: 8 intervalov in dve fizični uri, vendar en zgodovinski vzorec za datum. Primerjamo povprečno moč, ne dveh ur energije z eno uro. Dnevna referenčna energija je vsota urnih median, pomnoženih z dejanskim trajanjem ustrezne ure izbranega dne. Dnevno `referenceSampleDays` je najmanjše število vzorcev med obstoječimi urami. Deljenje uporablja HalfEven na 12 decimalnih mest; API ne uporablja `f64` za izračune.

`summary.import/export` vsebuje `comparableHours`, `aboveHours`, `belowHours`, `incompleteHours`, `insufficientHistoryHours`, `nonexistentHours`. Šteje lokalne urne vrstice, zato ponovljena ura šteje enkrat. Ponavljajoč niz vsebuje `from`, `to`, `days`, `direction`, `affectedHours`. Zahteva vsaj tri zaporedne popolne primerljive dni, vsak z najmanj tremi odstopajočimi urami iste smeri in brez odstopajoče ure nasprotne smeri. Nepopoln ali nepodprt dan niz prekine. Niz ni dokaz spremembe navad ali vzroka.

Skupini ponedeljek–petek/sobota–nedelja vsebujeta `selectedDays`; vsaka smer ima `completeDays`, `comparableDays`, `averageMeasuredKwhPerDay`, `averageReferenceKwhPerDay`. Obe povprečji uporabljata natanko iste popolne primerljive dneve. Praznikov brez potrjenega koledarja ne določamo posebej.

### Izvedba, prikaz in preverjanje

`backend::patterns::PatternAccumulator` je ločen od SQL/HTTP in ponovno uporabi `SeriesCalculator`. Adapter z eno indeksirano pretočno poizvedbo prebere samo A+/A−. Surove odčitke obdeluje po eni UTC uri; v pomnilniku ostanejo urni povzetki omejenih največ 87 dni in izhodni največ 31-dnevni pregled. API ne vrača izvornih odčitkov. P+ ni potreben. Migracij, zapisov v bazo, novih cen ali sprememb avtentikacije ni.

Toplotni zemljevid uporablja isti odgovor na zahtevo in ohrani energijske barve; odstopanje doda z besedilom in ↑/↓. Jesenski ponovljeni celici uporabljata isto primerjavo združene lokalne ure, kar je v podrobnostih izrecno navedeno. Primerjava iste sezone med leti ponovno uporabi `/seasons` in `/comparison`: pomlad marec–maj, poletje junij–avgust, jesen september–november, zima leta Y december Y−1–februar Y. Obe polni koledarski sezoni sta izrecno izbrani; nepopolni smeri nimata celotne razlike. Ob različni dolžini se pokažeta trajanje in povprečje kWh/dan iz Rust izračuna.

Preverjanje 6. 12. 2026: 86 Rust testov uspešnih (dva obstoječa izolirana testa baze preskočena), Clippy brez opozoril, 66 frontend testov uspešnih, Svelte brez napak/opozoril in uspešna produkcijska gradnja. Sedem novih testov jedra preveri mediano/kvartile, absolutni in relativni prag, ničle, natančnost prek `f64`, ločeno osnovo, ponavljajoče nize, skupine, nepopolne/označene/neveljavne podatke, pomanjkanje zgodovine in oba premika ure. Neodvisni decimalni pregled obstoječih urnih povzetkov potrdi rezultate za obe merilni mesti, oba premika ure, najzgodnejši dan in prazno prihodnost; preverjene so zavrnitve vhodov. Lokalni 31-dnevni pregled je vrnil približno 720 kB v 0,3 s; to ni produkcijski benchmark ali meritev RAM-a. Brskalniški pregled potrdi nalaganje na zahtevo, Lite/Pro, smeri, datume, strani, tabele, referenčne datume, napako/ponovni poskus, oznake heatmapa, sezonsko primerjavo in prestopno zimo, obe temi in širini 320/390 px. Zgodovinskih odstopanj ne pretvarjamo v domnevne naprave, napovedi ali denarne prihranke.

## Odsek 9.1-D: največje obremenitve in zaporedja nad pragom

Nadgrajen je obstoječi `GET /api/meters/{id}/duration?from=2026-11-01&to=2026-11-27&thresholdKw=5`. Obstoječa polja krivulje in strogega praga ostanejo; ni dodatne poizvedbe ali nove poti. Vhodna pravila ostajajo: vključena lokalna datuma, največ 1096 dni; nenegativen prag z največ 22 celoštevilskimi in 20 decimalnimi mesti, brez eksponenta. Privzeti prag 5 kW je samo nastavitev analize. Neveljavni, neznani in podvojeni parametri vrnejo 400. Odgovor doda `timestampMeaning: intervalEnd`.

Moč je za vsak uporabni interval `energyKwh × 4`; D ne uporabi izvornega P+ ali trenutnih meritev kot nadomestila. `valueBasis: usableIntervals`, pokritost, obravnava oznak in UTC meje `(start, end]` so nespremenjeni. Dodatna polja posamezne smeri so:

| Polje | Pomen |
| --- | --- |
| `peaks.limit`, `peaks.truncated` | 20 in podatek, ali je uporabnih intervalov več od omejitve. |
| `peaks.maximumOccurrences` | Število vseh uporabnih intervalov z največjo močjo; 0 pri prazni seriji. |
| `peaks.items` | Največ 20 intervalov z `startUtc`, `endUtc`, `energyKwh`, `powerKw`, `annotated`. Urejeni po moči padajoče, pri izenačenju po UTC koncu naraščajoče. |
| `threshold.energyKwh` | Vsota celotne energije intervalov strogo nad pragom; ni energija nad mejo. Pri uporabnih podatkih brez intervalov nad pragom je `0`, brez uporabnih podatkov `null`. |
| `threshold.runs.limit`, `total`, `truncated` | Omejitev 50, število vseh zaporedij ter oznaka omejenega seznama. |
| `threshold.runs.items` | Prvih največ 50 opaženih zaporedij po času. |
| `threshold.runs.longest` | Najdaljše zaporedje celotnega izbora, tudi če ni med prvimi 50; brez zaporedij `null`. Pri enakem trajanju odloča večja največja moč, nato zgodnejši čas. |

Posamezno zaporedje vsebuje `startUtc`, `endUtc`, `intervals`, `hours`, `energyKwh`, `maximumPowerKw`, `peakIntervalEndUtc`, `annotatedIntervals`. Začetek je začetek prvega intervala, konec pa konec zadnjega: pokrito fizično trajanje `[startUtc,endUtc)`. `hours = intervals / 4`; `peakIntervalEndUtc` je končna časovna značka prvega intervala z največjo močjo tega zaporedja. Vse decimalne količine so natančni nizi; odstotki obstoječega praga ostanejo HalfEven na 12 mest.

Zaporedje sestavljajo neposredno sosednji uporabni intervali z močjo strogo večjo od praga. Enakost, nižja moč, manjkajoč interval, podvojitev ali neveljavna intervalna vrednost zaporedje prekine. Uporabna neklasificirana oznaka ga sama ne prekine. Dodaten neveljaven zapis zunaj časovne mreže nima izmišljenega intervala; ostane v števcu neveljavnih zapisov, obstoječi uporabni intervali pa ostanejo uporabni. Zaporedja se povežejo prek notranjih urnih delov in polnoči, če so intervali dejansko sosednji. Vrzeli ne zapolnimo in ne ugibamo dejanskega trajanja dogodka zunaj izbora.

Največji intervali se izbirajo tudi med uporabnimi ničlami. Če je vsa energija ničelna, je maksimum `0`, pojavitev je toliko kot uporabnih intervalov, nad nenegativnim pragom pa ni zaporedij. Pri praznih podatkih so seznam vrhov in zaporedij prazni, maksimum in trajanje/energija praga pa niso izmišljene ničle. Delna pokritost omejuje vse ugotovitve na prejete uporabne podatke. Jesenski ponovljeni intervali ostanejo ločeni UTC intervali; spomladi ni izmišljenih štirih intervalov. Dan lahko traja 23/24/25 ur. Lokalni prikaz v tabelah vključuje odmike UTC.

`DurationAccumulator` še naprej uporablja `SeriesRollup`/`SeriesCalculator` in eno pretočno indeksirano SQL poizvedbo po urnih delih. Poleg obstoječega števca različnih moči hrani največ 20 vrhov, prvih 50 zaporedij, trenutno in najdaljše zaporedje; ne hrani vseh izvornih odčitkov. Omejevanje seznamov in vzorčenje krivulje ne spremenita skupnih pragovnih seštevkov, števila zaporedij, pravega najdaljšega zaporedja ali pojavitev maksimuma. Ni migracij, zapisovanja ali sprememb HMAC/avtorizacije.

Preverjanje 6. 12. 2026: 92 Rust testov in 71 frontend testov uspešnih, dva obstoječa izolirana testa baze preskočena; Clippy in Svelte brez opozoril, produkcijska gradnja uspešna. Novi kontrolni primeri preverijo visoko decimalno natančnost, izenačenja, omejitvi 20/50, najdaljše zaporedje zunaj omejenega seznama, prehode med urnimi deli, strogo enakost, ničle/praznino, vrzeli/podvojitve/neveljavne podatke in DST. Neodvisni decimalni pregled izvornih SQL odčitkov preveri obe mesti, oba premika ure, najzgodnejši dan brez P+, prazno prihodnost, 20-mestni prag ter celotno 744-dnevno zgodovino. Preverjene so zavrnitve vhodov. Največji 1096-dnevni pregled je lokalno vrnil približno 73 kB v 2 s; to ni produkcijski benchmark ali meritev RAM-a. Brskalniški pregled potrdi Lite/Pro, nalaganje na zahtevo, potrjevanje osnutka praga, obe smeri, razširljive sezname, omejena zaporedja, DST odmike, praznino, napako/ponovni poskus, obe temi ter širini 320/390 px. To ostaja zgodovinska analiza obremenitve, brez sklepanja o napravah, pogodbenih prekoračitvah, omrežnini ali prihranku.

## Odsek 9.1-E: preverljive ugotovitve

`GET /api/meters/{id}/insights?from=2026-11-21&to=2026-11-27&thresholdKw=5&startHour=22&endHour=6`

Največ 31 vključenih lokalnih dni in 56 predhodnih koledarskih dni za referenco; prikaz daljšega obdobja lista označene dele. Privzete analitične nastavitve so prag 5 kW in nočno okno 22:00–06:00. Nenegativen prag ima enako pogodbo kot `/duration`: največ 22 celoštevilskih in 20 decimalnih mest, brez eksponenta. Uporablja isti `parse_threshold` kot obstoječi API. Uri sta celi 0–23 in različni. Neveljavni, neznani in podvojeni parametri vrnejo 400; neobstoječe mesto 404. UTC meje `(start,end]`, 15-minutni končni časi, `Europe/Ljubljana`, GET/HMAC in `no-store` ostanejo enaki.

Odgovor vsebuje `meter`, `from`, `to`, `timezone`, `intervalMinutes`, `timestampMeaning: intervalEnd`, `startUtc`, `endUtc`, `referenceFrom`, `referenceTo`, `method: evidenceRulesV1`, `startHour`, `endHour`, normalizirani decimalni `thresholdKw`, dve `series` in `findings`. Referenca je vedno 56 dni pred začetkom prikazanega izbora do predhodnega dne; izbrano obdobje ni del svoje osnove. `series` sta urejeni `import`, `export` in vsebujeta isti `analysis` iz obstoječega jedra, vključno s pokritostjo in decimalnimi količinami. Izvorna P+ ni potrebna.

Vsaka ugotovitev vsebuje:

| Polje | Pomen |
| --- | --- |
| `id` | Stabilen ključ `kind:direction` znotraj konkretnega izračuna; ni trajno shranjen dogodek. |
| `kind` | Ena od spodnjih podprtih vrst, brez poljubnega generiranega besedila. |
| `priority` | `data`, `review` ali `information`; odgovor je stabilno urejen po tem vrstnem redu. To ni ocena nevarnosti ali prihranka. |
| `direction` | `import` ali `export`; nočna ocena je samo za odjem. |
| `source` | `quality`, `night`, `patterns` ali `load`. |
| `evidence` | Urejeni dokazi `{key,value}`; količine in števci so natančni nenegativni decimalni nizi. Enote in uporabniška poimenovanja določa pogodba ključa. |
| `focus` | `null` ali `{startUtc,endUtc}` za dokazani interval, najdaljše opaženo zaporedje nad pragom ali izbrani ponavljajoči se niz dni. Fizično trajanje je `[startUtc,endUtc)`. |

Pogodba pravil:

| Vrsta | Sprožilec in podlaga |
| --- | --- |
| `noData` | Ni uporabnih intervalov smeri. Dokazi: `missingIntervals`, `duplicateIntervals`, `invalidReadings`. Za to smer ne dodamo drugih ugotovitev ali izmišljenih ničel. |
| `incompleteData` | Uporabni intervali obstajajo, pokritost pa je `partial`; enaki trije kakovostni števci. |
| `qualityAnnotations` | Vsaj en uporaben interval ima neklasificirano oznako. Dokaz `annotatedIntervals`; ni samodejna napaka. |
| `persistentAbove` / `persistentBelow` | Obstaja niz po obstoječem pravilu C. Izberemo najdaljši niz dni, pri izenačenju najzgodnejši; ne trdimo, da drugega niza ni. Dokazi zgodovinske primerjave ter `runDays`, `affectedHours`; `focus` zajame njegove cele lokalne dni. |
| `historicalDeviation` | Brez zgornjega niza, vendar vsaj ena primerljiva lokalna ura nad ali pod razponom C. |
| `historicalWithinRange` | Vsaj ena primerljiva ura in nobeno označeno odstopanje. To ni ocena vseh ur, učinkovitosti ali zdravja naprav. |
| `historyUnavailable` | Nobene primerljive lokalne ure. Nezadostna zgodovina in nepopolne trenutne ure ostanejo različna razloga. |
| `thresholdDuration` | Vsaj en uporaben interval strogo nad pragom D. Dokazi: `thresholdKw`, `aboveIntervals`, `aboveDurationHours`, `abovePercent`, `aboveEnergyKwh`, `runCount`, `longestHours`; `focus` je pravo najdaljše zaporedje D. |
| `measuredMaximum` / `zeroMeasurements` | Brez intervalov strogo nad pragom D. Prvi uporabni maksimum je pozitiven oziroma ničeln. Dokazi: `maximumPowerKw`, `maximumOccurrences`, `thresholdKw`; `focus` je najzgodnejši največji interval. |
| `nightBaseline` / `nightBaselineUnavailable` | Odjem ima uporabne meritve; B ima oceno oziroma nezadostno osnovo. Dokazi `eligibleNights`, `minimumNights`; razpoložljiva ocena doda `baselineKw`, tudi kadar je natančno nič. |

Vse štiri zgodovinske skupine in obe vrsti ponavljajočih nizov uporabljajo dokaze `comparableHours`, `aboveHours`, `belowHours`, `insufficientHistoryHours`, `incompleteHours`. To so števci lokalnih ur C, ne fizično trajanje v urah D. Jesenska ponovljena lokalna ura šteje enkrat v C in z dejanskim številom intervalov v D. Pravila mediane, kvartilov, pragov, nizov, nočnih P10 in uporabnosti so neposredno podedovana od A–D. E ne izvede novih statističnih ali finančnih formul. Pokritost `series.analysis.coverage` velja za celotni izbrani del, ne za število primerljivih ur ali primernih celih noči.

`backend::insights::InsightsAccumulator` upravlja en pretočni niz časovno urejenih A+/A− odčitkov. Surove zapise trenutne UTC ure posreduje istim `SeriesCalculator` pravilom, trenutni del pa istočasno `QualityRollup`, `DurationAccumulator` in `NightAccumulator`; celotna omejena zgodovina gre v `PatternAccumulator`. Ugotovitve se sestavijo iz njihovih zaključenih rezultatov, ne iz ločenih SQL agregatov ali podatkov v brskalniku. Ena indeksirana poizvedba prebere največ 87 koledarskih dni. Uporabnik prejme največ devet ugotovitev in dva kratka analitična povzetka; referenčni profili, izvorne meritve in vse nočne vrstice niso del odgovora. Ni migracij, zapisovanja, pošiljanja obvestil ali sprememb avtorizacije.

Vmesnik pokaže tri ugotovitve, ostale in dokaze po želji. Podrobnost odpre izvorno analizo na istem prikazanem delu, z isto smerjo, pragom in nočnim oknom. To je novo branje izvornega API-ja, ne trajen zgodovinski posnetek; ob sočasni spremembi meritev se lahko podrobnost razlikuje. Spremembe nastavitev v podrobnosti ne prepišejo ugotovitve brez nove potrditve njenega obrazca. Iz odstopanja ne sklepamo na napravo, vzrok ali finančni učinek; zgodovinski vzorec ne postane opozorilo v živo.

Preverjanje 6. 12. 2026: 98 Rust testov in 76 frontend testov uspešnih, dva obstoječa izolirana testa baze preskočena, Clippy in Svelte brez opozoril, produkcijska gradnja uspešna. Šest novih testov jedra preveri razvrščanje, sledljivost, prazne/ničelne/nepopolne/označene podatke, pomanjkanje zgodovine/noči, oba premika ure, visoko decimalno natančnost in zavrnitve vhodov. Frontend preveri podprte vrste, obvezne dokaze, meje datuma/reference, pokritost, trajanje, stalne ID-je, manjkajoče vire ter zavrne izmišljene dneve vzorca. Neodvisni pregled primerja dokaze E s samostojnimi API-ji A–D za obe mesti, oba premika ure, začetek zgodovine, prazno prihodnost, različna nočna okna in 20-mestni prag. Lokalni največji 31-dnevni pregled je vrnil približno 4,5 kB v 0,3 s; to ni produkcijski benchmark ali meritev RAM-a. Brskalniški pregled potrdi Lite/Pro, tri/vse ugotovitve, dokaze, potrjevanje nastavitev, pravilno smer/obdobje/nastavitve v izvornih analizah, Escape in vračanje fokusa, listanje, prazne podatke, napako/ponovni poskus, enolične ID-je, obe temi ter širini 320/390 px. Ponovno sta preverjena obstoječa zgodovinski in obremenitveni pregled.


## Odsek 9.1-F: poročila in datoteke

`GET /api/meters/{id}/report?from=YYYY-MM-DD&to=YYYY-MM-DD&grouping=month|year` vrne `{report, signature}`. `to` je vključen lokalni dan, največ 1096 dni; privzeto `month`. Jedro `backend::reports::ReportAccumulator` uporabi obstoječa pravila `SeriesCalculator`/`SeriesRollup`/`BalanceRollup` v enem urejenem SQL branju A+/A−. Izračuni so decimalni; v pomnilniku ostane tekoči urni del in največ 37 mesečnih oziroma štiri letne skupine. UTC okno je `(startUtc,endUtc]`, koledar Europe/Ljubljana in časovna značka konec 15-minutnega intervala.

`report` vsebuje `meter`, `from`, `to`, `grouping`, `timezone`, `intervalMinutes`, `timestampMeaning`, `startUtc`, `endUtc`, `generatedAtUtc`, `expiresAtUtc`, `method: energyReportV1`, `summary` in `rows`. Vsaka vrstica ima `label` (YYYY-MM oziroma YYYY), dejanske lokalne datume/UTC meje, `calendarPartial` in `summary`. Povzetek vsebuje `import`, `export`, `matchedIntervals`, `netImportKwh`. Smer vsebuje nullable decimalne nize `energyKwh`, `averagePowerKw`, `maximumPowerKw`, nullable `peakIntervalEndUtc`, števce `expectedIntervals`, `receivedIntervals`, `usableIntervals`, `missingIntervals`, `duplicateIntervals`, `invalidReadings`, `annotatedIntervals`, decimalni `coveragePercent` in `complete`. Povprečna moč uporablja dejansko uporabno trajanje; maksimum je 15-minutno povprečje. Razlika celotnega izbora je nullable in dovoljena samo ob popolnem paru brez neveljavnih zapisov obeh smeri. Oznake ostanejo vključene brez domneve napake. Ni uporabnih meritev pomeni null, ne izmišljene ničle.

`signature` je HMAC-SHA256 nad kanonično serde serializacijo tipiziranega `report`, z ločeno domeno `elektrarna-report-v1\n`. Veljavnost je 30 minut. `POST /api/meters/{id}/report-export` sprejme JSON `{snapshot: {report, signature}, format: csv|xlsx|pdf}`. Preveri podpis, ID poti in veljavnost; ob nepravilnem podpisu ali tujem ID-ju vrne 403, ob poteku 410. Izvoz ne bere baze in ne zaupa preračunanim vrednostim odjemalca. Datoteke imajo ustrezen MIME, `Content-Disposition: attachment`, nadzorovano ime in `Cache-Control: no-store`; SvelteKit proxy preveri obstoječi HMAC odgovora tudi nad binarnimi bajti. To je celovitost posnetka, ne nova avtorizacija lastništva.

CSV povzetka je UTF-8 z BOM, podpičji, CRLF in ubežanimi polji. Vrstica `vrsta_vrstice=summary` predstavlja celotni izbor, vrstice `period` posamezne skupine; ne seštevajo se skupaj. Decimalke ostanejo natančni nizi. Besedila z začetkom formule imajo zaščitno apostrofo. XLSX uporablja `rust_xlsxwriter` z listi Poročilo, Pokritost, O podatkih. Vrednosti so številčne le do 15 pomembnih mest in ob natančnem decimalnem povratnem zapisu; ostale so besedilo. Datumi pred 1900 so ISO besedilo, drugi tipizirani Excelovi datumi. Ni dodatnega računanja ali poslovnih formul v Excelu. PDF uporablja lastno HTML/SVG predlogo in Ironpress CLI s slovenskimi znaki, tabelami/prelomi ter številkami strani; spletna temna tema ne spremeni tiska. Izpis PDF zaokroži na največ tri decimalna mesta. `IRONPRESS_BIN` je neobvezna pot do CLI. Zasebna začasna mapa se ob zaključku/napaki odstrani, proces ima 45-sekundni timeout in `kill_on_drop`. Dva sočasna izvoza (skupaj s CSV meritev) in največ 16 MiB datoteke; zasedenost vrne 429.

`GET /api/meters/{id}/interval-export?from=YYYY-MM-DD&to=YYYY-MM-DD&series=energy|import|export|power|all` je ločeno novo branje izvornih zapisov za največ 31 lokalnih dni. Ni del podpisanega posnetka povzetka in se lahko ob sočasnem uvozu razlikuje. Največ 25.000 izbranih zapisov, sicer 413 z navodilom za krajši izbor; podatki se ne odrežejo tiho. Vrstice vsebujejo `zapis_id`, ID/naziv mesta, začetni/končni UTC in lokalni čas z odmikom, vrsto/naziv/količino/enoto, izvorno decimalno vrednost, JSON oznake in njihovo prisotnost, pričakovano mrežo, število ponovitev intervala in uporabnost. Izvoz ohrani podvojene/neveljavne zapise z oznako; vrstice manjkajočih meritev niso izmišljene. Izven mreže začetka 15-minutnega intervala ne ugiba. Manjkajoč podatek in dejanska ničla ostaneta različna. Lite/Pro omejitev izbire v UI ni nova varnostna pravica.

Preverjanje 6. 12. 2026: 108 Rust testov in 83 frontend testov uspešnih, dva obstoječa izolirana testa baze preskočena; Clippy/Svelte brez opozoril, produkcijska gradnja uspešna. Neodvisno so primerjani povzetki/skupine s samostojnim analitičnim API-jem za obe mesti, celo zgodovino, oba premika ure in prazno obdobje. Izvorni CSV se ujema z API-jem meritev po ID-jih, vrednostih, enotah, časih in oznakah. XLSX je preverjen po vsebini/vrstah in vizualno, PDF s Popplerjem po šumnikih, grafih in prelomih. Preverjena sta visoka decimalna natančnost in literalna obravnava imen, ki spominjajo na formule. Brskalniško preverjanje pokriva Lite/Pro, mesece/leta, primerjavo, vse prenose, prazna obdobja, omejitve, napako/potek/ponovni poskus/preklic, obe temi in mobilni prikaz. Baza, migracije in izvorni podatki niso spremenjeni.


## Odsek 9.1-G: skupna validacija in uskladitev veljavnosti

Celotna matrika, ukazi in rezultati so v [analytics-validation.md](analytics-validation.md). Skupni testi `backend/tests/analytics_consistency.rs` povežejo A/B/C/D/E/F na istih namernih vhodih. `frontend/tests/live-analytics.mts` z ukazom `npm --prefix frontend run test:live` neodvisno preveri dejanske API-je in izvorni CSV prek obstoječega posrednika, brez neposrednih poverilnic baze. Številski kontrolni izračun uporablja BigInt z 20 decimalnimi mesti; za deljenja/denar upošteva dokumentirano HalfEven zaokroževanje. Testne cene niso cenik aplikacije.

Za vse prej opisane odgovore velja natančnejše pravilo: `EnergyBalance.complete` je true samo, ko so uporabni vsi pričakovani pari **in obe smeri nimata neveljavnih zapisov**. `matchedIntervals` še vedno šteje samo dejanske skupne uporabne intervale; `available` in `unannotated` ohranita njihov delni rezultat. 100 % ujemajočih intervalov ob dodatnem neveljavnem odčitku zunaj mreže zato ne potrdi celotne razlike. Neposredni izračun in `BalanceRollup` uporabljata isto pravilo. Frontend preveri še stanje izvornih analiz. Poročila, sezonsko dnevno povprečje neto in primerjava zato ne dobijo nasprotujoče oznake popolnosti.

Dnevni izvorni API ohrani podvojene in neveljavne prejete zapise. Odjemalec dovoli enak čas pri različnih ID-jih in zapise znotraj dneva, ki niso na pričakovani mreži; podvojeni ID, neveljavna oblika, zapis zunaj dneva ali padajoči časovni vrstni red še vedno pomenijo zavrnitev. Podvojitev in neveljavnost se obravnavata v izračunu in prikažeta kot izločitev, ne kot napaka celotnega prenosa. Dnevni graf uporablja samo uporabne intervale. Lokalni CSV iz prikazanih izvornih odčitkov ohrani natančnost, doda `zapis_id`, `merilno_mesto_id`, `stanje_intervala` in `uporaben_interval` ter zunaj mreže ne ugiba začetka; ni novo strežniško branje kot `/interval-export`.

Preverjanje 6. 12. 2026: 112 Rust in 88 frontend testov uspešnih, dva obstoječa izolirana testa baze preskočena, oblikovanje/Clippy/Svelte in produkcijska gradnja uspešni. Dvanajst živih kontrolnih obdobij ter zgodovinske vsote obeh mest se ujemajo z neodvisnim pregledom. Brskalniške regresije in meje preizkusa povečanega prikaza so zapisane v kontrolni matriki. Migracije in izvorne meritve niso spremenjene.


## Poročila za izbrani pogled

`POST /api/meters/{id}/report-prepare` pripravi vsebino Lite/Pro. Telo JSON vsebuje `from`, `to`, `grouping: month|year`, `profile: lite|pro`, `analysisFrom`, `analysisTo`, `detailDate`, `thresholdKw`, `startHour`, `endHour`. Izbor analiz je znotraj glavnega obdobja in zajema največ 31 koledarskih dni. Podrobni dan je znotraj tega izbora. Cene se ne dodajajo privzeto.

Pro lahko doda par `comparisonFrom`/`comparisonTo`, `seasonComparison: {kind, currentYear, previousYear}` in `finance` v obliki obstoječega `FinanceReportInput`. Cenik potrebuje vse dosedanje potrditve in enako glavno obdobje. Lite te Pro vhode zavrne. Nepodprte nastavitve in neznana polja so zavrnjeni pred branjem podatkov.

Odgovor ostaja `SignedReport` z metodo `energyReportV1` in dodatnim `report.edition`: `profile`, `bundleId`, `analysisFrom`, `analysisTo`, `detailDate`, `settings`, `sections: [{title,charts,tables}]`. HMAC posnetka vključuje te podatke in identifikator podpisane vsebine. Celotna podlaga grafov se ne prenaša v pomnilnik brskalnika. `GET /report` ostaja nespremenjen osnovni mesečni/letni izvoz brez `edition`.

Priprava ponovno uporabi obstoječe analitične adapterje in računska jedra. Ločena povezava z eno povezavo v skladu pripravi `REPEATABLE READ` in `START TRANSACTION WITH CONSISTENT SNAPSHOT, READ ONLY`; zaključni ID povezave potrdi, da med branji ni prišlo do zamenjave seje. Transakcijski ukazi uporabljajo neparametrizirani protokol `raw_sql`. Po pripravi se izvede rollback in povezava se zapre. V meritve in shemo se ne zapisuje.

Vsebina se hrani do 30 minut v omejenem pomnilniku Rust procesa (32 MiB, največ 64 posnetkov). Veljavnih posnetkov ne izrivamo zaradi nove zahteve; ob zasedenosti je nova priprava zavrnjena s 429. Priprava je omejena na enega sočasnega izvajalca, izvoza na dva. Priprava ima limit 110 sekund, frontend posrednik 120 sekund, odjemalec 125 sekund. Posrednik tudi za daljšo zahtevo ohrani preverjanje izvora, velikosti telesa, podpisa in preklica.

`POST /report-export` sprejme isti `{snapshot,format}`. Za posnetek z `edition` izdela bogati PDF/XLSX/CSV iz shranjene vsebine, brez ponovnega branja baze ali ponovnega vrednotenja cen. Spremenjen podpis ali drugo mesto vrne 403; pretečen ali izgubljen podrobni posnetek 410. Ponovni zagon procesa zahteva ponovno pripravo. Pri več instancah je potrebna skupna shramba ali usmerjanje na isto instanco.

PDF uporablja SVG geometrijo, ki ne spreminja decimalnih poslovnih rezultatov. Excel uporablja lastne stolpčne/črtne/razsevne grafe, stopničaste podlage in podatkovne tabele z varovalom 15-mestne natančnosti. Ponovljena jesenska ura je v toplotnem zemljevidu PDF razdeljena, v Excelu pa dobi dodatno vrstico; oba UTC zapisa ostaneta v podlagi. CSV je normaliziran po odsekih/prikazih in ohrani natančne negativne številčne nize ter zaščito besedilnih polj pred formulami.
