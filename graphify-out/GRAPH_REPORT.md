# Graph Report - Petrolium  (2026-12-03)

## Corpus Check
- 11 files · ~3,487 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 1 file(s) not represented in the graph (top: (none) 1)

## Summary
- 146 nodes · 248 edges · 9 communities (8 shown, 1 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 10 edges (avg confidence: 0.6)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `93d4b46b`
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
- words.rs
- petrolium

## God Nodes (most connected - your core abstractions)
1. `Stat` - 25 edges
2. `Snapshot` - 21 edges
3. `App` - 14 edges
4. `History` - 11 edges
5. `Benchmark` - 9 edges
6. `Preset` - 9 edges
7. `card()` - 8 edges
8. `Tab` - 8 edges
9. `show()` - 8 edges
10. `spawn()` - 8 edges

## Surprising Connections (you probably didn't know these)
- `Settings` --references--> `Alerts`  [INFERRED]
  src/main.rs → src/alerts.rs
- `App` --references--> `Run`  [INFERRED]
  src/main.rs → src/benchmark.rs
- `App` --references--> `Benchmark`  [INFERRED]
  src/main.rs → src/benchmark.rs
- `App` --references--> `History`  [INFERRED]
  src/main.rs → src/history.rs
- `Settings` --references--> `Preset`  [INFERRED]
  src/main.rs → src/overlay.rs

## Import Cycles
- None detected.

## Communities (9 total, 1 thin omitted)

### Community 0 - "App"
Cohesion: 0.11
Nodes (12): App, main(), Settings, Tab, Alerts, Benchmark, Dashboard, History (+4 more)

### Community 1 - "Stat"
Cohesion: 0.09
Nodes (16): card(), show(), word_for(), Stat, .ALL, CoreClock, CpuClock, CpuUsage (+8 more)

### Community 2 - "benchmark.rs"
Cohesion: 0.14
Nodes (11): Active, avg(), Benchmark, delta(), DURATION, LAYERS, Run, SCENE (+3 more)

### Community 3 - "Snapshot"
Cohesion: 0.16
Nodes (4): Alerts, CAPACITY, History, Snapshot

### Community 4 - "sensors.rs"
Cohesion: 0.17
Nodes (4): SAMPLE_EVERY, Sampler, spawn(), throttle_reason()

### Community 5 - "overlay.rs"
Cohesion: 0.19
Nodes (7): Preset, .ALL, Detailed, Esports, Minimal, short(), show()

### Community 6 - "Petrolium"
Cohesion: 0.22
Nodes (8): Features, For who, Layout, Petrolium, Platform & scope, Tech, What it won't do, Why

### Community 7 - "words.rs"
Cohesion: 0.46
Nodes (6): BAD, DIM, GOOD, gpu_temp(), load(), WARN

## Knowledge Gaps
- **20 isolated node(s):** `petrolium`, `Dashboard`, `Overlay`, `Benchmark`, `History` (+15 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 62 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **1 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Stat` connect `Stat` to `App`, `Snapshot`, `sensors.rs`, `overlay.rs`?**
  _High betweenness centrality (0.248) - this node is a cross-community bridge._
- **Are the 5 inferred relationships involving `App` (e.g. with `Benchmark` and `Run`) actually correct?**
  _`App` has 5 INFERRED edges - model-reasoned connections that need verification._
- **What connects `petrolium`, `Dashboard`, `Overlay` to the rest of the system?**
  _20 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `App` be split into smaller, more focused modules?**
  _Cohesion score 0.10591133004926108 - nodes in this community are weakly interconnected._
- **Why does `Snapshot` connect `Snapshot` to `App`, `Stat`, `benchmark.rs`, `sensors.rs`?**
  _High betweenness centrality (0.211) - this node is a cross-community bridge._
- **Should `Stat` be split into smaller, more focused modules?**
  _Cohesion score 0.09259259259259259 - nodes in this community are weakly interconnected._
- **Why does `App` connect `App` to `Stat`, `benchmark.rs`, `Snapshot`?**
  _High betweenness centrality (0.194) - this node is a cross-community bridge._