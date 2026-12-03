# Graph Report - Petrolium  (2026-12-03)

## Corpus Check
- 18 files · ~16,411 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 3 file(s) not represented in the graph (top: (none) 2, .exe 1)

## Summary
- 450 nodes · 882 edges · 20 communities (19 shown, 1 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 35 edges (avg confidence: 0.71)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `e9e30226`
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
- clock
- serialize

## God Nodes (most connected - your core abstractions)
1. `Stat` - 49 edges
2. `App` - 30 edges
3. `Snapshot` - 26 edges
4. `OverlayStyle` - 23 edges
5. `Appearance` - 21 edges
6. `paint()` - 15 edges
7. `color()` - 14 edges
8. `Fps` - 14 edges
9. `Level` - 13 edges
10. `History` - 13 edges

## Surprising Connections (you probably didn't know these)
- `stat_list()` --calls--> `color()`  [INFERRED]
  src/editor.rs → src/theme.rs
- `Settings` --references--> `Alerts`  [INFERRED]
  src/main.rs → src/alerts.rs
- `Settings` --references--> `Profile`  [INFERRED]
  src/main.rs → src/profiles.rs
- `Settings` --references--> `Appearance`  [INFERRED]
  src/main.rs → src/theme.rs
- `App` --references--> `Benchmark`  [INFERRED]
  src/main.rs → src/benchmark.rs

## Import Cycles
- 1-file cycle: `src/dashboard.rs -> src/dashboard.rs`

## Communities (20 total, 1 thin omitted)

### Community 0 - "App"
Cohesion: 0.08
Nodes (12): App, main(), old_settings_get_the_new_overlay_once_keeping_names(), OVERLAY_VERSION, Settings, Tab, Alerts, Appearance (+4 more)

### Community 1 - "dashboard.rs"
Cohesion: 0.06
Nodes (37): appearance_tab(), fps_section(), overlay_style(), overlay_tab(), OverlayEdit, pick(), axis_top_is_a_tidy_number(), card() (+29 more)

### Community 2 - "benchmark.rs"
Cohesion: 0.12
Nodes (20): Active, active(), age(), avg(), Benchmark, counts_throttle_episodes_not_samples(), delta(), delta_is_percent_and_refuses_mixed_scales() (+12 more)

### Community 3 - "set_autostart"
Cohesion: 0.21
Nodes (12): autostart_enabled(), RegCloseKey(), RegCreateKeyExW(), RegDeleteValueW(), RegQueryValueExW(), RegSetValueExW(), request_fps_permission(), run_key() (+4 more)

### Community 4 - "sensors.rs"
Cohesion: 0.08
Nodes (17): Alerts, fires_when_enabled_and_over_limit(), hot(), off_by_default(), CAPACITY, csv_has_header_and_blank_for_missing(), History, ring_buffer_caps_at_one_hour() (+9 more)

### Community 5 - "tray.rs"
Cohesion: 0.09
Nodes (9): Action, Open, OverlayEditor, Quit, ToggleAlwaysShow, ToggleAutostart, ToggleOverlay, icon() (+1 more)

### Community 6 - "Petrolium"
Cohesion: 0.22
Nodes (8): Features, For who, Layout, Petrolium, Platform & scope, Tech, What it won't do, Why

### Community 7 - "winapi.rs"
Cohesion: 0.13
Nodes (22): BitBlt(), BitmapInfoHeader, capture_screen(), CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC(), DeleteObject(), GetDC() (+14 more)

### Community 9 - "Stat"
Cohesion: 0.06
Nodes (25): Preset, .ALL, Detailed, Esports, Minimal, short(), Stat, .ALL (+17 more)

### Community 10 - "Hotkey"
Cohesion: 0.22
Nodes (8): GetMessageW(), Hotkey, CycleProfile, ToggleOverlay, ToggleRecording, Msg, RegisterHotKey(), spawn_hotkeys()

### Community 11 - "profiles.rs"
Cohesion: 0.24
Nodes (14): auto_picks_profile_by_program_ignoring_case(), Choice, Auto, Fixed, empty_program_never_matches(), game_detection_needs_frames_and_fullscreen_or_profile(), game_in_front(), is_game() (+6 more)

### Community 12 - "fps.rs"
Cohesion: 0.07
Nodes (19): Columns, extract(), finds_columns_by_name_in_any_order(), Fps, KEEP, older_frametime_column_also_works(), PRESENTMON, PRESENTMON_FILE (+11 more)

### Community 13 - "overlay.rs"
Cohesion: 0.07
Nodes (32): color_button(), move_item(), move_item_puts_it_where_dropped(), show(), stat_list(), Live, Content, core_labels() (+24 more)

### Community 14 - "foreground"
Cohesion: 0.25
Nodes (8): Foreground, foreground(), GetForegroundWindow(), GetMonitorInfoW(), GetWindowRect(), GetWindowThreadProcessId(), MonitorFromWindow(), MonitorInfo

### Community 15 - "claim_single_instance"
Cohesion: 0.22
Nodes (9): claim_single_instance(), CreateMutexW(), DwmSetWindowAttribute(), FindWindowW(), GetLastError(), prepare_overlay(), SetForegroundWindow(), SetLayeredWindowAttributes() (+1 more)

### Community 16 - "exe_name"
Cohesion: 0.40
Nodes (6): CloseHandle(), CreateToolhelp32Snapshot(), exe_name(), Process32FirstW(), Process32NextW(), ProcessEntry

### Community 17 - "kill_with_us"
Cohesion: 0.40
Nodes (4): AssignProcessToJobObject(), CreateJobObjectW(), kill_with_us(), SetInformationJobObject()

### Community 18 - "clock"
Cohesion: 0.67
Nodes (3): clock(), GetLocalTime(), local_time()

### Community 19 - "serialize"
Cohesion: 0.31
Nodes (3): load(), path(), save()

## Knowledge Gaps
- **54 isolated node(s):** `petrolium`, `Dashboard`, `Overlay`, `Benchmark`, `History` (+49 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 157 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **1 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `App` connect `App` to `benchmark.rs`, `sensors.rs`, `tray.rs`, `Hotkey`, `profiles.rs`, `fps.rs`, `foreground`?**
  _High betweenness centrality (0.290) - this node is a cross-community bridge._
- **Are the 9 inferred relationships involving `App` (e.g. with `Benchmark` and `Run`) actually correct?**
  _`App` has 9 INFERRED edges - model-reasoned connections that need verification._
- **What connects `petrolium`, `Dashboard`, `Overlay` to the rest of the system?**
  _54 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `App` be split into smaller, more focused modules?**
  _Cohesion score 0.08333333333333333 - nodes in this community are weakly interconnected._
- **Why does `Stat` connect `Stat` to `dashboard.rs`, `sensors.rs`, `overlay.rs`?**
  _High betweenness centrality (0.142) - this node is a cross-community bridge._
- **Should `dashboard.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.05803571428571429 - nodes in this community are weakly interconnected._
- **Why does `Snapshot` connect `sensors.rs` to `App`, `dashboard.rs`, `benchmark.rs`, `overlay.rs`?**
  _High betweenness centrality (0.136) - this node is a cross-community bridge._