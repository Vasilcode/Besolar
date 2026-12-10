# Obdelava podatkov in pomnilnik

Strežnik v Rustu preveri meritve in izračuna povzetke. SvelteKit skrbi za strežniški izris, obrazce in interaktivni vmesnik. Rust modul `src/calculations/energy.rs` nima odvisnosti od Axuma ali baze: iz decimalnih vrednosti izračuna število odčitkov, število oznak kakovosti in maksimum. Vrednosti ostanejo `BigDecimal`, v JSON pa nizi. Pretvorba v JavaScript `number` se uporablja samo za položaje v grafu; tabela in povzetek ohranita natančnost.

SQLx dnevne meritve bere s tokom `.fetch()`. Zbiralnik sproti polni končni odgovor in povzetke; ne ustvarja dodatnega vektorja vseh podatkovnih vrstic in jih ne razvršča ponovno v Rustu. Končni JSON še vedno vsebuje meritve izbranega dne in se zaradi preverjanja HMAC sestavi v pomnilniku. To ni pretakanje odgovora do brskalnika.

Odjemalec hrani izbrani dan kot nespremenljiv objekt z `$state.raw`. Graf uporablja reference na odčitke in številske čase. LayerChart uporablja samo SVG gradnike, brez generičnega sestavljalnika grafov. Modul se naloži po prejemu podatkov; diagnostika povezave šele ob odprtju razdelka. Prijava in registracija ne nalagata grafov ali energetskih podatkov. Menjava izbire prekine prejšnjo zahtevo.

Sočasne prijave z geslom omejuje `AUTH_MAX_CONCURRENT`, da zahtevnejše zgoščevanje gesel ne raste z neomejenim številom vzporednih zahtev. To dopolnjuje omejevanje pogostosti zahtev.

## Lokalna meritev pred prenovo prijavnega ozadja

Spodnja meritev je bila opravljena pred dodatkom animiranih SVG motivov in steklene kartice na prijavnih straneh; ni ponovna meritev prenovljene prijave. Produkcijski SvelteKit Node build, lokalni Rust/MySQL, Chrome brez prikaza, velikost pogleda 1440 × 1000. Za vsako stran so bili uporabljeni trije novi brskalniški konteksti brez predpomnilnika; meritev sledi nalaganju grafa oziroma obrazca in omrežni umiritvi. Pomnilnik je `JSHeapUsedSize` po prisilnem čiščenju GC. Tabela navaja srednji vzorec po porabi pomnilnika.

| Meritev | Pregled pred spremembo | Pregled po spremembi | Prijava po spremembi |
| --- | ---: | ---: | ---: |
| JavaScript, naloženi razpakirani bajti | 644.239 | 589.058 | 205.028 |
| Zahteve za JavaScript | 41 | 24 | 13 |
| Zasedeni JS heap, bajti | 8.397.064 | 7.398.484 | 3.088.924 |
| DOM vozlišča | 2.299 | 1.977 | 256 |

Pri tem lokalnem vzorcu pregled naloži približno 8,6 % manj JavaScripta in po GC zadrži približno 11,9 % manj JS pomnilnika. To niso meritve celotnega RAM-a zavihka, stisnjenega omrežnega prenosa ali strežniškega procesa. Rezultati so odvisni od brskalnika, podatkov in naprave; razvojni Vite ni primerljiv s produkcijskim buildom.

## Nadaljnje širjenje

Za večmesečne prikaze dodamo agregacijske API poizvedbe in vrnemo omejeno število točk. Celotne zgodovine ne nalagamo v brskalnik. Trenutni API je omejen na izbran dan; za množične izvoze pripravimo ločen strežniški postopek. WebAssembly za obstoječi graf in obrazce ni potreben: podatkovno jedro ostane na strežniku.
