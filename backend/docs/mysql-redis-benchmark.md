# Preizkus MySQL in Redis

## Podatki in okolje

Preizkus uporablja ločena lokalna vsebnika MySQL 8.4.13 in Redis 8.12.2. MySQL je imel na voljo štiri procesorska jedra, največ 2 GiB pomnilnika in 512 MiB za InnoDB buffer pool. Redis je imel 64 MiB prostora za predpomnilnik.

V shemo z obstoječimi indeksi smo vstavili 10.722.528 izmišljenih meritev. Sto merilnih mest je imelo po eno leto 15-minutnih meritev odjema, oddaje in povprečne moči. Eno od teh mest je imelo tri leta podatkov, vključno s prestopnim letom. Uporabili smo decimalne vrednosti in vzorčne oznake kakovosti. Podatki in indeksi so zasedli približno 2,31 GiB po oceni `information_schema.tables`.

## Branje iz MySQL

Merili smo isto poizvedbo, ki jo uporablja analitika. Ta bere eno merilno mesto in interval z mejama `od < cas_utc <= do`, filtrira tri vrste meritev ter vrstice preda Rustu po času in ID-ju. Pri vseh obdobjih je `EXPLAIN ANALYZE` pokazal indeksno branje razpona po `idx_meritve_mesto_cas`. Čas opisuje izvedbo poizvedbe v MySQL. Celoten odgovor vključuje še branje vrstic, izračun, serializacijo in podpis v Rustu.

| Obdobje | Prebranih vrstic | Prva izvedba | Mediana 7 ponovitev |
| --- | ---: | ---: | ---: |
| Dan spomladanskega premika ure | 276 | 2,62 ms | 0,27 ms |
| Februar | 8.064 | 12,5 ms | 7,5 ms |
| Eno leto | 105.120 | 132 ms | 97 ms |
| Tri leta | 315.648 | 342 ms | 293 ms |

Prvi zajem ni bil izveden po ponovnem zagonu MySQL. Del strani je lahko že bil v pomnilniku. Za ponovitev v ločeni bazi uporabite isti stavek kot v analitiki s predpono `EXPLAIN ANALYZE` ter določite merilno mesto, časovni razpon v UTC in vrste meritev. [Poizvedba v Rustu](../src/measurement_api/analytics.rs) · [MySQL EXPLAIN ANALYZE](https://dev.mysql.com/doc/refman/8.4/en/explain.html)

## Čas odgovora API-ja

Primerjali smo optimizirano gradnjo Rust API-ja z izklopljenim Redisom in z že shranjenim odgovorom v Redisu. Čas vključuje lokalni HTTP in sprejem celotnega odgovora. Pri zaporednih scenarijih je bilo 20 zahtev brez Redisa in 30 zadetkov v Redisu. Za letni pregled s petimi sočasnimi zahtevami je bilo v vsakem načinu 30 zahtev za različna merilna mesta. Prvi odgovor ob praznem predpomnilniku za tri leta je trajal 433 ms.

| API in obdobje | Mediana brez Redisa | p95 brez Redisa | Mediana z zadetkom | p95 z zadetkom |
| --- | ---: | ---: | ---: | ---: |
| Pregled dneva ob premiku ure | 2,60 ms | 4,93 ms | 1,60 ms | 3,00 ms |
| Pregled meseca | 13,27 ms | 15,41 ms | 1,40 ms | 4,39 ms |
| Pregled leta | 149,74 ms | 206,17 ms | 1,27 ms | 2,23 ms |
| Primerjava sezon za eno leto | 163,17 ms | 191,41 ms | 0,93 ms | 2,04 ms |
| Pregled treh let | 381,87 ms | 467,51 ms | 1,67 ms | 4,36 ms |
| Pregled leta s petimi sočasnimi zahtevami | 576,23 ms | 709,75 ms | 2,15 ms | 17,04 ms |

Priprava letnega podatkovnega povzetka za poročilo je brez Redisa dosegla mediano 108 ms in p95 117 ms v 12 zahtevah. Čas izdelave PDF ali Excela ni del meritve.

Vsebina odgovorov je bila bajtno enaka z Redisom in brez njega, podpisi HMAC pa veljavni. S ponovnim uvozom iz Moj Elektro in CSV smo preverili prikaz popravljenega decimalnega odčitka. Drugi račun tudi po polnjenju predpomnilnika ni imel dostopa do tujih meritev. Ko smo začasno ustavili testni Redis, je sezonski pregled vrnil enak rezultat iz MySQL, v tem vzorcu v 238 ms.

## Predpomnilnik

Rust uporablja Redis pri zahtevah za pregled obdobja in sezon. Po preverjanju pravice do merilnega mesta poišče rezultat po ID-ju, reviziji meritev, vrsti analize in obdobju. Pri pregledu obdobja je del ključa tudi ločljivost. Revizija se spremeni v isti transakciji kot zapisi iz Moj Elektro ali CSV. Po spremembi aplikacija uporabi nov ključ, prejšnji rezultat pa poteče po 300 sekundah. Pri ročnem SQL popravljanju meritev naj ista transakcija posodobi še `merilna_mesta.measurements_revision` z vrednostjo `UUID_TO_BIN(UUID())`.

Redis hrani odgovore do 2 MiB. Ob napaki ali časovni omejitvi uporabi Rust MySQL. Compose privzeto zažene Redis v internem omrežju, z omejitvijo 64 MiB in politiko `allkeys-lru`. Zunaj Compose lahko skrbnik nastavi `REDIS_URL`. Če je ta prazen, se API poveže samo z MySQL. Za predpomnilnik uporabimo zaupanja vredno storitev v zasebnem omrežju. [Redis cache-aside](https://redis.io/docs/latest/develop/use-cases/cache-aside/) · [Omejitev pomnilnika v Redisu](https://redis.io/docs/latest/reference/eviction/)

## Odločitev o InfluxDB

MySQL obdržimo kot glavno bazo za aplikacijske podatke in meritve. Na preizkušenem naboru je indeks omejil branje na izbrano merilno mesto in časovni razpon. Redis je skrajšal ponovne oglede, prvi ogled pa je ostal odvisen od MySQL in izračuna v Rustu.

Ko se približamo večjemu številu merilnih mest, preizkus ponovimo s sočasnimi uvozi, pregledi in poročili ter z uporabniki, ki izbirajo različna obdobja. Če bodo prvi večletni pregledi prepočasni, najprej primerjamo dnevne povzetke v MySQL. InfluxDB je kandidat, če meritve tudi po tem pokažejo, da večino časa porabimo za branje časovnih vrst. Pred selitvijo morata izbrana izdaja in model zapisa podpreti letne poizvedbe ter ohraniti decimalno natančnost, oznake kakovosti in meje četrturnih intervalov.
