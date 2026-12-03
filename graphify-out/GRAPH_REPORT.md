# Graph Report - Petrolium  (2026-12-03)

## Corpus Check
- 27 files · ~19,061 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 5 file(s) not represented in the graph (top: (none) 2, .ico 1, .iss 1)

## Summary
- 589 nodes · 1121 edges · 26 communities (23 shown, 3 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 42 edges (avg confidence: 0.74)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `c0b9d2ee`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- App
- winapi_other.rs
- benchmark.rs
- set_autostart
- sensors.rs
- tray.rs
- fonts.rs
- winapi.rs
- petrolium
- Stat
- Hotkey
- profiles.rs
- fps.rs
- overlay.rs
- foreground
- claim_single_instance
- exe_name
- Action
- update.rs
- steps
- theme.rs
- Releasing Petrolium
- overlay_backdrop
- Petrolium

## God Nodes (most connected - your core abstractions)
1. `Stat` - 49 edges
2. `App` - 32 edges
3. `Snapshot` - 28 edges
4. `OverlayStyle` - 23 edges
5. `Appearance` - 21 edges
6. `paint()` - 16 edges
7. `overlay_backdrop()` - 16 edges
8. `Fps` - 14 edges
9. `color()` - 14 edges
10. `History` - 13 edges

## Surprising Connections (you probably didn't know these)
- `Settings` --references--> `Alerts`  [INFERRED]
  src/main.rs → src/alerts.rs
- `App` --references--> `Run`  [INFERRED]
  src/main.rs → src/benchmark.rs
- `App` --references--> `Benchmark`  [INFERRED]
  src/main.rs → src/benchmark.rs
- `show_runs()` --calls--> `fmt()`  [EXTRACTED]
  src/benchmark.rs → src/words.rs
- `graph()` --calls--> `color()`  [INFERRED]
  src/dashboard.rs → src/theme.rs

## Import Cycles
- 1-file cycle: `src/dashboard.rs -> src/dashboard.rs`

## Communities (26 total, 3 thin omitted)

### Community 0 - "App"
Cohesion: 0.07
Nodes (14): App, icon(), main(), old_settings_get_the_new_overlay_once_keeping_names(), OVERLAY_VERSION, Settings, Tab, Alerts (+6 more)

### Community 1 - "winapi_other.rs"
Cohesion: 0.12
Nodes (8): Foreground, foreground(), Hotkey, CycleProfile, ToggleOverlay, ToggleRecording, kill_with_us(), spawn_hotkeys()

### Community 2 - "benchmark.rs"
Cohesion: 0.12
Nodes (20): Active, active(), age(), avg(), Benchmark, counts_throttle_episodes_not_samples(), delta(), delta_is_percent_and_refuses_mixed_scales() (+12 more)

### Community 3 - "set_autostart"
Cohesion: 0.21
Nodes (12): autostart_enabled(), RegCloseKey(), RegCreateKeyExW(), RegDeleteValueW(), RegQueryValueExW(), RegSetValueExW(), request_fps_permission(), run_key() (+4 more)

### Community 4 - "sensors.rs"
Cohesion: 0.06
Nodes (22): Alerts, fires_when_enabled_and_over_limit(), hot(), off_by_default(), fills_what_exists_and_leaves_the_rest_empty(), read_num(), read_str(), reads_numbers_with_trailing_newline_and_ignores_junk() (+14 more)

### Community 5 - "tray.rs"
Cohesion: 0.09
Nodes (9): Action, Open, OverlayEditor, Quit, ToggleAlwaysShow, ToggleAutostart, ToggleOverlay, icon() (+1 more)

### Community 6 - "fonts.rs"
Cohesion: 0.18
Nodes (10): db(), family(), Installed, installed(), lists_and_loads_an_installed_font(), load(), picker(), STATE (+2 more)

### Community 7 - "winapi.rs"
Cohesion: 0.09
Nodes (30): clock(), AssignProcessToJobObject(), BACKDROP, BitBlt(), BitmapInfoHeader, capture_screen(), CreateCompatibleBitmap(), CreateCompatibleDC() (+22 more)

### Community 9 - "Stat"
Cohesion: 0.05
Nodes (35): axis_top_is_a_tidy_number(), card(), CARD_W, graph(), nice_ceil(), show(), word_for(), short() (+27 more)

### Community 10 - "Hotkey"
Cohesion: 0.22
Nodes (8): GetMessageW(), Hotkey, CycleProfile, ToggleOverlay, ToggleRecording, Msg, RegisterHotKey(), spawn_hotkeys()

### Community 11 - "profiles.rs"
Cohesion: 0.24
Nodes (14): auto_picks_profile_by_program_ignoring_case(), Choice, Auto, Fixed, empty_program_never_matches(), game_detection_needs_frames_and_fullscreen_or_profile(), game_in_front(), is_game() (+6 more)

### Community 12 - "fps.rs"
Cohesion: 0.06
Nodes (23): Columns, extract(), finds_columns_by_name_in_any_order(), Fps, KEEP, launch(), older_frametime_column_also_works(), PRESENTMON (+15 more)

### Community 13 - "overlay.rs"
Cohesion: 0.07
Nodes (28): color_button(), move_item(), move_item_puts_it_where_dropped(), show(), stat_list(), Live, Content, core_labels() (+20 more)

### Community 14 - "foreground"
Cohesion: 0.25
Nodes (8): Foreground, foreground(), GetForegroundWindow(), GetMonitorInfoW(), GetWindowRect(), GetWindowThreadProcessId(), MonitorFromWindow(), MonitorInfo

### Community 15 - "claim_single_instance"
Cohesion: 0.40
Nodes (5): claim_single_instance(), CreateMutexW(), GetLastError(), SetForegroundWindow(), ShowWindow()

### Community 16 - "exe_name"
Cohesion: 0.40
Nodes (6): CloseHandle(), CreateToolhelp32Snapshot(), exe_name(), Process32FirstW(), Process32NextW(), ProcessEntry

### Community 17 - "Action"
Cohesion: 0.20
Nodes (8): Action, Open, OverlayEditor, Quit, ToggleAlwaysShow, ToggleAutostart, ToggleOverlay, Tray

### Community 18 - "update.rs"
Cohesion: 0.10
Nodes (27): agent(), compares_versions_numerically(), CURRENT, download(), fetch_text(), finds_installer_and_its_checksum(), hashes_files(), INSTALLER_PREFIX (+19 more)

### Community 19 - "steps"
Cohesion: 0.12
Nodes (16): GH_TOKEN, jobs, release, name, on, push, permissions, contents (+8 more)

### Community 20 - "theme.rs"
Cohesion: 0.08
Nodes (32): appearance_tab(), fps_section(), overlay_style(), overlay_tab(), OverlayEdit, pick(), Appearance, apply() (+24 more)

### Community 21 - "Releasing Petrolium"
Cohesion: 0.50
Nodes (3): Fallback: release from this machine, Installer notes, Releasing Petrolium

### Community 22 - "overlay_backdrop"
Cohesion: 0.16
Nodes (14): CreateSolidBrush(), CreateWindowExW(), dwm_osd_look(), DwmSetWindowAttribute(), FindWindowW(), GetModuleHandleW(), InvalidateRect(), overlay_backdrop() (+6 more)

### Community 23 - "Petrolium"
Cohesion: 0.29
Nodes (6): Build from source, First run, Fonts, Install, Other systems and graphics cards (experimental), Petrolium

## Knowledge Gaps
- **68 isolated node(s):** `petrolium`, `Starting`, `Running`, `NoPermission`, `Dashboard` (+63 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 209 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **3 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `App` connect `App` to `benchmark.rs`, `sensors.rs`, `profiles.rs`, `fps.rs`, `update.rs`?**
  _High betweenness centrality (0.126) - this node is a cross-community bridge._
- **Are the 7 inferred relationships involving `App` (e.g. with `Benchmark` and `Run`) actually correct?**
  _`App` has 7 INFERRED edges - model-reasoned connections that need verification._
- **What connects `petrolium`, `Starting`, `Running` to the rest of the system?**
  _68 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `App` be split into smaller, more focused modules?**
  _Cohesion score 0.07439613526570048 - nodes in this community are weakly interconnected._
- **Why does `Stat` connect `Stat` to `sensors.rs`, `theme.rs`, `overlay.rs`?**
  _High betweenness centrality (0.093) - this node is a cross-community bridge._
- **Should `winapi_other.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.11578947368421053 - nodes in this community are weakly interconnected._
- **Why does `Snapshot` connect `sensors.rs` to `App`, `Stat`, `benchmark.rs`, `overlay.rs`?**
  _High betweenness centrality (0.080) - this node is a cross-community bridge._