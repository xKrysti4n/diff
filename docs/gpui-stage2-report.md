# Raport Etapu 2 — Migracja pozostałych widoków do GPUI (`diff-desktop`)

Data: 2026-12-27  
Sprzęt testowy: AMD Ryzen 7 5700X, AMD Radeon RX 6800, Windows 11 (`10.0.26300.0`), 96 DPI (100%), Rust `1.101.0` (`x86_64-pc-windows-msvc`, Edition 2024).

## 1. Wydzielone współdzielone biblioteki

Zgodnie z `PLAN-GPUI.md` współdzielona grafika i komponenty UI zostały wydzielone z `apps/diff-desktop` do dedykowanych crate'ów w workspace:

- **`crates/diff-graphics`**:
  - `rift_scene.rs` — 1:1 port `riftScene.ts` (panorama Rift zależna od pory dnia + boczne doliny ≥1400 px, buforowana w `SceneCache` bez pętli animacji).
  - `regions.rs` — wszystkie 13 palet regionów Runeterry (`Ionia`, `Noxus`, `Demacia`, `Piltover`, `Zaun`, `Freljord`, `Shurima`, `ShadowIsles`, `Targon`, `Bilgewater`, `Void`, `BandleCity`, `Ixtal`), mapowanie bohaterów, algorytm ordered Bayer 4×4 dithering dla hero splasha (`dither_hero_splash_bgra`) oraz proceduralne doliny regionalne (`render_region_valley_bgra`).
  - `image_cache.rs` — współdzielony cache LRU (`SharedImageCache`) z osobnymi limitami CPU/GPU oraz asynchronicznym ditherowaniem splashy (`get_or_request_dithered_splash`).
- **`crates/diff-ui`**:
  - `theme.rs` — tokeny Obsidian Dither, kolory tierów/rzadkości/ścieżek run/rang oraz `apply_obsidian_theme`.
  - `assets.rs` — `DiffAssets` (wbudowane ikony SVG dla wszystkich widoków Etapu 1 i 2 + fonty Space Grotesk, Plus Jakarta Sans, JetBrains Mono).
  - `components.rs` — współdzielone kontrolki (`view_masthead`, `game_icon`, `tooltip_card`, `dither_rule`, `stat_box`, `toggle_switch`, `led_dot`).

## 2. Zrealizowany zakres (2.1 – 2.5)

| Podetap | Widok | Zaimplementowany zakres | Status |
|---|---|---|---|
| **2.1** | **Champion** (`views/champion.rs`) | Otwieranie z Tier List (Board & Table) z dokładnym `(champion_id, role, mode)` i powrót (`← Tier List` / `Alt+←`), Hero KPIs, Bayer 4×4 regional splash, 13 regionalnych dolin widescreen, interaktywny Rune Matrix + 3×3 stat shards, Item Progression, 1–18 Skill Grid, Diversity cards, Items Matrix 2\|3\|4\|5 z cross-highlightingiem, Matchups z filtrowaniem/sortowaniem, ARAM Mayhem Augments, Pin/Unpin ulubionych oraz 1-klikowy import run i czarów do LCU. | Zrealizowane i zweryfikowane |
| **2.2** | **Draft** (`views/draft.rs`) | Panele Ally/Enemy Team z rolami i banami, Win Probability + profil obrażeń AD/AP/True, zakładki Pick/Ban/Build, rekomendacje `DraftEngine`, inline panel buildu, `DraftBanner` (Champ Select + In Game), odtwarzanie wbudowanych fixture i przejścia scenariuszy mock aż po start meczu i rozłączenie. | Zrealizowane i zweryfikowane |
| **2.3** | **Augments** (`views/augments.rs`) | `view_masthead`, filtr bohatera (przez paletę), filtr rzadkości (All/Prismatic/Gold/Silver), wyszukiwanie, spotlight 3 kart wykrytego rolla ARAM Mayhem (`Best Pick` / `Pickable` / `Reroll`), tooltipy oraz czyszczenie stanu wykrytych opcji po rozłączeniu. | Zrealizowane i zweryfikowane |
| **2.4** | **Settings** (`views/settings.rs`) | 3 sekcje (`General`, `Overlay HUD`, `Data & LCU`): auto-import run/czarów, domyślna kolejka, skróty klawiszowe, sprawdzanie aktualizacji (GitHub Releases), sterowanie overlayem `diff-overlay` (Launch / Lock / Stop + hotkeye), status LCU, tryb Mock/Replay + nagrywanie/odtwarzanie fixture, status i odświeżanie cache DDragon, konfiguracja endpointów i trwałość w `%LOCALAPPDATA%\diff\config.json`. | Zrealizowane i zweryfikowane |
| **2.5** | **Elementy globalne** (`views/overlays.rs`, `shell.rs`) | Command Palette (`Ctrl+K`, tryb Pin, Draft picker, Augment champion filter) z nawigacją `↑`/`↓`/`Enter`/`Esc`, skróty `Alt+1..4`, `Alt+←/→`, `/`, `?`, `Esc`, toasty, okna dialogowe (`HUD`, `League Client / Mock Scenarios`, `Shortcuts`, `Feedback`), pasek dolny z przypiętymi bohaterami oraz aktywna detekcja stanu klienta League. | Zrealizowane i zweryfikowane |

## 3. Wyniki testów automatycznych

Uruchomiono `cargo test -p diff-desktop` oraz `cargo check --workspace` (0 błędów, 0 ostrzeżeń w `diff-desktop`, `diff-ui`, `diff-graphics`):

- `tests/tierlist_tests.rs` (Etap 1 — regresja): **7 / 7 passed**
- `tests/stage2_tests.rs` (Etap 2 — 2.1–2.5): **6 / 6 passed**
  - `stage2_1_champion_open_from_tierlist_and_return`
  - `stage2_1_runeterra_regions_and_bayer_dithering`
  - `stage2_2_draft_engine_fixtures_and_mock_lifecycle`
  - `stage2_3_augments_search_detected_roll_and_disconnect_clear`
  - `stage2_4_settings_config_persistence_and_status`
  - `stage2_5_command_palette_and_shortcuts_model`

## 4. Pomiary pamięci RAM (release `diff-desktop.exe` vs Tauri baseline)

Pomiary zebrane na binarce `--release` (`target/release/diff-desktop.exe`) z pełnym lokalnym datasetem (`meta-dataset.json` + katalog 16.24.1 + 64M-meczowy dataset ARAM Mayhem):

| Widok (GPUI release) | Rozmiar okna | Private Working Set | Working Set | Private Bytes |
|---|---:|---:|---:|---:|
| **Settings** | 1360×860 | **29.5 MB** | 70.9 MB | 59.6 MB |
| **Draft** | 1360×860 | **38.4 MB** | 81.0 MB | 72.2 MB |
| **Champion (Ahri / Ionia)** | 1360×860 | **38.9 MB** | 81.4 MB | 75.3 MB |
| **Augments (ARAM Mayhem In-Game + roll)** | 1360×860 | **43.8 MB** | 86.7 MB | 76.4 MB |
| **Champion widescreen (z dolinami Ionii)** | 1600×900 | **49.1 MB** | 91.6 MB | 88.5 MB |
| **Tier List Board (regresja)** | 1360×860 | **51.6 MB** | 94.1 MB | 84.1 MB |
| *Referencja: Tauri + WebView2 (Etap 0/1)* | *1360×860* | *93.7–136.6 MB* | *—* | *545.1 MB* |

Wszystkie 5 ekranów mieszczą się wyraźnie poniżej celów z sekcji 4 planu (`< 100 MB` w spoczynku, `< 150 MB` przy przeglądaniu buildów), utrzymując ~2–3× niższy Private Working Set i ~6–9× niższe Private Bytes względem wersji Tauri + WebView2.

## 5. Weryfikacja wizualna (zrzuty ekranu)

Zweryfikowano wzrokowo zrzuty wszystkich widoków w `1360×860` oraz `1600×900` (widescreen):
- Podczas inspekcji wyłapano i natychmiast poprawiono kontrast badge'a regionu (`Ionia`) i przycisku `Spells` na jasnych fragmentach splasha, a także kolejność uruchomienia subskrypcji `EventBus` oraz deterministyczne mapowanie syntetycznych ID z `MockLeagueAdapter` na 3 karty wykrytego rolla w ARAM Mayhem.
- Aplikacja Tauri (`apps/diff-app`) pozostaje w pełni nienaruszona jako punkt odniesienia do Etapu 5.

## 6. Korekta po porównaniu z Tauri — port 1:1 z kodu źródłowego

Pierwsza wersja widoków Etapu 2 nie odwzorowywała aktualnych ekranów Tauri (m.in. przeprojektowany w `aa7e30d` Draft z Command Deck, `ChampionView` z kartami buildów i zakładkami `Overview / Items / Matchups / Augments`, płaski `AugmentsView` oraz `SettingsView` i powłoka `App.tsx`). Widoki zostały przepisane bezpośrednio na podstawie kodu TSX/CSS Tauri:

- **Powłoka** (`views/chrome.rs`): górna belka 52 px (`.ds-chrome`), dolna belka 48 px (`.ds-bottom-bar`: `Offline`, `PINNED +`, `Pin favorites with +`, `Shortcuts`, `Feedback`, `Settings`), `DraftBanner` (`.ds-live`) oraz wspólny `ViewMasthead` (`.ds-mast`, 136 px, panorama Rift z maską i `Patch` pillem).
- **Champion / Builds** (`views/builds.rs`): hero 222 px z Bayer 4×4 splash (1280×? dla 1600 px z dolinami regionu), topbar, statystyki, zakładki, karty `Recommended / Highest WR / Most played`, interaktywne runy + stat shardy, `Item path` z `Situational`, siatka `Skill order` 1–18, zakładki `Items` / `Matchups` / `Augments` i dialogi `Game mode` / `Lane matchup`.
- **Draft** (`views/draft_deck.rs`, `views/draft_sheet.rs`): obie szyny drużyn z lanami i banami, pas szansy zwycięstwa z panoramą Rift (zmierzch/noc wg fazy), pasek filtrów, siatka 6 kart z tierami i deltami, pasek CTA `Lock in`, przyklejony dock championa oraz 3-kolumnowy arkusz `Builds / Runes / Spells` + `Item explorer` (`By slot / Core sets / Early game`).
- **Augments** (`views/augments.rs`): płaska lista `.ds-sheet`, filtr rzadkości i wyszukiwanie, karty wykrytego rolla oraz wiersze z ikoną, rzadkością, opisem i `WR` / `Δpp`.
- **Settings** (`views/settings.rs`): zakładki `General / Overlay HUD / Data & LCU` w mastheadzie, płaskie listy z przełącznikami, domyślna kolejka, aktualizacje, hotkeye, status LCU, fixtures, statystyki cache i pola endpointów.

Weryfikacja końcowa: `cargo test -p diff-desktop` (13/13), `cargo check --workspace`, build `--release`, zrzuty wszystkich widoków w `1360×860` oraz `1600×900` (Champion) porównane z referencyjnymi ekranami Tauri.
