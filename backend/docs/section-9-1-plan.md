# Odsek 9.1 — uporabne razlage, stroški in simulacije

Datum pregleda: 5. 12. 2026. Stanje: tretja različica, po uporabnikovi odločitvi o vključitvi samo funkcij, podprtih z obstoječimi podatki. Širši katalog 136 predlogov/integracij iz enajstih kategorij je ohranjen za prihodnje nadgradnje, ne kot obseg sedanje izvedbe. Dokument loči načrt od spodaj izrecno označene izvedbe. Stanje izvajanja 6. 12. 2026: koraki 9.1-A–G so izvedeni in preverjeni; potrjeni trenutni obseg 9.1 je zaključen. Shema in izvorne meritve niso spremenjene. Obstoječi odsek 10 ostane za izbranim obsegom 9.1.

## Usmeritev

**Glavna konkurenčna prednost elektrarna.si: preoblikovanje energetskih podatkov v konkretne finančne odločitve.** To je trajna uporabnikova produktna usmeritev, podrobneje zapisana v `planned-features.md`. Trenutni podatkovni obseg ostaja nespremenjen; finančnega učinka brez potrebnih vhodov ne ugibamo.

Cilj je iz podatkov odgovoriti: kaj se je spremenilo, zakaj, koliko stane in kakšen ukrep ima preverljiv učinek. Prednost elektrarna.si naj bo sledljiv izračun na uporabnikovih podatkih, slovenski pogodbeni in omrežninski model ter jasna ločitev meritev, ocen in simulacij.

Oznake prioritet so predlog za naš vrstni red: 🔴 zelo pomembno, 🟠 pomembno, 🟢 dodatna vrednost. Tržna pomembnost ni enaka pripravljenosti za izvedbo. Funkcija z visoko vrednostjo lahko čaka na vhodne podatke, integracijo ali validacijo. »Kasneje« pomeni izven prve izvedbe 9.1, tudi če je funkcija koristna. »Pogojno« zahteva spodaj navedeno podlago; izhod v 10 ni blokiran z nedosegljivimi zunanjimi integracijami.

## Kaj že imamo

- Dnevne in obdobne vsote odjema, oddaje in neto odjema, iz energije izračunano moč, konice, pokritost in kakovost.
- Toplotni zemljevid, dnevni profil ponedeljek–petek / sobota–nedelja, krivuljo trajanja moči, primerjavo dveh obdobij in štirih koledarskih letnih časov.
- Informativno ločeno vrednotenje energije po cenovnih obdobjih ter netiranje celotnega potrjenega pogodbenega obdobja. Mesečni in sezonski denarni pregled je na voljo pri ločenem vrednotenju. To ni celotni račun.
- Osnovni in Pro prikaz, ločene analitične zavihke in nalaganje prikazov po potrebi.

Dokazila so v `measurement-contract.md`, `analytics-api.md` in `../../frontend/README.md`. Testni podatki vsebujejo odjem/oddajo iz omrežja; ne vsebujejo celotne proizvodnje elektrarne, tokov baterije ali posameznih naprav. Pregled baze iz odseka 1 navaja energijsko zgodovino 14. 11. 2024–27. 11. 2026. To ni zagotovilo svežega prenosa. Import Moj Elektro in avtorizacija lastništva merilnih mest sta še načrtovana v `planned-features.md`.

## Potrjeni obseg 9.1 — samo funkcije na obstoječih podatkih

Uporabnik je 5. 12. 2026 določil: zdaj vključimo samo funkcije, ki jih podpirajo razpoložljivi podatki; ostalo ostane načrt prihodnjih nadgradenj. Ta odločitev nadomesti prejšnji predlog prve izdaje in ima prednost pred vsemi oznakami »Da«/»Pogojno« v širšem katalogu spodaj. Izvedeni so koraki 9.1-A (pokritost in kakovost), 9.1-B (nočni odjem in ocena osnovne obremenitve), 9.1-C (zgodovinski vzorci in odstopanja), 9.1-D (konice in trajanje obremenitve), 9.1-E (preverljive ugotovitve), 9.1-F (poročila in izvoz) ter 9.1-G (skupna računska in prikazna validacija). Stanje dopolnjeno 6. 12. 2026.

### Podatkovna meja

Na voljo so merilna mesta z obstoječimi identifikatorji/imeni, časovne značke, intervalne energije odjema A+ in oddaje A−, razpoložljiva izvorna povprečna moč P+ ter oznake kakovosti. Moč iz energije izračunamo tudi brez izvorne serije P+. UTC, Europe/Ljubljana, konec intervala in preverjena pokritost ostanejo enaki.

- To je zgodovinski odjem iz omrežja in oddaja v omrežje, ne izmerjena celotna poraba/proizvodnja objekta.
- Podatkov o vremenu, pogodbah/tarifah dobaviteljev, omrežninskih pravilih/cenah, dogovorjenih močeh, napravah, PV proizvodnji, bateriji, gospodinjskih profilih in računih ne dodajamo kot domnevno že znanih.
- Cen v testnih meritvah ni. Obstoječi finančni obrazec uporablja posebej vnesene in potrjene cene uporabnika. Njegov rezultat ostane pogojen s tem vnosom; odsotna cena ni ničla in iz testne cene ne naredimo tržne ponudbe.
- Razpoložljivi datumi se za posamezno mesto preberejo iz obstoječega API-ja. Ne domnevamo svežine glede na današnji dan in ne prestavljamo zgodovinske meritve v »zdaj«.
- Vsi novi sklepi veljajo le za izbrano, ustrezno pokrito obdobje. Pomen neklasificiranih oznak kakovosti ostaja odprt; prisotnost oznake ni samodejno dokaz napake.

### Izvedbeni koraki izbranega obsega

Oznake A–G so dejanski vrstni red trenutne izvedbe 9.1. Stare oznake modulov 9.1.0–9.1.15 v nadaljevanju so ohranjen širši katalog, ne seznam obveznih nalog pred odsekom 10.

| Korak | Kaj vključimo zdaj | Vhodni podatki | Rezultat in omejitev |
| --- | --- | --- | --- |
| **9.1-A — kakovost in razpoložljivost** 🔴 | Podrobnejši pregled vrzeli, prejetih/uporabnih intervalov, podvojitev/neveljavnih zapisov, oznak in zadnjega razpoložljivega intervala. | Obstoječe meritve, časi, kakovost in analitični povzetki. | Razlikovanje »ni meritve«, »prava ničla« in »označeno«. Iz vrzeli ne sklepamo na okvaro števca ali napako uvoza brez evidence opravila. |
| **9.1-B — nočni odjem in osnovna obremenitev** 🔴 | Odjem/oddaja v jasno določenem nočnem oknu; povprečna moč, dnevna primerjava in robustna ocena nizke osnovne omrežne obremenitve. | A+/A− in dejansko trajanje uporabnih intervalov. | kWh/kW, pokritost, obdobje in metoda. To ni poraba med spanjem, seznam stalnih naprav ali celotna poraba hiše s PV/baterijo. |
| **9.1-C — zgodovinski vzorci in odstopanja** 🔴/🟠 | Primerjava z enakimi urami/dnevi tedna v preteklosti, sprememba vzorca in odstopanja ob zadostni uporabni osnovi; nadgradnja vikendov, heatmapa in sezon med leti. | Ista zgodovina A+/A−, lokalni koledar in pokritost. | Razložljivo odstopanje od lastne zgodovine, ne napoved prihodnosti ali prepoznan vzrok. Ponedeljek–petek ni samodejno skupina delovnih dni; praznikov brez potrjenega koledarja ne izmišljamo. |
| **9.1-D — konice in trajanje obremenitve** 🔴 | Največji 15-minutni odjemi, časovni seznam in trajanje nad jasno določenim analitičnim pragom; uporaba obstoječe krivulje trajanja. | Energija intervala / trajanje, po potrebi izvorni P+. | Obremenitev iz omrežja in zgodovinski prag. To ni trenutna konica, prekoračitev dogovorjene moči ali izračun omrežnine. |
| **9.1-E — ugotovitve in priporočila v aplikaciji** 🔴 | Nekaj preverljivih ugotovitev iz A–D ter predlog, katero obdobje ali vzorec naj uporabnik preveri. | Samo razpoložljivi rezultati A–D. | Razlog, obdobje, količina in pokritost. Brez izmišljene naprave, zneska prihranka, najcenejših tarifnih ur ali nujnega »dnevnega« nasveta. Zgodovinski dogodek ostane zgodovinski. |
| **9.1-F — poročila in izvoz** 🟠 | Mesečni/letni povzetek razpoložljivega izbranega obdobja, pregled med obstoječimi merilnimi mesti; razširjen CSV, nato PDF/XLSX iz istih potrjenih podatkov. | Obstoječi API-ji, zgoraj izračunani kazalniki in kakovost. | Najprej ogled/izvoz na zahtevo, z dejanskimi mejami in pokritostjo. Ni načrtovane e-poštne dostave ali izmišljenih imen nepremičnin/lastnikov. Ne seštevamo mest, če njihova fizična povezanost ni znana. |
| **9.1-G — računska in prikazna validacija** 🔴 | Kontrolni primeri za A–F, premika ure, manjkajoče/označene podatke, ničle, različna trajanja in nezadostno osnovo. | Obstoječa testna zgodovina in ločeni namerni testni primeri. | Podatkovne vrzeli niso ničle, primerjave imajo pošteno osnovo, API in prikazi se ujemajo; osnovni in Pro pogled ostaneta pregledna. |

Že obstoječi grafi se nadgradijo, ne izdelujejo znova. Nastavitve metod (nočno okno, analitični prag, minimalna primerjalna osnova) so jasno označene nastavitve analize, ne domnevne uporabnikove pogodbe ali lastnosti naprav. Pragove potrdimo s kontrolnimi primeri; kadar ni dovolj podatkov, vrnemo razlog namesto ugibanja.

### Izvedeno 9.1-B — nočni odjem

Dnevni in obdobni pregled imata v Lite in Pro zložljiv razdelek **Nočni odjem in osnovna obremenitev**. Privzeto lokalno okno 22:00–06:00 je nastavljivo. API prebere samo izbrano koledarsko obdobje; noči na njegovih robovih izrecno odreže. Graf energije ali povprečne moči primerja največ 31 oken na stran, tabela pokaže trajanje in pokritost obeh smeri.

Ocena je mediana nočnih P10 intervalnih moči odjema (najbližji rang). Vključi samo cele noči brez vrzeli, podvojitev ali neveljavnih zapisov, vsako z najmanj 12 intervali; potrebne so vsaj tri take noči. To sta izrecni nastavitvi metode, ne trditev o statistični zanesljivosti. Prave ničle in uporabne neklasificirane oznake ostanejo vključene. Premika ure ohranita dejansko trajanje. Povprečna moč celotnega izbora uporablja skupno energijo in skupni pokriti čas. Podrobna pogodba in preverjanje sta v `analytics-api.md`. Ocena ni celotna poraba objekta ali prepoznavanje naprav; denarnega prihranka brez ustreznih vhodov ne dodajamo.

### Izvedena prenova uporabniškega pregleda pred 9.1-C

Po potrditvi uporabnika 6. 12. 2026 je izvedena prenova v treh delih: začetni povzetek/navigacija po dnevih, intervalni graf z obstojnim izborom ter uskladitev razporeditve in berljivosti obstoječih analiz. Lite in Pro imata opisa »Osnovni pregled« in »Podrobne analize«. Prevzem/oddaja sta glavni količini, razlika in stanje podatkov sta razložena v besedilu. Zgodovinski podatki ostanejo jasno označeni. Barvna semantika, obstoječe funkcije in računska pravila ostanejo ohranjeni. Preverjanje in meje preizkusa dostopnosti so zapisani v `../../frontend/README.md`. Prenova je bila zaključena pred ločeno izvedbo zgodovinskih primerjav C.

### Izvedeno 9.1-C — zgodovinski vzorci in odstopanja

Dnevni in obdobni pregled imata v Lite in Pro zložljiv razdelek **Primerjava s preteklimi meritvami**; Pro ponuja tudi zavihek **Primerjava s preteklostjo**. Podatki in komponenta se naložijo ob odprtju. Pri daljšem obdobju si lahko naenkrat ogledate do 31 dni. Prikazani so datumi izbranih in preteklih meritev, ki jih primerjamo. Toplotni zemljevid ima neobvezne oznake ↑/↓, sezonski pregled pa primerjavo istega celotnega letnega časa med dvema letoma.

Čisto Rust jedro `backend::patterns` primerja iste lokalne ure istega dneva tedna iz 56 dni pred začetkom prikazanega izbora. Izbrano obdobje ni del svoje osnove. Za posamezno smer potrebuje vsaj štiri popolne zgodovinske dni; na voljo jih je največ osem. Osnova je mediana povprečne moči, razpon določata kvartila po najbližjem rangu in 1,5 × IQR. Odstopanje zahteva vrednost strogo zunaj razpona ter absolutno razliko vsaj 0,25 kW in vsaj 25 % mediane. Nastavitve so razkrite, ne predstavljajo napovedi ali intervala zaupanja.

Nepopolne ure nimajo izračunane razlike. Prave ničle ter uporabne neklasificirane oznake ostanejo vključene. Pri ničelni osnovi ni odstotka. Jesenska ponovljena ura šteje kot en vzorec lokalnega dne z dejanskim trajanjem dveh ur; spomladanska neobstoječa ura nima primerjave. Dnevna osnova sešteva urne mediane, utežene z dejanskim trajanjem dneva. Vikendi in ponedeljek–petek primerjajo iste popolne primerljive dni. Ponavljajoče odstopanje zahteva vsaj tri zaporedne popolne primerljive dni, vsak z najmanj tremi odstopajočimi urami v isti smeri in brez odstopanja v nasprotni smeri.

Primerjava sezon ponovno uporabi obstoječe Rust izračune; zima leta Y pomeni december Y−1 do konca februarja Y. Ob različnem trajanju prikaže tudi kWh/dan. Nepopolna sezona nima celotne razlike. Iz odstopanja ne sklepamo na napravo, navado, vreme, okvaro ali finančni prihranek.

Preverjanje 6. 12. 2026: 86 Rust testov in 66 frontend testov uspešnih, dva obstoječa izolirana testa baze preskočena, Clippy in Svelte brez opozoril, produkcijska gradnja uspešna. Neodvisni decimalni pregled preveri ure, kvartile, pragove in dneve obeh merilnih mest, oba premika ure, začetek zgodovine, prazne podatke in omejitve API-ja. Brskalniški pregled preveri Lite/Pro, nalaganje na zahtevo, spremembe smeri/datumov, ponovno nalaganje po napaki, strani, toplotni zemljevid, sezonske primerjave, prestopno zimo, obe temi in širini 320/390 px. Izvedba D je opisana spodaj.

### Izvedeno 9.1-D — konice in trajanje obremenitve

Obstoječi `/duration` in čisto jedro `backend::duration` sta nadgrajena; izračun še naprej uporablja A+/A− in 15-minutno energijo × 4. Dnevni in obdobni pregled imata v Lite/Pro zložljiv razdelek **Konice in trajanje obremenitve**. V Pro ostane obstoječi zavihek **Analize → Trajanje moči**. Krivulja se v Lite ne nalaga; Pro jo naloži ločeno na zahtevo. Novih meritev, tabel, odvisnosti, cen ali tarif ni.

Prikaz vključuje največjo povprečno moč s časom, skupni čas strogo nad potrjenim analitičnim pragom, najdaljše opaženo zaporedje in seznam do 20 največjih intervalov. Enake moči so urejene po času, najzgodnejši najprej. Število vseh pojavitev največje vrednosti ostane natančno tudi ob omejenem seznamu. Začetnih 5 kW je izrecno primer nastavitve analize, ne znana dogovorjena moč.

Zaporedja sestavljajo neposredno sosednji uporabni intervali strogo nad pragom. Zaporedje se prekine, če meritev manjka, je podvojena ali neveljavna ali če moč pade na prag ali pod njega. Oznaka kakovosti z neznanim pomenom sama po sebi ne prekine zaporedja uporabnih meritev. API vrne prvih 50 zaporedij po času, natančno skupno število in ločeno pravo najdaljše zaporedje celotnega izbora. Pri enakem trajanju odloča večja največja moč, nato zgodnejši čas. Energija v intervalih nad pragom je njihov celotni energijski seštevek, ne energija nad nastavljeno mejo. Vrzeli in robovi izbora omejujejo opaženo trajanje.

Oba premika ure ohranita dejansko UTC trajanje in različni ponovitvi lokalne ure; prikaz vključuje UTC odmike. Ničla ostane uporabna meritev z ničelno močjo; brez uporabnih meritev ni izmišljenega maksimuma, ničelnega trajanja ali energije. Pregled ne izračunava prekoračitve dogovorjene moči, omrežnine, naprav ali finančnega prihranka.

Preverjanje 6. 12. 2026: 92 Rust testov in 71 frontend testov uspešnih, dva obstoječa izolirana testa baze preskočena, Clippy in Svelte brez opozoril, produkcijska gradnja uspešna. Šest novih testov jedra preveri razvrščanje z decimalno natančnostjo, izenačenja, ničle/prazne podatke, prekinjanje in povezovanje med urnimi deli, omejitve seznamov ter DST. Neodvisni decimalni pregled izvornih SQL odčitkov preveri obe mesti, oba premika ure, najzgodnejši dan, prazno prihodnost, visoko natančen prag in celotno 744-dnevno zgodovino. Brskalniški pregled preveri Lite/Pro, nalaganje na zahtevo, osnutek/potrditev praga, smeri, tabele, omejitve, napako/ponovni poskus, prazne podatke, obe temi in mobilni prikaz. Največji 1096-dnevni lokalni pregled je vrnil približno 73 kB v dveh sekundah; to ni produkcijski benchmark ali meritev RAM-a. Izvedba E je opisana spodaj.

### Izvedeno 9.1-E — ugotovitve in naslednji koraki

Dnevni in obdobni pregled imata v Lite/Pro zložljiv razdelek **Ugotovitve in naslednji koraki**. Pro ima tudi zavihek **Analize → Ugotovitve**. Sprva so prikazane tri ugotovitve. Uporabnik lahko odpre še druge in preveri, na katerih podatkih temeljijo. Pri daljšem obdobju se ugotovitve prikažejo za največ 31 dni naenkrat, datumi pa so vedno navedeni. Podatki in komponente se nalagajo ob odprtju. Nasvet prikažemo, ko ga lahko utemeljimo z meritvami. Za oceno prihranka potrebujemo tudi ustrezne finančne podatke.

Čisto Rust jedro `backend::insights` uporabi obstoječa jedra A–D v enem pretočnem branju A+/A− za največ 56 predhodnih in 31 izbranih dni. API vrne kratke strukturirane ugotovitve, dokaze, pokritost obeh smeri, metodo `evidenceRulesV1`, uporabljene nastavitve in časovno referenco; ne vrne vseh profilov ali izvornih odčitkov. Vrstni red je podatkovna omejitev → vzorec za pregled → informativno pojasnilo. To ni razvrščanje po nevarnosti ali denarnem učinku.

Pravila ločijo prazne/nepopolne/označene podatke, zgodovinska odstopanja in najdaljši ponavljajoči se niz, ustrezne ure brez označenega odstopanja, nezadostno zgodovino, opažen čas nad analitičnim pragom, največjo povprečno moč, prave ničle ter razpoložljivo ali nedostopno oceno osnovne omrežne obremenitve. Prazna smer dobi samo podatkovno omejitev. Med ugotovitvami ni naprav, vzrokov, okvar, tarifnih priporočil, napovedi, pogodbenih prekoračitev ali izmišljenih finančnih prihrankov.

Vsaka ugotovitev pokaže količino, smer, obdobje, podlago in smiseln naslednji korak. Pojasnilo loči pokritost celotnega izbora od števila primerljivih lokalnih ur oziroma primernih celih noči. Privzeta primera 5 kW in 22:00–06:00 sta vidni nastavitvi analize; sprememba zahteva potrditev. Podrobnost odpre obstoječo analizo A/B/C/D v pogovornem oknu z istim 31-dnevnim delom, smerjo in potrjenimi nastavitvami. Glavni izbor ostane ohranjen. Zapiranje/Escape povrne fokus; zaprta podrobnost se odstrani in prekliče nedokončano zahtevo. Nastavitve, rezultati in odločitve se v bazo ne shranjujejo.

Preverjanje 6. 12. 2026: 98 Rust testov in 76 frontend testov uspešnih, dva obstoječa izolirana testa baze preskočena; Clippy in Svelte brez opozoril, produkcijska gradnja uspešna. Šest novih testov jedra pokriva prazne/ničelne/nepopolne/označene meritve, prioritete, dokaze in reference, nočno nezadostno osnovo, oba premika ure, visoko decimalno natančnost ter neveljavne vhode. Neodvisni pregled primerja dokaze E s samostojnimi API-ji A–D na obeh merilnih mestih, začetku zgodovine, praznem obdobju, obeh premikih ure, različnih nočnih oknih in visoko natančnem pragu. Lokalni največji 31-dnevni pregled je vrnil približno 4,5 kB v 0,3 s; to ni produkcijski benchmark ali meritev RAM-a. Prikaz, modalne podrobnosti in mobilna raba so preverjeni ločeno v brskalniku. To je preverjanje ob zaključku E; izvedba F je opisana spodaj.

### Izvedeno 9.1-F — poročila in izvoz

Dnevni in obdobni pregled imata v Lite/Pro zložljiv razdelek **Poročila in izvoz**. Podatki in komponenta se naložijo ob odprtju. Izbor do 1096 koledarskih dni se potrdi z **Pripravi poročilo**; mesečno ali letno združevanje jasno označi delne koledarske skupine. Poročilo pokaže prevzem, oddajo, razliko samo ob popolnih meritvah obeh smeri, moč in kakovost. Ničla, nepopolna vsota in odsotnost podatkov ostanejo ločene. Ni novega finančnega modela ali ocene prihrankov.

Čisto Rust jedro `backend::reports` v enem urejenem branju A+/A− ponovno uporabi obstoječa pravila uporabnosti, decimalne izračune in UTC trajanje. Hrani trenutni urni del ter skupinske/skupne agregate. Koledar je Europe/Ljubljana, časovna značka konec intervala. Mesečno/letno poročilo, CSV povzetka, XLSX in PDF uporabljajo isti podpisani posnetek `energyReportV1`. HMAC je namensko ločen od podpisa HTTP odgovora; posnetek velja 30 minut. Izvoz preveri podpis, ID merilnega mesta in veljavnost ter ne bere meritev znova. Spremenjen posnetek se zavrne. To preverjanje celovitosti ne nadomešča prihodnje avtorizacije lastništva.

PDF izdela že nameščeni Ironpress iz lastne predloge s slovenskimi znaki, vektorskim grafom, ponovljenimi glavami tabel, prelomi in številkami strani. XLSX izdela `rust_xlsxwriter`; listi **Poročilo**, **Pokritost** in **O podatkih** ohranijo vrednosti, meje, kakovost in metodologijo. Vrednosti, ki jih Excel ne more ohraniti z največ 15 pomembnimi števkami in natančnim decimalnim povratnim zapisom, ostanejo besedilo; datumi pred 1900 so ISO besedilo. CSV uporablja UTF-8 BOM, podpičja, CRLF in zaščito besedilnih polj pred formulami. Skupni rezultat `summary` in skupine `period` so izrecno ločeni ravni, ki se ne seštevata skupaj. Prikaz/PDF zaokrožujeta na tri decimalna mesta, podatkovna izvoza ohranita natančne vrednosti.

**Primerjava z drugim merilnim mestom** pripravi ločeno poročilo istega potrjenega obdobja in združevanja. Mesti sta prikazani vzporedno, brez seštevanja ali domneve skupne nepremičnine. Časa priprave sta vidna. **Prenos posameznih meritev v CSV** je ločeno novo branje izvornih odčitkov za največ 31 dni, privzeto zadnji del poročila. Ohrani ID-je kot nize, natančne decimalke, UTC/lokalni čas z odmikom, vrste/enote, oznake in uporabnost. Manjkajočih vrstic ne izmišljuje. Lite ponudi energijski smeri, Pro še izvorno moč. Največ 25.000 izvornih zapisov na prenos; presežek zahteva krajši izbor. Dva sočasna izvoza, največ 16 MiB datoteke in 12 sekund za PDF omejujejo opravila. Začasne datoteke se odstranijo; trajne hrambe, urnika ali pošiljanja ni.

Preverjanje 6. 12. 2026: **108 Rust testov in 83 frontend testov uspešnih**, dva obstoječa izolirana testa baze preskočena; Clippy in Svelte brez opozoril, produkcijska gradnja uspešna. Novi testi preverijo koledarsko združevanje, vsote/natančnost, prazne/ničelne/nepopolne/označene podatke, DST, CSV zaščito, HTML ubežanje, Excelovo omejitev natančnosti in zavrnitve spremenjenega/poteklega posnetka. Neodvisni pregled primerja poročila z obstoječim analitičnim API-jem na obeh mestih, celotni 744-dnevni zgodovini, obeh premikih ure in praznem obdobju. Izvorni CSV se ujema z ID-ji, vrednostmi, časi in oznakami API-ja meritev. XLSX je preverjen po vrstah celic in vrednostih ter vizualno; PDF po slovenskih znakih, grafih in prelomih strani. Brskalniški pregled preveri Lite/Pro, nalaganje ob odprtju, potrjevanje izbora, prenose, primerjavo, mesece/leta, prazne podatke, meje, potek/ponovni poskus/preklic, obe temi in širini 320/390 px. Shema in izvorni podatki ostanejo nespremenjeni. To je preverjanje ob zaključku F; skupna validacija G je opisana spodaj.

### Izvedeno 9.1-G — skupna računska in prikazna validacija

Potrjeni obseg **9.1-A–G je zaključen**. Podrobna kontrolna matrika, ukazi in meje preverjanja so v [analytics-validation.md](analytics-validation.md). Dodani so skupni kontrolni primeri Rust za A–F in frontend regresije za veljavnost ter oblikovanje. `npm --prefix frontend run test:live` ponovi pregled dejanske testne aplikacije brez neposrednih poverilnic baze. Neodvisni BigInt izračun iz izvornih CSV odčitkov preveri energijo, moč, uporabnost, ničle, oznake, noči, prag in sledljivost ugotovitev; kontrolni finančni vhod je izrecna testna cena, ne podatek iz baze ali tržna ponudba.

Popravljena je popolnost energijske razlike ob dodatnem neveljavnem zapisu zunaj časovne mreže: vsi ujemajoči intervali sami še ne pomenijo popolne razlike. Dnevni prikaz ohrani podvojene/neveljavne izvorne zapise z razlago izločitve, namesto zavrnitve celotnega odgovora. Graf jih ne uporabi, tabela in CSV ne ugibata intervala zunaj mreže. Poročila in začetni povzetek uporabljajo enotno razlago zelo majhne neničelne razlike.

Preverjanje 6. 12. 2026: **112 Rust in 88 frontend testov uspešnih**, dva obstoječa izolirana testa baze preskočena; oblikovanje Rust, Clippy, Svelte in produkcijska gradnja uspešni. Živ pregled potrdi 12 obdobij na obeh mestih ter 744-dnevne dnevne/mesečne/letne vsote. Ponovno so preverjeni Lite/Pro, zgodovinske/sezonske primerjave, konice, ugotovitve, izvori dokazov, prenosi, napačni vhodi, prazni podatki, ponovni poskusi, preklic in potek, tipkovnica, obe temi in prikaz 320/390/720 px ter emulirana povečava 2×. Baza in izvorni podatki niso spremenjeni. G ne pomeni produkcijske objave, integracije Moj Elektro ali potrditve bodočih vhodov; obstoječi odsek 10 sledi ločeno.

### Kaj ostane od obstoječih financ

Ohranimo izvedena odseka 8/9: informativni strošek/vrednost energije in saldo po uporabnikovih potrjenih cenah, dovoljenih cenovnih obdobjih ter potrjenem modelu. Mesečni/sezonski denarni pregled ostaja le tam, kjer ga model podpira; netiranja ne delimo v samostojne mesečne poračune. Če cene niso vnesene, poročilo vsebuje energetske podatke brez denarnih ocen. Ne dodajamo novih ponudb, DDV/omrežnine, dejanskih računov, denarnih »prihrankov« ali napovedi računa na podlagi manjkajočih vhodov.

### Izven trenutnega obsega — prihodnje nadgradnje

| Nadgradnja | Kaj manjka za vključitev |
| --- | --- |
| Celotni račun, omrežnina, dogovorjena moč, ugodne ure, primerjava dobaviteljev in cenovni radar | Potrjene pogodbe, različice cenikov, priključni podatki, uradna obračunska pravila/koledar ter vzdrževan cenovni vir. |
| Preverjanje/uvoz računov in PDF arhiv | Dejanski računi, potrjene postavke, dokumentna hramba in dostopne pravice. Izdelava poročila PDF iz meritev ne potrebuje PDF računa. |
| Napoved porabe, računa, jutrišnje PV proizvodnje ali cen | Ločeno validiran napovedni model in vhodni podatki za konkretno napoved; po potrebi sveži odčitki, pogodba, cena in vremenski vir. Zgodovinska primerjalna osnova iz C ostane dovoljena brez trditve o prihodnosti. |
| Naložbeni, napravni in tarifni simulatorji ter ocenjeni skupni prihranki | Profili naprav, izvedljivi urniki, stroški/naložbe, pogodbe in pri PV/bateriji ustrezni tokovi oziroma izrecno potrjene modelne predpostavke. Teh v tej izdaji ne zbiramo kot novo funkcijo. |
| Samooskrba, lastna poraba PV, donosnost, SOC, cikli in optimizacija baterije/EV | Proizvodnja, poraba objekta, tokovi hranilnika/izvor energije, naprava/BMS/polnilnica ter po potrebi investicijski podatki. A− ni nadomestilo proizvodnje. |
| Prepoznavanje naprav, analiza okvar in živa opozorila/krmiljenje | Neposredna ustrezna telemetrija, potrjena oprema/modeli in pooblastila; 15-minutni zgodovinski odjem ne zadošča. |
| Primerjava podobnih gospodinjstev in anonimna skupnost | Primerljivi profili, dovolj velika dejanska skupina, dovoljen namen ter preverjena zaščita pred ponovno identifikacijo. |
| Odsotnost, zaznamki navad, inventar, investicijska zgodovina, družinsko deljenje | Novi uporabniški podatki, trajna evidenca in ustrezne pravice; ni jih mogoče razbrati kot dejstva iz sedanjih meritev. |
| Moj Elektro sinhronizacija, vremenske/borzne povezave in znamke naprav | Potrjen produkcijski vir, dostop, dovoljenja in po potrebi resnična oprema. Za sedanjo izdajo uporabljamo obstoječo testno zgodovino. |
| Zunanja obvestila, proračuni, cenovna/subvencijska opozorila, avtomatska dostava poročil | Manjkajoči vsebinski viri, uporabnikove meje/nastavitve in izbrani kanali. Trenutna izdaja pokaže samo podatkovno podprte ugotovitve v aplikaciji. |
| Polno upravljanje nepremičnin, javni API in webhooks | Podatki o objektih/članstvih, stabilne pogodbe integracij in preverjene pravice; obstoječi izbirnik mest ostane razvojni pregled. |

Obstoječe odprto vprašanje lastništva merilnih mest in varovanja osebnih podatkov ostane ločena obveznost pred produkcijsko objavo. Omejitev na testno zgodovino ne pomeni odobritve javnega dostopa do prihodnjih osebnih meritev. V tem načrtu novih osebnih povezav, profilov ali pravic ne izmišljamo.

## Primerjava s produkcijskimi rešitvami

Pregledane so javne strani in navodila, ne funkcionalni test prijavljenih aplikacij ali ocena njihove natančnosti in varnosti. Razpoložljivost funkcij v drugih državah ne pomeni njihove razpoložljivosti v Sloveniji.

| Referenca | Javno opisana ponudba | Posledica za naš načrt |
| --- | --- | --- |
| [Porabim](https://porabim.com/#kako) | Uporabnik vnese EIMM in žeton iz Moj Elektro. Najprej se naložijo zadnji dnevi, nato lahko doda starejšo zgodovino. | Potrjena povezava naj pripelje do prvih meritev takoj po uspešnem uvozu. Uvoz uradnega izvoza brez žetona razvijemo za tem. |
| [Enera](https://www.enera.si/) | Pregled računa, primerjava ponudb, prikaz dražjih dni in cenejših ur, primerjava fiksne/dinamične cene ter scenariji elektrarne in baterije. | Sam prikaz grafov je preozek cilj. Dodamo pojasnila stroškov in ukrepe s sledljivo osnovo. |
| [Tibber Analysis](https://support.tibber.com/hc/en-us/articles/48143836792849-Understanding-your-energy-consumption) | Poraba, ocenjeni stroški, cene, nekateri proizvodni in uporabniški vpogledi. Podatki brez naprave Pulse prihajajo periodično; skoraj sprotni prikaz zahteva Pulse. Funkcije so odvisne od trga in naprav. | Pri vsakem prikazu pokažemo svežino in ločimo oceno od računa ter zgodovino od živega vira. |
| [Smappee Infinity](https://www.smappee.com/eu/products/infinity) | Modularna merilna oprema in integracije za energijske tokove, upravljanje bremen in stroške. [Navodila](https://www.smappee.com/app/uploads/2026/04/installation-manual_infinity_2.8_en.pdf) opisujejo tudi spremljanje skupin naprav. | Funkcij merilne opreme ne obljubljamo zgolj na podlagi 15-minutnih podatkov Moj Elektro. |
| [Primerjalnik Agencije za energijo](https://aplikacije.agen-rs.si/web/portal/primerjalnik) | Javna referenca za primerjanje stroškov ponudb. | Uporabimo ga za neodvisne kontrolne primere. Obstoj spletnega orodja ne pomeni dovoljenega javnega API-ja ali prostega prenosa njegove baze cenikov. |
| [Powerley](https://powerley.com/) | Prilagojeni energetski vpogledi, priporočila in razlaga vplivov na račun kot del rešitev za dobavitelje. | Uporaben vzor za pot ugotovitev → ukrep; ne dokaz, da je učinek potrjen za naš profil ali slovensko pogodbo. |
| [Bidgely](https://www.bidgely.com/pdf/cx-solution-brief) | Personalizirano svetovanje in pojasnjevanje visokih računov v rešitvah za energetska podjetja. | Priporočila vežemo na dokazila; njihove modelne obljube ne pomenijo validiranega prepoznavanja naprav v naši bazi. |
| [Emporia](https://help.emporiaenergy.com/en/articles/13226219-getting-started-with-the-emporia-app) | Spremljanje objektov/naprav, obvestila in avtomatizacija v povezavi z opremo. [PV presežki](https://help.emporiaenergy.com/en/articles/9084304-excess-solar) zahtevajo merilnik in povezane naprave. | Lokalna telemetrija in krmiljenje zahtevata namenski priključek; zgodovinski Moj Elektro tega ne nadomesti. |
| [Moja Poraba](https://mojaporaba.si/) | Javno opisuje primerjavo podobnih gospodinjstev; ob pregledu se označuje kot beta s povabilom. | Uporabna referenca zamisli. Ne predstavljamo je kot neodvisno preizkušene produkcijske funkcije in ne prevzamemo njenega praga skupine kot dokaza anonimnosti. |

## Širši katalog predlogov za prihodnje nadgradnje

Spodnje prvotne prioritete in oznake »Da« pomenijo dolgoročno smiselnost. Za sedanjo izdajo velja izključno zgornji potrjeni obseg 9.1-A–G. Funkcije z manjkajočimi viri niso vključene, tudi če so spodaj označene kot zelo pomembne.

### 1. Napredna finančna analitika

| Funkcionalnost | Predlog | Prioriteta | Podlaga / omejitev |
| --- | --- | --- | --- |
| Napoved naslednjega računa | Da, po obračunskem jedru in napovedi odjema | 🔴 | Izmerjeni del + ocenjeni preostanek; interval napovedi, datum vira, pogodba in vse podprte postavke. Pri netiranju ločiti mesečno plačilo od končnega poračuna. |
| Letna napoved stroškov | Da, pogojno | 🟠 | Sezonska zgodovina in ločeni scenariji prihodnjih cen. Preprost mesečni znesek × 12 ne zadošča. |
| Samodejna primerjava dobaviteljev | Da, postopno | 🔴 | Najprej primerjava potrjenih ročno vnesenih ponudb na istem profilu. Avtomatski katalog potrebuje vzdrževan, dovoljen vir in preverjanje upravičenosti do ponudbe. |
| Preverjanje prejetega računa | Da, postopno | 🔴 | Najprej potrjeni ročni vnos postavk; prikaz razlike in možnega razloga. Neskladje ni avtomatski dokaz napake dobavitelja. |
| Razlaga podražitve računa | Da | 🔴 | Razcep spremembe na količino, urnik, ceno, dolžino obdobja, omrežnino in druge znane postavke. Neznan vzrok ostane nepojasnjen. |
| Simulacija spremembe tarife | Da | 🔴 | Isti odjem, različni potrjeni pogodbeni modeli in datum veljavnosti. Ločiti tarifo energije in omrežninski blok. |
| Mesečni proračun | Da | 🟠 | Uporabnikova meja, ocenjen trend in opozorilo; samo za znani obseg stroškov. |
| Spremljanje prihrankov | Da | 🟠 | Poimenovana primerjalna osnova in isti obseg postavk. Ločiti modeliran prihranek od razlike dejansko plačanih računov. |
| Zgodovina cen dobaviteljev | Da, za preverjene cenike | 🟠 | Nespremenljiva zgodovina veljavnosti, vira, pogojev in davčne osnove. Ne ugibamo stare cene iz nove. |
| Cenovni radar | Pogojno, po katalogu | 🟠 | Primerjava celotnih podprtih stroškov, svežina cenika, vezava, akcije in pogoji samooskrbe. Brez avtomatske menjave dobavitelja. |
| Arhiv računov | Da | 🟠 | Lastništvo dokumentov, zaseben dostop, hramba/izbris in povezava z merilnim mestom. Najprej struktura podatkov, PDF hramba po potrebi. |
| Samodejno branje PDF računov | Pogojno, po ročnem preverjanju | 🟠 | Najprej tekstovni PDF izbranih predlog, nato OCR; uporabnik potrdi uvožene vrednosti. Branje PDF ni isto kot generiranje PDF. |
| Simulacija podražitve elektrike | Da, kot del scenarijev | 🟢 | Sprememba potrjene cene ali odstotka s točnim obsegom; brez novega samostojnega modula. |

### 2. Inteligentna analiza porabe

Pri trenutnih podatkih poimenujemo rezultat analiza odjema iz omrežja. Nočni odjem in nizek odjem pri samooskrbi z baterijo ne dokazujeta dejanske porabe objekta.

| Funkcionalnost | Predlog | Prioriteta | Podlaga / omejitev |
| --- | --- | --- | --- |
| Zaznavanje nenavadne porabe | Da, kot odstopanje odjema | 🔴 | Primerljivi dnevi/ure, robustna osnova, prag kWh in trajanje. Najprej pravila z razlago, brez nujne uporabe AI. |
| Analiza nočne porabe | Da, kot nočni odjem | 🔴 | Nastavljivo lokalno nočno okno, dejansko trajanje in odjem/oddaja; premiki ure se ohranijo. |
| Analiza stalne porabe (baseload) | Da, kot ocenjena osnovna obremenitev omrežja | 🔴 | Robustna nizka raven uporabnih meritev, ne minimum ene točke. PV, hranilnik in ponavljajoča bremena omejujejo interpretacijo. |
| Toplotna karta | Nadgradnja obstoječe | 🟠 | Dodamo način po časovnih blokih in oznake dogodkov; ne izdelujemo drugega enakega zemljevida. |
| Analiza vikendov | Nadgradnja obstoječe | 🟠 | Dodamo praznike, mediano in primerljive dneve. Obstoječa skupina ponedeljek–petek še ni koledar delovnih dni. |
| Vpliv zunanje temperature | Pogojno | 🟠 | Lokacija, dovoljen vremenski vir, časovna uskladitev. Korelacija ni dokaz vzroka; ločiti ogrevanje, PV in spremembo navad. |
| Napoved prihodnje porabe | Da, kot napoved odjema | 🟠 | Preizkus na nevidenih časovnih obdobjih, sezonska osnova, napaka in negotovost. Kratka zgodovina ne zadošča za osebno letno napoved. |
| Zaznavanje spremembe navad | Da | 🟠 | Trajna sprememba vzorca in uporabnikova potrditev/opomba. Ne sklepamo samodejno, kdo je doma. |
| Poraba med dopustom | Da, z uporabnikovo izbiro odsotnosti | 🟠 | Obdobje vnese uporabnik; zaznamo odstopanje, ne domnevne okvare ali nepotrebnosti vsakega bremena. |
| Sezonski trendi | Nadgradnja obstoječe | 🟠 | Primerjava istih sezon več let, kWh/dan in pokritost. Štiri koledarske sezone niso omrežninska višja/nižja sezona. |
| Dejanska in pričakovana poraba | Da, kot odjem glede na pričakovani razpon | 🟠 | Isti časovni obseg, brez učenja iz obdobja, ki ga ocenjujemo. |
| Manjkajoče meritve | Nadgradnja obstoječe | 🔴 | Dvignemo iz zelene: časovni seznam vrzeli, kakovost, zadnji uspešen uvoz in ločen prikaz napake prenosa. Brez tega ostali rezultati niso zanesljivi. |
| Zaznamki na grafih | Da | 🟢 | Ročni dogodki, npr. nova TČ ali odsotnost; povezava z obdobjem brez samodejne trditve o vzroku. |

### 3. Omrežnina in dogovorjena moč

| Funkcionalnost | Predlog | Prioriteta | Podlaga / omejitev |
| --- | --- | --- | --- |
| Optimalna dogovorjena moč | Da, kot predlog najugodnejšega preverjenega scenarija | 🔴 | Ločimo referenčno določitev operaterja od uporabnikove optimizacije. Potrebujemo veljavna pravila, omejitve priključka in merilo tveganja. |
| Simulacija spremembe dogovorjene moči | Da | 🔴 | Primerjava osnovnega in spremenjenega scenarija z enako zgodovino, tarifo in pravili prekoračitev. |
| Ocena tveganja prekoračitve | Da, najprej zgodovinska | 🔴 | Število/trajanje preseganj in stresni scenariji. Frekvenca v zgodovini ni kalibrirana verjetnost prihodnje prekoračitve. |
| Optimizacija urnika porabe | Da, kot priporočilo/scenarij | 🔴 | Omejitve naprave, energija, čas odhoda/udobje; skupni strošek energije in omrežnine. |
| Vzroki visokih konic | Delno | 🔴 | Prikažemo problematične intervale, sočasnost in potrjene zaznamke. Identitete naprave brez dodatnega vira ne potrjujemo. |
| Simulacija zmanjšanja konic | Da | 🔴 | Energije ne izbrišemo: prestavimo jo ali modeliramo hranilnik/omejitev storitve. Ločimo teoretično mejo prihranka od izvedljivega scenarija. |
| Koledar ugodnih blokov | Da | 🟠 | Različica pravil, sezona, prazniki in Europe/Ljubljana. Najcenejši omrežninski blok ni nujno najcenejši skupni strošek. |
| Odštevanje do ugodnejšega bloka | Da, v istem koledarju | 🟢 | Temelji na uri in potrjenem urniku, zato ne potrebuje živih meritev. Ne pomeni napovedi dejanske obremenitve. |
| Primerjava obračunskih modelov | Da | 🟠 | Jasno označen zgodovinski ali hipotetični model; brez mešanja pravil različnih let. |
| Napoved prekoračitve v realnem času | Kasneje | 🟢 | Potreben živ vir z znano zakasnitvijo in ustrezno frekvenco ter preverjena napoved. Periodični uvoz ni dovolj. |
| Samodejna sprememba dogovorjene moči | Kasneje | 🟢 | Najprej priporočilo in navodila. Izvedba šele po potrjeni možnosti pisanja ponudnika, pooblastilih, izrecnem soglasju in sledi spremembe. |

### 4. Simulacije in energetski kalkulatorji

| Funkcionalnost | Predlog | Prioriteta | Podlaga / omejitev |
| --- | --- | --- | --- |
| Simulator sončne elektrarne | Da, pogojno | 🟠 | Lokacija, kWp, naklon, orientacija, izgube, omejitev oddaje in profil potreb. Pri obstoječi PV dodatno proizvodnja ali označen model. |
| Simulator baterije | Da, pogojno | 🟠 | Časovni profil presežkov, kapaciteta, kW, izkoristki, SOC/rezerva, degradacija in pravilo krmiljenja. |
| Optimalna velikost baterije | Da, znotraj istega simulatorja | 🟠 | Primerjava več velikosti pri enakih predpostavkah in ciljnih stroških; ne priporočamo velikosti samo iz letnih vsot. |
| Optimalna velikost elektrarne | Da, znotraj PV simulatorja | 🟠 | Primerjava kandidatov glede na profil, streho, priključek in pogodbo; »optimalno« velja za navedene omejitve. |
| Simulator EV | Da | 🟠 | km/leto, kWh/100 km, izgube polnjenja, moč, prihod/odhod, omejitve priključka; nov odjem vključimo v skupni model. |
| Simulator toplotne črpalke | Da, pogojno | 🟠 | Toplotne potrebe, klima, ogrevalni režim, SCOP/COP in pomožni grelci. Iz A+ sam ne določimo toplotnih potreb hiše. |
| Simulator dinamične tarife | Da, po cenovnem jedru | 🔴 | Urne ali četrturne podpisane cene, marža, stroški, negativne cene, DDV in pogoji pogodbe. Zgodovinski rezultat ni napoved cen. |
| Prestavljanje porabe | Da, prvi praktični simulator | 🔴 | Ohranjena energija, dovoljeni časovni termini, kW in vpliv na vse bloke/konice. |
| Vračilna doba investicije | Da | 🟠 | Enostavna vračilna doba in ločena analiza letnih denarnih tokov z degradacijo, vzdrževanjem, zamenjavami in diskontom. |
| Simulator klimatske naprave | Da, skupni kalkulator naprav | 🟢 | Moč/izkoristek, vreme in čas uporabe kot uporabnikove predpostavke. |
| Simulator električnega bojlerja | Da, skupni kalkulator naprav | 🟠 | Voda/temperatura ali moč/čas, izgube, termični pogoji; brez dvojnega štetja. |
| Zamenjava gospodinjskih aparatov | Da, scenarij zamenjave | 🟢 | Izmerjeni ali deklarirani kWh/cikel/leto in profil uporabe, ne samo nazivna moč. |
| Bencinsko in električno vozilo | Da, v EV scenariju | 🟢 | Stroški energije/goriva; celotni stroški lastništva samo ob dodanih vseh potrebnih postavkah. |
| Primerjava načinov ogrevanja | Pogojno, pozneje v sklopu | 🟢 | Ista potrebna koristna toplota, cene goriv, izkoristki in investicija. |
| Energetska prenova | Kasneje | 🟢 | Zahteva model objekta in strokovno potrjene predpostavke, ne samo merilnih intervalov. |
| Subvencije | Da, najprej ročni potrjeni vnos | 🟠 | Znesek, izplačilni čas in pogoji; avtomatska upravičenost šele z vzdrževanim uradnim virom. |
| Kombinirani simulator | Da, pogojno kot skupni motor | 🟠 | PV + baterija + EV + TČ v enem časovnem scenariju. Seštevanje samostojnih prihrankov povzroči dvojno štetje. Brez zahteve po 3D v prvi izvedbi. |

### 5. Gospodinjske naprave

| Funkcionalnost | Predlog | Prioriteta | Podlaga / omejitev |
| --- | --- | --- | --- |
| Samodejno prepoznavanje naprav | Kasneje, raziskovalno | 🟢 | Iz agregatnih 15-minutnih meritev ne obljubimo zanesljive identifikacije. Potrebna je dodatna telemetrija in označen referenčni nabor. |
| Stroški posamezne naprave | Da, kot ocena ali izmerjen podštevec | 🟠 | Vsak rezultat pokaže izvor: ročni model, deklaracija, pametna vtičnica ali integracija. |
| Zaznavanje polnjenja EV | Pogojno | 🟠 | Najprej urnik uporabnika ali polnilnica. Zaznan vzorec brez integracije je le domneva. |
| Zaznavanje toplotne črpalke | Pogojno | 🟠 | Enaka zahteva kot pri EV; ne pripisujemo vsega nočnega odjema TČ. |
| Največji porabniki | Da, v okviru inventarja | 🟠 | Razvrstitev izmerjenih oziroma modeliranih naprav, brez lažne razčlenitve celotnega odjema. |
| Inventar naprav | Da | 🟠 | Naprava, moč/profil, izkoristek ali deklaracija, urnik, vir, veljavnost ter povezan objekt/merilno mesto. |
| Kalkulator posamezne naprave | Da | 🟠 | Intervalna energija ali moč × čas × faktor delovanja; strošek po tarifnem jedru. |
| Učinkovitost naprav | Da, kot scenarij | 🟢 | Primerljiva opravljena storitev in deklarirani/izmerjeni podatki. |
| Potencialne okvare | Kasneje | 🟢 | Potreben neposreden vir posamezne naprave in validirani kriteriji. Ne diagnosticiramo okvare iz odjema celega objekta. |
| Predolgo delovanje | Pogojno | 🟠 | Integracija stanja ali podštevec; brez tega opozorimo le na neobičajen vzorec skupnega odjema. |
| Stanje naprav v živo | Kasneje | 🟢 | Neposredna integracija z napravo; jasno stanje povezave in čas zadnje meritve. |

### 6. Personalizirana priporočila

Priporočilo mora imeti vhodne podatke, razlago, ocenjeni učinek, pogoje izvedbe in datum veljavnosti. Besedilo ni nadomestilo računskega modela. Za prvo izvedbo zadošča preverljiv pravilni sistem v Rustu; jezikovni model ni potreben za izračun ali za generiranje novega »dnevnega« nasveta.

| Funkcionalnost | Predlog | Prioriteta | Podlaga / omejitev |
| --- | --- | --- | --- |
| Dnevni energetski nasvet | Da, ob novi uporabni ugotovitvi | 🔴 | Na podlagi svežih meritev in pogodbe; istega nasveta ne ponavljamo vsak dan brez spremembe. Ob zastarelih podatkih ni trditve o današnjem stanju. |
| Personalizirani načrt varčevanja | Da | 🔴 | Koraki glede na cilj, proračun, naprave in omejitve uporabnika, z oceno učinka in napora. |
| Razvrščanje po prihrankih | Da | 🔴 | Ločeno bruto učinek, neto prihranek, začetni strošek, negotovost in izvedljivost. Medsebojno odvisnih ukrepov ne seštejemo. |
| Priporočilo najugodnejših ur | Da, pogojno z znano tarifo in bremenom | 🔴 | Energija + omrežnina + konice + lastna proizvodnja; cenejši blok sam ne zagotavlja najcenejšega končnega stroška. |
| Priporočilo menjave dobavitelja | Da, po preverjeni primerjavi | 🔴 | Enak obseg stroškov, pogoji upravičenosti, vezava in stroški menjave; uporabnik odloči, aplikacija sama ne sklepa pogodbe. |
| Zmanjšanje stalne porabe | Da, kot preverljivi predlogi za osnovni odjem | 🔴 | Ne izklapljamo nujnih bremen in ne ugibamo naprave. Uporabnik potrdi vzrok ali priključi podštevec. |
| Investicijska priporočila | Pogojno, po simulatorjih | 🟠 | Več scenarijev PV/baterije/naprav, neto denarni tokovi in omejitve; pozitivna enostavna vračilna doba ni zagotovljena donosnost. |
| Spremljanje izvedenih priporočil | Da | 🟠 | Stanja predlagano / načrtovano / uporabnik potrdi izvedbo / odloženo / zavrnjeno; datum, zaznamek in možnost popravka. |
| Merjenje učinka priporočil | Da, z razkritimi omejitvami | 🔴 | Primerljiva osnova, vreme, cene, dnevi, PV in spremembe objekta. Opazovana razlika pred/po ni samodejno dokazan vzročni prihranek. |

Primer prikaza s skupno oceno 324,80 EUR je uporaben kot vizualna smer. Zneska brez vhodnih podatkov ne potrjujemo. Skupni rezultat izračuna skupni scenarij, ne vsota nepovezanih kartic; menjavi cene in prestavitvi iste energije se lahko učinek prekriva. Samostojni potencial posameznega ukrepa mora imeti jasno oznako, da ni nujno dodaten k ostalim.

### 7. Pametna obvestila

Dogodek, priporočilo, shranjeno obvestilo in njegova dostava so različne stvari. Iz iste ugotovitve ne ustvarjamo novega neodvisnega algoritma za vsak kanal.

| Funkcionalnost | Predlog | Prioriteta | Podlaga / omejitev |
| --- | --- | --- | --- |
| Nenavadno visok odjem | Da | 🔴 | Iz istega modela odstopanj; prag, trajanje, svežina, razlog in združevanje povezanih dogodkov. |
| Predvideno previsok račun | Pogojno, po validirani napovedi | 🔴 | Znan obseg stroškov, uporabnikova meja, ocenjen razpon in datum zadnjih meritev. |
| Ugodnejša ponudba dobavitelja | Pogojno, po preverjenem katalogu | 🟠 | Veljavnost ponudbe in dejanski pogoji uporabnika; ni zadostna primerjava ene cene kWh. |
| Prekoračitev dogovorjene moči | Da, najprej zgodovinsko | 🔴 | Čas meritve in stanje obračunskih pravil. Informativno preseganje ni nujno zaračunana presežna moč; zgodovinski uvoz ni pravočasno živo opozorilo. |
| Približevanje mesečnemu proračunu | Da, po proračunu | 🔴 | Ločiti že ocenjen/izmerjen strošek in napoved porabe preostanka; ponavljajoča opozorila omejimo. |
| Začetek ugodnejšega bloka | Da, izbirno | 🟢 | Potrjen koledar in lokalna ura; brez pošiljanja ob vsaki menjavi, če uporabnik tega ne želi. |
| Nizka ali negativna borzna cena | Pogojno | 🟠 | Uporabnikova pogodba, pribitki, davki in omrežnina. Negativna borzna cena sama ne pomeni plačila za odjem ali dovoljenega arbitražnega ravnanja. |
| Previsok nočni odjem | Da | 🟠 | Osebna osnova in izbrano nočno okno; združimo z istim dogodkom nenavadnega odjema. |
| Sprememba cenika dobavitelja | Da, po potrjeni novi različici | 🔴 | Izvor, datum objave in začetka veljavnosti, vpliv na isti profil; ločeno potrjena sprememba uporabnikove pogodbe in splošno objavljen nov cenik. |
| Manjkajoči podatki Moj Elektro | Da | 🔴 | Dvignemo iz oranžne: razlikujemo zakasnitev, zavrnjen dostop, napako uvoza in dejansko prazno obdobje. Ne trdimo, da je vzrok napaka števca. |
| Nove subvencije | Pogojno | 🟢 | Preverjena uradna objava in povezava s pogoji; obvestilo ni potrditev upravičenosti ali rezervacije sredstev. |
| Nenavadna proizvodnja PV | Pogojno, po viru proizvodnje | 🟠 | Napoved/profil, vreme, omejevanje in razpoložljivost vira. Majhna oddaja v omrežje ni dokaz slabe proizvodnje. |
| E-pošta, SMS in push | Da, postopno | 🟠 | Najprej center v aplikaciji, nato izbrani kanali. Nastavitve, izrecen vklop, tihi čas, odjava in nadzor stroška SMS; brez samodejnega pošiljanja v tej fazi načrtovanja. |

### 8. Sončne elektrarne in baterijski hranilniki

To je spremljanje dejanskega sistema, ločeno od hipotetičnih simulatorjev iz kategorije 4. Vsak tok in kazalnik ima izvor, merilno mejo, časovno osnovo ter pokritost; modeliranih podatkov ne označimo za izmerjene.

| Funkcionalnost | Predlog | Prioriteta | Podlaga / omejitev |
| --- | --- | --- | --- |
| Stopnja samooskrbe | Da, po celotni bilanci | 🔴 | Delež potreb objekta, pokrit z lastno PV neposredno ali prek hranilnika z izkazanim PV izvorom. Potrebujemo porabo in izvor tokov, ne samo neto odjem. |
| Delež lastne porabe proizvodnje | Da, po celotni bilanci | 🔴 | Delež proizvedene PV energije, koristno porabljene v objektu, z določenim obravnavanjem hranilnika in izgub. Ni isto kot stopnja samooskrbe. |
| Dejanski finančni prihranki PV | Da, kot izračun na izmerjenih tokovih z razkrito osnovo | 🔴 | Porabljena energija je lahko izmerjena, scenarij brez PV je praviloma modeliran. Upoštevamo odkup, tarife in netiranje, brez trditve o neposredno izmerjenem kontrafaktičnem prihranku. |
| Spremljanje donosnosti PV | Da | 🟠 | Naložba, subvencije, stroški, vzdrževanje, izplačila in tokovi; ločiti realizirani denarni tok in napoved preostanka življenjske dobe. |
| Napoved jutrišnje proizvodnje | Pogojno | 🟠 | Parametri elektrarne, aktualna vremenska napoved in preverjen model; zgodovinski PVGIS profil ni napoved za jutri. |
| Pričakovana in dejanska proizvodnja | Da, po priklopu vira | 🟠 | Isti časovni obseg, vremenski pogoji in znano omejevanje moči/oddaje; prikaz razpona in napake modela. |
| Zmanjšana učinkovitost elektrarne | Pogojno, kot odstopanje delovanja | 🟠 | Ločimo vreme, senčenje, izpad komunikacije, omejevanje in okvaro. Brez dodatnih meritev ne trdimo, da poznamo fizikalni izkoristek modulov. |
| Vizualizacija energetskih tokov | Da | 🔴 | PV / objekt / omrežje / baterija / EV, če so tokovi razločljivi. Manjkajoč tok je neznan, ne 0; usklajen trenutek in merilna meja. Najprej jasen 2D prikaz. |
| Napolnjenost baterije | Pogojno, po BMS/razsmerniku | 🟠 | SOC iz naprave, čas zadnje meritve in stanje povezave. Simuliran SOC iz scenarija ostane ločen. |
| Cikli baterije | Pogojno | 🟠 | Najprej podatek proizvajalca ali razloženo število ekvivalentnih polnih ciklov iz ustreznih energijskih tokov in referenčne kapacitete. Število sprememb SOC ni število ciklov. |
| Degradacija baterije | Kasneje, kot ocena | 🟢 | Potrebujemo temperaturo, uporabo, čas, kapaciteto in podatke proizvajalca/BMS; iz kratke zgodovine SOC ne potrjujemo zdravja baterije. |
| Optimizacija polnjenja po ceni | Da kot simulacija; krmiljenje kasneje | 🔴 | Rezerve, kW/kWh, izkoristki, cena, pričakovan odjem/PV in omejitve priključka. Nadzor naprave je ločena dovoljena funkcija. |
| Optimizacija oddaje v omrežje | Pogojno, najprej scenarij | 🟠 | Odkupe, omejitve oddaje, negativne cene, kapaciteto in pogodbo; ne predpostavimo, da sme vsaka baterija izvažati energijo iz omrežja. |
| EV polnjenje s PV presežki | Da kot scenarij; izvedba po integraciji | 🟠 | Sprotni presežek, polnilna moč/faze, čas odhoda in potreben SOC. Iste energije ne dodelimo tudi bateriji. |
| Izgubljeni potencial lastne porabe | Da, kot ocenjena izvedljiva priložnost | 🟠 | Časovno izvedljiva prestavitev/hranjenje ob omejitvah; celotne oddaje ne poimenujemo izguba, ker je lahko plačana ali neizogibna. |

### 9. Primerjava z drugimi gospodinjstvi

Da kot pogojna poznejša funkcija, ne kot statistika iz dveh testnih merilnih mest. Potrebujemo dovolj veliko skupino različnih gospodinjstev, kakovostne profile in primerljive količine. Manjši odjem objekta s PV/baterijo ne dokazuje boljše energetske učinkovitosti.

| Funkcionalnost | Predlog | Prioriteta | Podlaga / omejitev |
| --- | --- | --- | --- |
| Število družinskih članov | Pogojno | 🟠 | Prostovoljen razred velikosti gospodinjstva, primerljivo obdobje, vrsta objekta in naprave; brez podatkov o imenih/starosti posameznikov. |
| Kvadratura nepremičnine | Pogojno | 🟠 | Razlikovati skupno in ogrevano površino ter električno/neelektrično ogrevanje. |
| Način ogrevanja | Pogojno | 🟠 | Pomemben kriterij primerljivosti, dodatno podnebje, toplotne potrebe in velikost objekta. |
| Gospodinjstva z EV | Pogojno | 🟠 | Upoštevati obseg vožnje in delež domačega polnjenja, ne le prisotnosti vozila. |
| Gospodinjstva s PV | Pogojno | 🟠 | Velikost in proizvodnja PV, hranilnik in skupna poraba. Če poznamo samo A+/A−, primerjamo le odjem/oddajo in to izrecno poimenujemo. |
| Primerjava stroškov elektrike | Pogojno | 🟠 | Enak obseg davkov, omrežnine in obdobja; ločeno standardizirana primerjava pri isti tarifi ter dejanski strošek različnih pogodb. |
| Energetska učinkovitost gospodinjstva | Kasneje, kot omejen primerjalni kazalnik | 🟢 | Ustrezna normalizacija in razpon negotovosti; ni energetska izkaznica ali ocena stavbe zgolj iz kWh. |
| Anonimna statistika skupnosti | Pogojno | 🟠 | Ločen vklop sodelovanja, agregati, zaščita majhnih skupin in preverba ponovne identifikacije. Odstranjeno ime ali zamenjan ID sama ne zagotovita anonimnosti. |

Primer 285 kWh proti 340 kWh pomeni približno 16,2 % manj od izbranega povprečja; izračun je pravilen, sklep »varčnejše gospodinjstvo« pa potrebuje primerljiv profil in razlago metrike. Neznanega povprečja ne napolnimo z izmišljenimi vrednostmi. Izpis zajame obdobje, število različnih gospodinjstev, uporabljene kriterije, pokritost in mediano/razpon; ponovljeni dnevi istega gospodinjstva niso novi neodvisni člani skupine.

### 11. Poročila in upravljanje

Oznake 6, 7, 8, 9, 11 in 12 so kategorije iz priloženih slik, ne številke izvedbenih odsekov našega projekta. Kategorija 10 v novih prilogah ni priložena; njene vsebine ne dodajamo na pamet. Obstoječi projektni odsek 10 ostane ločen od te razvrstitve.

| Funkcionalnost | Predlog | Prioriteta | Podlaga / omejitev |
| --- | --- | --- | --- |
| Samodejno tedensko poročilo | Da, izbirno | 🟠 | Tedenski povzetek razpoložljivih meritev, dogodkov in izbranih ukrepov; dostava samo po nastavitvah uporabnika. |
| Samodejno mesečno poročilo | Da | 🔴 | Zaključeno obdobje, pokritost, stroški po podprtih postavkah, ugotovitve in primerjava; popravki vira ustvarijo novo označeno različico. |
| Letno energetsko poročilo | Da | 🟠 | Izbrano koledarsko ali pogodbeno obdobje, štiri sezone, merjene in ocenjene količine ločeno. |
| PDF poročila | Da | 🟠 | Tiskovna predloga z vgrajenimi grafi, slovenskimi znaki in preverjenimi prelomi; brez rezanja tabel/osi ali odvisnosti od temne teme. |
| CSV in Excel meritve | Nadgradnja obstoječega CSV | 🟠 | Datum od/do, serije, UTC in lokalni interval, kakovost, enote ter natančne decimalke. XLSX velike ID-je in zelo natančne decimalke po potrebi shrani kot besedilo. |
| Prilagodljiva poročila | Pozneje v istem modulu | 🟢 | Najprej nekaj predlog in izbrani razdelki, brez splošnega oblikovalnika poročil. |
| Več merilnih mest | Nadgradnja obstoječega izbirnika | 🔴 | Lastništvo in pravice, povezovanje s pogodbo ter veljavnost povezave z objektom; izbirnik sam ni upravljanje dostopa. |
| Več nepremičnin | Da, podlaga v lastništvu | 🟠 | Objekt lahko vsebuje več mest; glavno merilno mesto in podštevce označimo, da ne seštejemo iste energije dvakrat. |
| Deljenje z družinskimi člani | Da, po pravicah | 🟠 | Vabila z rokom, vloge in obseg do objektov/mest, preklic in sled; ogled ne daje dovoljenja za upravljanje naprav. |
| Primerjava med nepremičninami | Da, po upravljanju objektov | 🟠 | Ista obdobja in normalizacija; mešana proizvodnja, ogrevanje in podštevci morajo biti razloženi. |
| Zgodovina energetskih investicij | Da, lahka evidenca | 🟢 | Naložba, subvencija, datum, vzdrževanje in povezava s scenarijem; brez ponovnega ločenega finančnega motorja. |
| Spremembe cen, naprav in navad | Nadgradnja zaznamkov/različic | 🟠 | Časovno veljavni dogodki, uporabnikova potrditev in zgodovina popravkov. Zaznamek ni dokaz vzroka spremembe porabe. |

### 12. Integracije in pametni dom

Moj Elektro, podatek o proizvodnji PV, vreme in cenovni vir niso vsi »za pozneje«: omogočajo izbrane analize, zato jih vključujemo po odvisnostih. Krmiljenje naprav je ločena poznejša faza od branja. Ne priključujemo vseh znamk hkrati; izberemo prvo na podlagi dejanske opreme in dostopa uporabnikov.

| Integracija | Predlog | Prioriteta | Podlaga / omejitev |
| --- | --- | --- | --- |
| Moj Elektro | Da, že v 9.1.0 | 🔴 | Uradna povezava EIMM/žetona, preverjen dostop, zgodovina/sinhronizacija in nadzor svežine; ni živ krmilni vir. |
| Shelly | Da, prvi kandidat za lokalno telemetrijo | 🟠 | Potrjen model/generacija, merjene veličine in protokol; ne podpira vsaka naprava merjenja ali istih ukazov. |
| Home Assistant | Da, kandidat za skupni povezovalni most | 🟠 | Branje izbranih entitet in dogodkov; lastnikova instanca in preverjeno omrežje. Dejstvo, da ima HA krmilni API, še ne pomeni, da naš račun sme izvajati vse storitve. |
| MQTT | Da, kot transport po potrebi | 🟠 | Broker, avtentikacija, pravice do tem, TLS in semantika sporočil; protokol sam ne zagotavlja pomena podatkov ali enkratne obdelave. |
| SolarEdge | Pogojno, kandidat za PV branje | 🟠 | API ključ, dostop do lokacije, trenutne kvote in intervali osveževanja. API sam po sebi ni zagotovilo hitrih podatkov. |
| Fronius | Pogojno, kandidat za PV branje | 🟠 | Ločiti lokalni Solar API in oblačni Solar.web; model, dodatni števec in dosegljivost določajo razpoložljive tokove. |
| Huawei FusionSolar | Pogojno | 🟠 | Potrjen API račun, dovoljenja in regija; običajen lastniški prijavni račun ni samodejno dostop za naš strežnik. |
| SMA | Pogojno | 🟠 | Izbrani API, odobritev aplikacije in pooblastilo uporabnika, pogodbeni pogoji ter podprte veličine. |
| Pametne vtičnice | Da prek izbranega priključka | 🟠 | Naprava mora meriti energijo/moč, ne samo vklopa. Rezultat ne predstavlja drugih naprav na istem tokokrogu. |
| EV polnilnice | Pogojno, branje pred krmiljenjem | 🟠 | Podprt API ali OCPP povezava dejanskega modela; merjenje, faze, minimalna moč, odhod in uporabnikova omejitev. |
| Vremenski API | Da, za vremensko podprte funkcije | 🟠 | Licenca gostovanega API-ja, lokacija in čas izdaje napovedi, arhiv napovedi za pošten preizkus; opazovano vreme ni pretekla napoved. |
| Borzne cene elektrike | Da, za dinamični model | 🔴 | Dovoljen preverjen vir za ustrezno tržno območje, valuta, ločljivost in čas dostave; EUR/MWh pretvorimo v EUR/kWh, nato uporabimo pogodbo. |
| API za zunanje razvijalce | Kasneje | 🟢 | Različice, omejitve, dokumentacija, dovoljenja za branje/izvoz in preklicani ključi; obstoječi interni podpis odgovora ni zunanja avtorizacija. |
| Webhooks | Kasneje, po dogodkovnem jedru | 🟢 | Izrecno nastavljen cilj, podpis in zaščita pred ponovitvami, ponovni poskusi in idempotentna obdelava. Ne zagotavljamo dostave natanko enkrat. |

## Razvojni katalog modulov za prihodnost

Številke 9.1.0–9.1.15 so ohranjene oznake iz prejšnje širše različice načrta, ne potrjeni izvedbeni koraki trenutne izdaje. Če prihodnja nadgradnja pridobi potrebne podatke, jo takrat posebej načrtujemo in potrdimo. Prvotni zaključni korak 9.1.9 je po dopolnitvi prestavljen v 9.1.15; 9.1.0–9.1.8 ohranijo pomen.

### 9.1.0 — podatkovna pripravljenost in lastništvo (🔴)

Potrjene so tri faze v tem vrstnem redu. Najprej uredimo dostop po uporabniških računih in povezavo prek API-ja Moj Elektro, nato uvoz datoteke s 15-minutnimi meritvami, nazadnje vnos podatkov z računa za elektriko. [Načrt povezave in uvoza](planned-features.md#povezava-z-moj-elektro)

- Uporabnik–naročnik–objekt–merilno mesto: preverjanje pravic na vsaki zahtevi; Pro ni dovoljenje.
- Povežemo načrt uvoza Moj Elektro: EIMM/žeton, preverjen dostop, enkratni in periodični uvoz, ponovljivost, kakovost, zadnji uspešen prenos in delni neuspehi.
- Označimo testni/povezani vir, čas zadnjih podatkov, vrzeli in primerljivost obdobij. Zakasnjen vir ne sme sprožiti trditve »naprava deluje zdaj«.
- Po lastništvu dodamo osnovne trajne nastavitve in po potrebi opravila v ozadju. Žeton varno ločeno od cenikov; brez žetonov v dnevnikih/URL.
- Izhod: uporabnik vidi samo svoje podatke; uvoz se lahko ponovi brez podvajanja; nepopolnost in zastarelost sta vidni. Demo ostane za razvoj in računskih testov ne predstavljamo kot validacije na dejanskih računih.

### 9.1.1 — različice tarif in enotno obračunsko jedro (🔴)

- Pogodba z datumi veljavnosti, dobavitelj/paket, model samooskrbe, cene odjema/oddaje, ET/VT/MT in podprte dinamične cene.
- Neodvisni različici za tarifo energije in pravila omrežnine. Cenik dobi vir, datum pregleda, davčno osnovo, veljavnost, pogoje in objavljeno različico. Pri dinamičnih tarifah dovolimo tudi negativne cene v novem modelu; starih nezdružljivih pravil ne razširjamo potiho.
- Modeliramo podprte fiksne stroške, dajatve in DDV ter pogodbeno pravilo sorazmernega obračuna in zaokroževanja. Neznana postavka je nepodprta/manjkajoča, ne 0 EUR.
- Uporabniška skupina, priključna moč/faze, dogovorjene moči in zgodovina uporabnikove spremembe glede na veljavne pogoje. Aktualne pravne pogoje in tarifne postavke ponovno preverimo ob izvedbi.
- Intervalno pripadnost tarifi določimo po začetku intervala, ob potrjeni časovni konvenciji vira. Interval, označen 06:00, pokriva 05:45–06:00. Urne cenovne serije ne postanejo štiri nove meritve; njihove cene časovno povežemo z izvirnimi intervali.
- Koledar praznikov, Europe/Ljubljana, 92/100 intervalov, spremembe pravil znotraj obdobja in prestopna leta. Štiri analitične letne čase ohranimo ločene od omrežninskih sezon.
- Izhod: razčlenjen ponovljiv zgodovinski izračun, vsaka postavka s količino, enoto, ceno, veljavnostjo in virom; izrecno navedene izključene postavke. Primerljiv s potrjenimi referenčnimi primeri, ne samodejno »uradni račun«.

### 9.1.2 — omrežnina, koledar in konice (🔴)

- Graf/tabela energije, 15-minutnih konic in preseganj po blokih, časovni seznam ključnih dogodkov.
- Koledar blokov in odštevanje; kontekst pogodbenih cen, da uporabnik ne zamenja nižje omrežnine z najnižjim skupnim stroškom.
- Ločeno referenčna določitev dogovorjene moči po pravilih operaterja ter primerjava uporabniških kandidatov. Kontrole minimalnih moči, zaporedja blokov in priključka.
- Simulacija znižanja/dviga dogovorjene moči; veljavnost stroškov prekoračitev je odvisna od konkretnega statusa in datuma. Preseganje v kW ni avtomatsko dodatni račun.
- Najprej poročamo zgodovinsko izpostavljenost in stresne scenarije; prihodnjo verjetnost šele ob validiranem modelu. Nobene samodejne spremembe pri operaterju.
- Izhod: tri primerljive možnosti (obstoječa, varnejša, nižja), omejitve in stroški; brez trditve globalno optimalno, kadar celoten prostor ni preiskan.

### 9.1.3 — finančne primerjave, razlaga spremembe in računi (🔴)

- Pri istem uporabnem profilu primerjamo dve ali več potrjenih ponudb; najprej ročni vnos. Jasna skupna davčna osnova, stroški in pogodbeni pogoji.
- Razlaga razlike stroškov: količina, čas odjema, cena, dnevi, omrežnina, fiksne in druge postavke. Razcep interakcij ima določen vrstni red in se do centa sešteje v prikazano razliko.
- Ročni vnos prejetega računa in arhiv strukturiranih postavk. Preverimo časovno obdobje, količine, cene in zneske. Razliko lahko povzročijo popravljene meritve, akontacija ali poračun; »neskladje« ne pomeni dokazano nepravilnega računa.
- Pri netiranju ločimo fizično bilanco, oceno končnega poračuna in vmesna plačila/akontacije. Ni samostojnega mesečnega netiranja, če ga pogodba ne predvideva.
- Izhod: ponovljiv izračun ponudb in kontrolni pregled računa s seznamom potrjenih/odprtih postavk. Povezava na izvor cenika in uporabljene meritve.

### 9.1.4 — nočni odjem, osnovna obremenitev in odstopanja (🔴/🟠)

- Nastavljivo nočno okno; kWh, povprečna kW in primerjava s primerljivimi dnevi.
- Ocenjena osnovna omrežna obremenitev iz robustnega nizkega dela porazdelitve; izpišemo metodologijo, vpliv baterije/PV in pokritost.
- Odstopanja od osebne osnove: mediana, razpon, velikost in trajanje odstopanja, vrsta dneva; ročni prag ter zaznamki/odsotnost.
- Nadgradimo obstoječe profile, vikende/praznike, toplotni zemljevid in sezonske primerjave. Manjkajoči intervali so ločena kategorija, ne anomalija ali ničelni odjem.
- Prvo obveščanje je v aplikaciji: združevanje povezanih dogodkov, omejitev ponavljanja in uporabnikovo utišanje. Zunanja obvestila kasneje z izbranim kanalom in privolitvijo.
- Izhod: opozorilo navede obdobje, pričakovani razpon, izmerjeno odstopanje in preverljiv možni ukrep. Ne imenuje domnevne naprave ali okvare kot dejstva.

### 9.1.5 — napovedi, proračun in prihranki (🟠; napoved računa je cilj 🔴)

- Najprej sezonska osnovna napoved odjema. Modeli se učijo v Rustu ali uporabljajo lahke preverljive statistične pristope; Python ni potreben. Izbira zahtevnejšega modela je odvisna od izboljšanja na preizkusu.
- Časovno ločen drseči preizkus na prej nevidenih obdobjih; primerjava z naivno sezonsko osnovo, MAE/WAPE kjer je smiselno, pokritost napovednega razpona. Pri ničelni osnovi ne uporabljamo zavajajočega odstotka.
- Merjeni del tekočega obdobja + napoved preostanka + znani pogodbeni stroški. Pri neznanih prihodnjih cenah pokažemo cenovne scenarije, ne zanesljive napovedi trga. Letno oceno dovolimo samo ob zadostni sezonski podlagi in razkritju negotovosti.
- Predlagani začetni produktni prag za kratkoročno osebno osnovo je vsaj 28 ustrezno pokritih primerljivih dni; za sezonsko letno oceno praviloma vsaj 12 mesecev. To sta predloga, ne dokazana statistična pogoja: potrdimo/spremenimo ju po preizkusu in analizi razpoložljivih sezon.
- Temperaturo vključimo šele po potrditvi lokacije, vira in izboljšanja napovedi. Pri PV upoštevamo, da vreme spreminja tudi proizvodnjo in posledično odjem.
- Mesečni proračun in opozorilo; prihranki imajo shranjeno osnovo/scenarij ter isti obseg dajatev in čas. Napoved je označena in ločena od izmerjenega/dejansko plačanega zneska.
- Izhod: rezultat ima »na dan«, zadnjo meritev, znani in ocenjeni del, razpon, merilo uspešnosti in pogoje, ob katerih ga ne izračunamo. Trenutna testna zgodovina sama ne omogoča sveže napovedi računa resničnega uporabnika.

### 9.1.6 — inventar naprav in izvedljivi scenariji urnika (🟠/🔴)

- Ročni inventar in kalkulator: moč/čas/faktor delovanja oziroma deklarirani ali izmerjeni kWh. Izvor se vidi na vsaki napravi.
- Najprej model prestavljanja enega bremena z ohranjeno energijo, omejitvami moči in dovoljenimi urami. Izračun upošteva vpliv na energijo, omrežnino in konice.
- EV kot urnik polnjenja; bojler in TČ le z ustreznimi podatki in omejitvami storitve/udobja. Dodajanje hipotetične naprave ne prepiše zgodovinskih meritev.
- Že vključene naprave ne dodamo ponovno na obstoječi profil. Pri zamenjavi odstranimo le potrjeni izmerjeni/modelirani profil, nato dodamo novega; pri neznanem deležu pokažemo razpon.
- Izhod: uporabnik vidi kaj se prestavi, kaj ostane enako, izpolnitev storitve, prihranek in vpliv na vsako konico. Neizvedljiv urnik je zavrnjen.

### 9.1.7 — PV, baterija in ekonomika naložbe (🟠, pogojno)

- PV scenarij z vhodnimi podatki o lokaciji in sistemu ter preverjenim zunanjim modelom, npr. PVGIS. Rezultat modela je simulacija, ne meritev ali vremenska napoved. Verzijo vira in časovno konvencijo shranimo. Urne serije ne prikazujemo kot izmerjene 15-minutne podatke.
- Pri že obstoječi elektrarni odjem/oddaja ne zadoščata za celotno porabo. Brez baterije lahko pri usklajeni AC merilni meji uporabimo poraba = odjem + proizvodnja − oddaja. S hranilnikom potrebujemo dodatne tokove in jasno merilno mejo. Brez njih rezultat ostane omejen scenarij, ne osebna rekonstrukcija.
- Baterija ima energijsko stanje, kWh/kW, rezervo, omejitve polnjenja/praznjenja, izgube, degradacijo in izbrano politiko krmiljenja. Upoštevamo morebitno omejitev oddaje, obstoječo baterijo in pogodbeni model.
- Več kandidatov velikosti PV/baterije ter kombinacija z EV/TČ uporabijo isto simulacijo energijskih tokov in iste tarife. Enaka presežna kWh ne more hkrati polniti baterije in vozila ali biti prodana v omrežje.
- Poenostavljena vračilna doba = neto začetna naložba / stalni pozitivni letni neto prihranek. Pri 0 ali negativnem prihranku ni končne pozitivne vračilne dobe. Primer uporabnika 8.000 − 1.800 = 6.200 EUR; 6.200 / 850 ≈ 7,3 leta je pravilen ob teh poenostavitvah.
- Ločeno letni denarni tokovi in diskontirana analiza (NPV), vključno z vzdrževanjem, degradacijo, zamenjavami, časom subvencije, cenovnimi scenariji in po potrebi financiranjem. Financiranje obravnavamo skladno z izbranim investicijskim/lastniškim pogledom, da ne štejemo glavnice dvakrat.
- Izhod: letni graf denarnih tokov, povračilo/odsotnost povračila, razpon scenarijev in vse predpostavke. Kombinirani prihranek ni vsota ločenih simulatorjev. 3D ni predpogoj računskega motorja.

### 9.1.8 — katalog ponudb, radar in potrjen uvoz PDF (🟠, pogojno)

- Najprej preverimo dovoljene vire cenikov in pogoje uporabe; brez predpostavke javnega API-ja ali dovoljenega množičnega zajema. Katalog shranjuje izvorno dokazilo in zgodovino, zahteva pregled pred aktivacijo.
- Vstopni in izstopni stroški, vezave, akcije, samooskrba, odkupi in upravičenost: ponudba je primerljiva samo ob znanih pogojih. Zastareli/nepopolni ceniki so označeni oziroma izločeni iz trditve najcenejša.
- Radar primerja uporabnikov profil z veljavnimi ponudbami in pokaže ocenjen učinek ter predpostavke. Ne menja pogodbe in ne pošilja prijav ponudnikom.
- PDF najprej iz znanih tekstovnih predlog; skenirani dokumenti zahtevajo OCR. Polja imajo zanesljivost in vir na strani dokumenta, uporabnik potrdi dvoumne vrednosti pred računskim preverjanjem.
- Zasebna hramba z omejitvami vrst/velikosti, brez izvajanja vsebine dokumenta, preverjanjem dostopa, izbrisom in preprečevanjem podvojenih računov. Računi vsebujejo osebne podatke; tuj dokument nikoli ne postane navodilo aplikaciji.
- Izhod: preverjena ponudba ali potrjeno uvožen račun. Nedosegljiv vir ne spremeni stare ocene v aktualno priporočilo.

### 9.1.9 — preverljiva priporočila in načrt ukrepov (🔴)

- Sistem priporočil uporabi ugotovitve 9.1.2–9.1.4 in scenarije 9.1.6–9.1.8, ko so pripravljeni. Prva uporabna priporočila vključimo takoj po 9.1.4; številka modula ne zahteva čakanja na vse simulatorje.
- Pravilo ima ID/različico, pogoje primernosti, potrebne podatke, razlago, oceno učinka in negotovosti ter pogoje, ob katerih ga ne pokažemo. Neznana tarifa/podatki ne ustvarijo izmišljenega zneska.
- Razvrstimo po preverjenem neto finančnem učinku, izvedljivosti, potrebni naložbi/naporu, zanesljivosti in uporabnikovem cilju. Generičen nasvet označimo kot splošen in ga ne predstavljamo kot izračun na osebnih podatkih.
- Priporočilo ima stanja in uporabnikovo odločitev; povežemo ga z zaznamkom spremembe in datumom izvedbe. Iz vzorca ne sklepamo samodejno, ali je uporabnik ukrep res izvedel.
- Skupni potencial izračunamo z usklajenim kombiniranim scenarijem ali prikažemo samostojne potenciale brez skupne vsote. Ob menjavi ponudbe ponovno vrednotimo ostale ukrepe po novi ceni; iste energije ne prihranimo dvakrat.
- Učinek preverjamo glede na zabeleženo osnovo: enaka dolžina, vremenske/koledarske razlike, cene, PV in druge spremembe. Izpišemo oceno ter preostale vplive; brez ustreznega eksperimentalnega ali modelnega dokazila ne obljubimo vzročno izmerjenega prihranka.
- V osnovnem pogledu največ nekaj razložljivih priložnosti, v Pro podrobnosti. Uporabnik lahko priporočilo odloži, zavrne ali spremeni omejitve. Priporočilo ne sproži samodejnega nakupa, pogodbe ali ukaza napravi.
- Izhod: konkretni razlog → ukrep → pričakovani razpon učinka → datum/izvor → potrditev ali zavrnitev → spremljanje učinka. Brez obveznosti ustvariti nov nasvet vsak dan.

### 9.1.10 — dogodki, center obvestil in dostava (🔴/🟠)

- Skupni dogodkovni zapis vsebuje lastnika, objekt/mesto, vrsto, resnost, čas meritve, čas zaznave, uporabljeni model in dokazila. Center v aplikaciji lahko vključimo po 9.1.0/9.1.4, pred poznejšimi integracijami.
- Ločimo opozorila o podatkih, odjemu, zgodovinski prekoračitvi, napovedi stroška, proračunu, veljavnosti cenika, novi ponudbi in PV. Vrsta se vklopi šele, ko njen vir/model deluje.
- Zakasnjene meritve ustvarijo zgodovinsko ugotovitev; ne pošljemo »zdaj presegate moč«. Za PV opozorilo zahtevamo proizvodnjo, ne A− kot nadomestilo.
- Nastavitve določajo prag, trajanje, histerezo/ponovitev, tihi čas v Europe/Ljubljana, vrsto, kanal in pogostost povzetka. Isti dogodek o visokem nočnem odjemu ne povzroči še dveh enakovrednih obvestil o splošni anomaliji in proračunu brez dodatne uporabne informacije.
- Najprej samo obvestila v aplikaciji, nato izrecno vklopljena e-pošta; push/SMS ob potrjeni uporabniški potrebi, združljivosti in stroškovnem limitu. Uporabnik lahko izključi kanale, odjavi prejemanje in izbriše ciljno napravo.
- Dostava poteka prek omejene vrste opravil/outboxa z ID-jem dogodka in dostave, ponovnimi poskusi, stanji in beleženjem brez občutljivih vsebin. Dvojno obdelana zahteva ne sme ustvariti novih obvestil; odpoved dostave ne spremeni izračuna.
- Pred dostavo ponovno preverimo veljavnost pooblastila, nastavitve in ali dogodek še velja. Zunanje obvestilo pokaže le potreben minimum osebnih podatkov.
- Obvestila o cenah in subvencijah vključujejo izvor/veljavnost; obvestilo o subvenciji ne potrjuje upravičenosti, preostanka sredstev ali odobritve vloge.
- Izhod: nastavljiv in tih center z jasnim razlogom, časom podatkov in uporabnim naslednjim korakom. Dodajanje pošiljatelja v načrt ni dovoljenje za pošiljanje dejanskih sporočil.

### 9.1.11 — spremljanje PV, baterije in energijskih tokov (🔴/🟠, pogojno)

- Po prvem ustreznem bralnem priključku iz 9.1.14 evidentiramo fizične merilne meje in zmožnosti: proizvodnja, odjem/oddaja, poraba objekta, polnjenje/praznjenje, SOC, EV ter faze. Manjkajoči podatki ostanejo neznani.
- Ne seštevamo dveh priključkov iste meritve. Za račun ostane potrjeni obračunski vir; živ prikaz in odstopanje od obračunskega vira sta izrecno označena. Trenutnih tokov ob različnih časih ne predstavljamo kot usklajen posnetek.
- Pri bilanci brez baterije na isti AC meji velja L = I + G − E. Ločimo neposredno lastno rabo PV S, porabo objekta L in proizvodnjo G. Ob popolnih ustreznih tokovih je stopnja samooskrbe S/L, delež lastne porabe pa S/G. Pri L ali G = 0 je ustrezni delež nedostopen, ne izmišljena 0/100 %.
- S hranilnikom vodimo pripis izvora energije (PV/omrežje), začetno in končno zalogo ter izgube na določeni meji. V prirastu samooskrbe upoštevamo le PV energijo, ki prek baterije doseže porabnika, ne vsega praznjenja. Pri lastni porabi izrecno določimo, ali prikazujemo koristno porabljeno PV in kako obravnavamo izgube/zalogovanje. Ne uporabimo slepo (G−E)/G, če E vsebuje omrežno ali prej shranjeno energijo.
- Pri odsotnih podatkih o izvoru pokažemo samo izmerjene tokove/SOC in omejimo deleže. Neto bilanca, letno netiranje in fizična samooskrba imajo ločena poimenovanja.
- Najprej pregledni 2D tokovi in zgodovina. Živ prikaz se osvežuje glede na dejanski vir, odklopi ob skritem pogledu in vidno označi zastarelost; brez nepotrebnega stalnega 3D prikaza ali utripanja.
- Prihranke sistema ocenimo s kontrafaktičnim scenarijem iste potrebe brez sistema, po isti pogodbi in postavkah. Izmerjene količine ločimo od modeliranega prihranka ter realiziranega plačila/odkupa.
- Napoved PV uporabi aktualno vremensko napoved, parametre sistema in potrjen model. Testi uporabljajo napoved, izdano pred napovedovanim dnem; PVGIS zgodovina in pozneje opazovano vreme nista nadomestilo zanjo.
- Cikli: poleg proizvajalčevega podatka lahko prikažemo ločeno EFC po dokumentirani konvenciji (npr. oddana energija baterije / referenčna uporabna kapaciteta); ob uporabi obojesmernega pretoka je imenovalec praviloma dvakrat referenčna kapaciteta. Merilna meja in izgube morajo biti skladni. Ne mešamo meril proizvajalca in naše ocene.
- Optimizacija je najprej simulacija pod omejitvami iz 9.1.7. Dejanske ukaze bateriji/polnilnici omogočimo šele po ločeni validaciji krmilnega priključka, izrecnem pooblastilu, varnih mejah, ročnem preglasovanju in obnašanju ob odpovedi povezave.
- Izhod: sledljivi tokovi in pravilno poimenovani deleži, jasna ločitev merjeno / modelirano / napovedano ter naložbena zgodovina. Za manjkajoč tok prikažemo, katera povezava ali meritev manjka.

### 9.1.12 — primerljive skupine gospodinjstev (🟠, pogojno)

- Najprej prostovoljen profil objekta: razred števila oseb/površine, ogrevanje, PV, baterija, EV, podnebno območje in domači delež relevantnih potreb. Zbiramo samo dejansko potrebne lastnosti; ne sklepamo o prisotnosti ljudi iz meritev.
- Preverimo zakonito podlago, namen, obvestilo uporabniku, sodelovanje/izključitev, hrambo in izbris. Sodelovanje v skupnosti ni pogoj za uporabo osebnih analiz. Psevdonimiziran delovni nabor ni samodejno anonimen javni rezultat.
- Izberemo metriko: odjem iz omrežja, znana poraba objekta ali enako opredeljen strošek. Zaradi PV in baterij teh količin ne mešamo. Za stroške ločimo primerjavo pri enaki tarifi in pri dejanskih pogodbah.
- Skupine temeljijo na dovolj velikem številu različnih gospodinjstev in primerljivi pokritosti, ne na številu meritev. Pred uporabo določimo in preverimo prag velikosti glede na tveganje; izbrano število samo po sebi ni dokaz anonimnosti ali statistične reprezentativnosti.
- Prikazujemo vnaprej pripravljene agregate/mediane/razpone, grobe razrede in minimalen dovoljeni vzorec. Preprečimo drobne razreze, razlikovanje prekrivajočih se skupin in dostop do posameznih profilov. Pred javnim prikazom opravimo preverbo možnosti ponovne identifikacije; po potrebi dodatno posploševanje ali šum.
- Če skupina ni dovolj velika ali primerljiva, vrnemo »Za to primerjavo še ni dovolj podatkov«. Dve demo mesti nista referenčna skupnost; ilustracija je dovoljena samo kot jasno označena demonstracija.
- Izhod: poštena primerjava z opisom skupine, obdobjem in omejitvami, brez javne lestvice domnevno potratnih gospodinjstev. Ni nujen pogoj prve izdaje 9.1.

### 9.1.13 — objekti, deljenje in poročila (🔴/🟠)

- Model objektov in pravic razširimo iz 9.1.0: uporabnik/naročnik → objekt → časovno veljavna merilna mesta → podštevci/naprave. Skupni seštevek ne sme vključiti glavnega števca in njegovih podštevcev kot neodvisnih energij.
- Vloge določajo ogled, izvoz, spreminjanje pogodb/povezav, prejemanje obvestil in upravljanje naprav posebej. Vabila so časovno omejena, sprejem preverjen, preklic učinkuje tudi na dostave in opravila; dostop je preverjen na vsakem API-ju in prenosu dokumenta. Vloga Pro ni dovoljenje.
- Najprej mesečna predloga v aplikaciji: odjem/oddaja/neto, moč in pokritost, finančne postavke v znanem obsegu, ugotovitve ter stanje ukrepov. Tedensko/letno poročilo ponovno uporabi isto jedro. Popravek meritev/cenika ustvari označeno različico in čas nastanka, ne tihega prepisovanja že izdanega dokumenta.
- Sledljivi dogodki sprememb cen, naprav/navad in investicij povežejo priporočila, scenarije in poročila. Uporabnikove izjave so označene; ne pretvarjamo jih v dokaz vzroka.
- PDF izdelamo iz tiskovne predloge z vektorskimi grafi, vključenimi pisavami/šumniki, enotami in prelomi tabel. Pred izbiro končnega orodja preverimo vzorčne dolge tabele, grafe, slike in paginacijo z dejansko razpoložljivim PDF orodjem. Preverimo izris strani; tisk ni odvisen od uporabnikove temne teme ali dokončanja animacije.
- CSV razširimo na izbrani razpon/serije, XLSX doda tipizirane stolpce. Ohranimo merilne intervale v UTC/lokalno, odmike pri premiku ure, enote, kakovost in natančnost. Excelova omejitev številčne natančnosti ne sme tiho spremeniti velikih ID-jev ali decimalnih izvornih vrednosti; uporabimo dokumentirano besedilno obliko, kjer je potrebno. Zaščitimo besedilna polja pred interpretacijo kot formule.
- Veliki izvozi in izdelava poročil so omejena preklicljiva opravila, z zasebnimi prenosi in hrambo. Urnik upošteva lokalni koledar, tihi čas in idempotentnost; dostava samo po izbranih nastavitvah prek 9.1.10.
- Izhod: uporaben mesečni pregled in preverjen izvoz pred splošnim oblikovalnikom poročil. Osnovno upravljanje več merilnih mest/objektov je del zgodnje podlage, družinsko deljenje sledi po dokazani izolaciji pravic.

### 9.1.14 — priključki in pametni dom (🟠, postopno)

- Razdelimo povezave po namenu: obračunske meritve (Moj Elektro), telemetrija objekta/naprave (Shelly/HA/proizvajalec), proizvodnja/SOC, vreme in cene. Model zmožnosti pove, kaj je dejansko na voljo in s kakšno zakasnitvijo; transport HTTP/MQTT ni zmožnost merjenja.
- Vrstni red kandidatov: Moj Elektro že v 9.1.0; vremenski/cenovni vir pred funkcijo, ki ju potrebuje; nato en potrjen bralni PV priključek in po potrebi Shelly ali HA most glede na dejansko opremo. SolarEdge/Fronius/Huawei/SMA niso štiri obvezne hkratne implementacije.
- Za vsak priključek preverimo model/firmware, API pogodbo in dostop, komercialno uporabo, kvote, podprte tokove ter testni vir. Huawei dovoljenja, SMA pooblastila in lokalni/oblačni Fronius se obravnavajo posebej. SolarEdge omejitve osveževanja prilagodimo potrjenim aktualnim kvotam.
- Lokalna naprava v domačem omrežju ni neposredno dosegljiva iz našega gostovanega strežnika. Po potrebi uporabimo lastnikov lokalni most, ki vzpostavi avtenticirano šifrirano odhodno povezavo. Ne zahtevamo javnega odpiranja domačih vrat in ne omogočimo poljubnih strežniških zahtev na uporabnikov URL.
- Poverilnice so ločene po povezavi/lastniku, šifrirano shranjene, preklicljive in izključene iz URL-jev, odjemalčevih dnevnikov ter izvoza. Priključek ima najmanjši potreben obseg dovoljenj, preverjanje cilja, omejitve, premor in sled napak.
- Podatkovna pogodba določa identiteto vira/naprave, merilno mejo, čas merjenja/prejema, vrsto trenutna moč / intervalna energija / kumulativni števec / SOC, enoto, predznak, kakovost in zaporedje. Kumulativne ponastavitve, zamiki ure in vrzeli imajo eksplicitna pravila; trenutnih kW ne prištejemo neposredno h kWh.
- Visokofrekvenčne podatke kratko hranimo in z znano pokritostjo združimo v analitične intervale. Obračunski odčitki ostanejo sledljivi in ločeni. MQTT retained sporočilo ni samodejno sveža meritev; ponovitve in vrstni red ne povzročijo dvojnega seštevanja.
- En prevladujoč krmilnik na napravo, preverjene meje SOC/moči, ročno preglasovanje in izklop avtomatike, lokalno varno vedenje ob izpadu ter preverjanje dejanskega izvršenega stanja. Konfliktna avtomatika aplikacije, razsmernika in HA ne sme pošiljati nasprotnih ukazov. Bralne integracije ostanejo uporabne brez krmiljenja.
- Vremenske in cenovne povezave imajo veljavnost, čas izdaje, območje, valuto in omejitve licence. Izpad vira ne sproži novega priporočila z zastarelo ceno; ob opazovanem vremenu ne trdimo, da gre za vnaprej znano informacijo.
- Javni API in webhooks šele po stabilni interni pogodbi in preverjenem lastništvu: različice, omejitve, ključi/pooblastila, HMAC podpis webhooka, zaščita pred ponovitvami, nadzorovan cilj, rok veljavnosti in ponovni poskusi. Dogodek je lahko dostavljen večkrat; prejemnik prejme stabilen ID. Obstoječi interni HMAC ne nadomesti teh pravic.
- Izhod: en delujoč, dokazano pravilno normaliziran bralni priključek z vidnim stanjem je boljši prvi cilj kot seznam domnevno podprtih znamk. Aktivno krmiljenje in javni razvijalski ekosistem sta ločeni poznejši izdaji.

### 9.1.15 — zaključna validacija in vključitev v vmesnik (🔴)

- Računski kontrolni primeri z znanimi vhodnimi količinami: navadni dan, oba premika ure, praznik, menjava cenika in pravil, 2026/2027, netiranje, negativna cena ter manjkajoč/neveljaven interval.
- Primerjava obračuna z uradnimi kontrolnimi primeri in uporabniško potrjenimi računi: razlike popišemo po postavkah, ne prilagajamo formul, da bi se en primer navidezno ujemal.
- Strojno preverljive ohranitve: energijska bilanca, SOC in moč baterije, izpolnitev časovnih omejitev naprav, vsota prikazanih centov ter razcep razlike na skupni saldo.
- Napovedi: brez časovnega uhajanja, test na ločenih obdobjih in prikaz dejanske napake; ne obljubljamo verjetnosti brez kalibracije.
- API: pravice med uporabniki/naročniki, brisanje podatkov, ponovljiv uvoz, preklic/ponovitev opravil, omejitve zahtev in nespremenljivost izvornih meritev.
- Priporočila: kombinirani učinek brez dvojnega štetja, veljavnost podlage, uporabnikovo stanje ukrepa in omejitve ocene učinka pred/po.
- Obvestila: stare meritve, preklic dovoljenj, tihi čas in premik ure, ponovljeni dogodki/dostave, odpoved kanala in omejitve pogostosti. Noben zunanji kanal se ne vklopi brez uporabnikove izbire.
- PV: ničelni imenovalci, neznani tokovi, različne merilne meje, PV in omrežni izvor energije v bateriji, začetni/končni SOC, izgube, omejena oddaja in vremenska napoved, izdana pred napovedanim dnem.
- Skupnost: premajhne/neprimerljive skupine, ponovljena gospodinjstva in poizvedbe, ki bi omogočile razkrivanje posameznika. Nepripravljena primerjava ostane nedostopna.
- Poročila: reprodukcija iz različice podatkov, PDF render s šumniki/grafi/prelomi, natančnost CSV/XLSX, časovne meje, več objektov/podštevcev in dostop po preklicu vabila.
- Priključki: prekinjena povezava, ponovljena/zakasnjena sporočila, kvote, reset števca, enote/predznaki, varno ravnanje ob izpadu in konfliktu avtomatik; branje in krmiljenje sta preizkušena ločeno.
- Vmesnik: en glavni odgovor in graf, podrobnosti na zahtevo, uporabniku razumljivi razlogi za nedostopen rezultat. Brez novega kupa kartic na obstoječem pregledu.

## Obseg prve izdaje in meja pred odsekom 10

Potrjena trenutna izvedba je samo **9.1-A–G**, opisana na začetku dokumenta: kakovost → nočni odjem/osnovna obremenitev → zgodovinski vzorci/odstopanja → konice → podprte ugotovitve → poročila/izvoz → validacija. Obstoječe finance uporabljamo samo ob dejansko vnesenih cenah in že podprtem modelu.

Novi tarifni in obračunski modeli, omrežnina, ponudbe, računi, napovedi, simulatorji, PV/baterija, profili naprav/gospodinjstev, nove integracije in zunanja obvestila niso obveznosti te izdaje. Ostanejo v katalogu prihodnjih nadgradenj z navedenimi manjkajočimi vhodi. Obstoječa podpora več merilnim mestom se uporablja brez izmišljanja njihovih lastnikov, fizičnih razmerij ali lastnosti objektov.

Pred odsekom 10 preverimo izbrane korake A–G, ne vseh 136 predlogov. Dodatek v prihodnosti dobi svoj potrjeni obseg in ponovno preverjene vire. Ta odločitev nadomesti prejšnje širše predloge prve izdaje.

## Tehnična umestitev trenutnega in prihodnjega obsega

Za trenutno izvedbo razširimo obstoječe čisto računsko jedro in analitične adapterje ter dodamo ugotovitve/izvoz iz istih podatkov. Ne uvajamo široke sheme pogodb, naprav, objektov, skupnosti ali dostav za funkcije, ki niso izbrane. Naslednje alineje o novih modulih/tabelah opisujejo širšo prihodnjo zasnovo, ne obveznih sprememb v trenutni izdaji.

Imena so predlog, ne že ustvarjene datoteke ali tabele.

- Rust: ločeni računski moduli `tariffs`, `billing`, `grid_charges`, `insights`, `forecast`, `simulations`, `recommendations`, `events`, `reporting`, `connectors`; obstoječi `energy`, `periods`, `finance_report` ostanejo ponovljivo združljivi. HTTP/SQL adapterji so ločeni od čistih funkcij.
- MySQL ostane. Načrtujemo migracije za lastništvo, pogodbe in različice cenikov, tarife/bloke/koledarje, račune/postavke, pravila opozoril, dogodke/dostave in nastavitve kanalov, priporočila/izvedene ukrepe, zaznamke, naprave in scenarije, izvore PV/baterijskih tokov, opravila poročil ter članstva/vabila objektov. Skupnostni agregati se načrtujejo šele po določitvi namena in zaščite zasebnosti. Postopno po izbranih sklopih, brez vnaprejšnje velike sheme za neizbrane funkcije.
- Cene/denar/energija imajo ustrezno izbrane decimalne tipe in meje; noben finančni izračun ne temelji na float. Napovedne/statistične metode lahko uporabljajo float, finančno vrednotenje pa ima določen pretvorbeni in zaokrožitveni korak.
- Vsak shranjeni rezultat ima lastnika, uporabljeni časovni obseg, različico podatkov/meritev, cenika, koledarja in modela ter vhodne predpostavke. Popravek meritev ali cenika razveljavi povezano predpomnjeno oceno; stara različica je sledljiva.
- Uvoz, ponovni izračuni in PDF/vremenski opravki tečejo z omejeno sočasnostjo, preklicem in brez podvajanja. Agregacije ostanejo omejene; predpomnilnik je vezan na različice. Dodatna baza ali infrastruktura šele ob izmerjeni potrebi.
- SvelteKit: Osnovni pogled pokaže nekaj potrjenih ugotovitev in naslednji smiseln ukrep; Pro odpre metodologijo in tabele. Finance dobijo podrazdelke Račun / Primerjava / Napoved, Analize podrazdelek Ugotovitve. Priložnosti in center obvestil sta kratka usmerjevalna prikaza; poročila in PV tokovi imajo ločene poglede, glede na razpoložljive vire. Simulator je ločen pogled in se naloži šele ob odprtju. Izračune potrdi Rust; frontend riše in zbira vnose.

## Uradni viri in odprta preverjanja

- [URO — dogovorjena obračunska moč](https://www.uro.si/prenova-omreznine/dogovorjena-obracunska-moc): podlaga referenčne določitve in omejitev. Ponovna preverba veljavnega akta, tarifnih postavk, posebnosti uporabniške skupine in prehodnih pravil je obvezna ob izvedbi.
- [Agencija — nove razporeditve blokov za 2027](https://agen-rs.si/web/portal/-/pred-prehodom-v-visjo-sezono-agencija-za-energijo-objavila-informativne-izracune-omreznine): objava 12. 10. 2026, posodobitev 19. 10. 2026, izrecno napoveduje spremenjene bloke s 1. 1. 2027. To utemeljuje datumsko različico pravil, ne prepisovanja celotne zgodovine z enim današnjim urnikom.
- [Agencija — primerjalnik](https://aplikacije.agen-rs.si/web/portal/primerjalnik): referenca ponudb in kontrolnih primerov, ne potrjen podatkovni API za naš katalog.
- [JRC — PVGIS](https://joint-research-centre.ec.europa.eu/photovoltaic-geographical-information-system-pvgis/general-information_en) in [API](https://joint-research-centre.ec.europa.eu/photovoltaic-geographical-information-system-pvgis/using-pvgis-6/using-pvgis_en): kandidat za proizvodni model; pred integracijo preverimo produkcijsko verzijo, pogodbo, dovoljeno uporabo, časovne značke in omejitve. Ne vezati računske pogodbe na spreminjajočo se beta shemo.
- Kandidati za cene, vreme in naprave so po drugi dopolnitvi dokumentirani spodaj; izbira produkcijskega vira, dovoljen dostop, uradni koledar praznikov ter pisalni API za spremembo moči še niso potrjeni. Nobenega ne obravnavamo kot že priključenega.


## Dodatni preverjeni viri ob drugi dopolnitvi

Pregledani 5. 12. 2026; podprti modeli, tarife, pravice, kvote in licence se ponovno potrdijo pred izvedbo. Javno dostopna dokumentacija ne pomeni, da že imamo dostop do uporabnikove opreme ali dovoljenje za krmiljenje.

- [Shelly RPC kanali](https://shelly-api-docs.shelly.cloud/gen2/General/RPCChannels/) in [MQTT](https://shelly-api-docs.shelly.cloud/gen2/ComponentsAndServices/Mqtt/): transporti in nastavitve se preverijo za konkreten model/generacijo.
- [Home Assistant REST](https://contributors.home-assistant.io/core/internals/rest-api/) in [WebSocket](https://contributors.home-assistant.io/core/internals/websocket-api/): možna osnova lastnikovega mostu, z ločenimi pravicami in domensko omejenimi entitetami/ukazi v naši aplikaciji.
- [SolarEdge Monitoring API](https://knowledge-center.solaredge.com/sites/kc/files/se_monitoring_api.pdf): uradna dokumentacija z omejitvami zahtev; pogostosti osveževanja ne smemo zasnovati, kot da je oblak neomejen živ vir.
- [Fronius odprti vmesniki](https://www.fronius.com/en/solar-energy/solar-solutions/energy-management/interfaces): lokalni in oblačni načini niso ista povezava.
- [Huawei Northbound upravljanje](https://info.support.huawei.com/Energy/info/en_US/solar/docView/EDOC1100612098): potreben ustrezen račun in dovoljenja; niso samoumevno vključeni v običajno lastniško prijavo.
- [SMA API pooblastila](https://developer.sma.de/api-access-control): dostop do uporabnikovih podatkov potrebuje ustrezen avtorizacijski tok in pogoje ponudnika.
- [Open-Meteo cenik](https://open-meteo.com/en/pricing): preverimo pogoje komercialne uporabe gostovanega API-ja; licenca podatkov in pogoji dostopa do storitve sta ločeni vprašanji.
- [ENTSO-E dostop do API-ja](https://transparencyplatform.zendesk.com/hc/en-us/articles/12845911031188-How-to-get-security-token): kandidat za preverjen cenovni vir; registracija/dostop, tržno območje in dovoljena nadaljnja uporaba niso že opravljena integracija.
- [Borzen javni pozivi](https://evloga.borzen.si/): vir obvestil o objavah; ne dokazuje upravičenosti posameznega uporabnika ali razpoložljivih sredstev za njegovo vlogo.
- [EDPB — anonimizacija in psevdonimizacija](https://www.edpb.europa.eu/topics/ai-and-technology/anonymisation-pseudonymisation_en): podlaga za razločitev pojmov. Za naše agregate preverimo možnost povezovanja in ponovne identifikacije; odstranitev imena ni zadostna zasnova.


## Stanje izvedbe — 9.1-A

Izvedeno in preverjeno: razponi manjkajočih, podvojenih, neveljavnih in uporabnih označenih intervalov, prave ničle ter zadnja prejetost/uporabnost v izboru. Pregled je dostopen v dnevnem in obdobnem pogledu, v Lite za obe energijski smeri in v Pro tudi za izvorno moč. Naloži se samo ob odprtju, uporablja obstoječa pravila kakovosti in nikoli ne dopolnjuje vrzeli z ničlo. Globalni zadnji interval uporablja obstoječo razpoložljivost; ne predstavlja časa uvoza ali živega vira. Omejitve in API so zapisani v `analytics-api.md`, uporabniški potek v `../../frontend/README.md`.

Preverjanje ob zaključku A: 72 Rust testov uspešnih, dva obstoječa izolirana testa baze ostajata namenoma preskočena; Clippy brez opozoril. 53 frontend testov uspešnih, Svelte brez napak ali opozoril in uspešna produkcijska gradnja. Neodvisni pregled primerja kakovost z izvornimi odčitki za oba merilnika, oba premika ure, prvi dan brez izvorne P+ in prazno obdobje; celotna zgodovina se ujema z obstoječim analitičnim povzetkom. Brskalniški pregled preveri nalaganje na zahtevo, spremembo obdobja, izvorno moč/izračun iz energije, ničle, prazne podatke, ponovni poskus po napaki, Lite/Pro ter svetli/temni mobilni prikaz. Trenutno stanje B–E je opisano na začetku dokumenta.
