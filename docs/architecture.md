# Architecture

## Domain model

- `Asset` identifies required production media and its earliest availability time.
- `ProductionTask` identifies a job, required asset IDs, prerequisite task IDs, exclusive resource, duration, and finish-by deadline.
- `Reservation` describes an already-booked half-open resource interval `[start, end)`.
- `ScheduledTask` records the resulting interval; `Schedule` is ordered deterministically by start, resource, and task ID.

## Planning flow

1. Validate identifiers, uniqueness, positive durations, required assets, dependency references, reservation intervals, and existing reservation conflicts.
2. Repeatedly choose a dependency-ready task by earliest deadline, then task ID.
3. Set its release time to the latest of `now`, asset availability, and dependency completion.
4. Place it in the earliest contiguous gap on its exclusive resource; skip existing reservations and previously planned work.
5. Reject the plan if its finish exceeds its deadline. If no task is dependency-ready, reject the dependency cycle.

The planner is deterministic and respects all returned constraints. Earliest-deadline-first is a practical heuristic for this problem and does not claim global optimality for arbitrary precedence/resource scheduling.

## Boundaries

The library is in-memory and has no persistence, wall-clock parsing, media file access, or distributed locking. Callers own the time unit and must provide a consistent snapshot of assets and reservations. Adjacent half-open intervals do not conflict.
