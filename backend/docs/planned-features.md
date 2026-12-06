# Dogovorjene dopolnitve elektrarna.si

Zapis 1. decembra 2026 dopolnjuje načrt energetskih izračunov, grafov, financ, letnih časov in osnovnega ter Pro pogleda.

## Glavna produktna usmeritev

Uporabnik je določil: **največja konkurenčna prednost elektrarna.si mora biti preoblikovanje energetskih podatkov v konkretne finančne odločitve.**

Pri izbiri funkcij in oblikovanju prikazov sledimo poti: podatek → razumljiva ugotovitev → izvedljiv ukrep → finančni učinek z razkritimi predpostavkami. Prednost dobijo funkcije, ki uporabniku pomagajo izbrati smiseln ukrep in razumeti njegov učinek na stroške. Grafi in analize to odločitev podpirajo.

Finančne učinke prikažemo samo ob razpoložljivih in potrjenih vhodih. Če cen ali drugih potrebnih podatkov ni, pojasnimo omejitev in pokažemo podprto energijsko ugotovitev. Ocenjeni prihranki ostanejo ločeni od dejanskih plačil, medsebojno odvisnih ukrepov pa ne seštevamo brez skupnega scenarija. Ta usmeritev ne spreminja dogovorjenega obsega trenutne izvedbe 9.1.

## Neto odjem

Neto odjem je prevzeta energija iz omrežja minus oddana energija v omrežje. Pozitivno pomeni presežek odjema, negativno presežek oddaje, ničla izenačeni količini. To je energijski podatek v kWh, ločen od celotne porabe objekta in finančnega rezultata. Jedro ga že računa na skupnih uporabnih intervalih; vmesnik ga izrecno poimenuje in razloži.

## Povezava z Moj Elektro

Potrjen predlog uporabniškega poteka: uporabnik vnese API žeton, identifikator EIMM in začetni ter končni datum. Rust strežnik preveri dostop in prenese odčitke v lokalno bazo. Uporabnik vidi stanje, napredek, zadnji uspešen prenos in morebitno napako. Pregledi in grafi uporabljajo lokalno shranjene podatke.

Uradna [OpenAPI specifikacija](https://docs.informatika.si/mojelektro/api/mojelektro-openapi.yaml) določa `/meter-readings` s parametri `usagePoint`, `startTime`, `endTime`, `option` in avtentikacijo `X-API-TOKEN`. API podpira tudi kataloga `/reading-type` in `/reading-qualities`, ki ju potrebujemo za potrditev registrov in pravil kakovosti. Specifikacija sama ne zagotavlja dostopa vsakega žetona do vsakega mesta, razpoložljive zgodovine ali posebnih omejitev zahtev.

Uvoz meritev sam po sebi ne zagotavlja podatkov o celotni proizvodnji, porabi naprav ali pogodbenih cenah. Te vhodne podatke preverimo in dodamo glede na vir ter pogodbo.

Izvedba integracije sledi posebej, po analitičnem API-ju in ureditvi dostopnih pravic. Ta zapis ni navedba že delujočega prenosa. Trenutna testna baza ostaja vir za razvoj.

Predvidene naloge:

- Lastništvo povezave, merilnega mesta in opravil uvoza se veže na prijavljenega uporabnika oziroma naročnika. Veljavnost dostopa do EIMM preveri tudi ponudnikov API.
- Žeton gre v telo zahteve do našega strežnika, nato v ponudnikovo glavo `X-API-TOKEN`. Ne zapisujemo ga v URL, lokalno shrambo brskalnika, poročila ali dnevnike.
- Za redno sinhronizacijo se žeton hrani šifrirano na strežniku, s ključem ločenim od baze. HMAC podpis ni nadomestilo za šifriranje. Za enkratni uvoz lahko pripravimo uporabo brez trajnega shranjevanja žetona.
- Strežniški naslov ponudnika je nadzorovana konfiguracija. Uporabnik ne določa poljubnega ciljnega URL-ja.
- Daljša obdobja se prenašajo v omejenih kosih, v ozadju. Velikost in pogostost prilagodimo potrjenim omejitvam ponudnika; ob napakah ohranimo napredek.
- Uporabimo evidenco `uvozi` ter določimo stanja opravila, lastništvo, ponovne poskuse in preklic. Pri 401/403 uporabniku pojasnimo težavo z dostopom; pri začasnih napakah upoštevamo omejitve in ponudnikov čas ponovnega poskusa, če je na voljo.
- Ponavljanje uvoza ne podvaja intervalov. Za naknadno popravljene odčitke določimo politiko posodabljanja in sledljivost izvora ter kakovosti.
- Preverimo časovne meje ponudnikove poizvedbe na majhnem vzorcu; naša pogodba uporablja konec intervala in izbiro `(začetek, konec]` v UTC.
- Po uvozu osvežimo razpoložljivo obdobje, pokritost, povzetke in grafe. Omogočimo naknadno dopolnitev manjkajočih podatkov in kasneje redno sinhronizacijo.

Razdelek za povezavo naj bo poimenovan »Poveži Moj Elektro«, izvedba prenosa pa »Uvozi meritve«. Vnos EIMM in žetona sam po sebi še ne pomeni uspešne povezave. Uspeh pokažemo po preverjenem dostopu in potrjenem rezultatu uvoza. Petnajstminutna ločljivost ne pomeni podatkov v živo.

## Predlog odseka 9.1

Pregled enajstih priloženih kategorij s skupno 136 vrsticami predlogov in integracij, njihovo vrednotenje in odvisnosti so zapisani v [načrtu odseka 9.1](section-9-1-plan.md). Tretja različica z dne 5. 12. 2026 po uporabnikovi odločitvi omejuje trenutno izvedbo na korake 9.1-A–G, ki uporabljajo obstoječe meritve: kakovost, nočni odjem, osnovno obremenitev, zgodovinska odstopanja, konice, ugotovitve in poročila/izvoz. Obstoječe finance ostanejo vezane na dejansko vnesene cene. Predlogi z manjkajočimi podatki so ohranjeni samo za prihodnje nadgradnje. Izvedeni in preverjeni so koraki 9.1-A (kakovost in razpoložljivost), 9.1-B (nočni odjem in ocenjena osnovna omrežna obremenitev), 9.1-C (zgodovinski vzorci in odstopanja), 9.1-D (konice in trajanje obremenitve), 9.1-E (preverljive ugotovitve), 9.1-F (poročila in izvoz) in 9.1-G (skupna računska in prikazna validacija). Potrjeni trenutni obseg 9.1-A–G je zaključen. Stanje: 6. 12. 2026.


Pred nadaljevanjem 9.1-C je bila 6. 12. 2026 po uporabnikovi potrditvi izvedena prenova pregledov: dve glavni energijski količini z razlago razlike, razumljivo stanje meritev, koledarska navigacija po dnevih, intervalni stolpci/stopničasta moč in obstojna izbira intervala z dotikom ter tipkovnico. Obstoječe analize, obe temi in globini Lite/Pro ostanejo dostopne. Podrobnosti preverjanja so v `../../frontend/README.md`; računski obseg A–G je nespremenjen.

Izvedeni C primerja iste lokalne ure/dneve tedna z osmimi predhodnimi tedni, z najmanj štirimi popolnimi zgodovinskimi dnevi in razkritimi pragovi mediane/IQR. Doda ponavljajoča se odstopanja, pošteno dnevno primerjavo vikendov, oznake odstopanj na toplotnem zemljevidu ter primerjavo istega letnega časa med leti. Nepopolni podatki nimajo celotne razlike; iz zgodovine ne ugibamo naprav, vzrokov ali finančnih prihrankov. Izvedeni D nadgradi obstoječo krivuljo trajanja z največjimi 15-minutnimi obremenitvami, opaženimi zaporedji strogo nad analitičnim pragom in njihovim trajanjem/energijo. Uporablja samo obstoječe meritve; vrzeli ne povezujejo zaporedij in prag ni dogovorjena moč. Izvedeni E pripravi nekaj sledljivih ugotovitev iz A–D, z obdobjem, pokritostjo, količinami in naslednjim korakom. Prazni podatki ali nezadostna osnova ustvarijo pojasnilo omejitve, ne izmišljenega rezultata. Podrobnost ohrani potrjeno obdobje, smer in analitične nastavitve. Prikaz ne ugiba naprav, vzrokov ali prihrankov. Izvedeni F doda mesečna/letna poročila, ločeno primerjavo obstoječih merilnih mest ter CSV/PDF/XLSX iz istega podpisanega 30-minutnega posnetka. Izvorni CSV je omejen na 31 dni in je ločeno novo branje. Poročila ne dodajajo finančnih ocen, trajne hrambe ali dostave. Izvedeni G doda ponovljivo skupno validacijo, neodvisen pregled dejanskih API-jev ter popravke popolnosti razlike in obravnave izločenih surovih zapisov. Matrika, rezultati in meje preverjanja so v [analytics-validation.md](analytics-validation.md). Obstoječi odsek 10 sledi ločeno.
