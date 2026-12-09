# eco-media-workload-scheduler

A deterministic Rust planner for media production pipelines. It plans ingest, edit, render, mix, and delivery work against asset availability, task dependencies, resource reservations, and hard deadlines.

## Run

```powershell
cargo run
```

The example prints a small episode plan. The library API is `schedule(tasks, assets, reservations, now)`: all time values use one caller-selected integer unit (for example, minutes from an epoch).

## Validate

```powershell
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo build --all-targets
```

The scheduler rejects unknown assets/dependencies, cycles, invalid or overlapping external reservations, and work that cannot meet its deadline. It uses deterministic earliest-deadline-first ordering and is a planning heuristic, not a proof of globally optimal schedules.

See [Architecture](docs/architecture.md) and the [project site](docs/index.html).
