# elektrarna.si

SvelteKit vmesnik za pregled odjema in oddaje električne energije.

## Podatki in obdobja

Neto odjem je prevzeta minus oddana energija. Pozitivno pomeni presežek odjema, negativno presežek oddaje. Dnevni pregled pridobi razpoložljivo obdobje iz `/api/meters/{id}/availability` in začetni dan izbere iz baze. Odjemalec `getPeriodAnalytics` podpira `/api/meters/{id}/analytics?from=...&to=...&resolution=hour|day|month`; vrne omejene skupine in strežniški povzetek. Podrobnosti so v `../backend/docs/analytics-api.md`, načrt povezave žetona in EIMM z Moj Elektro pa v `../backend/docs/planned-features.md`.

Pregled obdobja podpira hitro izbiro tedna, meseca, leta ter lastne datume in združevanje po urah/dnevih/mesecih. `period-overview.svelte` upravlja zahteve, povzetke, tabelo in primerjavo; `period-chart.svelte` izriše energijo, moč ter neto odjem. Obe komponenti se naložita po potrebi. `getPeriodComparison` preveri odgovor Rust endpointa `/comparison`; poslovne razlike se ne računajo z JavaScript `Number`. Pretvorba decimalnih vrednosti v `Number` je namenjena samo geometriji grafov. Dnevni prikaz ima tudi možnost skupnih intervalnih stolpcev prevzema in oddaje, izvoz pa ohrani posamezno izbrano serijo.

## Znamka in temi

Skupni logotip je v `src/lib/components/brand/brand-logo.svelte`. Motiv žarnice z grafom izhaja iz priloženega SVG-ja, poenostavljen je za manjše velikosti, brez belega ozadja in v zeleni paleti projekta. Samostojni datoteki `static/brand/elektrarna-si-logo.svg` in `static/brand/elektrarna-si-logo-dark.svg` sta pripravljeni za uporabo na svetlem oziroma temnem ozadju. Ikona zavihka je v `src/lib/assets/favicon.svg`.

Semantične barve so določene v `src/routes/layout.css`: ozadje, besedilo, obrobe, obrazci, graf in ilustracija imajo ločene spremenljivke. Pri novih komponentah uporabimo te spremenljivke, da delujejo v obeh temah.

`theme-toggle.svelte` je skupni preklop na pregledu, prijavi in registraciji. Izbira `light` oziroma `dark` se shrani pod `elektrarna.theme` v lokalni shrambi brskalnika. Brez izrecne izbire se upošteva sistemska nastavitev; spremembe se uskladijo tudi med zavihki. Za ponovno sledenje sistemu izbrišemo ta ključ. Če shramba ni dosegljiva, preklop še vedno deluje v odprti strani. Kratek skript v `src/app.html` nastavi temo pred prvim izrisom. Prijavni podatki se v tem ključu ne shranjujejo.

Oznake časa na grafu uporabljajo Geist in enako široke številke. Obroba besedila je izključena; druga vrstica prikazuje časovni zamik, da ostanejo razlike ob premiku ure razvidne.

Everything you need to build a Svelte project, powered by [`sv`](https://github.com/sveltejs/cli).

## Creating a project

If you're seeing this, you've probably already done this step. Congrats!

```sh
# create a new project
npx sv create my-app
```

To recreate this project with the same configuration:

```sh
# recreate this project
npx sv@1.7.1 create --template minimal --types ts --install npm frontend
```

## Adding features

Add features to your project with `sv add`:

```sh
npx sv add
```

For example, to add Tailwind CSS:

```sh
npx sv add tailwindcss
```

## Developing

Once you've created a project and installed dependencies with `npm install` (or `pnpm install` or `yarn`), start a development server:

```sh
npm run dev

# or start the server and open the app in a new browser tab
npm run dev -- --open
```

## Building

To create a production version of your app:

```sh
npm run build
```

You can preview the production build with `npm run preview`.

> To deploy your app, you may need to install an [adapter](https://svelte.dev/docs/kit/adapters) for your target environment.

## Toplotni zemljevid — odsek 5.1

V »Obdobja in primerjava« odpri »Analize → Toplotni zemljevid«. Komponenta `energy-heatmap.svelte` se naloži šele ob odprtju in prebere urne agregacije obstoječega Rust API-ja. Preklop med odjemom in oddajo uporabi isti odgovor. Največ 31 lokalnih dni je prikazanih naenkrat; daljša obdobja so razdeljena na zaporedna okna brez prekrivanja. Lestvica je relativna za trenutno okno in smer, zato barv med različnimi okni ne primerjamo neposredno.

`src/lib/charts/heatmap.ts` razporedi strežniške vsote v lokalne dneve in ure, brez računanja poslovnih vsot v JavaScriptu. Čas skupine je začetek ure, izvorne časovne značke meritev pa še naprej pomenijo konec 15-minutnega intervala. Prikaz loči ničelno energijo, odsotne uporabne podatke, delno pokritost in oznake kakovosti. Ob jesenskem premiku sta ponovljeni uri ločeni z GMT odmikoma; spomladi je neobstoječa ura označena posebej. Izbira polja razkrije natančen decimalni niz, časovni interval in pokritost. Podprto je upravljanje s puščicami, Home in End ter vodoravni pomik na manjših zaslonih.

To je prvi del odseka 5. Tipičen dnevni profil in krivulja trajanja moči sledita posebej.

## Barve podatkov

Zelena paleta ostaja za znamko in vmesnik. Za podatkovne prikaze uporabljamo ločene semantične spremenljivke v `layout.css`: `--data-import` je modra, `--data-export` oranžna, `--data-average` modra in `--data-peak` vijolična. Neto odjem uporablja modro za presežek odjema in oranžno za presežek oddaje; ti barvi ne pomenita finančnega dobička ali izgube. Toplotni zemljevid uporablja `--heat-1` do `--heat-5`, od hladnih modrih do toplih rumenih, oranžnih in rdečih odtenkov. Rdeča na zemljevidu označuje visoko energijo, ne napake. Ničla, manjkajoči intervali in oznake kakovosti ostajajo ločeni tudi z vzorci in besedilom. Palete imajo prilagoditve za svetlo in temno temo. Odločitve o prihodnjih grafih naj sledijo pomenu podatkov, brez omejevanja na barve znamke.

## Tipičen dnevni profil — odsek 5.2

V »Obdobja in primerjava« odpri »Analize → Dnevni profil«. Dva grafa z enakim merilom prikazujeta odjem in oddajo po lokalnih urah: ponedeljek–petek ter sobota–nedelja. Prazniki so za zdaj razvrščeni po dnevu v tednu. To je zgodovinski vzorec povprečne moči v kW, brez napovedovanja ali dopolnjevanja manjkajočih meritev. Pod grafoma je tabela s številom različnih prispevajočih dni, intervalno pokritostjo in oznakami kakovosti. Komponenta in podatki se naložijo ob odprtju. `getTypicalProfile` preveri obliko odgovora in koledarsko število dni; izračun ostaja v Rustu. Krivulja trajanja moči sledi v odseku 5.3.

## Krivulja trajanja — odsek 5.3

V »Obdobja in primerjava« odpri »Analize → Trajanje moči«. Rust razvrsti 15-minutne moči odjema in oddaje po velikosti; vodoravna os je delež uporabnega pokritega časa posamezne smeri. To ni časovno zaporedje ali trenutna konica. Manjkajoči in neuporabni intervali niso ničle, resnične ničle pa ostanejo vključene. Pri različni pokritosti smeri imata odstotka različni osnovi, kar je v prikazu označeno.

Vnos praga omogoča decimalno piko ali vejico. Tabela »Čas strogo nad …« izključi intervale z močjo, enako pragu. Prag se izračuna na vseh uporabnih intervalih tudi takrat, ko je stopničasta krivulja zaradi preglednosti vzorčena. Največ 257 prikazanih točk na smer ohrani zgornjo in spodnjo moč ter zadnjo kumulativno točko pri 100 %. Tabela točk prikazuje dejanski čas z močjo vsaj navedene vrednosti (≥), zato je izrecno ločena od strogega praga (>). Komponenta in podatki se naložijo ob odprtju. Izračun ne določa dogovorjene moči, kazni ali prihranka.

## Sezonski pregled — odsek 6

V »Obdobja in primerjava« odpri »Analize → Letni časi«. Privzeto uporablja potrjeno obdobje glavnega pregleda. Izbira »Štiri sezone leta« omogoča celotno zimo ter pomlad, poletje in jesen izbranega leta: npr. leto 2025 zajame 1. 12. 2024–30. 11. 2025. »Uporabi izbrano obdobje« vrne prikaz na datume glavnega pregleda. Pregled vedno izpiše dejansko uporabljene datume. Menjava merilnega mesta odstrani rezultate prejšnjega mesta.

Sezone so koledarske: pomlad marec–maj, poletje junij–avgust, jesen september–november, zima december–februar. Zima ima oznako z obema letoma. Graf omogoča odjem/oddajo, neto odjem in povprečno energijo na izbrani koledarski dan. Neto odjem je energijska razlika, ne finančni rezultat. Modra pomeni odjem, oranžna oddajo; nepopolne sezone so svetlejše in imajo tudi besedilno oznako.

Tabela loči izbrani del sezone od celotnih koledarskih meja, število izbranih dni, pričakovane intervale ter dejansko pokritost obeh smeri in bilance. Dnevno povprečje je na voljo le ob popolni pokritosti izbranega dela za zadevno smer; pri manjkajočih podatkih ostane `null`. Del sezone zaradi datumskega filtra je posebej označen tudi, če so vsi intervali tega dela prisotni. Komponenta in podatki se naložijo šele ob odprtju. Izračuni ostajajo v Rustu; ni novih knjižnic ali sprememb baze.

## Osnovni pogled in elektrarna Pro — odsek 7

Privzeti pogled je osnovni. V glavi ali stranski navigaciji odpri »Profil in pogled«, izberi pogled in potrdi »Shrani pogled in odpri pregled«. Obrazec deluje z običajnim POST in preusmeritvijo 303 tudi brez JavaScripta. Po shranjevanju se pregled ponovno naloži; izbira ne ohrani začasno izbranega datuma ali merilnega mesta, temveč uporabi običajen začetni pregled z zadnjim razpoložljivim dnevom.

Osnovni pogled pokaže prevzem in oddajo z razlago razlike ter stanje meritev, energijske grafe, izvorne odčitke in izvoz ter energijske povzetke daljših obdobij. Dnevni graf privzeto pokaže odjem in oddajo skupaj; tabela in CSV še vedno sledita izbrani seriji. Pro doda kazalnike moči, surovo serijo moči, šifre registrov, diagnostiko povezave, primerjavo dveh obdobij, toplotni zemljevid, tipičen dnevni profil, krivuljo trajanja in sezonski pregled. Posamezne analize se še naprej naložijo šele ob odprtju. Izračuni in podatki so v obeh pogledih enaki; kakovost in manjkajoči intervali ostanejo označeni v obeh.

Nastavitev je za zdaj **na ravni brskalnika**, tudi za prijavljenega uporabnika. Ni sinhronizirana z računom ali drugimi napravami. Piškotek `elektrarna.view-mode` vsebuje samo `basic` ali `pro`, ima `HttpOnly`, `SameSite=Lax`, pot `/`, veljavnost 365 dni in na HTTPS `Secure`. Server ga prebere v `+layout.server.ts`, zato je pravilen pogled izrisan že v začetnem HTML. Manjkajoča/neveljavna vrednost pomeni osnovni pogled; ni odvisnosti od localStorage. Brisanje piškotka vrne privzeti pogled. Tematska izbira ostane ločena in se ne spreminja.

Shranjevanje poteka samo na `/profil` z zahtevo istega izvora, URL-encoded telesom do 2048 bajtov in natanko enim dovoljenim poljem `viewMode`. Podvojena, manjkajoča ali neznana polja se zavrnejo. Strani uporabljajo `Cache-Control: private, no-store`. Profil pokaže podatke o uporabniku, kadar je prijavljen, razvojni predogled pa omogoča izbiro pogleda tudi brez prijave.

Pro je trenutno izbira uporabniškega vmesnika, ne naročnina ali pravica za dostop do API-ja. Ta piškotek ne sme postati dokaz plačila, lastništva merilnega mesta ali dovoljenja. Obstoječe omejitve dostopnih pravic ostanejo ločena naloga. V odseku 7 ni novih Rust formul, sprememb avtentikacije, migracij ali zapisovanja v testno bazo. Za sinhronizacijo med napravami kasneje dodamo uporabniško nastavitev v Rust API in bazo.

Preverjanje odseka 7: 45 frontend testov uspešnih, `svelte-check` brez napak ali opozoril in uspešna produkcijska gradnja. Brskalniški pregled produkcijske gradnje je preveril privzeti osnovni pogled, shranjevanje Pro prek profila in osvežitev, obstojnost piškotka po ponovnem nalaganju, pravilni začetni HTML, ločena brskalniška konteksta, delovanje brez JavaScripta, vrnitev na osnovni pogled, ohranitev teme, obe temi in širini 320/390 px. Osnovni pogled ne nalaga modulov podrobnejših analiz ali njihovih API zahtev. Izvorni dnevni odgovor je bil pred in po preklopu enak. Preverjeni so neveljavne in podvojene izbire, tuji izvor, napačen Content-Type, preveliko telo ter odsotnost zapisovanja piškotka ob napaki. Dodatno je preverjeno, da osnovni pogled pri popolni energiji ne opozori na manjkajočo skrito izvorno serijo moči. Pro regresijski pregled je ponovno preveril obdobja, primerjavo dveh obdobij, oba premika ure, manjkajoče podatke in sezonski pregled.

## Informativno vrednotenje energije — odsek 8

Spodnji opis ohranja pravila prve različice in združljivega API-ja `/finance`; trenutni vmesnik je opisan v odseku 9. Prva različica podpira samo ločeno vrednotenje bruto odjema in bruto oddaje z dvema nenegativnima enotnima cenama v EUR/kWh **brez DDV**, veljavnima za celotno potrjeno obdobje. Ceni nimata privzetih vrednosti. Neznana cena oddaje ni ničla; če za oddajo ni plačila, uporabnik izrecno vnese 0. Podprtih je največ šest celoštevilskih in šest decimalnih mest. Vnos podpira decimalno vejico ali piko.

Uporabnik mora izbrati model in potrditi, da njegova pogodba ločeno vrednoti obe smeri z navedenima enotnima cenama. Letno netiranje, več tarif, spremenljive/negativne cene, vrednotenje neto presežkov, DDV, omrežnina, prispevki, trošarina in druge pogodbene postavke še niso modelirani. Za nepodprt način vmesnik ne izračuna rezultata. To ni račun, donosnost elektrarne ali prikaz celotnega finančnega položaja.

Rust računa strošek prevzete energije in vrednost oddane energije ločeno; energijski saldo v EUR je vrednost oddaje minus strošek odjema. Vsaka postavka se za celotno izbrano obdobje zaokroži na cent po pravilu HalfEven, nato se prikazana zneska odštejeta. Pozitivni denarni saldo je zelen, negativni rdeč; barvi odjema in oddaje v energijskih grafih ostajata modra/oranžna. Graf vrednotenja pokaže strošek kot odliv pod ničlo, vrednost oddaje kot priliv in rezultat; natančni zneski so v tabeli.

Za zneske je potrebna popolna uporabna pokritost odjema, oddaje in skupne bilance. Pri delnih/praznih podatkih so vsi denarni zneski `null`, tudi če so delni kWh znani. Oznake kakovosti ostanejo vključene in opozorjene. Rezultat je v vsakem primeru informativen. Sprememba vnosov ne spremeni že izračunanih zneskov; rezultat izpiše uporabljeni ceni in pokaže opozorilo o spremenjenem osnutku.

Komponenta in knjižnica grafov se naložita ob odprtju. Izračun se izvede šele ob potrditvi obrazca, prek POST s cenami v JSON telesu (ne v URL). Cene in rezultat ostanejo samo v pomnilniku odprte komponente: ne shranjujemo jih v profil, piškotke, localStorage ali bazo. Zapiranje ali sprememba obdobja jih odstrani. Pro še naprej ostaja izbira prikaza, ne pravica za dostop do API-ja. V odseku 8 ni migracij ali sprememb testnih meritev.

## Finančne primerjave in razporeditev — odsek 9

Trenutni vmesnik nadomesti prejšnje gumbe »Prikaži …« z zavihki. V »Obdobja in primerjava« so ločeni **Pregled**, **Analize**, **Finance**, **Podatki** in **Primerjava**. Osnovni pogled ponuja Pregled in Podatke. Pregled vsebuje povzetke in en glavni graf; Analize odprejo samo enega od prikazov: toplotni zemljevid, dnevni profil, trajanje moči ali letne čase. Preostali analitični prikazi se ob menjavi odklopijo. Dnevna tabela posameznih odčitkov je privzeto zaprta; povezava »Tabela meritev« odpre ustrezno dnevno tabelo ali zavihek Podatki za obdobje.

V zavihku Finance uporabnik najprej izbere model in vnese pogodbeni ceni brez DDV. Ločeno vrednotenje podpira do 48 zaporednih cenovnih obdobij ter rezultat, mesečne in sezonske grafe/tabele. Cene se lahko spremenijo na meji lokalnega dneva. Natančne postavke posameznega meseca se zaokrožijo na cent HalfEven; sezone in celotni rezultat so vsota istih mesečnih zneskov. Podrobnosti pokažejo uporabljeni cenik in razliko glede na enkratno zaokrožitev celotnega obdobja. To je informativni model, ne pravilo dejanskega dobaviteljevega računa.

Netiranje zahteva eno cenovno obdobje in posebno potrditev celotnega pogodbenega obračunskega obdobja ter pravila vrednotenja presežka. Vrednoti samo skupni neto primanjkljaj oziroma presežek. Mesečni in sezonski prikaz pri tem vsebujeta samo energijo; samostojnih finančnih rezultatov ne izmišljamo. DDV, omrežnina in druge postavke računa ter donosnost elektrarne ostajajo izključeni. Več tarif v istem dnevu, negativne in dinamične cene niso podprte.

Novi `getFinanceReport` kliče POST `/api/meters/{id}/finance-report` in preveri model, cenik, pokritost, denarne decimalne nize ter skladnost mesečnih/sezonskih centov s skupnim rezultatom. Izračuni ostajajo v Rustu z BigDecimal; pretvorba v JavaScript Number je namenjena samo geometriji grafa. Manjkajoče meritve niso ničle in preprečijo denarni rezultat prizadetega obdobja. Neveljavni dodatni odčitki prav tako preprečijo denarni rezultat. Koledarsko odrezani meseci/sezone so označeni, ne predstavljajo celotnega meseca oziroma sezone.

Finance se naložijo šele ob prvem odprtju. Izračun se izvede samo ob potrditvi obrazca, brez cen v URL. Preklop med zavihki ohrani osnutek in zadnji rezultat v pomnilniku; skrit finančni prikaz prekliče nedokončano zahtevo. Sprememba glavnega obdobja, merilnega mesta, dnevni pogled ali ponovna naložitev te vnose odstranijo. Cene in rezultati se ne shranjujejo v profil, piškotke, localStorage ali bazo. Pro ostaja izbira prikaza, ne dostopna pravica.

Preverjanje odseka 9 (4. 12. 2026): 68 Rust testov in 50 frontend testov uspešnih; dva obstoječa testa, ki zahtevata izolirano testno bazo, ostajata namenoma preskočena. Clippy ter Svelte preverjanje sta brez opozoril, produkcijska gradnja uspešna. Neodvisni decimalni pregled je preveril mesečne postavke, seštevanje po sezonah, spremembo cene sredi meseca, celotno 744-dnevno zgodovino, obe spremembi ure, prazno obdobje in netiranje celotnega obdobja. Preverjene so zavrnitve neveljavnih cenikov, manjkajočih potrditev, neznanih polj, neveljavnih koledarskih mej in tujega izvora. Na lokalni ogreti testni bazi je 25-mesečni finančni pregled trajal približno 2,5 sekunde; to ni produkcijski benchmark.

Brskalniški pregled produkcijske gradnje je preveril prazen začetni cenik brez samodejnih finančnih zahtev, cene v POST telesu, decimalno vejico, več cenovnih obdobij, mesečne in sezonske grafe/tabele, shranjen osnutek med zavihki, netiranje brez mesečnih denarnih postavk, privzeto zaprto dnevno tabelo, ločene analize in njihov odklop ob preklopu, primerjavo dveh obdobij, osnovni pogled, obe temi in širini 320/390 px brez vodoravnega prelivanja strani. Grafi in tabele imajo po potrebi svoj vodoravni pomik. Baza in izvorni odčitki niso spremenjeni.

## Preglednejša razporeditev vmesnika

Dnevni pregled v ospredje postavi dve energijski količini na skupni obarvani površini: prevzem in oddajo. Neto razlika je razložena v stavku pod njima. Stanje obeh energijskih smeri je ob povzetku, dodatne moči v Pro pa so prikazane v urejenih vrsticah. Izbira merilnega mesta in navigacija po dnevih sta pred povzetkom; koledar se odpre na zahtevo. Mobilni graf uporablja označen izbirnik vrste meritve; široki zaslon ohrani kratke gumbe za odjem, oddajo, moč in skupni prikaz. Tehnična šifra vrste meritve in razlaga izvora sta v podrobnostih. Oznaka testnih podatkov ostane vidna ob naslovu.

Pri pregledu obdobja je izbrani razpon vedno izpisan, nastavitve datumov, hitre izbire in združevanje pa odpre gumb »Spremeni obdobje«. Po uspešnem nalaganju se nastavitve zaprejo. Glavni povzetki so ločeni od sekundarnih kazalnikov in pomoči pri branju grafa. Relevantna opozorila o manjkajočih ali označenih meritvah ostanejo vidna.

Mesečni in sezonski finančni prikaz najprej pokažeta graf; tabela z natančnimi zneski in pokritostjo se odpre posebej. Pri netiranju je energijska tabela odprta, saj denarnega grafa posameznih mesecev ali sezon ni. Do štirje finančni stolpci se prilagodijo širini zaslona; daljši pregledi ohranijo vodoravni pomik z izrecnim namigom. Energijski sezonski pregled ima ločeno zložljivo tabelo. Vnosi finančnega obrazca ter vsi računski modeli ostanejo isti.

Preverjanje: 50 frontend testov uspešnih, Svelte brez napak ali opozoril in uspešna produkcijska gradnja. Brskalniški pregled preveri osnovni in Pro pogled, širine 320, 390, 768, 1024, 1280 in 1600 px, obe temi, nastavitve obdobja, odpiranje tabel, finančni izračun, shranjene osnutke med zavihki ter prikaze prijave, registracije in profila. Vodoravni pomik je omejen na daljše grafe in tabele.

## Elektrarna Lite / Elektrarna Pro in navigacija

Uporabniški imeni sta **Elektrarna Lite** (privzeto) in **Elektrarna Pro**. Obstoječi vrednosti preference `basic`/`pro` in piškotek `elektrarna.view-mode` ostaneta združljiva. Pogled lahko uporabnik izbere neposredno v glavi ali v profilu; oba obrazca uporabljata obstoječi preverjeni POST `/profil` in delujeta tudi brez JavaScripta. Preklop izvede osvežen začetni pregled po dosedanjem obnašanju nastavitve. Izbira ostane nastavitev prikaza, ne dostopna pravica.

Glavni meni v Lite vodi do Dnevnega pregleda, Pregleda obdobja in Tabele meritev. Pro doda neposredne poti do Analiz, Financ in Primerjave obdobij. Aktivna postavka sledi dejansko izbranemu razdelku. Profil in nastavitve ter Pomoč in podatki so ločeni od glavnih pregledov; razlaga podatkov in tehnično preverjanje povezave sta ohranjena v pomoči. Na širokem zaslonu stranski meni nadomesti podvojeno navigacijo po razdelkih, na telefonu ostanejo tudi bližnjice v vsebini.

Izbrani prikaz uporablja parametra `view=day|period` in `section=overview|data|analyses|finance|comparison`. Povezavo lahko uporabnik ponovno odpre; osvežitev in zgodovina brskalnika odpreta ustrezni dovoljeni razdelek. Lite ne odpre Pro prikazov z ročno vnesenim parametrom. To omeji vmesnik, ne spreminja avtorizacije API-ja. Preklop razdelkov znotraj istega obdobnega pregleda ohrani potrjeno obdobje in finančni osnutek; ponovna naložitev strani ohrani razdelek, začasne vnose pa ponastavi.

Mobilni meni ima označen gumb Meni, aktivno postavko, zapiranje z Escape/zunanjim klikom, omejeno kroženje fokusa, vrnitev fokusa na sprožilec in onemogočeno ozadje med odprtjem. Vsebine in funkcije obstoječih pregledov ostanejo dostopne. Razlage in naslovi uporabljajo krajše izraze; številčne meritve, finančne formule in backend se ne spreminjajo.

Preverjanje: 50 frontend testov uspešnih, Svelte brez napak ali opozoril in uspešna produkcijska gradnja. Brskalniški pregled preveri privzeti Lite, oba preklopa in piškotek, profil, POST brez JavaScripta, aktivni meni, neposredne povezave/osvežitev/zgodovino, ohranitev obdobja in finančnega osnutka med razdelki, dostop do analiz/primerjave/tabele, temi, širine 320–1600 px, mobilni fokus/Escape in nedostopnost Pro prikaza v Lite. Rust in izvorni podatki ostanejo nespremenjeni.

Zavihka »Posamezni dan« in »Obdobja in primerjava« sta odstranjena iz skupnega sklopa filtrov, ker ju nadomestita poti Dnevni pregled in Pregled obdobja v glavnem meniju. V dnevnem pregledu ostaneta izbira merilnega mesta in datuma, v obdobju pa merilno mesto ter obstoječi gumb Spremeni obdobje. Funkcije obeh pregledov ostanejo enake.

## Odsek 9.1-A — pokritost in kakovost podatkov

V dnevnem povzetku ali povzetku obdobja odpri **Preveri meritve** ali razširi **Pokritost in kakovost podatkov** pod tabelo. V razdelku Tabela meritev pregleda obdobja je ohranjena tudi bližnjica **Pregled kakovosti**. Pregled uporablja dejansko potrjeni razpon glavnega pregleda in se naloži šele ob odprtju; zapiranje odstrani komponento in prekliče nedokončano zahtevo. Sprememba datuma/mesta/obdobja ne ohrani zastarelega rezultata.

Lite ponuja odjem in oddajo, Pro dodatno izvorno povprečno moč. Prikaz loči uporabne intervale, manjkajoče odčitke in prave ničle ter pokaže prejetost, podvojitve, neveljavne zapise in uporabne označene meritve. Izbirnik vrste težave odpre tabelo združenih obdobij z UTC odmiki in dejanskim trajanjem. Naenkrat je izpisanih največ 100 obdobij posamezne vrste, z natančnim skupnim številom in opozorilom, če je treba izbor skrajšati. Daljša tabela se prikaže na zahtevo; na telefonu ima svoj vodoravni pomik.

Zadnja meritev v celotni zgodovini je ločena od zadnjega prejetega in uporabnega intervala v izbranem obdobju. Časi so konci intervalov. Pomen oznak kakovosti ostaja nepotrjen in ne pomeni samodejne napake meritve. Vrzel ne dokazuje okvare naprave, napake uvoza ali manjkajoče proizvodnje PV. Prvi dan testne zgodovine brez izvorne P+ ohrani uporabne energijske izračune. Iz nepopolnih podatkov ne izdelujemo celotne denarne ocene.

Novi `getMeasurementQuality` validira metapodatke, izbrano obdobje, tri vloge serij, obstoječe analize, števila, čase zadnjih intervalov, pravilno mrežo, razpone, združevanje, omejitve seznamov in ujemanje s pokritostjo. Računska pravila in razpone določi Rust; prikaz preračuna le že znano število 15-minutnih intervalov v ure. Brez novih odvisnosti, migracij, zunanjih virov ali sprememb izvornih meritev.

Preverjanje 9.1-A: 53 frontend testov uspešnih, Svelte brez napak ali opozoril in uspešna produkcijska gradnja. Rust ima 72 uspešnih testov ter Clippy brez opozoril; dva obstoječa izolirana testa baze sta preskočena. Neodvisni pregled dejanske testne zgodovine potrdi ujemanje z izvornimi odčitki in analitičnimi povzetki, oba premika ure, prvi dan brez izvorne P+ in prazna obdobja. Brskalniški pregled preveri nalaganje na zahtevo, spremembe datumov, ponovni poskus po napaki, prave ničle in Lite/Pro, obe temi ter širini 320/390 px. Lokalni ogreti preizkus 744 dni je vrnil približno 10 kB JSON v približno dveh sekundah; to ni produkcijski benchmark ali meritev RAM-a.

## Odsek 9.1-B — nočni odjem in osnovna obremenitev

V dnevnem pregledu ali pregledu obdobja odpri **Nočni odjem in osnovna obremenitev** pod pregledom kakovosti. Razdelek je na voljo v Elektrarna Lite in Pro ter se naloži šele ob odprtju. Privzeti uri sta 22:00–06:00 naslednjega dne; spremembo potrdi z **Uporabi uri**. Ura začetka in konca morata biti različni. Sprememba izbire brez potrditve ne zamenja prikazanega izračuna. Zapiranje prekliče nedokončano zahtevo.

Prikazane so vsoti nočnega odjema/oddaje, dejansko pokrito trajanje in povprečna moč odjema. Graf preklaplja med kWh in povprečnimi kW; datumi označujejo začetek celotnega nočnega okna. Noči na meji izbranega koledarskega obdobja so odrezane in v grafu blede, enako nepopolna pokritost posamezne smeri. Tabela razkrije dejanske meje z odmiki GMT, trajanje, obe pokritosti in podlago za oceno. Daljša obdobja imajo največ 31 oken na stran; tabela najprej pokaže 12 vrstic trenutne strani in ima lasten vodoravni pomik.

Ocena nizke ravni nočnega odjema uporablja mediano nočnih P10 intervalnih moči odjema (najbližji rang). Potrebuje vsaj tri cele, popolnoma pokrite noči, vsako z vsaj 12 intervali odjema in brez neveljavnih zapisov. To je nastavljena metoda analize. Pri prekratkem ali nepopolnem izboru uporabnik vidi razlog, ne izmišljenega rezultata. En sam dan s privzetima urama vsebuje dva odrezana dela in zato ne zadošča za oceno. Prave ničle in uporabne neklasificirane oznake kakovosti ostanejo vključene. Ocena ne identificira naprav ali celotne porabe objekta s sončno elektrarno/baterijo.

Novi `getNightReport` preveri izbrane datume/uri, lokalne koledarske meje, neprekrivajoča se okna, pokritost, prisotnost vrednosti, seštevke števcev in pogoje za oceno. Rust opravi decimalne vsote, dejansko uteževanje, P10 in mediano; `Number` v grafu služi samo geometriji. Premika ure ohranita dejansko trajanje; neobstoječe pomladansko okno 02:00–03:00 ima prazne količine, jesensko pa obe ponovitvi. Ni novih odvisnosti, cen, migracij ali sprememb izvornih meritev.

Preverjanje 9.1-B: 57 frontend testov uspešnih, Svelte brez napak/opozoril, uspešna produkcijska gradnja; 79 Rust testov uspešnih, dva obstoječa izolirana testa baze preskočena, Clippy brez opozoril. Preverjeni so dejanski odčitki obeh mest, premika ure, različna trajanja, ničle, nepopolna osnova in prazna obdobja, najdaljši razpon, Lite/Pro, spremembe nastavitev in datumov, preklop enote, nalaganje na zahtevo, ponovni poskus po napaki, strani/tabele, obe temi in širini 320/390 px. Koraka 9.1-A in B sta izvedena; naslednji je C — zgodovinski vzorci in odstopanja.

## Prenova uporabniškega pregleda pred 9.1-C — 6. 12. 2026

Začetni zaslon »Vaš pregled elektrike« jasno pove izbrano merilno mesto, datum in stanje energijskih meritev. Skupni `energy-summary.svelte` v dnevnem pregledu in pregledu obdobja pokaže »Iz omrežja ste prevzeli« in »V omrežje ste oddali«; razlika je razložena v stavku iz strežniške bilance. Pri nepopolnih skupnih intervalih ne prikazuje razlike kot rezultata celotnega dne/obdobja. Stanje se opira na obe energijski smeri, loči manjkajoče, podvojene in neveljavne zapise ter neklasificirane oznake. Odsoten odgovor pomeni nepotrjeno stanje, ne dokaza prazne baze. Pričakovano število intervalov prihaja iz API-ja (tudi 92/100 ob premiku ure).

Dnevni pregled ima gumbe **Prejšnji dan**, **Naslednji dan** in **Zadnji dan s podatki**, meje iz razpoložljivosti ter koledar za poljubni datum. Civilne datume premikamo po koledarju, ne za 24 ur UTC. Vidna sta zadnji razpoložljivi datum in opozorilo o zgodovinskih meritvah brez spremljanja v živo. Časov uvoza ali zadnjega uspešnega preverjanja ne izmišljamo. Imeni ostajata **Elektrarna Lite · Osnovni pregled** in **Elektrarna Pro · Podrobne analize**. Manj izpostavljen izbirnik v glavi ter profil ohranita obstoječi POST in piškotek `basic`/`pro`; to je nastavitev globine prikaza.

Dnevna energija je prikazana s stolpci za celotne 15-minutne intervale, izvorna povprečna moč s stopničasto črto brez povezovanja prek vrzeli. GMT ni več na vsaki običajni oznaki; ponovljene lokalne ure in spremembe odmika ostanejo razločene. Navpična vodilna črta označi izbor. Natančne vrednosti obeh smeri ostanejo pod grafom po dotiku; izbiro podpira označen drsnik, puščice, Home/End in izvorna tabela. Prave ničle imajo vrednost, vrzeli in neveljavne vrednosti je nimajo. `dailyIntervals` za prikaz ponovno razporedi zapise na pričakovano mrežo ter izloči podvojene/neveljavne pozitivne tokove; izvorna tabela/CSV ohranita prejete vrednosti. Decimalne vrednosti se v izpisu ne pretvarjajo v plavajočo vejico. Preverljiv stavek o največjem prevzemu uporablja strežniško izračunani interval; pri delni pokritosti se omeji na razpoložljive meritve.

Grafi so na ozadju vsebine, z manj zunanjimi okvirji. Razdelke ločujejo naslovi in razmiki, moči so v vrsticah, tabele in posamezna opozorila ohranijo smiselne ločnice. Pojasnila so praviloma 16 px, osi dnevnega grafa 14 px in glavne kontrole najmanj 44–48 px. Obe temi uporabljata skupno površino `--summary-background`. Barvi prevzema/oddaje ostajata dosledno modra/oranžna; finančna in toplotna semantika ostaneta ločeni. Obstoječe analize, finance, diagnostika, kakovost, nočni pregled in prenosi ostanejo dostopni. **Prenesi meritve** v izvorni tabeli prenese izbrano serijo v CSV.

Preverjanje: 62 frontend testov uspešnih, `svelte-check` brez napak ali opozoril in uspešna produkcijska gradnja. Brskalniški pregled potrdi navigacijo in meje datumov, DST 92/100, izbor s tipkovnico/miško/dotikom in njegovo obstojnost, natančne vrednosti obeh smeri, CSV, nalaganje kakovosti/nočnega pregleda na zahtevo, Lite/Pro in POST brez JavaScripta, stopničasto moč, vse obstoječe analize in informativni finančni izračun, obe temi in širine 320–1440 px. Ločeni namerni primeri preverijo prave ničle, štiri manjkajoče meritve oddaje, neveljavno negativno vrednost, označene meritve, prazno obdobje in napako povezave; v bazo niso zapisani. Reprezentativna ključna besedila imajo v preizkusu kontrast vsaj 4,92 : 1 v svetli in 6,62 : 1 v temni temi. Postavitev in dostop do kontrol/tabele sta preverjena pri emulaciji 200-odstotne povečave (1280 fizičnih / 640 CSS pik, DPR 2). To je ciljno preverjanje, ne celovita izjava o skladnosti WCAG. Ta prenova ne spreminja Rust formul, API-jev, migracij ali meritev. Naslednji ostaja 9.1-C.
