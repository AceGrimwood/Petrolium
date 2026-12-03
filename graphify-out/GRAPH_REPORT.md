# Graph Report - Petrolium  (2026-12-03)

## Corpus Check
- 24 files · ~18,715 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 5 file(s) not represented in the graph (top: (none) 2, .ico 1, .iss 1)

## Summary
- 533 nodes · 1020 edges · 30 communities (26 shown, 4 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 41 edges (avg confidence: 0.74)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `88b6fdc6`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- App
- dashboard.rs
- benchmark.rs
- set_autostart
- sensors.rs
- tray.rs
- Petrolium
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
- kill_with_us
- update.rs
- steps
- theme.rs
- OverlayStyle
- overlay_backdrop
- Petrolium
- Level
- BACKDROP
- Appearance
- Theme

## God Nodes (most connected - your core abstractions)
1. `Stat` - 49 edges
2. `App` - 32 edges
3. `Snapshot` - 26 edges
4. `OverlayStyle` - 23 edges
5. `Appearance` - 21 edges
6. `overlay_backdrop()` - 16 edges
7. `paint()` - 15 edges
8. `Fps` - 14 edges
9. `color()` - 14 edges
10. `Level` - 13 edges

## Surprising Connections (you probably didn't know these)
- `App` --references--> `Benchmark`  [INFERRED]
  src/main.rs → src/benchmark.rs
- `App` --references--> `Run`  [INFERRED]
  src/main.rs → src/benchmark.rs
- `App` --references--> `Fps`  [INFERRED]
  src/main.rs → src/fps.rs
- `App` --references--> `History`  [INFERRED]
  src/main.rs → src/history.rs
- `App` --references--> `Choice`  [INFERRED]
  src/main.rs → src/profiles.rs

## Import Cycles
- 1-file cycle: `src/dashboard.rs -> src/dashboard.rs`

## Communities (30 total, 4 thin omitted)

### Community 0 - "App"
Cohesion: 0.08
Nodes (13): App, icon(), main(), old_settings_get_the_new_overlay_once_keeping_names(), OVERLAY_VERSION, Settings, Tab, Alerts (+5 more)

### Community 1 - "dashboard.rs"
Cohesion: 0.18
Nodes (7): axis_top_is_a_tidy_number(), card(), CARD_W, graph(), nice_ceil(), show(), color()

### Community 2 - "benchmark.rs"
Cohesion: 0.12
Nodes (20): Active, active(), age(), avg(), Benchmark, counts_throttle_episodes_not_samples(), delta(), delta_is_percent_and_refuses_mixed_scales() (+12 more)

### Community 3 - "set_autostart"
Cohesion: 0.21
Nodes (12): autostart_enabled(), RegCloseKey(), RegCreateKeyExW(), RegDeleteValueW(), RegQueryValueExW(), RegSetValueExW(), request_fps_permission(), run_key() (+4 more)

### Community 4 - "sensors.rs"
Cohesion: 0.07
Nodes (17): Alerts, fires_when_enabled_and_over_limit(), hot(), off_by_default(), CAPACITY, csv_has_header_and_blank_for_missing(), History, ring_buffer_caps_at_one_hour() (+9 more)

### Community 5 - "tray.rs"
Cohesion: 0.09
Nodes (9): Action, Open, OverlayEditor, Quit, ToggleAlwaysShow, ToggleAutostart, ToggleOverlay, icon() (+1 more)

### Community 6 - "Petrolium"
Cohesion: 0.22
Nodes (8): Features, For who, Layout, Petrolium, Platform & scope, Tech, What it won't do, Why

### Community 7 - "winapi.rs"
Cohesion: 0.12
Nodes (22): BitBlt(), BitmapInfoHeader, capture_screen(), CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC(), DeleteObject(), GetDC() (+14 more)

### Community 9 - "Stat"
Cohesion: 0.08
Nodes (20): short(), Stat, .ALL, CoreClock, CpuClock, CpuCores, CpuUsage, Fan (+12 more)

### Community 10 - "Hotkey"
Cohesion: 0.22
Nodes (8): GetMessageW(), Hotkey, CycleProfile, ToggleOverlay, ToggleRecording, Msg, RegisterHotKey(), spawn_hotkeys()

### Community 11 - "profiles.rs"
Cohesion: 0.24
Nodes (14): auto_picks_profile_by_program_ignoring_case(), Choice, Auto, Fixed, empty_program_never_matches(), game_detection_needs_frames_and_fullscreen_or_profile(), game_in_front(), is_game() (+6 more)

### Community 12 - "fps.rs"
Cohesion: 0.06
Nodes (23): Columns, extract(), finds_columns_by_name_in_any_order(), Fps, KEEP, older_frametime_column_also_works(), PRESENTMON, PRESENTMON_FILE (+15 more)

### Community 13 - "overlay.rs"
Cohesion: 0.07
Nodes (28): color_button(), move_item(), move_item_puts_it_where_dropped(), show(), stat_list(), Live, Content, core_labels() (+20 more)

### Community 14 - "foreground"
Cohesion: 0.25
Nodes (8): Foreground, foreground(), GetForegroundWindow(), GetMonitorInfoW(), GetWindowRect(), GetWindowThreadProcessId(), MonitorFromWindow(), MonitorInfo

### Community 15 - "claim_single_instance"
Cohesion: 0.21
Nodes (8): clock(), claim_single_instance(), CreateMutexW(), GetLastError(), GetLocalTime(), local_time(), SetForegroundWindow(), ShowWindow()

### Community 16 - "exe_name"
Cohesion: 0.40
Nodes (6): CloseHandle(), CreateToolhelp32Snapshot(), exe_name(), Process32FirstW(), Process32NextW(), ProcessEntry

### Community 17 - "kill_with_us"
Cohesion: 0.40
Nodes (4): AssignProcessToJobObject(), CreateJobObjectW(), kill_with_us(), SetInformationJobObject()

### Community 18 - "update.rs"
Cohesion: 0.09
Nodes (27): agent(), compares_versions_numerically(), CURRENT, download(), fetch_text(), finds_installer_and_its_checksum(), hashes_files(), INSTALLER_PREFIX (+19 more)

### Community 19 - "steps"
Cohesion: 0.12
Nodes (16): GH_TOKEN, jobs, release, name, on, push, permissions, contents (+8 more)

### Community 20 - "theme.rs"
Cohesion: 0.16
Nodes (8): apply(), custom_overlay_label_falls_back_to_default_when_blank(), DashboardView, Cards, Monitoring, default_is_afterburner_red_on_black(), repair_fixes_short_color_list_and_silly_scale(), roundtrips_through_json()

### Community 21 - "OverlayStyle"
Cohesion: 0.23
Nodes (9): default_label_color(), default_mode(), OverlayStyle, Rgba, Show, .ALL, Both, Graph (+1 more)

### Community 22 - "overlay_backdrop"
Cohesion: 0.16
Nodes (14): CreateSolidBrush(), CreateWindowExW(), dwm_osd_look(), DwmSetWindowAttribute(), FindWindowW(), GetModuleHandleW(), InvalidateRect(), overlay_backdrop() (+6 more)

### Community 23 - "Petrolium"
Cohesion: 0.22
Nodes (7): Build from source, First run, Install, Petrolium, Fallback: release from this machine, Installer notes, Releasing Petrolium

### Community 25 - "Level"
Cohesion: 0.29
Nodes (9): word_for(), Level, Bad, Dim, Good, Warn, fmt(), gpu_temp() (+1 more)

### Community 28 - "Appearance"
Cohesion: 0.58
Nodes (7): appearance_tab(), fps_section(), overlay_style(), overlay_tab(), OverlayEdit, pick(), Appearance

### Community 29 - "Theme"
Cohesion: 0.25
Nodes (7): Theme, Afterburner, .ALL, Dark, Light, Midnight, Terminal

## Knowledge Gaps
- **59 isolated node(s):** `petrolium`, `Alerts`, `Appearance`, `Benchmark`, `Dashboard` (+54 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 186 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **4 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `App` connect `App` to `benchmark.rs`, `sensors.rs`, `tray.rs`, `Hotkey`, `profiles.rs`, `fps.rs`, `foreground`, `update.rs`?**
  _High betweenness centrality (0.277) - this node is a cross-community bridge._
- **Are the 10 inferred relationships involving `App` (e.g. with `Benchmark` and `Run`) actually correct?**
  _`App` has 10 INFERRED edges - model-reasoned connections that need verification._
- **What connects `petrolium`, `Alerts`, `Appearance` to the rest of the system?**
  _59 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `App` be split into smaller, more focused modules?**
  _Cohesion score 0.07862679955703211 - nodes in this community are weakly interconnected._
- **Why does `Snapshot` connect `sensors.rs` to `App`, `dashboard.rs`, `benchmark.rs`, `overlay.rs`, `Level`?**
  _High betweenness centrality (0.113) - this node is a cross-community bridge._
- **Should `benchmark.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.11827956989247312 - nodes in this community are weakly interconnected._
- **Why does `Stat` connect `Stat` to `dashboard.rs`, `sensors.rs`, `overlay.rs`, `theme.rs`, `OverlayStyle`, `Level`, `Appearance`?**
  _High betweenness centrality (0.112) - this node is a cross-community bridge._