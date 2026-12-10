# Odsek 9.1-G — računska in prikazna validacija

Do 6. 12. 2026 smo dogovorjene funkcije iz odsekov 9.1-A–F preverili na zgodovini testnih meritev in na posebej pripravljenih kontrolnih primerih. G ne dodaja podatkov, tarif ali funkcij prihodnjih nadgradenj. Shema in izvorne meritve ostajajo nespremenjene.

## Ponovljivi pregledi

Iz korena projekta:

```sh
cargo test --manifest-path backend/Cargo.toml
cargo fmt --manifest-path backend/Cargo.toml --check
cargo clippy --manifest-path backend/Cargo.toml --all-targets -- -D warnings
npm --prefix frontend run test:api
npm --prefix frontend run check
npm --prefix frontend run build
```

Za skupne kontrolne primere brez baze:

```sh
cargo test --manifest-path backend/Cargo.toml --test analytics_consistency
```

Za dejansko lokalno testno aplikacijo z delujočima frontend in backend storitvama:

```sh
npm --prefix frontend run test:live
```

Privzeti naslov je `http://localhost:5180`. Drugo okolje izberemo izrecno:

```sh
ANALYTICS_BASE_URL=http://127.0.0.1:5181 npm --prefix frontend run test:live
```

Živ pregled je namenjen testnim meritvam. Ne potrebuje žetona Moj Elektro ali neposrednih poverilnic baze. Sam prebere razpoložljiva mesta/datume, izbere začetek/konec zgodovine, razpoložljiva kontrolna dneva premika ure leta 2026, zadnjih največ 31 dni ter prazno obdobje po koncu zgodovine. Za poročila C/E ne preseže 31-dnevne meje. Zgodovinsko primerjavo po dnevih omeji na zadnjih največ 744 koledarskih dni zaradi meje 800 skupin. Prazna baza ali odsotnost uporabne zgodovine pomeni neuspešen pregled z razlogom, ne lažno uspešnega preverjanja.

Skript `frontend/tests/live-analytics.mts` uporablja dejanske API-je prek SvelteKit posrednika in obstoječih preverjanj odgovorov. Izvorne vrstice CSV neodvisno prešteje in sešteje z BigInt ter merilom 20 decimalnih mest. Iz teh podatkov preveri energijo, povprečno in največjo moč, uporabnost, ničle, oznake, trajanje in skupno pokritost smeri. Za kontrolni finančni izračun pošlje izrecni ceni **0,15 in 0,05 EUR/kWh brez DDV**; to sta testna vhoda in nista ponudba ali shranjena nastavitev uporabnika. POST pokliče samo izračun in izvoz že pripravljenega posnetka, ne prijave, uvoza ali pisanja v bazo. Podatki se ne shranjujejo in nobeno sporočilo se ne pošlje.

## Kontrolna matrika

| Primer | Preverjena lastnost | Dokazilo |
| --- | --- | --- |
| Običajni dan, začetek/konec zgodovine | `(start,end]`, konec intervala ob polnoči pripada izbranemu dnevu; 96 intervalov. | Rust jedra, skupni testi, dnevni API in izvorni CSV. |
| 29. 3. 2026 / 25. 10. 2026 | 92/100 intervalov, dejanski UTC čas, ločena jesenska odmika, brez izmišljene spomladanske ure. | Skupni testi A–F, živi API obeh mest, grafi/tabele. |
| Ničla, manjkajoč zapis, negativna vrednost, podvojitev, zapis zunaj mreže | Različni statusi; podvojeni interval je izločen v celoti. Surovi zapis je ohranjen, njegova izločitev je razložena. | `analytics_consistency.rs`, `analytics-consistency.test.mts`, brskalniški kontrolni odgovor. |
| Vsi intervali prisotni in dodatni neveljavni zapis | 100 % skupne intervalne pokritosti še ne potrdi popolne razlike. Obe smeri morata izpolniti enako pravilo veljavnosti kot posamezen povzetek. | Skupni Rust in frontend testi; `BalanceSums`, odjemalčev `parseBalance`. |
| Uporabna neklasificirana oznaka | Ostane vključena in prešteta; oznaka sama ne postane napaka. | Jedra A–F, natančna primerjava oznak z izvornimi odčitki. |
| Visoka decimalna natančnost | Energija se ne pretvori v plavajočo vejico in se ne zaokroži pred združevanjem. | BigDecimal kontrolni primeri, neodvisni BigInt pregled in preverjanje velikih ID-jev. |
| Prazno obdobje / nezadostna zgodovina / prekratka osnova noči | `null` in razlog namesto izmišljene ničle, vrha, razlike ali ocene. | Jedra, živi API, dnevni/obdobni Lite in Pro prikaz. |
| Noči in njihovi odrezani robovi | Energija uporablja samo pripadajoče uporabne intervale, moč dejanski pokriti čas. | Neodvisni izračun po vrnjenih nočnih mejah; primerjava E z B. |
| Lastna preteklost ob premiku ure | Izbrani dnevi ne vstopajo v svojo osnovo; ponovljena ura je en lokalni vzorec z dejanskim trajanjem. | Skupni kontrolni primer C/E z znano močjo 4 → 8 kW; reference API in grafi. |
| Konice in zaporedja | Strogo preseganje praga, izločene vrzeli ne povezujejo zaporedij, kW je 15-minutno povprečje. | Neodvisen seznam uporabnih intervalov, E/D dokazi in obstoječi testi omejenih seznamov. |
| Različna trajanja, prestopni dan, mesec/leto | Dnevni/mesečni/letni seštevki so enaki, ko zajamejo iste intervale; različna trajanja so razkrita. | Skupni testi, živi pregled do 744 dni, sezonske primerjave in primerjava obdobij. |
| Finančni kontrolni primer | Samo potrjeni testni ceni; postavke zaokrožene HalfEven na cente, saldo oddaja minus strošek prevzema. Nepopoln izbor nima izmišljenega denarnega rezultata. | Neodvisni BigInt izračun `test:live`; obstoječi testi ločenega vrednotenja in netiranja. |
| Poročilo / CSV | Isti posnetek in natančni nizi; dnevni CSV ohrani ID, stanje in uporabnost, zunaj mreže ne ugiba začetka intervala. | Izvorni API, podpisani CSV povzetka, frontend kontrolni primer in dejanski prenos. |
| Zaokrožen izpis zelo majhne razlike | Pozitivna/negativna neničelna razlika pod 0,001 kWh je razložena, namesto »0 kWh več«. | Skupni oblikovalnik `netDifferenceExplanation`, half-even kontrolni primeri. |
| Tipkovnica, mobilni prikaz in večja pisava | Izbor grafa loči ničlo/vrzel/izločitev, Escape povrne fokus iz podrobnosti; stran nima vodoravnega preliva pri 320/390/720 px. | Brskalniški pregled produkcijske gradnje; emuliran prikaz 720 CSS px pri faktorju 2. |

## Popravki ob validaciji

1. `EnergyBalance.complete` sedaj zahteva vse skupne uporabne intervale **in odsotnost neveljavnih zapisov obeh smeri**. Pravilo velja za neposredni in združeni izračun. Uporabni delni rezultat na skupnih intervalih ostane ohranjen, vendar ni predstavljen kot potrjena celotna razlika. Odjemalec preveri še skladnost z analitičnim stanjem obeh izvornih smeri. To uskladi dnevni/obdobni pregled, primerjave, sezonski prikaz in poročila.
2. Dnevni odjemalec ne zavrne celotnega odgovora zaradi različnih zapisov ob istem času ali zapisa zunaj mreže. Še vedno zavrne podvojen ID, neveljavno obliko, zapis zunaj izbranega dne in padajoči časovni vrstni red. Graf uporablja samo uporabne intervale; tabela ohrani surove zapise ter jasno označi podvojitev, negativno vrednost oziroma zapis zunaj mreže. Pri zadnjem pokaže čas zapisa, ne izmišljenega intervala. Dnevni CSV sledi istemu pravilu in doda ID-je, stanje in uporabnost; decimalna vrednost ostane izvorna.
3. Dnevni/obdobni povzetek in poročilo uporabljajo isto besedilo razlike. Zelo majhna neničelna razlika ostane neničelna tudi v razlagi, če številčni izpis zaokroži na tri mesta.

## Rezultat in meje preverjanja

- **112 uspešnih Rust testov**: 79 knjižničnih, 29 strežniških in 4 skupni kontrolni testi. Dva obstoječa testa, ki zahtevata ločeno prazno MySQL bazo za preverjanje sheme/migracij, ostaneta namenoma preskočena; ne zaganjamo ju nad delovno testno bazo.
- **88 uspešnih frontend testov**, Svelte brez napak ali opozoril, Clippy brez opozoril, oblikovanje Rust in produkcijska gradnja uspešna.
- **12 živih kontrolnih obdobij** na mestih 1 in 4, dodatno zgodovinske vsote 744 dni po dnevih/mesecih/letih ter primerjava začetnega/končnega dneva.
- Ponovno preverjeni Lite/Pro, zgodovinski vzorci, toplotne oznake, sezonske primerjave, konice, ugotovitve, modalne podrobnosti in PDF/XLSX/CSV prenosi; napake, preklic in potek posnetka ohranijo pravilna stanja. Nova namerna neveljavna vhodna sporočila v brskalniškem testu ne spreminjajo baze.
- Preverjeni svetla/temna tema, tipkovnica in odzivnost. Emulacija 720 CSS px s faktorjem 2 preveri povečano risanje in razporeditev; to ni formalna izjava o skladnosti WCAG ali test z vsemi bralniki zaslona.

Poročila PDF/XLSX ponovno uporabijo v F vizualno preverjene predloge; G ni spreminjal njunega generatorja. Preverjanje je razvojno funkcionalno preverjanje, ne produkcijski benchmark ali meritev porabe RAM-a. Potrditev pomena ponudnikovih oznak kakovosti, lastništvo/pravice do merilnih mest ter bodoča integracija Moj Elektro ostanejo ločene obveznosti načrta. Zaključek G ne pomeni produkcijske objave ali izvedbe teh nadgradenj.


## Pregled kode in uporabniških poti — 6. 12. 2026

Po validaciji G je sledil pregled frontend in Rust kode, nastavitev gradnje, prijavnih poti, poročil, navigacije in grafov. Spremembe ne spreminjajo sheme ali izvornih meritev.

- Odstranjenih je 13 potrjeno nedosegljivih datotek: vgrajen demo JSON in njegov ovoj, opuščeni finančni gradnik ter neuporabljeni gradniki Card/Label. Odstranjeni so tudi tipi tega demo vira, prejšnji `dailyPlot` ter opuščeni navigacijski vhod `dataRequest`. Preverjanje je sledilo statičnim in dinamičnim uvozom iz vseh poti aplikacije. Podprti finančni API ostaja, ker ga uporabljajo kontrolni pregledi.
- Pri poročilih zaprtje primerjave prekliče zahtevo in ponastavi stanje gumba. Sprememba izbranega drugega mesta odstrani stari rezultat in njegove prenose. Potek posnetka preverjamo po HTTP 410, ne z iskanjem besede v sporočilu.
- Obrazca za prijavo/registracijo preverita velikost tudi brez `Content-Length`, obliko, podvojena polja, besedilne vrednosti in dolžine. Neveljavno multipart telo vrne 400, preveliko telo 413. Gesel ne krajšamo ali obrezujemo. Preklic izvorne zahteve se posreduje tudi prijavnemu posredniku.
- Celotni časovni izpisi meritev in priprave poročil vsebujejo lokalni GMT odmik, zato jesenski ponovljeni uri nista enaka časovna podatka.
- Neznane vrste meritev nimajo izmišljenih enot, smeri ali grafa. Izvorna tabela in CSV ohranita njihove vrednosti z oznako `unsupported`; negativnega neznanega podatka ne razglasimo za neveljaven prevzem. Za znane smerne meritve ostajajo v veljavi dosedanja pravila.
- Odstranjeni so fiksni primeri sezon iz uporabniških pojasnil. Pravila ostanejo splošna: zima pripada letu, v katerem se konča. Odstranjeno je tudi začetno generično navodilo za ustvarjanje drugega Svelte projekta iz README.
- Node/Docker in Vercel imata ločena preverjena izhoda. Vercel uporablja podprti Node 24; gradnja ni več odvisna od tega, ali razvijalčev računalnik uporablja Node 25. Docker vedno izbere Node adapter.

15 minut, UTC/Europe/Ljubljana, šifre vrst meritev, pravila zaokroževanja, omejitve obdobij ter analitični privzeti prag niso demo podatki. Ostajajo izrecne poslovne oziroma tehnične nastavitve; privzeti prag ni predstavljen kot uporabnikova dogovorjena moč. Pogodbene cene se še naprej vnesejo izrecno.

Med pregledom je bil nedokončan osnutek dodatnih poročil Lite/Pro izločen iz gradnje. Poznejša dokončana izvedba je opisana spodaj in v frontend README; arhiv osnutka ni del aktivne aplikacije.

Preverjanje po popravkih: 112 Rust testov uspešnih, dva obstoječa izolirana DB testa preskočena; 91 frontend testov uspešnih; Clippy, Rust fmt in Svelte brez napak ali opozoril. Uspeli sta produkcijski gradnji Node in Vercel ter gradnja produkcijske Docker slike. Neodvisni živi pregled je ponovno preveril 12 obdobij in zgodovinske vsote obeh mest. Brskalniški pregledi so preverili poročila PDF/XLSX/CSV, preklic/ponovitev primerjave, spremembo drugega mesta, potek po HTTP statusu, neznano vrsto meritev, neveljavne prijavne obrazce, Lite/Pro navigacijo, pomoč, mobilni meni, graf s tipkovnico, prikaz napačnih izvornih vrstic, sezonske/nočne/zgodovinske analize, konice, ugotovitve in obe temi. Pri širinah 320/390/720/1440 px ni bilo vodoravnega preliva celotne strani. V preverjenih poteh ni bilo neobravnavanih napak JavaScript.

To ni potrdilo, da so odpravljene vse morebitne napake, ali potrditev produkcijske pripravljenosti. Lastništvo in pravice do posameznih merilnih mest ter neklasificirane oznake kakovosti ostajajo obveznosti iz obstoječega načrta. Med pregledom ni bilo prijav z dejanskimi poverilnicami, ustvarjanja uporabnikov, migracij, uvoza ali pisanja v delovno bazo.


## Dokončana razširitev poročil Lite/Pro

Poročila vključujejo vse pripadajoče vrste grafov in ugotovitev, s preglednim seznamom vsebine ter izrecnim obsegom podrobnih analiz. Pro lahko vključi zadnji potrjeni cenik za isto obdobje. PDF, Excel in CSV izhajajo iz istega bralnega posnetka in ohranijo pravila kakovosti, UTC in decimalne natančnosti.

Preverjeni so dnevni Lite, 31-dnevni Pro s potrjenima kontrolnima cenama, prehod na zimski čas, prazno prihodnje obdobje, primerjava merilnih mest ter 744-dnevna zgodovina drugega mesta. Predloge so pregledane po renderiranih PDF straneh; Excel je odprt v Microsoft Excelu brez zahteve po popravljanju datoteke. Preverjeni so vsi zavihki, nativni grafi, vrzeli, ločena ponovljena ura, natančen zapis cen in odsotnost formulskih napak. Brskalniški pregled preveri dejanske prenose, nastavitve poročila, potek posnetka, potrjeni cenik, Lite/Pro razliko, temno temo ter širine 320/390/720/1440 px. Izračuni ostajajo v Rustu; v bazo ni dodanega cenika, uporabnikov ali meritev.


Končni pregledi razširitve: **118 Rust testov in 93 frontend testov uspešnih**, dva obstoječa izolirana testa baze preskočena; Clippy, Rust fmt in Svelte brez opozoril oziroma napak. Uspeli sta gradnji Node in Vercel. Pro poročilo za 744-dnevno zgodovino ima enak natančen povzetek kot osnovni izvoz ter 25 mesečnih vrstic; podrobni izbor 31 dni je izrecno razkrit. Na lokalni testni bazi je priprava tega primera trajala približno 13 sekund, kar ni produkcijski benchmark.

## Računski pregled pred uvozom Moj Elektro

Primerjava povprečne moči uporabi natančna seštevka energije in trajanje veljavnih meritev. Pri 2 kWh proti 1 kWh v 45 minutah je razlika 1,333333333333 kW. Zgodovinska odstopanja uporabljajo nezaokrožene pragove, mediana nočne osnovne obremenitve pa ohrani natančnost srednjih vrednosti. Finančno jedro preveri pokritje cenovnih obdobij in skladnost neto energije. V zgodovinskem grafu poročila ostanejo vrzeli pri preskočeni pomladni uri in pri nepopolnih urnih meritvah.

Uspelo je 126 Rust testov, vključno s tremi testi na ločeni MySQL bazi, ter 94 testov vmesnika API na strani frontenda. Clippy je končal brez opozoril. Test sočasnega zapisa potrdi, da primerjave, sezone in finance med izračunom ohranijo isti bralni posnetek. Neodvisni izračun iz izvornih odčitkov je preveril 12 obdobij na obeh testnih merilnih mestih, vključno z obema premikoma ure.

Pri pripravi poročila Pro za 25.–27. 11. 2026 so bili vključeni primerjava obdobij, primerjava sezone med leti ter finančni pregled. Pri kontrolnih cenah 0,15 in 0,05 EUR/kWh se je saldo 1,36 EUR ujemal z neodvisnim izračunom. Iz istega pripravljenega poročila so uspeli prenosi CSV, Excel in PDF. Analitika delovne baze je bila izvedena samo z branjem.
