# Raport odbioru — Etap 0 i Etap 1 (Tier List w GPUI)

## Środowisko testowe

- **CPU:** AMD Ryzen 7 5700X 8-Core Processor
- **GPU:** AMD Radeon RX 6800
- **OS:** Windows 11 (`Microsoft Windows NT 10.0.26300.0`, 96 DPI / 100%)
- **Toolchain:** Rust `1.101.0` (`x86_64-pc-windows-msvc`, Edition 2024, `rust-toolchain.toml`), Visual Studio 2022 Community + Windows SDK `10.0.26100.0`
- **Commit bazowy:** `aa7e30d`
- **Zależności GPUI (zweryfikowane `cargo tree -d` — jedna wersja `gpui`):**
  - `gpui = "=0.3.0"`
  - `gpui_platform_windows = "=0.3.0"` (Direct3D 11)
  - `gpui-base = "1.1.0"`
  - `gpui-component = "1.1.0"`
  - `gpui-kit-assets = "1.1.0"`

> **Uwaga techniczna:** `gpui 0.3.0` wymaga stabilnego `std::mem::DropGuard` (Rust `>= 1.99`, dlatego przypięto `rust-toolchain.toml` do `1.101.0`). Bezpośrednie użycie `gpui_platform_windows` zamiast `gpui_platform` eliminuje konflikt zależności `unicode-properties` z `egui 0.38.1` w `diff-overlay` (który powodował opcjonalny `gpui_platform_web`).

## Porównanie wydajności i pamięci (Release, 1360×860, 100% DPI, stały zestaw danych Patch `16.24.1`, `DIFF_SCENE_HOUR=13.5`)

| Metryka | Tauri (`diff-app.exe` + WebView2, 8 procesów) | GPUI (`diff-desktop.exe`, 1 proces) | Zmiana |
|---|---:|---:|---:|
| **Private Working Set (Board, mediana 5 prób)** | 93,7 MB *(do 136,6 MB po 4,5 s)* | **50,5 MB** *(34,0 MB w Table)* | **-46% do -63%** |
| **Private Bytes (mediana 5 prób)** | 545,1 MB *(519,5–560,4 MB)* | **83,1 MB** *(67,1 MB w Table)* | **-84,8%** |
| **Working Set łącznie (mediana 5 prób)** | 297,2 MB *(do 521,8 MB)* | **91,5 MB** *(75,7 MB w Table)* | **-69% do -82%** |
| **CPU w bezczynności** | — | **0,000% – 0,033%** | cel `< 0,5%` spełniony |
| **Czas do interaktywnej Tier List (359 wpisów)** | 30–49 ms puste okno + hydracja WebView2 | **298 ms** *(od startu widoku; 524 ms od procesu)* | ciepły start ok. 0,5 s |
| **Cache ikon LRU (Board, 65 ikon)** | cache przeglądarki WebView2 | **2,3 MB CPU / 3,0 MB GPU** | budżet `16 MB / 24 MB` |
| **Cache ikon LRU (Table, 37 ikon)** | cache przeglądarki WebView2 | **1,3 MB CPU / 1,7 MB GPU** | ładowanie leniwe + overscan |

## Ocena renderowania panoramy (Etap 1.3)

Porównano buforowany `RenderImage` (rasteryzacja CPU 4×4 Bayer raz na zmianę minuty / progu 1400 px / aktywacji okna) z własnym renderowaniem proceduralnym na klatkę:

- **Czas generacji w release (`cargo test --release`):**
  - Panorama Rift `896×144` (448×72 ×2 nearest-neighbor, 516 KB BGRA): **1,35 ms** (raz na minutę).
  - Dolina boczna `336×1080` (168×540 ×2 nearest-neighbor, 1,45 MB BGRA): **3,38 ms** (raz na minutę, tylko przy szerokości ≥ 1400 px).
- **Koszt na klatkę przy buforowanym obrazie:** **0 µs CPU** i **1 quad teksturowany D3D11**.
- **Decyzja:** Zachowano prostsze rozwiązanie z buforowanym `RenderImage` oraz jawne zwalnianie starych tekstur przez `window.drop_image(...)`. Własny shader nie daje mierzalnej korzyści w jakości ani czasie klatki przy statycznej panoramie odświeżanej raz na minutę.

## Weryfikacja wizualna i testy automatyczne

- **Zrzuty zweryfikowane wizualnie:**
  - `1360×860` Board Matrix (dzień `13.5`) — zachowana paleta Obsidian Dither, fonty `Space Grotesk` / `Plus Jakarta Sans` / `JetBrains Mono`, 5-kolumnowa macierz ról, górne wyrównanie kolumn i liter tierów (`S+`), dwukolorowe logo `diff`, herby rang i natywne przyciski okna.
  - `1360×860` Table (noc `23.0`) — wirtualizowane wiersze (`uniform_list`), ciągły lewy pasek tieru, kolorowany WR + kropkowany miernik 50%, 3 klikalne ikony kontr, sortowanie dwukierunkowe i księżycowa panorama nocna z gwiazdami.
  - `1040×680` Board Matrix — brak obcięć tekstu i nagłówków, widoczny tier `S+` od góry.
  - `1600×900` Board Matrix (noc `23.0`) — poprawnie aktywowane boczne doliny (zachodnia cytadela z wodospadami, wschodni wiadukt z kryształową świątynią) z wycentrowaną kolumną główną.
- **Testy automatyczne (`cargo test -p diff-desktop`):** 7/7 zaliczonych:
  - kolejność rankingowa i deterministyczne rozstrzyganie remisów,
  - normalizacja wyszukiwania (`Kai'Sa`, `Cho’Gath`, `Lee Sin`), filtry trybu/rangi/roli i sortowanie dwukierunkowe (3-stanowy cykl),
  - ignorowanie spóźnionych odpowiedzi przy szybkiej zmianie trybu oraz obsługa błędu i ponowienia,
  - sekwencja klawisza `Escape` (menu → zapytanie → fokus) oraz emisja zdarzenia nawigacji `(champion_id, role, mode)`,
  - rozdzielone limity bajtów CPU i GPU w cache LRU + kolejka `drop_image`,
  - panorama dzienna/nocna i unikanie zbędnej regeneracji w ramach tej samej minuty,
  - spójność danych `LocalCoreDataService` z `diff-core` dla wszystkich 4 trybów.
- **Do manualnej weryfikacji na monitorze użytkownika:** kontrola skalowania systemowego Windows `125%` i `150%` (środowisko testowe pracowało w 96 DPI / 100%).
