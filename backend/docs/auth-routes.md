# Prijavne poti in posredovanje sej

V Rustu povežemo `BesolarAuthSchema` s knjižnico Better Auth prek adapterja SeaORM. Adapter in energetski API uporabljata isti nabor povezav SQLx z bazo MySQL. Zato za oba veljajo iste omejitve števila povezav in ista nastavitev časovnega pasu UTC. SQLx ostaja odgovoren za migracije. Za prijavo sta vključena `EmailPasswordPlugin` in `SessionManagementPlugin`.

## Dosegljive poti

Zahteve pošljemo na naslov spletne strani, v Docker razvoju praviloma `http://localhost:5180`.

| Metoda | Pot | Vsebina JSON |
| --- | --- | --- |
| POST | `/api/auth/sign-up/email` | `name`, `email`, `password` |
| POST | `/api/auth/sign-in/email` | `email`, `password` |
| GET | `/api/auth/get-session` | brez telesa |
| POST | `/api/auth/sign-out` | `{}` |
| GET | `/api/auth/providers` | brez telesa |
| POST | `/api/auth/sign-in/social` | SvelteKit pošlje zahtevo, Rust določi ponudnika in cilja |
| GET | `/api/auth/callback/google` | Google vrne stanje in kodo v poizvedbi |

SvelteKit posreduje samo te prijavne poti. Rust prav tako omeji izpostavljene poti Better Auth na ta seznam. Prijava po e-pošti trenutno zahteva geslo dolžine od 12 do 128 znakov. Ob uspešni prijavi Better Auth nastavi podpisane piškotke; SvelteKit ohrani vsako glavo `Set-Cookie` posebej in je ne sestavi z vejicami. JavaScript piškotka `HttpOnly` ne bere; brskalnik ga samodejno pošilja pri zahtevah na isti izvor. Obnovitev strani zato ohrani sejo.

Odjava in potek seje se preverjata v bazi. Predpomnjenja seje v piškotku ne vključujemo. Registracija je v tej razvojni fazi omogočena; pošiljanje potrditvenih e-poštnih sporočil še ni priključeno. Za energetski API Rust preveri veljavno sejo in lastništvo merilnega mesta. Merilna mesta brez lastnika so na voljo samo, kadar ima backend omogočen predogled testnih podatkov.

## Obrazci

`/prijava` in `/registracija` uporabljata strežniško izrisane obrazce ter SvelteKit form actions. Obrazca in odjava delujejo tudi brez JavaScripta. `enhance` doda stanje pošiljanja in posodobitev brez polnega nalaganja. Napaka ohrani ime in e-poštni naslov, geslo pa se počisti in nikoli ni del podatkov odgovora, strani ali spletne shrambe.

`src/lib/server/auth-session.ts` posreduje zahteve prek istega podpisanega API posrednika. Preveri izvor obrazca in ohrani preverjene prijavne piškotke ter njihove zastavice. Strežniški layout preveri sejo samo, če je prisoten piškotek seje. Odjemalec prejme le javna polja uporabnika `id`, `name`, `email`; surova seja in žeton se ne vključita v podatke layouta. Prijavljen uporabnik se iz prijavnih strani preusmeri na pregled, kjer je na voljo odjava.

Prijavna stran ne nalaga grafa ali meritev. Interaktivni graf na pregledu potrebuje JavaScript.

Obrazca uporabljata svetlo podlago in barve projekta. Ob strani je SVG prikaz poti podatkov od števca prek podatkov o odjemu in oddaji do pregleda v aplikaciji v `energy-scene.svelte`, izključena iz drevesa dostopnosti. S CSS je animiran samo prenos podatkov med spodnjimi elementi; paneli ostajajo ločena okoliščina ilustracije. Animacija nima uporabniškega gumba za ustavitev; sistemska nastavitev `prefers-reduced-motion` jo izključi. Števec, podatki in aplikacija so razmaknjeni z ločenimi napisi. Opis namena aplikacije je ob naslovu obrazca in ostane viden tudi na telefonu. Na manjšem prikazu je ilustracija skrita. Polja in glavna gumba so visoki 50 px, prikaz gesla ima besedilno oznako, opisi in povezave so povečani.

Prijava in registracija uporabljata isti obrazec **Nadaljuj z Googlom**. Rust določi dovoljenega ponudnika in cilj brskalnika. Better Auth preveri stanje povratnega klica, piškotek, PKCE in Googlovo identiteto. Po uspehu uporabi isto sejo kot pri prijavi z e-poštnim naslovom. Če račun s tem e-poštnim naslovom že obstaja, uporabnika usmerimo na prijavo z geslom. Obstoječih računov samodejno ne povezujemo.

## Nastavitve

- `AUTH_SECRET`: ločena naključna skrivnost z najmanj 32 znaki; ne sme biti ista kot `API_HMAC_KEY`. Pri običajnih ponovnih zagonih ostane enaka. Menjava lahko razveljavi obstoječe podpisane piškotke.
- `AUTH_BASE_URL`: javni izvor spletne strani, ne notranji Docker naslov Rust storitve.
- `AUTH_TRUSTED_ORIGINS`: izrecen seznam dovoljenih izvorov, ločen z vejicami; vključuje osnovni izvor. Nadomestni znaki in poti niso dovoljeni.
- `AUTH_SESSION_TTL_SECS`: veljavnost seje med eno uro in 30 dnevi; privzeto sedem dni. Better Auth lahko aktivno sejo osveži po enem dnevu.
- `AUTH_MAX_CONCURRENT`: največ sočasnih operacij prijave in registracije z geslom na Rust proces; privzeto 2, dovoljeno 1–16. Zasedena zmogljivost vrne 503 in `Retry-After: 1`, brez čakalne vrste. Preverjanje sej in odjava ne porabljata teh mest.
- `ORIGIN`: javni izvor za produkcijski SvelteKit Node adapter. Nastavimo ga na dejanski javni naslov; za lokalni produkcijski preizkus navedemo tudi vrata. Docker Compose ga nastavi iz `AUTH_BASE_URL`. Razvojni Vite uporablja naslov zahteve.
- `GOOGLE_CLIENT_ID` in `GOOGLE_CLIENT_SECRET`: podatka OAuth odjemalca vrste **Web application**, nastavljena samo v okolju Rust backenda. Gumb je dejaven, kadar sta oba podatka nastavljena in je stran odprta na naslovu `AUTH_BASE_URL`.

V Google Auth Platform dodajte odjemalca vrste **Web application**. Med **Authorized redirect URIs** vpišite točen naslov `<AUTH_BASE_URL>/api/auth/callback/google`. Za razvoj je to `http://localhost:5180/api/auth/callback/google`, za javno objavo pa isti naslov z dejansko domeno HTTPS. V načinu **Testing** dodajte Google račune, s katerimi želite preizkusiti prijavo. Po vnosu obeh spremenljivk v lokalni `backend/.env` znova zaženite backend z `./dev be`. [Navodila za Google OAuth](https://developers.google.com/identity/protocols/oauth2/web-server)

Pri javnem HTTPS naslovu Better Auth uporablja varne piškotke skladno s svojim načinom HTTPS. Posrednik zastavic `HttpOnly`, `SameSite`, `Secure`, poti ali časa veljavnosti ne odstranjuje in ne prepisuje. Za produkcijsko postavitev za reverse proxyjem posebej konfiguriramo zaupanja vredno pridobivanje IP-ja v Node adapterju. Uporabniške glave `X-Forwarded-For` ne posredujemo neposredno; SvelteKit jo nastavi iz `getClientAddress()`.

## Celovitost in omejitve zahtev

Protokol HMAC uporablja različico `v2`. Podpis odgovora vključuje metodo, pot s poizvedbo, status, enkratno oznako, čas, vezavo na zahtevo, vse glave `Set-Cookie` v izvirnem vrstnem redu in nespremenjene bajte telesa. Vezava na zahtevo vključuje telo, piškotek, izvor, uporabniški agent in preverjeni naslov odjemalca. Polja so dolžinsko kodirana, da sestavljanje ne ustvari dvoumnosti.

Prijavne poti, energetski API in povezava Moj Elektro zahtevajo podpis strežniškega posrednika SvelteKit. Rust preveri podpis in čas pred obdelavo zahteve. Časovno okno za preverjanje podpisa je 30 sekund. Enkratna oznaka se po uspešno preverjenem podpisu zabeleži za 60 sekund; ponovljena zahteva z isto oznako se zavrne z 401, tudi če je podpis še veljaven. Evidenca je v pomnilniku posameznega procesa, zato pri več instancah zaščita pred ponovitvijo ni skupna. SvelteKit ne posreduje telesa ali piškotkov odgovora ob neuspešnem preverjanju. HMAC ni šifriranje in ne nadomesti HTTPS pri javnem dostopu.

Rust povratni rezultat Google prijave pretvori v podpisan izid in ohrani potrjene piškotke. SvelteKit po povratnem klicu preusmeri brskalnik na pregled ali prijavo z lokalnim obvestilom.

POST zahteva na API mora imeti JSON, izvor pa se mora ujemati z izvorom spletne strani. Better Auth dodatno preveri dovoljen izvor. Telo zahteve je omejeno na 64 KiB. Omejevanje zahtev je trenutno v pomnilniku posameznega Rust procesa: splošno 100 zahtev/minuto, prijava 10/minuto in registracija 5/minuto, z dodatnimi morebitnimi omejitvami knjižnice. Pri več instancah bo treba omejitve uskladiti v skupnem sistemu. Omejitev v pomnilniku se ob ponovnem zagonu ponastavi.

## Preverjanje

`cargo test` in `npm run test:api` preverjata nastavitve in podpise, vključno s spremembami gesla v zahtevi, piškotkov, statusa, časa in podpisov. Integracijski test osnovne sheme ostaja v `tests/unit/auth_schema.rs` in se izvaja izključno na namenski testni bazi. Brskalniški preizkus preveri tudi obrazce z JavaScriptom in brez njega, napačno geslo, podvojen račun, odjavo in potek seje. Izvaja se z ločenim Rust strežnikom, produkcijskim SvelteKit buildom in ločeno MySQL bazo, da testni računi ne ostanejo v delovni bazi.
