# Dogovorjene dopolnitve elektrarna.si

Zapis 1. decembra 2026 dopolnjuje načrt energetskih izračunov, grafov, financ, letnih časov in osnovnega ter Pro pogleda.

## Glavna produktna usmeritev

Uporabnik je določil: **največja konkurenčna prednost elektrarna.si mora biti preoblikovanje energetskih podatkov v konkretne finančne odločitve.**

Pri izbiri funkcij in oblikovanju prikazov sledimo poti: podatek → razumljiva ugotovitev → izvedljiv ukrep → finančni učinek z razkritimi predpostavkami. Prednost dobijo funkcije, ki uporabniku pomagajo izbrati smiseln ukrep in razumeti njegov učinek na stroške. Grafi in analize to odločitev podpirajo.

Finančni učinek prikažemo, ko imamo potrjene cene in druge podatke za izračun. Če kaj manjka, pojasnimo, zakaj zneska ne moremo izračunati in kaj lahko uporabnik vseeno razbere iz meritev. Ocenjeni prihranki ostanejo ločeni od dejanskih plačil, medsebojno odvisnih ukrepov pa ne seštevamo brez skupnega scenarija. Ta usmeritev ne spreminja dogovorjenega obsega trenutne izvedbe 9.1.

## Neto odjem

Neto odjem je prevzeta energija iz omrežja minus oddana energija v omrežje. Pozitiven rezultat pomeni, da je uporabnik prevzel več energije, kot jo je oddal. Pri negativnem rezultatu je oddal več, kot je prevzel. Pri ničli sta količini enaki. To je energijski podatek v kWh, ločen od celotne porabe objekta in finančnega rezultata. Jedro izračuna neto odjem iz intervalov, ki imajo uporabne meritve v obeh smereh. Vmesnik pojasni, kaj pomeni prikazana razlika.

## Povezava z Moj Elektro

### Faza 1 — povezava prek API-ja Moj Elektro

Povezava z Moj Elektro je potrjena za izvedbo. Uporabnik izbere »Poveži Moj Elektro«, vpiše številko merilnega mesta (EIMM) in prilepi žeton. Ob obeh poljih vidi, kje podatek najde. Povezava do portala se odpre v novem zavihku, da obrazec ostane pri roki. Navodilo za žeton pojasni, da ga je treba kopirati takoj po ustvarjanju. Podpremo časovno omejene in neomejene žetone. [Navodila Moj Elektro](https://mojelektro.si/navodila)

Rust preveri dostop do vnesenega mesta in najprej prenese meritve za zadnje dni. Začetni in končni datum sta na voljo pri poznejšem uvozu daljšega obdobja. Po prvem uspešnem uvozu uporabnika usmerimo na dnevni pregled zadnjega dne z meritvami. Pregledi in grafi uporabljajo podatke iz naše baze.

Uporabnik po želji vključi samodejno osveževanje. Ob povezavi prikažemo, do katerega dne so meritve na voljo, kdaj je bil zadnji uspešen uvoz in kaj storiti ob težavi. Omogočimo zamenjavo žetona in odklop povezave. Odklop ustavi samodejne prenose in odstrani shranjeni žeton.

Uradna [OpenAPI specifikacija](https://docs.informatika.si/mojelektro/api/mojelektro-openapi.yaml) določa `/meter-readings` s parametri `usagePoint`, `startTime`, `endTime`, `option` in avtentikacijo `X-API-TOKEN`. API podpira tudi kataloga `/reading-type` in `/reading-qualities`, ki ju potrebujemo za potrditev registrov in pravil kakovosti. Specifikacija sama ne zagotavlja dostopa vsakega žetona do vsakega mesta, razpoložljive zgodovine ali posebnih omejitev zahtev.

Uvoz meritev sam po sebi ne zagotavlja podatkov o celotni proizvodnji, porabi naprav ali pogodbenih cenah. Te vhodne podatke preverimo in dodamo glede na vir ter pogodbo.

Pred prvim uvozom osebnih meritev uredimo dostop po uporabniških računih. Rust preveri pravico do merilnega mesta pri seznamih, posameznih meritvah, analizah, pripravi in prenosu poročil. Opravila za uvoz in primerjave več merilnih mest potrebujejo enako preverjanje. Preizkusimo, da uporabnik A prek teh poti ne more dostopati do merilnega mesta uporabnika B.

#### Izvedba uvoza

- Lastništvo povezave, merilnega mesta in opravil uvoza se veže na prijavljenega uporabnika oziroma naročnika. Veljavnost dostopa do EIMM preveri tudi ponudnikov API.
- Žeton gre v telo zahteve do našega strežnika, nato v ponudnikovo glavo `X-API-TOKEN`. Ne zapisujemo ga v URL, lokalno shrambo brskalnika, poročila ali dnevnike.
- Pri enkratnem uvozu je žeton na voljo samo med opravilom. Za samodejno osveževanje ga hranimo šifriranega na strežniku, s ključem ločenim od baze.
- Strežniški naslov ponudnika je nadzorovana konfiguracija. Uporabnik ne določa poljubnega ciljnega URL-ja.
- Daljša obdobja se prenašajo v omejenih kosih, v ozadju. Velikost in pogostost prilagodimo potrjenim omejitvam ponudnika; ob napakah ohranimo napredek.
- Uporabimo evidenco `uvozi` ter določimo stanja opravila, lastništvo, ponovne poskuse in preklic. Pri 401/403 uporabniku pojasnimo težavo z dostopom; pri začasnih napakah upoštevamo omejitve in ponudnikov čas ponovnega poskusa, če je na voljo.
- Ponavljanje uvoza ne podvaja intervalov. Za naknadno popravljene odčitke določimo politiko posodabljanja in sledljivost izvora ter kakovosti.
- Preverimo časovne meje ponudnikove poizvedbe na majhnem vzorcu; naša pogodba uporablja konec intervala in izbiro `(začetek, konec]` v UTC.
- Po uvozu osvežimo razpoložljivo obdobje, pokritost, povzetke in grafe. Samodejni prenos začne pri zadnjih uvoženih dnevih in lahko naknadno dopolni vrzeli.

Razdelek poimenujemo »Poveži Moj Elektro«, dejanje prenosa pa »Uvozi meritve«. Pred prvim uvozom ločeno prikažemo uspešno preverjanje dostopa in rezultat prenosa. Uporabniku pri zadnjem dnevu meritev pojasnimo, da so podatki zgodovinski.

### Faza 2 — uvoz datoteke z meritvami

V razdelku »Dodaj podatke« ponudimo tudi »Naloži datoteko z meritvami«. Uporabnik v Moj Elektro izbere merilno mesto in izvozi 15-minutne podatke, nato v Elektrarna.si izbere preneseno datoteko. Podpremo neposredni standardizirani izvoz CSV. Pred podporo Excelu preverimo aktualen vzorec izvoza iz portala. [Agencija za energijo o neposrednem izvozu CSV](https://www.agen-rs.si/-/omogocen-dostop-do-primerjalnika-stroskov-omreznine-)

Navodila pokažemo po korakih s posnetki dejanskih gumbov. Pred uvozom prikažemo merilno mesto, prepoznano obdobje in razpoložljive vrste meritev, da uporabnik potrdi pravo datoteko. Razumljivo pojasnimo neprepoznan izvoz, vrzeli in podvojene odčitke. Po potrditvi uporabimo ista pravila pretvorbe, kakovosti in ponovnega uvoza kot pri povezavi prek API-ja. Ob merilnem mestu pojasnimo, da se podatki iz datoteke osvežijo ob naslednjem nalaganju.

Za uporabnika, ki potrebuje pomoč, predvidimo navodila za svojca ali drugo zaupanja vredno osebo. Oseba z dostopom do merilnega mesta lahko pripravi datoteko, ki jo uporabnik naloži v svoj račun. Moj Elektro podpira tudi pooblastilo drugemu uporabniku portala za izbrano merilno mesto. [Navodila Moj Elektro](https://mojelektro.si/navodila)

### Faza 3 — vnos podatkov z računa za elektriko

Uporabniku brez dostopa do portala ali izvožene datoteke ponudimo »Vnesi podatke z računa«. Iz papirnega ali elektronskega računa prepiše obračunsko obdobje, količino obračunane energije v kWh, če je navedena, in skupni znesek. Za vsak vnos pokažemo primer, kje podatek najde. Tako dobi pregled obračunskih obdobij in stroškov. Podatke označimo kot obračunane vrednosti z računa. Za 15-minutne grafe, konice in deleže po urah uporabimo intervalne meritve. Poznejše branje PDF-ja ali fotografije bi pripravilo predizpolnjen obrazec, ki ga uporabnik preveri in potrdi. [Agencija za energijo o postavkah računa](https://aplikacije.agen-rs.si/web/portal/gospodinjski/elektrika/obrazlozitev-racuna)

### Potrjeni vrstni red izvedbe

1. **API Moj Elektro.** Najprej uredimo lastništvo merilnih mest in strežniško preverjanje pravic, nato povezavo, prvi uvoz in samodejno osveževanje po izbiri.
2. **Uvoz datoteke z meritvami.** Na istem postopku uvoza pripravimo nalaganje uradnega izvoza. Z uporabniki, ki API žetona še niso uporabljali, preverimo, ali sami najdejo pravi izvoz in razumejo, katere meritve so uvozili.
3. **Vnos z računa za elektriko.** Dodamo ročni vnos in pregled obračunskih obdobij. Na podlagi preizkusa se odločimo o samodejnem branju PDF-ja ali fotografije.

### Izvedba ročnega vnosa računov

V profilu je pod **Dodaj podatke** možnost **Vnesi račun za elektriko**. Uporabnik vnese obračunsko obdobje, skupni znesek in po želji obračunano energijo. Seznam omogoča urejanje in brisanje. Če se obdobje in znesek ujemata z drugim računom istega uporabnika, aplikacija pred shranjevanjem prikaže opozorilo in omogoči izrecno potrditev.

Računi so vezani na uporabnika in shranjeni ločeno od intervalnih meritev. Zadnja dva računa primerjamo, kadar se obdobji ne prekrivata. Prikažemo razliko v evrih in dolžino obeh obdobij. Zneski so zapisani na dve decimalni mesti, obračunana energija pa ohrani do 12 decimalnih mest.

### Izvedba povezave prek API-ja

V profilu je povezava **Poveži Moj Elektro**. Po preverjanju EIMM in žetona se v ozadju uvozi zadnjih sedem zaključenih dni. Za izbrano merilno mesto lahko pozneje uvozimo do 1096 dni, po največ 14 dni na zahtevo ponudniku. Zapisujemo potek in število odčitkov. Ponovitev ohrani eno vrstico za vsako kombinacijo mesta, registra in časa ter posodobi odčitek po zadnjem uspešnem prenosu. Pri neuspelem delu uvoza ostanejo prejšnji deli na voljo. Odklop ustavi načrtovane prenose in odstrani shranjeni žeton. Že uvožene meritve ostanejo v računu.

Migracija `0004_moj_elektro.sql` uvede lastništvo merilnih mest in evidenco povezav. Rust preveri lastnika pred branjem ali izvozom podatkov. Okolje izbere `MOJ_ELEKTRO_ENVIRONMENT` (`production` ali `test`). Za samodejno osveževanje se v okolje Rust backenda nastavi `MOJ_ELEKTRO_ENCRYPTION_KEY`, ločen naključni 32-bajtni ključ v šestnajstiškem zapisu. Žetoni so šifrirani z AES-256-GCM in vezani na merilno mesto. Po menjavi ključa je treba shranjene povezave ponovno potrditi. V javni postavitvi naj bo `DEMO_METERS_ENABLED=false`. Razvojni Docker Compose privzeto dovoljuje dostop do vzorčnih podatkov brez prijave.

Preizkus na ločeni MySQL bazi uporablja začasni strežnik z odgovori v dokumentirani obliki Moj Elektro. Pokriva povezavo, lastništvo, natančne decimalke, ponovno branje, samodejno osveževanje in odklop. Za potrditev dejanskega odgovora in časovnih meja na produkcijskem API-ju je potreben preizkus z veljavnim žetonom in upravičenim merilnim mestom. Do takrat neznane oznake kakovosti hranimo v izvorni obliki.

### Izvedba uvoza iz datoteke

V profilu je pod **Dodaj podatke** možnost **Naloži datoteko z meritvami**. Uvoz uporablja sejo Elektrarna.si. Podprta oblika je izvorni 15-minutni CSV s stolpci EIMM, GSRN MM in časovno značko ter vsaj eno od meritev A+, A− ali P+. Podpremo kodiranje UTF-8 z oznako BOM ali brez nje ter vejico in podpičje kot ločili. Dovoljen je en EIMM in GSRN na datoteko, do 12 MiB in do 1096 dni. Primer oblike je objavljen v [poročilu Agencije za energijo, str. 156](https://www.agen-rs.si/documents/10926/38704/Poro%C4%8Dilo_o_stanju_v%20energetiki_v_Sloveniji_za%20leto%202023_Agencija_za%20energijo.pdf#page=156).

Predogled pokaže obdobje med prvim in zadnjim dnevom zaznanih intervalov ter pokritost vsake prepoznane serije. Prazne celice ostanejo vrzeli. Enaki odčitki se upoštevajo enkrat. Ob nasprotujočih odčitkih je prikazana številka vrstice. Čas brez odmika beremo v `Europe/Ljubljana`. Obe ponovitvi jesenske ure brez odmika razločimo samo pri dveh popolnih zaporedjih četrturnih oznak v kronološkem vrstnem redu. Dvoumne vrstice izpustimo in navedemo njihovo število. Vrednosti ostanejo decimalne, izvorne časovne oznake pa ostanejo zabeležene.

Potrditev je vezana na račun, nespremenjene bajte datoteke in desetminutno veljavnost predogleda. CSV se po preverjanju shrani v eni transakciji, izvorna datoteka se trajno ne hrani. Merilno mesto iz datoteke je v pregledih označeno kot ločen vir. Ponavljanje uvoza istega mesta posodobi obstoječe odčitke datotečnega vira. Podatki povezave prek API-ja ohranijo svojo ločeno evidenco in urnik osveževanja.

Produkcijska Docker slika za SvelteKit nastavi `BODY_SIZE_LIMIT=12M`. Enako vrednost je treba določiti pri ročnem zagonu adapterja Node. Pri namestitvi na Vercel so za večje izvoze pomembne omejitve telesa zahteve. [Omejitev velikosti zahtev na Vercelu](https://vercel.com/docs/functions/limitations#request-body-size)

## Predlog odseka 9.1

Pregled enajstih priloženih kategorij s skupno 136 vrsticami predlogov in integracij, njihovo vrednotenje in odvisnosti so zapisani v [načrtu odseka 9.1](section-9-1-plan.md). Tretja različica z dne 5. 12. 2026 po uporabnikovi odločitvi omejuje trenutno izvedbo na korake 9.1-A–G, ki uporabljajo obstoječe meritve: kakovost, nočni odjem, osnovno obremenitev, zgodovinska odstopanja, konice, ugotovitve in poročila/izvoz. Obstoječe finance ostanejo vezane na dejansko vnesene cene. Predlogi z manjkajočimi podatki so ohranjeni samo za prihodnje nadgradnje. Izvedeni in preverjeni so koraki 9.1-A (kakovost in razpoložljivost), 9.1-B (nočni odjem in ocenjena osnovna omrežna obremenitev), 9.1-C (zgodovinski vzorci in odstopanja), 9.1-D (konice in trajanje obremenitve), 9.1-E (preverljive ugotovitve), 9.1-F (poročila in izvoz) in 9.1-G (skupna računska in prikazna validacija). Potrjeni trenutni obseg 9.1-A–G je zaključen. Stanje: 6. 12. 2026.


Pred nadaljevanjem 9.1-C je bila 6. 12. 2026 po uporabnikovi potrditvi izvedena prenova pregledov: dve glavni energijski količini z razlago razlike, razumljivo stanje meritev, koledarska navigacija po dnevih, intervalni stolpci/stopničasta moč in obstojna izbira intervala z dotikom ter tipkovnico. Analize so dostopne v pogledih Lite in Pro, oba pa podpirata svetlo in temno temo. Podrobnosti preverjanja so v `../../frontend/README.md`; računski obseg A–G je nespremenjen.

Izvedeni C primerja iste lokalne ure/dneve tedna z osmimi predhodnimi tedni, z najmanj štirimi popolnimi zgodovinskimi dnevi in razkritimi pragovi mediane/IQR. Doda ponavljajoča se odstopanja, pošteno dnevno primerjavo vikendov, oznake odstopanj na toplotnem zemljevidu ter primerjavo istega letnega časa med leti. Nepopolni podatki nimajo celotne razlike; iz zgodovine ne ugibamo naprav, vzrokov ali finančnih prihrankov. Izvedeni D nadgradi obstoječo krivuljo trajanja z največjimi 15-minutnimi obremenitvami, opaženimi zaporedji strogo nad analitičnim pragom in njihovim trajanjem/energijo. Uporablja samo obstoječe meritve; vrzeli ne povezujejo zaporedij in prag ni dogovorjena moč. Izvedeni E pripravi nekaj sledljivih ugotovitev iz A–D, z obdobjem, pokritostjo, količinami in naslednjim korakom. Prazni podatki ali nezadostna osnova ustvarijo pojasnilo omejitve, ne izmišljenega rezultata. Podrobnost ohrani potrjeno obdobje, smer in analitične nastavitve. Prikaz ne ugiba naprav, vzrokov ali prihrankov. Izvedeni F doda mesečna/letna poročila, ločeno primerjavo obstoječih merilnih mest ter CSV/PDF/XLSX iz istega podpisanega 30-minutnega posnetka. Izvorni CSV je omejen na 31 dni in je ločeno novo branje. Poročila ne dodajajo finančnih ocen, trajne hrambe ali dostave. Izvedeni G doda ponovljivo skupno validacijo, neodvisen pregled dejanskih API-jev ter popravke popolnosti razlike in obravnave izločenih surovih zapisov. Matrika, rezultati in meje preverjanja so v [analytics-validation.md](analytics-validation.md). Obstoječi odsek 10 sledi ločeno.
