# Graph Report - Petrolium  (2026-12-03)

## Corpus Check
- 13 files · ~5,916 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 2 file(s) not represented in the graph (top: (none) 2)

## Summary
- 211 nodes · 395 edges · 11 communities (10 shown, 1 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 18 edges (avg confidence: 0.71)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `7ef81bf6`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- App
- Stat
- benchmark.rs
- Snapshot
- sensors.rs
- overlay.rs
- Petrolium
- dashboard.rs
- petrolium
- theme.rs
- store.rs

## God Nodes (most connected - your core abstractions)
1. `Stat` - 32 edges
2. `Snapshot` - 23 edges
3. `Appearance` - 20 edges
4. `App` - 14 edges
5. `History` - 12 edges
6. `color()` - 12 edges
7. `Level` - 12 edges
8. `card()` - 10 edges
9. `Theme` - 10 edges
10. `Benchmark` - 9 edges

## Surprising Connections (you probably didn't know these)
- `App` --references--> `Run`  [INFERRED]
  src/main.rs → src/benchmark.rs
- `App` --references--> `Benchmark`  [INFERRED]
  src/main.rs → src/benchmark.rs
- `App` --references--> `History`  [INFERRED]
  src/main.rs → src/history.rs
- `Settings` --references--> `Appearance`  [INFERRED]
  src/main.rs → src/theme.rs
- `App` --references--> `Snapshot`  [INFERRED]
  src/main.rs → src/sensors.rs

## Import Cycles
- 1-file cycle: `src/dashboard.rs -> src/dashboard.rs`

## Communities (11 total, 1 thin omitted)

### Community 0 - "App"
Cohesion: 0.11
Nodes (11): Alerts, App, main(), Settings, Tab, Alerts, Appearance, Benchmark (+3 more)

### Community 1 - "Stat"
Cohesion: 0.11
Nodes (13): Stat, .ALL, CoreClock, CpuClock, CpuUsage, Fan, GpuTemp, GpuUsage (+5 more)

### Community 2 - "benchmark.rs"
Cohesion: 0.14
Nodes (15): Active, active(), age(), avg(), Benchmark, counts_throttle_episodes_not_samples(), delta(), delta_is_percent_and_refuses_mixed_scales() (+7 more)

### Community 3 - "Snapshot"
Cohesion: 0.16
Nodes (10): fires_when_enabled_and_over_limit(), hot(), off_by_default(), CAPACITY, csv_has_header_and_blank_for_missing(), History, ring_buffer_caps_at_one_hour(), snap() (+2 more)

### Community 4 - "sensors.rs"
Cohesion: 0.14
Nodes (6): idle_and_app_clocks_are_not_throttling(), reasons_are_named_in_plain_words(), SAMPLE_EVERY, Sampler, spawn(), throttle_reason()

### Community 5 - "overlay.rs"
Cohesion: 0.12
Nodes (8): MARGIN, Preset, .ALL, Detailed, Esports, Minimal, short(), show()

### Community 6 - "Petrolium"
Cohesion: 0.22
Nodes (8): Features, For who, Layout, Petrolium, Platform & scope, Tech, What it won't do, Why

### Community 7 - "dashboard.rs"
Cohesion: 0.13
Nodes (15): axis_top_is_a_tidy_number(), card(), graph(), nice_ceil(), show(), word_for(), color(), Level (+7 more)

### Community 9 - "theme.rs"
Cohesion: 0.10
Nodes (20): appearance_tab(), overlay_tab(), pick(), Appearance, apply(), DashboardView, Cards, Monitoring (+12 more)

### Community 10 - "store.rs"
Cohesion: 0.31
Nodes (3): load(), path(), save()

## Knowledge Gaps
- **32 isolated node(s):** `petrolium`, `Dashboard`, `Overlay`, `Benchmark`, `History` (+27 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 89 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **1 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Stat` connect `Stat` to `App`, `Snapshot`, `sensors.rs`, `overlay.rs`, `dashboard.rs`, `theme.rs`?**
  _High betweenness centrality (0.249) - this node is a cross-community bridge._
- **Are the 5 inferred relationships involving `App` (e.g. with `Benchmark` and `Run`) actually correct?**
  _`App` has 5 INFERRED edges - model-reasoned connections that need verification._
- **What connects `petrolium`, `Dashboard`, `Overlay` to the rest of the system?**
  _32 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `App` be split into smaller, more focused modules?**
  _Cohesion score 0.11231884057971014 - nodes in this community are weakly interconnected._
- **Why does `Snapshot` connect `Snapshot` to `App`, `benchmark.rs`, `sensors.rs`, `dashboard.rs`?**
  _High betweenness centrality (0.171) - this node is a cross-community bridge._
- **Should `Stat` be split into smaller, more focused modules?**
  _Cohesion score 0.1111111111111111 - nodes in this community are weakly interconnected._
- **Why does `App` connect `App` to `Stat`, `benchmark.rs`, `Snapshot`?**
  _High betweenness centrality (0.123) - this node is a cross-community bridge._