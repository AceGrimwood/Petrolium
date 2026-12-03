# Graph Report - Petrolium  (2026-12-03)

## Corpus Check
- 13 files · ~6,172 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 2 file(s) not represented in the graph (top: (none) 2)

## Summary
- 212 nodes · 387 edges · 11 communities (10 shown, 1 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 18 edges (avg confidence: 0.71)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `5bd611ca`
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
- Theme
- petrolium
- theme.rs
- store.rs

## God Nodes (most connected - your core abstractions)
1. `Stat` - 32 edges
2. `Snapshot` - 23 edges
3. `Appearance` - 20 edges
4. `App` - 15 edges
5. `History` - 12 edges
6. `Level` - 12 edges
7. `color()` - 12 edges
8. `Theme` - 10 edges
9. `graph()` - 9 edges
10. `card()` - 9 edges

## Surprising Connections (you probably didn't know these)
- `graph()` --calls--> `color()`  [INFERRED]
  src/dashboard.rs → src/theme.rs
- `card()` --calls--> `color()`  [INFERRED]
  src/dashboard.rs → src/theme.rs
- `show()` --calls--> `color()`  [INFERRED]
  src/dashboard.rs → src/theme.rs
- `Settings` --references--> `Appearance`  [INFERRED]
  src/main.rs → src/theme.rs
- `App` --references--> `Benchmark`  [INFERRED]
  src/main.rs → src/benchmark.rs

## Import Cycles
- 1-file cycle: `src/dashboard.rs -> src/dashboard.rs`

## Communities (11 total, 1 thin omitted)

### Community 0 - "App"
Cohesion: 0.09
Nodes (14): Alerts, fires_when_enabled_and_over_limit(), hot(), off_by_default(), App, main(), Settings, Tab (+6 more)

### Community 1 - "Stat"
Cohesion: 0.08
Nodes (20): axis_top_is_a_tidy_number(), card(), CARD_W, graph(), nice_ceil(), show(), word_for(), Stat (+12 more)

### Community 2 - "benchmark.rs"
Cohesion: 0.14
Nodes (15): Active, active(), age(), avg(), Benchmark, counts_throttle_episodes_not_samples(), delta(), delta_is_percent_and_refuses_mixed_scales() (+7 more)

### Community 3 - "Snapshot"
Cohesion: 0.20
Nodes (7): CAPACITY, csv_has_header_and_blank_for_missing(), History, ring_buffer_caps_at_one_hour(), snap(), window_keeps_only_recent_samples(), Snapshot

### Community 4 - "sensors.rs"
Cohesion: 0.14
Nodes (6): idle_and_app_clocks_are_not_throttling(), reasons_are_named_in_plain_words(), SAMPLE_EVERY, Sampler, spawn(), throttle_reason()

### Community 5 - "overlay.rs"
Cohesion: 0.09
Nodes (16): MARGIN, Preset, .ALL, Detailed, Esports, Minimal, short(), show() (+8 more)

### Community 6 - "Petrolium"
Cohesion: 0.22
Nodes (8): Features, For who, Layout, Petrolium, Platform & scope, Tech, What it won't do, Why

### Community 7 - "Theme"
Cohesion: 0.25
Nodes (7): Theme, Afterburner, .ALL, Dark, Light, Midnight, Terminal

### Community 9 - "theme.rs"
Cohesion: 0.13
Nodes (14): appearance_tab(), overlay_tab(), pick(), Appearance, apply(), color(), DashboardView, Cards (+6 more)

### Community 10 - "store.rs"
Cohesion: 0.36
Nodes (3): load(), path(), save()

## Knowledge Gaps
- **32 isolated node(s):** `Dashboard`, `Overlay`, `Benchmark`, `History`, `Alerts` (+27 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 90 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **1 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Stat` connect `Stat` to `App`, `Snapshot`, `sensors.rs`, `overlay.rs`, `theme.rs`?**
  _High betweenness centrality (0.256) - this node is a cross-community bridge._
- **Are the 5 inferred relationships involving `App` (e.g. with `Benchmark` and `Run`) actually correct?**
  _`App` has 5 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Dashboard`, `Overlay`, `Benchmark` to the rest of the system?**
  _32 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `App` be split into smaller, more focused modules?**
  _Cohesion score 0.09425287356321839 - nodes in this community are weakly interconnected._
- **Why does `Snapshot` connect `Snapshot` to `App`, `Stat`, `benchmark.rs`, `sensors.rs`?**
  _High betweenness centrality (0.171) - this node is a cross-community bridge._
- **Should `Stat` be split into smaller, more focused modules?**
  _Cohesion score 0.08021390374331551 - nodes in this community are weakly interconnected._
- **Why does `App` connect `App` to `Stat`, `benchmark.rs`, `Snapshot`?**
  _High betweenness centrality (0.141) - this node is a cross-community bridge._