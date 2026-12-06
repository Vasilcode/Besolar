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

## Razvoj in produkcijski zagon

Vse frontend ukaze izvajamo v `frontend/` oziroma z `npm --prefix frontend`. Lokalni Vite strežnik zaženemo z `npm run dev`. Razvojni Docker zagon celotnega projekta ostaja `./dev`; frontend je na `http://localhost:5180`, Rust API na `http://localhost:3001`.

`npm run build` privzeto ustvari samostojni Node strežnik v `frontend/build`. Produkcijski Docker izrecno uporabi `BUILD_TARGET=node` in ta strežnik zažene z `node build`. Vite je razvojni strežnik in orodje za gradnjo.

Za Vercel uporabimo `BUILD_TARGET=vercel npm run build`. V okolju Vercel se ta izbira vključi tudi samodejno prek `VERCEL=1`. Adapter uporablja Node 24, enako kot Docker, in ustvari `.vercel/output`. Neznana vrednost `BUILD_TARGET` prekine gradnjo z jasnim sporočilom. Izhod Vercel je izključen iz konteksta Docker gradnje.

Za dejanski zagon morajo biti nastavljeni `BACKEND_URL`, `API_HMAC_KEY` in pravilen javni `ORIGIN` oziroma Vercel izvor. Rust backend potrebuje enak HMAC ključ in ustrezna `AUTH_BASE_URL` ter `AUTH_TRUSTED_ORIGINS`. Skrivnosti ostanejo na strežniku. Vercel potrebuje dosegljiv Rust backend; lokalni naslov iz Docker omrežja zunaj njega ne deluje.

Konfiguracija sledi dokumentaciji za [Node adapter](https://svelte.dev/docs/kit/adapter-node) in [Vercel adapter](https://svelte.dev/docs/kit/adapter-vercel). Gradnja sama ne objavi aplikacije.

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

Preverjanje ob zaključku 9.1-B: 57 frontend testov uspešnih, Svelte brez napak/opozoril, uspešna produkcijska gradnja; 79 Rust testov uspešnih, dva obstoječa izolirana testa baze preskočena, Clippy brez opozoril. Preverjeni so dejanski odčitki obeh mest, premika ure, različna trajanja, ničle, nepopolna osnova in prazna obdobja, najdaljši razpon, Lite/Pro, spremembe nastavitev in datumov, preklop enote, nalaganje na zahtevo, ponovni poskus po napaki, strani/tabele, obe temi in širini 320/390 px.

## Prenova uporabniškega pregleda pred 9.1-C — 6. 12. 2026

Začetni zaslon »Vaš pregled elektrike« jasno pove izbrano merilno mesto, datum in stanje energijskih meritev. Skupni `energy-summary.svelte` v dnevnem pregledu in pregledu obdobja pokaže »Iz omrežja ste prevzeli« in »V omrežje ste oddali«; razlika je razložena v stavku iz strežniške bilance. Pri nepopolnih skupnih intervalih ne prikazuje razlike kot rezultata celotnega dne/obdobja. Stanje se opira na obe energijski smeri, loči manjkajoče, podvojene in neveljavne zapise ter neklasificirane oznake. Odsoten odgovor pomeni nepotrjeno stanje, ne dokaza prazne baze. Pričakovano število intervalov prihaja iz API-ja (tudi 92/100 ob premiku ure).

Dnevni pregled ima gumbe **Prejšnji dan**, **Naslednji dan** in **Zadnji dan s podatki**, meje iz razpoložljivosti ter koledar za poljubni datum. Civilne datume premikamo po koledarju, ne za 24 ur UTC. Vidna sta zadnji razpoložljivi datum in opozorilo o zgodovinskih meritvah brez spremljanja v živo. Časov uvoza ali zadnjega uspešnega preverjanja ne izmišljamo. Imeni ostajata **Elektrarna Lite · Osnovni pregled** in **Elektrarna Pro · Podrobne analize**. Manj izpostavljen izbirnik v glavi ter profil ohranita obstoječi POST in piškotek `basic`/`pro`; to je nastavitev globine prikaza.

Dnevna energija je prikazana s stolpci za celotne 15-minutne intervale, izvorna povprečna moč s stopničasto črto brez povezovanja prek vrzeli. GMT ni več na vsaki običajni oznaki; ponovljene lokalne ure in spremembe odmika ostanejo razločene. Navpična vodilna črta označi izbor. Natančne vrednosti obeh smeri ostanejo pod grafom po dotiku; izbiro podpira označen drsnik, puščice, Home/End in izvorna tabela. Prave ničle imajo vrednost, vrzeli in neveljavne vrednosti je nimajo. `dailyIntervals` za prikaz ponovno razporedi zapise na pričakovano mrežo ter izloči podvojene/neveljavne pozitivne tokove; izvorna tabela/CSV ohranita prejete vrednosti. Decimalne vrednosti se v izpisu ne pretvarjajo v plavajočo vejico. Preverljiv stavek o največjem prevzemu uporablja strežniško izračunani interval; pri delni pokritosti se omeji na razpoložljive meritve.

Grafi so na ozadju vsebine, z manj zunanjimi okvirji. Razdelke ločujejo naslovi in razmiki, moči so v vrsticah, tabele in posamezna opozorila ohranijo smiselne ločnice. Pojasnila so praviloma 16 px, osi dnevnega grafa 14 px in glavne kontrole najmanj 44–48 px. Obe temi uporabljata skupno površino `--summary-background`. Barvi prevzema/oddaje ostajata dosledno modra/oranžna; finančna in toplotna semantika ostaneta ločeni. Obstoječe analize, finance, diagnostika, kakovost, nočni pregled in prenosi ostanejo dostopni. **Prenesi meritve** v izvorni tabeli prenese izbrano serijo v CSV.

Preverjanje: 62 frontend testov uspešnih, `svelte-check` brez napak ali opozoril in uspešna produkcijska gradnja. Brskalniški pregled potrdi navigacijo in meje datumov, DST 92/100, izbor s tipkovnico/miško/dotikom in njegovo obstojnost, natančne vrednosti obeh smeri, CSV, nalaganje kakovosti/nočnega pregleda na zahtevo, Lite/Pro in POST brez JavaScripta, stopničasto moč, vse obstoječe analize in informativni finančni izračun, obe temi in širine 320–1440 px. Ločeni namerni primeri preverijo prave ničle, štiri manjkajoče meritve oddaje, neveljavno negativno vrednost, označene meritve, prazno obdobje in napako povezave; v bazo niso zapisani. Reprezentativna ključna besedila imajo v preizkusu kontrast vsaj 4,92 : 1 v svetli in 6,62 : 1 v temni temi. Postavitev in dostop do kontrol/tabele sta preverjena pri emulaciji 200-odstotne povečave (1280 fizičnih / 640 CSS pik, DPR 2). To je ciljno preverjanje, ne celovita izjava o skladnosti WCAG. Ta prenova ne spreminja Rust formul, API-jev, migracij ali meritev; izvedena je bila pred ločenim korakom 9.1-C.

## Odsek 9.1-C — zgodovinski vzorci in odstopanja

V dnevnem ali obdobnem pregledu odpri **Primerjava z vašo preteklostjo**. Dostopna je v Elektrarna Lite in Pro ter se naloži ob odprtju. Pro ima tudi zavihek **Analize → Primerjava s preteklostjo**. Izbira prikaza ostaja uporabniška nastavitev, ne avtorizacija API-ja.

Pregled pokaže primerljive ure, število odstopanj, dnevno energijo glede na zgodovinsko osnovo in izbrani dan po lokalnih urah. Za en sam dan je prikazan samo smiseln urni graf. Daljša obdobja so razdeljena na največ 31-dnevne dele z gumboma **Prejšnji dnevi/Naslednji dnevi**; vidna sta prikazani razpon in obdobje reference. Menjava smeri in dneva znotraj naloženega dela ne sproži nove zahteve. Natančne vrednosti, pokritost in dejanski datumi zgodovinskih vzorcev so v razširljivi urni tabeli. Dodatne podrobnosti vsebujejo ponavljajoča se odstopanja, primerjavo ponedeljek–petek/sobota–nedelja ter metodologijo.

Rust API `/api/meters/{id}/patterns` uporabi iste lokalne ure istih dni tedna v 56 dneh pred začetkom prikazanega izbora. Za posamezno uro/smer potrebuje najmanj štiri popolne dni (največ osem). Primerja mediano in kvartilni razpon z 1,5 × IQR; odstopanje mora biti strogo zunaj razpona ter vsaj 0,25 kW in vsaj 25 % mediane. Nastavitve niso napoved ali interval zaupanja. Dnevna osnova je vsota urnih median z dejanskim trajanjem dneva. Izbor ni del svoje osnove. Pri listanju se osnova ustrezno spremeni in je znova izpisana.

Ničle ostanejo ničle, manjkajoči podatki ne postanejo ničle. Nepopolne ure in nezadostna zgodovina nimajo izračunane razlike. Pri ničelni osnovi ne računamo odstotka. Uporabne neklasificirane oznake ostanejo vključene in razkrite; pomen oznake ni samodejno napaka. Jesenski ponovitvi ure združimo v en lokalni vzorec z dvema dejanskima urama, spomladanska neobstoječa ura nima primerjave. Ponavljajoč niz zahteva vsaj tri zaporedne popolne primerljive dni, vsak z najmanj tremi odstopajočimi urami v isti smeri in brez nasprotnega odstopanja. Vreme, naprave, navade in finančni prihranki niso izmerjeni ali sklepani iz teh odstopanj.

Na **Toplotnem zemljevidu** vklopi **Označi odstopanja od lastne zgodovine**. Šele vklop naloži zgodovino; toplotne barve ostanejo nespremenjene, ↑/↓ in opis celice označita odstopanje. Podrobnost izbrane celice vsebuje mediano, razliko in število vzorcev. Jesenski ponovljeni celici izrecno uporabljata skupno primerjavo lokalne ure. Izklop prekliče nedokončano zahtevo in odstrani oznake.

V **Letnih časih → Primerjava istega letnega časa med leti** izberi sezono in dve leti ter potrdi **Primerjaj isti letni čas**. Do potrditve ni zahtev za novo primerjavo. Prikaz ponovno uporabi obstoječe Rust `/seasons` in `/comparison` izračune, brez novih formul v JavaScriptu. Zima leta Y zajema december Y−1 do konca februarja Y, tudi prestopno leto. Različno dolgi sezoni pokažeta tudi kWh/dan. Nepopolne smeri imajo vidno omejitev in nimajo celotne razlike. Osnutek sprememb ne zamenja potrjenega rezultata brez nove potrditve.

`getPatternReport` preveri omejitev obdobja, metodo, referenčno časovno okno, profile, datume vzorcev, 24 lokalnih ur, pokritost 92/96/100, stanja in ničelne osnove, povzetke ter skupine. Izračun statistike ostane v Rustu; decimalne nize pretvarjamo v `Number` samo za geometrijo grafov. Komponente se naložijo po potrebi in prekličejo zastarele zahteve. Ni novih paketov, migracij ali zapisovanja meritev/cen.

Preverjanje 6. 12. 2026: **66 frontend testov in 86 Rust testov uspešnih**, dva obstoječa izolirana testa baze preskočena, Clippy in Svelte brez opozoril, produkcijska gradnja uspešna. Neodvisna decimalna primerjava z obstoječimi urnimi povzetki preveri oba merilnika, kvartile/pragove/dnevne osnove, oba premika ure, začetek zgodovine, prazno prihodnost in zavrnitve neveljavnih zahtev. Brskalniški pregled produkcijske gradnje potrdi Lite/Pro, nalaganje na zahtevo, smeri/dneve, reference in tabele, ponovni poskus po napaki, 31-dnevno listanje, heatmap oznake, sezonsko primerjavo, nepopolno sezono, prestopno zimo, obe temi ter širini 320/390 px. Lokalni 31-dnevni odgovor je imel približno 720 kB in čas 0,3 s; to ni produkcijski benchmark ali meritev RAM-a. To je preverjanje ob zaključku C; trenutna izvedba D je opisana spodaj.

## Odsek 9.1-D — konice in trajanje obremenitve

V dnevnem ali obdobnem pregledu odpri **Konice in trajanje obremenitve**. Razdelek je na voljo v Elektrarna Lite in Pro ter se naloži šele ob odprtju. V Pro je isti pregled tudi pod **Analize → Trajanje moči**. Osnova je 15-minutna energija A+/A−; izvorna P+ ni potrebna. Moč je povprečje intervala, ne trenutna konica.

Prikaz pokaže največjo moč in čas intervala, skupni čas strogo nad potrjenim pragom in najdaljše opaženo zaporedje nad pragom. Začetnih 5 kW je vidno označen primer nastavitve analize. Spremembo potrdi z **Preveri čas nad pragom**; do potrditve ostaja prejšnji rezultat. Podprti sta decimalna vejica in pika. Tudi zelo majhen potrjeni prag se izpiše v celoti. To ni dogovorjena moč ali obračun omrežnine. Menjava smeri uporabi isti že naloženi odgovor.

Seznam največjih obremenitev začetno pokaže pet intervalov in po želji do 20. Enake moči so urejene po času, najzgodnejši najprej. Skupno število vseh pojavitev maksimuma ostane natančno. Razdelek **Zaporedna obdobja nad pragom** pokaže do deset zaporedij, po želji do 50. API vrne prvih 50 po času, natančno skupno število in ločeno pravo najdaljše zaporedje celotnega izbora, tudi če ni med prvimi 50. Omejen seznam ima pojasnilo in navodilo za krajši izbor. Pri enakem trajanju odloča višja največja moč, nato zgodnejši čas.

Zaporedja sestavljajo neposredno sosednji uporabni intervali z močjo strogo nad pragom. Enakost, nižja moč, vrzel, podvojitev ali neveljavna intervalna vrednost jih prekine. Uporabna neklasificirana oznaka jih sama ne prekine. Robovi izbora in vrzeli omejujejo opaženo trajanje. Energija v vseh intervalih nad pragom pomeni njihovo celotno energijo, ne energijo nad nastavljeno mejo. Pri praznih podatkih ne izmišljamo maksimuma ali ničelnega trajanja; prava ničla ostane uporabna meritev. Oba premika ure ohranita dejansko trajanje in različni ponovitvi; tabele vključujejo UTC odmike.

Pro ohrani krivuljo trajanja obeh smeri, pragovno tabelo in točke krivulje. Siva črtkana črta označuje potrjeni prag, kadar je v območju osi. Časovna os krivulje pomeni delež pokritega časa posamezne smeri, ne koledarskega zaporedja. Vzorčenje na največ 257 točk ne spremeni natančnih pragovnih seštevkov, maksimumov ali zaporedij. Graf in LayerChart sta ločena v `duration-chart.svelte` in se v Lite ne nalagata. Povzetek, seznami in izračun so skupni obema pogledoma.

`getDurationCurve` dodatno preverja končne časovne značke, lokalne meje izbora, omejitvi 20/50, razvrščanje vrhov z decimalno primerjavo nizov, časovno mrežo, enoličnost, pokritost/ločitev zaporedij, veljavnost najdaljšega zaporedja ter razlike med praznimi in ničelnimi rezultati. Poslovni izračun ostaja v Rustu; ni novih paketov, tabel, migracij ali zapisovanja v testno bazo. Podrobna pogodba je v `../backend/docs/analytics-api.md`.

Preverjanje 6. 12. 2026: **71 frontend testov in 92 Rust testov uspešnih**, dva obstoječa izolirana testa baze preskočena, Clippy in Svelte brez opozoril, produkcijska gradnja uspešna. Neodvisni decimalni pregled izvornih SQL odčitkov potrdi obe mesti, oba premika ure, najzgodnejši dan, prazno prihodnost, visoko natančen prag in celotno 744-dnevno zgodovino. Brskalniški pregled preveri privzeti Lite brez nove zahteve, nalaganje ob odprtju, osnutek/potrditev praga in decimalno vejico, smeri brez ponovnega nalaganja, top 5/20, zaporedja 10/50 in opozorilo o omejitvi, DST odmike, napako/ponovni poskus, Pro krivuljo/točke, prazne podatke, obe temi in širini 320/390 px. Največji 1096-dnevni lokalni pregled je vrnil približno 73 kB v dveh sekundah; to ni produkcijski benchmark ali meritev RAM-a. To je preverjanje ob zaključku D; izvedba E je opisana spodaj.

## Odsek 9.1-E — ugotovitve in naslednji koraki

V dnevnem ali obdobnem pregledu odpri **Ugotovitve in naslednji koraki**. Razdelek je na voljo v Elektrarna Lite in Pro, v Pro tudi pod **Analize → Ugotovitve**. Ob odprtju se naloži en kratek `/insights` odgovor. Začetno so vidne tri ugotovitve; ostale odpre **Prikaži vseh … ugotovitev**. Daljša obdobja se pregledujejo po izrecno označenih največ 31-dnevnih delih z gumboma **Prejšnji dnevi/Naslednji dnevi**.

Ugotovitve sestavi Rust iz obstoječih jeder A–D v enem pretočnem branju podatkov. Vrstni red je podatkovna omejitev, vzorec za pregled, dodatno pojasnilo. To ni razvrščanje po nevarnosti ali prihranku. Prazna smer dobi samo pojasnilo brez izmišljenih maksimumov ali ničelnih trajanj; prave ničle ostanejo opaženi podatki. Pomanjkanje zgodovine in pomanjkanje primernih celih noči sta samostojni pojasnili, ne nadomestni napovedi. Nobena ugotovitev ne prepozna naprave, vzroka, okvare, prihranka ali optimalne porabe.

Vsaka ugotovitev pokaže smer, glavne količine, smiseln naslednji korak ter **Podlaga in omejitve** z obdobjem, pokritostjo izbora, oznakami in vsemi dokazi. Pokritost celotnega izbora je ločena od števila primerljivih lokalnih ur oziroma primernih celih noči. Pri izbranem nizu dni, največjem intervalu ali najdaljšem zaporedju je izpisan tudi konkretni čas. Lokalni časi vključujejo UTC odmike, ponavljajoči se niz pa vključene koledarske dni. Podrobnejša metodologija ostane dostopna v izvorni analizi.

Pod **Nastavitve teh ugotovitev** se prilagodijo analitični prag in uri nočnega okna. Privzeta primera 5 kW in 22:00–06:00 sta jasno označena. Spremembo potrdi **Posodobi ugotovitve**; osnutek do potrditve ne spremeni dokaza. Začetek in konec morata biti različna. Podprti sta decimalna vejica in pika; potrjeni prag se izpiše v celoti. To so nastavitve analize, ne dogovorjena obračunska moč ali dejstva o navadah uporabnika.

Gumb **Odpri: …** odpre isto podrobno analizo A/B/C/D v domačem pogovornem oknu brskalnika. Ohranijo se konkretni prikazani del obdobja, smer in potrjene nastavitve. Glavni pregled ostane odprt. **Zapri podrobnosti** ali Escape zapre okno in vrne fokus; zaprta komponenta se odstrani in prekliče nedokončano zahtevo. Podrobnosti ponovno preberejo podatke in so lahko ob sočasnem uvozu drugačne od predhodne ugotovitve. Dodatno raziskovanje nastavitev v podrobnosti ne prepiše ugotovitve brez nove potrditve njenega obrazca. Izbirniki v analizah A/B/C uporabljajo enolične ID-je tudi ob hkrati odprtem glavnem pregledu in podrobnosti. Lite ne naloži Pro krivulje trajanja.

`getInsights` preveri metodo, časovne meje/reference, potrjene nastavitve, analitično pokritost, obvezne vrste/dokaze/vire, prioritete, enoličnost, ničelne/prazne primere, trajanje in meje dokaznih oken. Število lokalnih ur preveri po koledarju z združitvijo jesenske ponovitve in brez izmišljene spomladanske ure. Izmišljene naprave ali denarni dokazi niso podprte vrste. Izračuni ostajajo v Rustu; frontend oblikuje fiksna pojasnila in vrednosti. Ni nove knjižnice AI, paketa, migracije, trajnega shranjevanja nastavitev ali pošiljanja obvestil.

Preverjanje 6. 12. 2026: **76 frontend testov in 98 Rust testov uspešnih**, dva obstoječa izolirana testa baze preskočena, Clippy in Svelte brez opozoril, produkcijska gradnja uspešna. Neodvisni pregled primerja dokaze E s samostojnimi API-ji A–D na obeh mestih, obeh premikih ure, začetku zgodovine, praznem obdobju, različnih nočnih oknih in visoko natančnem pragu. Lokalni največji 31-dnevni pregled je vrnil približno 4,5 kB v 0,3 s; to ni produkcijski benchmark ali meritev RAM-a. Brskalniški pregled preveri Lite/Pro, nalaganje na zahtevo, tri/vse ugotovitve, dokaze, nastavitve in decimalno vejico, odpiranje pravilne smeri/obdobja/nastavitev v izvornih analizah, Escape in vračanje fokusa, listanje, prazne podatke, napako/ponovni poskus, enolične ID-je, obe temi in širini 320/390 px. Preverjena sta tudi obstoječa prikaza zgodovinskih vzorcev ter obremenitev. To je preverjanje ob zaključku E; izvedba F je opisana spodaj.


## Odsek 9.1-F — poročila in izvoz

V dnevnem ali obdobjnem pregledu odprite **Poročila in izvoz**. Trenutni vmesnik ob odprtju pripravi poročilo Lite oziroma Pro prek `/report-prepare`; vsebina in nastavitve so podrobneje opisane v razdelku »Poročila Elektrarna Lite in Pro« spodaj. Osnutek do potrditve ne spremeni pripravljenega posnetka ali njegovih prenosov.

**Prenesi PDF**, **Prenesi Excel** in **Prenesi podatke CSV** uporabijo isti podpisani posnetek. Ob poteku izberite **Pripravi poročilo znova**. PDF in Excel vsebujeta pripadajoče grafe, ugotovitve in tabele. CSV vsebuje njihovo označeno podatkovno podlago. Nepopolnost in odsotne vrednosti ostajajo razkrite.

Pod **Primerjava z drugim merilnim mestom** pripravite ločeno poročilo drugega mesta za isto potrjeno obdobje in nastavitve. Mesti se ne seštevata, fizična povezanost ni znana. Cenik prvega mesta se na drugo mesto ne prenese samodejno. Sprememba izbire odstrani prejšnjo primerjavo in prekliče nedokončano zahtevo.

**Prenos posameznih meritev v CSV** je ločeno novo branje izvornih zapisov za največ 31 dni, z ID-ji, natančnimi vrednostmi, UTC/lokalnimi časi, enotami in oznakami uporabnosti. Manjkajočih odčitkov ne dopolnjuje. Pri uvozu v Excel dolge ID-je/natančne decimalke izberite kot besedilo. Omejitev 25.000 izvornih zapisov zahteva krajši izbor, nikoli tihega rezanja.

Osnovni `getEnergyReport` oziroma `GET /report` ostaja za združljivost podprt z prvotnim mesečnim/letnim povzetkom. Oba načina uporabljata preverjanje podpisanega posnetka, binarnega odgovora, koledarskih mej in natančnih decimalnih nizov. Izvoze izdelata Rust in Ironpress, brez nove FE knjižnice. `IRONPRESS_BIN` lahko nastavi pot do CLI. Podpis celovitosti ne nadomešča prihodnjih pravic do merilnih mest.

Preverjanje 6. 12. 2026: **83 frontend testov in 108 Rust testov uspešnih**, dva obstoječa izolirana testa baze preskočena; Clippy in Svelte brez opozoril, produkcijska gradnja uspešna. Preverjeni so vsi trije prenosi, enakost z obstoječimi analizami in izvornimi odčitki, UTC/DST, natančnost/vrste celic XLSX, šumniki in prelomi PDF, nalaganje na zahtevo, Lite/Pro, primerjava, potrditev izbora, prazna obdobja, meje, napake/potek/preklic, obe temi in mobilni širini 320/390 px. To je preverjanje ob zaključku F; skupna validacija G je opisana spodaj.


## Odsek 9.1-G — skupna validacija

Potrjeni obseg **9.1-A–G je zaključen**. Kontrolna matrika in navodila so v [analytics-validation.md](../backend/docs/analytics-validation.md). Celoten pregled API-jev ob delujočem lokalnem Docker okolju ponovi:

```sh
npm --prefix frontend run test:live
```

Privzeti naslov je `http://localhost:5180`; `ANALYTICS_BASE_URL` ga lahko izrecno spremeni. Pregled uporablja samo testno zgodovino in izrecni testni ceni 0,15/0,05 EUR/kWh; ničesar ne vpiše v bazo. Ne potrebuje žetona Moj Elektro. Izvorni CSV neodvisno prešteje/sešteje z BigInt in preveri skupne rezultate A–F, sledljivost E do B/C/D, finančni kontrolni izračun ter enakost zgodovinskih vsot po dnevih/mesecih/letih. Prazna baza ni uspešen pregled.

Dnevni prikaz ne zavrne celotnega odgovora zaradi različnih zapisov ob istem času ali zapisa zunaj mreže. Ohrani jih v izvorni tabeli, v stolpcu **Uporabnost in oznake kakovosti** pa loči izločitev od neklasificirane oznake. Graf ne riše podvojenih/negativnih odčitkov; ničla, manjkajoč interval in izločitev imajo različne opise tudi pri izboru s tipkovnico. Pri zapisu zunaj mreže prikaže dejanski čas zapisa, začetka intervala ne ugiba. Dnevni CSV ohrani izvorno decimalno vrednost, ID-je, stanje in uporabnost, zaščiti besedila pred formulami ter za tak zapis pusti začetek prazen.

Popolna energijska razlika zahteva vse skupne uporabne intervale in obe izvorni smeri brez neveljavnih zapisov. Tudi pri 100 % skupni intervalni pokritosti dodatni zapis zunaj mreže ne ustvari lažne potrditve celotnega rezultata. `parseBalance` preverja skladnost s stanjem obeh smeri. Dnevni/obdobni povzetek in poročilo uporabljajo `netDifferenceExplanation`; neničelna razlika pod 0,001 kWh je razložena namesto trditve »0 kWh več«.

Preverjanje 6. 12. 2026: **88 frontend in 112 Rust testov uspešnih**, dva obstoječa izolirana testa baze preskočena; Svelte/Clippy brez opozoril, oblikovanje Rust in produkcijska gradnja uspešna. Živ pregled preveri 12 obdobij na obeh mestih in 744-dnevno zgodovino. Brskalniški pregled ponovno preveri Lite/Pro, zgodovinske in sezonske primerjave, konice, ugotovitve/modalne vire, PDF/XLSX/CSV prenose, napake/ponovne poskuse/preklic/potek, oba premika ure, prazne podatke, obe temi, tipkovnico in 320/390/720 px. Povečani prikaz je emuliran s 720 CSS px in faktorjem 2; to ni formalni test skladnosti z WCAG. Nadgradnje z manjkajočimi podatki ostanejo v načrtu prihodnosti.


## Poročila Elektrarna Lite in Pro

V dnevnem ali obdobjnem pregledu odprite **Poročila in izvoz**. Vrsta poročila sledi izbranemu pogledu aplikacije. Po pripravi je prikazan seznam vključenih odsekov ter število grafov in tabel. Sprememba nastavitev ne spremeni že pripravljenega posnetka; za novo vsebino uporabite **Pripravi poročilo**.

| Vsebina | Lite | Pro |
| --- | --- | --- |
| Prevzem, oddaja, razlika in pokritost | Da | Da |
| Dnevni oziroma obdobni grafi, nočni pregled, zgodovinski vzorci in ugotovitve | Da | Da |
| Največji intervali in zaporedja nad analitičnim pragom | Da | Da |
| Izvorna moč, krivulja trajanja, toplotni zemljevid in dnevni profil | Ne | Da |
| Letni časi, primerjava obdobij in primerjava iste sezone med leti | Ne | Da |
| Finančni grafi in tabele | Ne | S potrjenim cenikom za isto obdobje |

Povzetki, kakovost, obremenitve, dnevni profil, sezone in finance uporabljajo celotno obdobje poročila, največ 1096 dni. Nočni pregled, zgodovinski vzorci, ugotovitve in toplotni zemljevid uporabljajo izrecno navedeni izbor največ 31 dni, privzeto zadnjih 31 dni glavnega obdobja. V **Nastavitvah vsebine poročila** lahko izberete drug del, podrobni urni dan, nočno okno, analitični prag in primerjalna obdobja. Zgodovinska osnova je enaka aplikaciji; poročilo ne ugiba naprav ali vzrokov.

Za finance v razdelku **Finance** najprej potrdite model, cene in izračun. Poročilo Pro lahko uporabi zadnji potrjeni cenik za enako obdobje. Nepotrjene spremembe obrazca ne prepišejo teh cen. Po spremembi obdobja ali merilnega mesta je potrebna nova potrditev. Pri primerjavi drugega merilnega mesta cenika prvega mesta ne uporabimo samodejno. Brez cenika so finance označene kot nevključene. Netiranje nima izmišljenih samostojnih mesečnih denarnih saldov.

**PDF** vsebuje ugotovitve, grafe, pojasnila in tabele, z ločenimi stranmi za grafe ter ponovljenimi glavami daljših tabel. **Excel** vsebuje vse odseke, lastne grafe, toplotni zemljevid v celicah ter podlago grafov. Zelo natančne vrednosti ostanejo besedilo, ko jih Excel ne more shraniti brez izgube; ločeni številčni stolpci služijo samo geometriji grafov. **CSV** vsebuje nastavitve, pojasnila, podatke tabel in grafov z oznako vrste vrstice, odseka in prikaza. Istega podatka iz različnih prikazov ne seštevamo skupaj. Manjkajoča vrednost ostane odsotna, ničla ostane ničla.

Pripravo in izvoze izvaja Rust. Vsi odseki posameznega poročila so prebrani v istem doslednem bralnem posnetku MySQL in ostanejo vezani na podpisani posnetek. Obstoječe osnovno poročilo GET ostaja podprto. Podrobni posnetki veljajo največ 30 minut in so v omejenem strežniškem pomnilniku; ponovni zagon backenda jih odstrani. Ob poteku uporabite **Pripravi poročilo znova**. Več instanc backenda v produkciji bo potrebovalo skupno shrambo teh posnetkov ali usmerjanje na isto instanco.

Priprava poročila ima daljši časovni limit od običajnih meritev in omejitev ene sočasne priprave. Vercel nastavitev zato dopušča do 120 sekund za zahtevo. Izvoza se izvajata največ dva sočasno; PDF ima svoj časovni limit. To so omejitve izdelave datotek, ne omejitve izvorne baze ali meritev.
