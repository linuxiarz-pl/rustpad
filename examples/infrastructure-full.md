# Przykład: infrastruktura produkcyjna i wszystkie funkcje eksploratora

Wklej do notatki RustPad 0.2.115 cały poniższy blok Markdown (łącznie z otwierającym i zamykającym ```infra).

```infra
title: Produkcja - infrastruktura, obserwowalnosc i bezpieczenstwo
direction: auto
view: scroll
node-size: auto
engine: dagre
density: auto
zoom: 90
print-hosts: yes

Klienci[client]: klient{1..2}.domena.local
DNS[dns]: dns{1..2}.domena.local
WAF[security]: waf{1..2}.domena.local
LVS[network]: lvs{1..2}.domena.local
HAProxy[proxy]: haproxy{1..10}.domena.local
Varnish[cache]: varnish{1..24}.domena.local
APP[app]: app{1..8}.domena.local
Workers[compute]: worker{01..04}.domena.local
MySQL[database]: mysql{1..2}.domena.local
MySQL_DR[database]: mysql-dr1.domena.local
Redis[cache]: redis{1..2}.domena.local
MQ[messaging]: rabbit{1..3}.domena.local
Macierz[storage]: san{1..2}.domena.local
Monitoring[monitoring]: prom{1..2}.domena.local
Logi[logging]: graylog1.domena.local
Backup[backup]: backup1.domena.local
SSO[identity]: keycloak1.domena.local
CI[ci]: runner{1..2}.domena.local
Partner[external]: api-partner.domena.local
Raporty[analytics]: clickhouse1.domena.local

# Ruch sieciowy - kazdy styl moze miec osobna kategorie
Klienci -> DNS: DNS 53 [type=traffic]
DNS -> WAF: publiczne IP [type=traffic]
WAF => LVS: HTTPS 443 [type=traffic, color=green, width=4]
LVS -> HAProxy: TCP 443 [type=traffic]
HAProxy <-> Varnish: HTTP 80 [type=traffic, color=blue, width=3]
Varnish -> APP: HTTP [type=traffic]
APP -> MySQL, Redis, Macierz: TCP [type=traffic]
APP => MQ: AMQP 5672 [type=traffic]
MQ <- Workers: consume [type=traffic]
APP <=> Redis: cache dwustronny [type=traffic, color=teal, width=3]
APP -o> Partner: webhook opcjonalny [type=traffic]

# Bazy, repliki i storage
MySQL <~> MySQL_DR: replikacja [type=replication, color=purple, line=dashed]
Workers == Macierz: wolumeny [type=storage, width=3]
MySQL, MySQL_DR ~> Backup: backup nocny [type=backup, line=dashed]
Macierz ~> Backup: snapshot [type=backup]

# Obserwowalnosc i utrzymanie
@proxy, @cache, @app, @database, @compute ~> Monitoring: metryki [type=monitoring, color=cyan, line=dashed]
* ..> Logi: syslog [type=logging, color=orange, line=dotted]
Monitoring <..> Logi: korelacja [type=monitoring]
CI ..> Workers: deploy [type=management, line=dotted]
APP -- Workers: warstwa aplikacyjna [type=other]
Raporty .. MySQL_DR: zrodlo danych [type=other]
APP ..> SSO: OIDC [type=security]

# Blokady: widoczne na schemacie, pomijane przez analize sciezek i awarii
HAProxy -x> MySQL: BLOKADA bezposredniego SQL [type=security, color=red, width=4]
WAF --x Macierz: zakaz dostepu do SAN [type=security]
```

## Jak przetestować funkcje

1. **Połączenia:** kliknij APP. Bezpośrednie relacje i sąsiednie grupy zostaną wyróżnione, a w panelu pokażą się nazwy hostów.
2. **Animacja:** kliknij **Animuj przepływ**; ponowne kliknięcie bloku albo **Wyczyść** usuwa zaznaczenie.
3. **Ścieżka A → B:** wybierz tryb **Ścieżka A → B**, potem **Klienci** i **MySQL**. Powinna pojawić się trasa przez WAF, LVS, HAProxy, Varnish i APP (a nie zakazany skrót HAProxy → MySQL).
4. **Blokada:** pozostając w trybie ścieżki, wybierz **HAProxy → MySQL**; droga może istnieć przez Varnish → APP, ale nigdy przez czerwone `-x>`.
5. **Awaria:** wybierz tryb **Symulacja awarii**, następnie **MySQL**. Zaznaczone zostaną usługi potencjalnie zależne od MySQL. Wynik opiera się wyłącznie na zadeklarowanych połączeniach.
6. **Filtry:** wybierz **security**, aby wyświetlić relacje bezpieczeństwa, w tym obie blokady; **logging** pokazuje wysyłanie logów.
7. **Skala i bloki:** użyj suwaka (co 5%) lub +/- (co 10%). Przy `view: scroll` 75% oznacza 75% naturalnej szerokości SVG, a nie szerokości okna. Przełącz **Bloki → Małe / Pełne**, aby niezależnie zmienić wymiary węzłów i przeliczyć połączenia. Minimapa służy do nawigacji; **Wyczyść** lub Escape resetuje zaznaczenie.
8. **Układ/druk:** `engine: dagre` włącza kontrolkę **Odstępy**; bez tej dyrektywy domyślny ELK ją ukrywa. `direction: auto` dopasowuje orientację do szerokości, `direction: TB` wymusza pion, a `view: fit` skaluje do szerokości. `print-hosts: yes` rozwija listy hostów w PDF.

Uwaga: `-x>` **nie blokuje faktycznego ruchu sieciowego**, tylko oznacza zakazaną relację i wyłącza ją z analizy tras. W notatce nie dodawaj ukośnika odwrotnego przed `:`, `~>` ani innymi operatorami.
