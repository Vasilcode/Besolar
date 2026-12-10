# Osnovna shema za Better Auth

Migracija `0003_auth_core.sql` doda štiri tabele, v katerih hranimo podatke o uporabnikih, njihovih računih in sejah ter zapise za preverjanje. Modeli v `src/authentication/auth_schema.rs` določajo `BesolarAuthSchema` za pripeto Rust različico Better Auth `1.0.0-alpha.5`, commit `23c89f4e51999fe5767804879c82c60249cf9f84`. Uporabljamo aplikacijske modele, kakor jih podpira uradni primer te različice, ter obstoječi SQLx postopek migracij. Vzporednega sistema migracij knjižnice ne zaganjamo.

## Tabele

- `users`: uporabniški ID, ime, enoličen e-poštni naslov, podatek o potrditvi naslova, slika in časa nastanka ter spremembe.
- `accounts`: povezava uporabnika z načinom prijave. Pri prijavi z geslom stolpec `password` vsebuje izhod knjižničnega zgoščevanja gesla. Tabela podpira tudi polja za prihodnje ponudnike prijave; teh integracij še ne vključujemo.
- `sessions`: enoličen žeton, uporabnik, veljavnost, aktivnost, naslov IP in uporabniški agent. Indeksa podpirata iskanje uporabnikovih sej ter poteklih sej.
- `verifications`: časovno omejeni potrditveni zapisi, potrebni pri potrjevanju naslova ali ponastavljanju gesla. Migracija sama ne pošilja e-pošte in ne vključuje teh postopkov.

Uporabniški ID-ji so nizi, usklajeni z Better Auth. Naročnik v energetski bazi ostaja ločen poslovni zapis; iz naročnikov ne ustvarjamo prijavnih uporabnikov. Povezave uporabnikov z merilnimi mesti in dovoljenja bodo ločena razširitev.

E-pošta je enolična tudi ob razliki v velikosti črk. ID-ji in žetoni uporabljajo primerjavo `utf8mb4_0900_as_cs`, ki razlikuje velikost črk. Binarna primerjava `_bin` v tej različici MySQL gonilnika povzroči preslikavo v `VARBINARY`, ki je trenutni adapter za ta besedilna polja ne podpira. Združljivost preverjamo z dejanskimi operacijami adapterja in z razlikovanjem žetonov po velikosti črk.

Seje in računi imajo tuj ključ na `users.id`. Brisanje uporabnika odstrani njegove prijavne račune in seje. Energetska zgodovina se s tem ne izbriše. Verifikacije niso neposredno vezane na uporabniški ID, ker lahko nastanejo pred potrditvijo računa. Datumi so v UTC z mikrosekundno ločljivostjo.

## Izvedba in preverjanje

Običajen zagon `./dev be` uporabi manjkajoče migracije pred zagonom API-ja. `./dev migrate` izvede samo migracije po zgraditvi aktualne slike. Že uporabljene migracije ostanejo nespremenjene; nadaljnje spremembe dodamo v novo datoteko.

Integracijski test `better_auth_schema_supports_signup_login_sessions_and_verifications` uporablja prazno namensko MySQL bazo, katere ime se konča z `_auth_test`, in URL v `BESOLAR_AUTH_TEST_URL`. Ukaz je `cargo test better_auth_schema_supports -- --ignored`. Test neposredno uporabi Better Auth ter preveri registracijo, shranjevanje zgoščenega gesla, napačno in pravilno geslo, ustvarjanje in potek sej, odjavo, potrditvene zapise ter omejitve baze. Testni računi nastanejo samo v namenski bazi.

Podatkovna osnova je povezana s prijavnimi potmi Rust API-ja in strežniškim posrednikom SvelteKit. Nastavitve, omejitve in piškotki so opisani v [prijavnih poteh](auth-routes.md). Obrazci za prijavo, registracijo in odjavo so vključeni. Pošiljanje e-pošte in dovoljenja za merilna mesta še niso vključeni. SQLx ostaja odgovoren za migracije, SeaORM adapter Better Auth pa za prijavne operacije.

Referenčni model je [uradni primer pripete različice Better Auth](https://github.com/better-auth-rs/better-auth-rs/blob/23c89f4e51999fe5767804879c82c60249cf9f84/examples/fullstack/backend/src/auth_schema.rs). Pri posodobitvi knjižnice ponovno preverimo modele, migracije in integracijski test; razvojna oznaka `alpha` ni obljuba stabilne sheme med različicami.
