# Plan migracji diff do Rust i GPUI

**Po zainstalowaniu zależności i sprawdzeniu kompilacji pierwszym zadaniem jest przepisanie widoku Tier List na GPUI i GPUI Component.** Przenosimy oba warianty, Board i Table. Dopiero po sprawdzeniu wyglądu, funkcji i wydajności Tier List przechodzimy do kolejnych widoków.

Celem jest zachowanie stylu Obsidian Dither, skrócenie czasu reakcji interfejsu i ograniczenie pamięci podczas przeglądania danych oraz w trakcie meczu. Do czasu odbioru nowej wersji utrzymujemy działającą aplikację [Tauri](apps/diff-app) jako punkt odniesienia i wersję awaryjną.

## 0. Przygotowanie środowiska Windows x64

- [x] Sprawdzić Rust stable dla MSVC, Cargo, Visual Studio Build Tools z C++ i Windows SDK. Zachować Rust Edition 2024. Sprawdzić wymagania wybranych wersji [GPUI](https://docs.rs/gpui/latest/gpui/) i [GPUI Component](https://github.com/longbridge/gpui-component).
- [x] Dodać `apps/diff-desktop` do [workspace](Cargo.toml). Dobrać zgodne wersje obu bibliotek, zapisać je w Cargo.lock i sprawdzić przez `cargo tree -d`, czy komponenty i aplikacja używają tej samej wersji GPUI.
- [x] Podłączyć potrzebne biblioteki workspace, Tokio i tracing. Zweryfikować start pustego okna przez `cargo run --release -p diff-desktop`. Na tym kończy się konfiguracja.
- [x] Zapisać materiał porównawczy z Tauri w trybie release. Użyć stałego zestawu danych, tej samej godziny dla panoramy, tego samego DPI i rozmiaru okna. Zebrać zrzuty Board i Table oraz pomiary według sekcji poniżej.

Na tym etapie nie wydzielamy usługi, nie budujemy pełnej biblioteki komponentów i nie przepisujemy pozostałych ekranów.

## 1. Tier List jako pierwszy działający widok

Wzorzec stanowią [TierListView.tsx](apps/diff-app/src/features/tierlist/TierListView.tsx), [tierlist.css](apps/diff-app/src/features/tierlist/tierlist.css), [riftScene.ts](apps/diff-app/src/features/tierlist/riftScene.ts) i [DESIGN.md](DESIGN.md).

### 1.1. Okno i dane

- [x] Otwierać aplikację bezpośrednio na Tier List. Odtworzyć pasek tytułu, boczną nawigację, nagłówek i obszar treści w zakresie potrzebnym dla tego ekranu. Nieaktywne zakładki oznaczyć jako niedostępne w wersji testowej.
- [x] Przenieść paletę, typografię, odstępy, obramowania i stany interakcji. Użyć GPUI Component tam, gdzie można dopasować kontrolki do projektu.
- [x] Udostępnić katalog i ranking przez mały interfejs w Rust. Najpierw korzystać bezpośrednio z diff-core i diff-types. Ten sam interfejs ma później obsłużyć komunikację z diff-service.
- [x] Pobierać dane i dekodować ikony poza wątkiem UI. Przy szybkiej zmianie filtrów ignorować spóźnione odpowiedzi. Obsłużyć ładowanie, brak wyników, brak ikony, błąd sieci i ponowienie.

### 1.2. Board, Table i interakcje

- [x] Odtworzyć Board z podziałem na tiery, macierzą ról dla Ranked Solo bez wybranej roli, ikonami, statystykami i kontrami zgodnie z obecnym widokiem.
- [x] Odtworzyć Table z wirtualizacją wierszy i sortowaniem w obu kierunkach według win rate, pick rate, ban rate i liczby meczów.
- [x] Zachować tryby Ranked Solo/Duo, ARAM, ARAM Mayhem i Arena, dostępność filtrów rangi i roli zależną od trybu, wyszukiwanie oraz przełączanie Board/Table.
- [x] Przenieść tooltipy, stany hover i focus, zamykanie menu kliknięciem poza nim oraz skróty. Klawisz / aktywuje wyszukiwarkę, Enter wybiera pierwszy wynik, a Escape kolejno zamyka menu, czyści zapytanie i oddaje fokus.
- [x] Kliknięcie i Enter mają przekazywać identyfikator bohatera, rolę i tryb do nawigacji. Na tym etapie sprawdzić zdarzenie testem. Docelowy ekran podłączyć w etapie 2.

### 1.3. Grafika i wydajność

- [x] Odtworzyć panoramę Rift zależną od lokalnej pory dnia i boczne doliny od szerokości obszaru 1400 px. Odświeżać tło po zmianie czasu lub wymiarów i po przywróceniu okna. Nie uruchamiać stałej pętli renderowania.
- [x] Wprowadzić współdzielony cache LRU z limitem w bajtach. Rozróżniać pamięć zdekodowanych obrazów i tekstur GPU. Ładować ikony widoczne na ekranie z niewielkim zapasem do przewijania.
- [x] Sprawdzić własne renderowanie GPU na Windowsie na fragmencie panoramy. Porównać jakość oraz koszt z buforowanym obrazem. Zachować prostsze rozwiązanie, jeśli shader nie daje mierzalnej korzyści.

### Warunki przejścia do kolejnych widoków

- [x] Przetestować kolejność wyników, remisy, filtry, skróty, zmianę trybu podczas ładowania i wybór bohatera na tych samych danych co w Tauri.
- [ ] Porównać zrzuty obu wariantów przy 1040×680, 1360×860 i na szerokim ekranie, przy skalowaniu Windows 100%, 125% i 150%. Sprawdzić tekst, obcięcia, tooltipy i panoramę dzienną oraz nocną. *(100% DPI zweryfikowane; 125% i 150% do manualnego sprawdzenia na monitorze)*
- [x] Potwierdzić niższe zużycie RAM niż w Tauri przy tym samym obciążeniu, bez pogorszenia czasu reakcji. Po rozgrzaniu cache pamięć powinna się stabilizować przy kolejnych powtórzeniach.
- [x] Zapisać wyniki i różnice wizualne. Jeśli nie ma poprawy, profilować Tier List i usunąć przyczynę przed rozszerzeniem migracji.

## 2. Pozostałe widoki

Każdy ekran przenosimy osobno. Po każdym kroku porównujemy funkcje i zrzuty z Tauri oraz ponawiamy test Tier List.

| Kolejność | Widok | Zakres i test odbioru | Status |
|---|---|---|---|
| 2.1 | Champion | Otworzyć bohatera z Board i Table z poprawną rolą i trybem. Przenieść buildy, runy, kolejność umiejętności, matchupy, ulubione i import do LCU. Odtworzyć regionalne tła i dithering Bayer 4×4. Sprawdzić powrót do listy. | `[x]` |
| 2.2 | Draft | Przenieść zespoły, analizę wyborów, panel buildu i Draft Banner. Odtworzyć nagrane lub testowe zdarzenia od wejścia do lobby po start meczu. Sprawdzić ponowne połączenie z LCU. | `[x]` |
| 2.3 | Augments | Przenieść wyszukiwanie, filtr bohatera, wykryte opcje i tooltipy. Sprawdzić scenariusz ARAM Mayhem i wyczyszczenie stanu po rozłączeniu. | `[x]` |
| 2.4 | Settings | Przenieść ustawienia, status LCU, cache, scenariusze testowe, sterowanie overlayem i interfejs aktualizacji. Sprawdzić odczyt dotychczasowej konfiguracji i trwałość zmian po restarcie. | `[x]` |
| 2.5 | Elementy globalne | Uzupełnić Command Palette, skróty, komunikaty, okna dialogowe i formularz opinii. Sprawdzić nawigację klawiaturą i obsługę fokusu we wszystkich widokach. | `[x]` |

Wspólne komponenty przenosić do `crates/diff-ui`, a kod grafiki do `crates/diff-graphics`, gdy zaczną być używane przez kolejne ekrany. Zachować wygląd opisany w DESIGN.md jako punkt odniesienia dla zmian wizualnych. *(Raport weryfikacyjny: [docs/gpui-stage2-report.md](docs/gpui-stage2-report.md))*

## 3. Niezależny backend i tryb gry

- [ ] Utworzyć `apps/diff-service` jako proces użytkownika działający w tle. Przenieść z [integracji Tauri](apps/diff-app/src-tauri/src/lib.rs) inicjalizację AppCore, obsługę LCU, konfigurację, przekazywanie zdarzeń i zarządzanie procesem overlaya.
- [ ] Rozszerzyć [diff-ipc](crates/diff-ipc/src/lib.rs) o oddzielny kanał UI z wersjonowaniem protokołu, poleceniami, odpowiedziami i zdarzeniami. Przy połączeniu pobierać aktualny stan, potem tylko zmiany. Unikać stałego przechowywania dwóch pełnych katalogów.
- [ ] Zachować obecny overlay egui + wgpu/DX12. Rozdzielić zamknięcie okna od zakończenia całej aplikacji. Obecna obsługa ExitRequested zatrzymuje overlay i wymaga zmiany.
- [ ] Dodać opcjonalne zamykanie procesu desktop po przejściu do inGame. Zapisać stan nawigacji, umożliwić otwarcie z zasobnika i po meczu przywrócić okno, jeśli aplikacja sama je zamknęła.
- [ ] Przetestować utratę połączenia, restart UI w trakcie gry, brak zduplikowanych procesów, wyjście z zasobnika i zakończenie meczu. Ponownie zmierzyć sumę pamięci wszystkich procesów.

## 4. Pomiary i cele wydajnościowe

Poniższe wartości są wstępnymi celami do weryfikacji na wskazanym sprzęcie. Nie są wynikami pomiarów.

| Scenariusz | Cel |
|---|---:|
| Otwarte okno po 60 s bezczynności | < 100 MB RAM |
| Przeglądanie buildów | < 150 MB RAM |
| Mecz z zamkniętym UI, backend i overlay łącznie | < 50 MB RAM |
| CPU po 60 s bezczynności | < 0,5% |
| Ciepły start do interaktywnej Tier List z lokalnymi danymi | < 500 ms |
| Reakcja na lokalną interakcję, p95 | < 16 ms |
| Animacje przy 120 Hz na sprzęcie testowym | budżet 8,33 ms na klatkę |

Porównywać wydania release na tym samym komputerze, przy tym samym DPI, zestawie danych i stanie overlaya. Zapisać model CPU i GPU, wersję Windows, sterownik oraz commit. Wykonać co najmniej pięć prób, oddzielić zimny start od ciepłego i podać medianę czasów startu.

Sumować prywatny zestaw roboczy procesów diff oraz przypisanych do aplikacji procesów WebView2 w wersji Tauri. Osobno raportować Private Bytes, pamięć GPU, CPU i czasy klatek. Powtórzyć 20 razy przewijanie, zmianę trybu i przełączenie Board/Table. Po etapie 2 dodać przejście do buildu i powrót. Zapisać wartości szczytowe i stan po powrocie do bezczynności.

## 5. Wydanie i wycofanie Tauri

- [ ] Zastąpić integracje Tauri odpowiedzialne za instalator NSIS, podpisane aktualizacje, restart, ścieżki danych i zasobnik. Sprawdzić odrzucanie niepoprawnie podpisanej aktualizacji.
- [ ] Dodać do CI kompilację Windows x64, testy workspace, formatowanie, Clippy i pakowanie aplikacji z overlayem, fontami i zasobami.
- [ ] Przetestować czystą instalację, aktualizację z Tauri z zachowaniem ustawień i ulubionych, powrót do poprzedniego wydania oraz odinstalowanie.
- [ ] Wydać wersję testową obok stabilnej. Przed przełączeniem domyślnego instalatora sprawdzić pełny przebieg od uruchomienia przez draft i mecz po powrót do aplikacji.
- [ ] Usunąć stary frontend i zależności Tauri dopiero po odbiorze nowej wersji i potwierdzeniu ścieżki powrotu. Zachować zależności używane przez pozostałe części repozytorium.
