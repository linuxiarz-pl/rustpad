# Diagramy infrastruktury `infra`

Dokumentacja funkcji `infra` w projekcie RustPad 0.2.102. Ten plik jest częścią repozytorium (`docs/`), a nie notatką w aplikacji. Nie ma przycisku pomocy ani modalu w edytorze lub podglądzie.

## Szybki start

Wstaw do notatki Markdown blok kodu oznaczony jako `infra`. Najpierw zdefiniuj grupy, potem połączenia. Każda grupa to jeden blok schematu, nawet gdy zawiera wiele hostów.

````markdown
```infra
title: Infrastruktura produkcyjna
direction: auto
view: scroll
node-size: compact
density: tight
zoom: 90
print-hosts: yes

WAF[security]: waf{1..2}.domena.local
APP[app]: app{1..8}.domena.local
MySQL[database]: mysql{1..2}.domena.local
Monitor[monitoring]: prom.domena.local
Logi[logging]: graylog.domena.local

WAF -> APP: HTTPS [type=traffic, color=green, width=3]
APP -> MySQL: SQL [type=traffic]
@app ~> Monitor: metryki [type=monitoring, line=dashed]
* ..> Logi: syslog [type=logging, color=orange]
WAF -x> MySQL: blokada SQL [type=security]
```
````

Dla dużych schematów użyj node-size: compact i density: tight. Opcja `view: fit` dopasowuje szerokość. Aby zobaczyć cały rysunek również w pionie, kliknij **Całość** przy powiększeniu.

## Grupy i hosty

Grupy deklaruj jako Nazwa[typ]: hosty. Typ w nawiasach określa kolor; można go pominąć, aby został rozpoznany na podstawie nazwy.

- `Web[app]: web01.local, web02.local` - lista hostów rozdzielonych przecinkami
- `Web[app]: web{01..08}.local` - zakres liczbowy z zachowaniem zer wiodących
- `Web: web1.local - web8.local` - zakres zapisany przez dwa hosty krańcowe
- `Workers[compute]: 3x` - sama liczba hostów, bez nazw
- `Web: 3x web{1..3}.local` - liczba musi zgadzać się z rozwiniętą listą

**Dostępne typy grup:** `network`, `proxy`, `cache`, `app`, `database`, `storage`, `monitoring`, `logging`, `backup`, `security`, `messaging`, `dns`, `compute`, `client`, `cloud`, `external`, `ci`, `identity`, `analytics`, `other`.

Nazwy grup muszą być unikalne. Aby kolory i selektory były przewidywalne, podaj jawny [typ]. Pełne listy hostów są dostępne w szczegółach węzła i inwentarzu pod diagramem.

## Połączenia

Zapisuj Grupa OPERATOR Grupa, opcjonalnie z etykietą po dwukropku i stylem w nawiasach. Możesz łączyć wiele grup w łańcuch i używać list rozdzielonych przecinkami.

| Operator | Znaczenie |
| --- | --- |
| `->`, `-->` | Strzałka w przód |
| `<-`, `<--` | Strzałka zwrotna |
| `<->`, `<-->` | Strzałki w obie strony |
| `=>`, `==>` | Gruba strzałka w przód |
| `<=>`, `<==>` | Grube połączenie dwukierunkowe |
| `--`, `---` | Linia bez strzałek |
| `==`, `===` | Gruba linia bez strzałek |
| `~>`, `-.->` | Przerywana strzałka w przód |
| `<~>`, `<-.->` | Przerywane połączenie dwukierunkowe |
| `~~`, `-.-` | Przerywana linia bez strzałek |
| `..>`, `<..>`, `..` | Linia kropkowana: kierunkowa / dwukierunkowa / bez strzałek |
| `-x>`, `--x` | Połączenie zablokowane; pomijane w analizie ścieżek i awarii |
| `-o>`, `--o` | Okrągłe zakończenie (np. połączenie opcjonalne) |

```infra
APP[app]: app1.local
DB[database]: db1.local
Cache[cache]: cache1.local
Monitor[monitoring]: prom.local
Logi[logging]: logs.local
APP -> DB, Cache: TCP
@app, @cache ~> Monitor: metryki [type=monitoring]
* ..> Logi: syslog [type=logging]
APP -x> Logi: blokada [type=security]
```

Selektory: @app wybiera wszystkie grupy typu app, a * — wszystkie grupy. W łańcuchach etykieta i styl dotyczą tylko ostatniego odcinka. Gwiazdka nie tworzy połączeń grupy z samą sobą.

Połączenia zablokowane -x> / --x to adnotacje na schemacie, a nie reguły zapory. Nie uczestniczą w wyznaczaniu ścieżek ani skutków awarii.

## Style i filtry

Dodaj [klucz=wartość, ...] po etykiecie lub końcach połączenia. Obsługiwane klucze i wartości:

- `color=blue`: red, green, blue, yellow, orange, purple, cyan, teal, gray/grey, pink, black lub szesnastkowy kolor #RGB/#RRGGBB
- `width=1..6`: grubość linii w pikselach (liczba całkowita 1–6)
- `line=solid | dashed | dotted` / `pattern=...`: styl linii
- `type=...` / `category=...`: kategoria relacji używana przez filtry, wyznaczanie ścieżek i analizę awarii

**Kategorie relacji:** `traffic`, `monitoring`, `logging`, `backup`, `replication`, `storage`, `security`, `management`, `other`.

Bez jawnego [type] kategoria jest ostrożnie wyznaczana z etykiety i kontekstu. Do pewnego filtrowania używaj [type=...]. Typ węzła [app] i typ relacji [type=traffic] to różne klasyfikacje.

## Układ i rozmiary

| Dyrektywa | Opis |
| --- | --- |
| `title: ...` | Tytuł nad diagramem (opcjonalny). |
| `direction: auto | LR | RL | TB | BT` | Kierunek układu: adaptacyjny, od lewej, od prawej, od góry, od dołu. |
| `view: fit | scroll` | Dopasowanie do szerokości podglądu (domyślnie) lub naturalny rozmiar z przewijaniem. |
| `node-size: auto | compact | full` | Szczegółowość etykiet: compact w jednej linii, full z opisem hostów; auto wybiera compact dla dużych topologii. |
| `density: auto | tight | normal | loose` | Rzeczywiste rozmiary bloków, tekstu i odstępy. Auto wybiera tight przy ≥10 grupach lub ≥24 połączeniach. Niezależne od zoomu i treści etykiet. |
| `print-hosts: yes | no` | Dodaj rozwinięty spis hostów do eksportu PDF. |
| `zoom: 40..250` | Początkowa skala diagramu od 40% do 250% co 5%, np. `zoom: 90` (domyślnie 100%). |

Domyślnie: node-size auto i density auto. Duże topologie (≥10 grup lub ≥24 połączenia) używają krótkich etykiet i ciasnego układu. Mniejsze schematy mają pełne etykiety i normalne odstępy.

node-size zmienia zawartość bloków, density — nominalną wielkość tekstu, marginesy wewnętrzne i odstępy oraz przelicza trasy połączeń. Zoom skaluje cały rysunek niezależnie. Zmiany opcji `node-size` i `density` w pasku narzędzi dotyczą bieżącego podglądu; zapisz je ręcznie w Markdown.

### Zapisywanie skali powiększenia

Dyrektywa `zoom: 90` ustawia 90% jako domyślny poziom powiększenia u każdej osoby otwierającej diagram, także na stronie publicznej. W edytowalnej notatce zmiana skali przyciskami `+`/`-` lub zakończenie przesuwania suwaka automatycznie zapisuje dyrektywę `zoom:` do właściwego bloku `infra` i uruchamia zwykły zapis współdzielony. W widoku publicznym i tylko do odczytu zmiana jest tymczasowa. Przycisk `100%` zapisuje `zoom: 100` w edytowalnej notatce.

W `view: scroll` skala jest liczona od naturalnego rozmiaru SVG, a w `view: fit` od szerokości dopasowanego diagramu. `zoom` nie zmienia nominalnych wymiarów węzłów ani odstępów - do tego służy `density`.

## Eksplorator i nawigacja

- **Połączenia**: kliknij blok, aby wyróżnić jego relacje i sąsiadów; kliknij ponownie, by wyczyścić
- **Ścieżka A → B**: wskaż początek i koniec, aby pokazać najkrótszą ścieżkę kierunkową (według liczby krawędzi)
- **Symulacja awarii**: wskaż grupę z awarią, aby oszacować zależności wsteczne, nie rzeczywisty stan incydentu
- **Relacje**: filtruj relacje według kategorii; filtr ma wpływ także na ścieżki i analizę awarii
- **Animuj przepływ**: animuj tylko wyróżnione połączenia; uwzględnia preferencje ograniczenia animacji
- **Powiększenie**: Przyciski +/- zmieniają skalę o 10%, suwak o 5% (40–250%), a 100% resetuje. W scroll skala odnosi się do naturalnego rozmiaru SVG, w fit — do rozmiaru dopasowanego.
- **Ctrl + kółko myszy / gest szczypania na touchpadzie**: płynne powiększanie i pomniejszanie w miejscu wskazywanym kursorem. Skrót działa tylko nad diagramem (nie powiększa strony przeglądarki); zwykłe przewijanie bez Ctrl działa jak dotychczas. Pozwala na tymczasową skalę 1–400%, również po użyciu przycisku **Całość**, bez zmiany zapisanego `zoom:`. W edytowalnej notatce stałą skalę nadal ustawiają przyciski i suwak.
- **Całość**: przycisk obok zoomu dopasowuje **cały diagram do szerokości i wysokości** dostępnego obszaru, nawet przy skali poniżej 40%. To tymczasowy tryb przeglądania, który nie zmienia `zoom:` w Markdown. Ponowne kliknięcie przywraca ręczną skalę; użycie suwaka lub +/- wyłącza dopasowanie. Przy zmianie rozmiaru okna dopasowanie aktualizuje się automatycznie. Przydaje się do szybkiego oglądu dużej topologii; eksport PDF ma niezależne dopasowanie do papieru.
- **Minimapa**: kliknij, aby nawigować po przewijanym diagramie
- **Nodes / Spacing**: kontrola zawartości etykiet i nominalnych rozmiarów węzłów. Trwałe ustawienia podaje się przez `node-size` i `density`.

Tab przełącza między blokami, Enter/Spacja zaznacza, a Escape lub Wyczyść zaznaczenie przywraca schemat. Panel szczegółów pokazuje hosty i powiązane relacje.

## PDF i drukowanie

Schematy są renderowane jako SVG w edytorze i widoku publicznym. Aby drukować, eksportuj PDF z RustPad. print-hosts: yes dodaje pełny spis hostów; opcja PDF Rozwiń hosty podczas drukowania robi to dla wszystkich diagramów.

Schemat dopasowuje się do strony. Kontrolki, minimapa, wyróżnienia nie są drukowane. Kierunek auto dostosowuje się do formatu strony.

## Limity i bezpieczeństwo

Limity diagramu: 40 grup, 500 rozwiniętych relacji, 400 hostów w grupie, łącznie 2000 hostów, 500 linii definicji i 800 znaków na linię. Błędy zawierają numer wiersza.

To schemat oparty wyłącznie na wprowadzonej definicji. Nie wykrywa serwerów, nie odpytuje hostów, nie monitoruje incydentów, nie ustawia zapory i nie sprawdza dostępności sieci. Analiza awarii to przybliżona analiza grafu.

## Pełny przykład

[Architektura produkcyjna z pełną listą funkcji](../examples/infrastructure-full.md).

[English version](infrastructure.md).
