use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub id: String,
    pub available_at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductionTask {
    pub id: String,
    pub asset_ids: Vec<String>,
    pub depends_on: Vec<String>,
    pub resource: String,
    pub duration: u64,
    pub deadline: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reservation {
    pub resource: String,
    pub start: u64,
    pub end: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledTask {
    pub id: String,
    pub resource: String,
    pub start: u64,
    pub end: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schedule {
    pub tasks: Vec<ScheduledTask>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScheduleError {
    EmptyId,
    DuplicateAsset(String),
    DuplicateTask(String),
    DuplicateDependency {
        task: String,
        dependency: String,
    },
    EmptyAssetSet(String),
    InvalidDuration(String),
    InvalidReservation,
    ReservationConflict(String),
    MissingAsset {
        task: String,
        asset: String,
    },
    MissingDependency {
        task: String,
        dependency: String,
    },
    SelfDependency(String),
    DependencyCycle,
    DeadlineMissed {
        task: String,
        finish: u64,
        deadline: u64,
    },
    TimeOverflow(String),
}

impl fmt::Display for ScheduleError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyId => write!(
                formatter,
                "identifiers and resource names must not be empty"
            ),
            Self::DuplicateAsset(id) => write!(formatter, "duplicate asset: {id}"),
            Self::DuplicateTask(id) => write!(formatter, "duplicate task: {id}"),
            Self::DuplicateDependency { task, dependency } => {
                write!(formatter, "task {task} repeats dependency {dependency}")
            }
            Self::EmptyAssetSet(task) => write!(formatter, "task {task} has no required assets"),
            Self::InvalidDuration(task) => write!(formatter, "task {task} has zero duration"),
            Self::InvalidReservation => {
                write!(formatter, "reservation interval must have start < end")
            }
            Self::ReservationConflict(resource) => {
                write!(
                    formatter,
                    "existing reservations overlap on resource {resource}"
                )
            }
            Self::MissingAsset { task, asset } => {
                write!(formatter, "task {task} references unknown asset {asset}")
            }
            Self::MissingDependency { task, dependency } => {
                write!(
                    formatter,
                    "task {task} references unknown dependency {dependency}"
                )
            }
            Self::SelfDependency(task) => write!(formatter, "task {task} depends on itself"),
            Self::DependencyCycle => write!(formatter, "task dependencies contain a cycle"),
            Self::DeadlineMissed {
                task,
                finish,
                deadline,
            } => {
                write!(
                    formatter,
                    "task {task} finishes at {finish}, after deadline {deadline}"
                )
            }
            Self::TimeOverflow(task) => {
                write!(formatter, "time calculation overflow for task {task}")
            }
        }
    }
}

impl std::error::Error for ScheduleError {}

/// Creates a deterministic earliest-deadline-first production plan.
/// Time values use the caller's chosen integer unit (for example, minutes from epoch).
pub fn schedule(
    tasks: &[ProductionTask],
    assets: &[Asset],
    reservations: &[Reservation],
    now: u64,
) -> Result<Schedule, ScheduleError> {
    let mut asset_by_id = BTreeMap::new();
    for asset in assets {
        if asset.id.trim().is_empty() {
            return Err(ScheduleError::EmptyId);
        }
        if asset_by_id.insert(asset.id.as_str(), asset).is_some() {
            return Err(ScheduleError::DuplicateAsset(asset.id.clone()));
        }
    }

    let mut task_by_id = BTreeMap::new();
    for task in tasks {
        if task.id.trim().is_empty() || task.resource.trim().is_empty() {
            return Err(ScheduleError::EmptyId);
        }
        if task.duration == 0 {
            return Err(ScheduleError::InvalidDuration(task.id.clone()));
        }
        if task.asset_ids.is_empty() {
            return Err(ScheduleError::EmptyAssetSet(task.id.clone()));
        }
        if task_by_id.insert(task.id.as_str(), task).is_some() {
            return Err(ScheduleError::DuplicateTask(task.id.clone()));
        }
    }

    for task in tasks {
        let mut dependencies = BTreeSet::new();
        for dependency in &task.depends_on {
            if !dependencies.insert(dependency) {
                return Err(ScheduleError::DuplicateDependency {
                    task: task.id.clone(),
                    dependency: dependency.clone(),
                });
            }
            if dependency == &task.id {
                return Err(ScheduleError::SelfDependency(task.id.clone()));
            }
            if !task_by_id.contains_key(dependency.as_str()) {
                return Err(ScheduleError::MissingDependency {
                    task: task.id.clone(),
                    dependency: dependency.clone(),
                });
            }
        }
        for asset in &task.asset_ids {
            if !asset_by_id.contains_key(asset.as_str()) {
                return Err(ScheduleError::MissingAsset {
                    task: task.id.clone(),
                    asset: asset.clone(),
                });
            }
        }
    }

    let mut occupied = BTreeMap::<&str, Vec<(u64, u64)>>::new();
    for reservation in reservations {
        if reservation.resource.trim().is_empty() {
            return Err(ScheduleError::EmptyId);
        }
        if reservation.start >= reservation.end {
            return Err(ScheduleError::InvalidReservation);
        }
        occupied
            .entry(reservation.resource.as_str())
            .or_default()
            .push((reservation.start, reservation.end));
    }
    for (resource, intervals) in &mut occupied {
        intervals.sort_unstable();
        if intervals.windows(2).any(|pair| pair[1].0 < pair[0].1) {
            return Err(ScheduleError::ReservationConflict((*resource).to_owned()));
        }
    }

    let mut remaining: BTreeSet<&str> = task_by_id.keys().copied().collect();
    let mut completion = BTreeMap::<&str, u64>::new();
    let mut planned = Vec::with_capacity(tasks.len());

    while !remaining.is_empty() {
        let mut ready: Vec<&ProductionTask> = remaining
            .iter()
            .filter_map(|id| {
                let task = task_by_id[id];
                task.depends_on
                    .iter()
                    .all(|dependency| completion.contains_key(dependency.as_str()))
                    .then_some(task)
            })
            .collect();
        if ready.is_empty() {
            return Err(ScheduleError::DependencyCycle);
        }
        ready.sort_by(|left, right| {
            left.deadline
                .cmp(&right.deadline)
                .then_with(|| left.id.cmp(&right.id))
        });
        let task = ready[0];

        let mut earliest = now;
        for asset_id in &task.asset_ids {
            earliest = earliest.max(asset_by_id[asset_id.as_str()].available_at);
        }
        for dependency in &task.depends_on {
            earliest = earliest.max(completion[dependency.as_str()]);
        }

        let intervals = occupied.entry(task.resource.as_str()).or_default();
        intervals.sort_unstable();
        let mut start = earliest;
        for &(reserved_start, reserved_end) in intervals.iter() {
            let end = start
                .checked_add(task.duration)
                .ok_or_else(|| ScheduleError::TimeOverflow(task.id.clone()))?;
            if end <= reserved_start {
                break;
            }
            if start < reserved_end {
                start = reserved_end;
            }
        }
        let end = start
            .checked_add(task.duration)
            .ok_or_else(|| ScheduleError::TimeOverflow(task.id.clone()))?;
        if end > task.deadline {
            return Err(ScheduleError::DeadlineMissed {
                task: task.id.clone(),
                finish: end,
                deadline: task.deadline,
            });
        }

        intervals.push((start, end));
        intervals.sort_unstable();
        completion.insert(task.id.as_str(), end);
        planned.push(ScheduledTask {
            id: task.id.clone(),
            resource: task.resource.clone(),
            start,
            end,
        });
        remaining.remove(task.id.as_str());
    }

    planned.sort_by(|left, right| {
        left.start
            .cmp(&right.start)
            .then_with(|| left.resource.cmp(&right.resource))
            .then_with(|| left.id.cmp(&right.id))
    });
    Ok(Schedule { tasks: planned })
}

#[cfg(test)]
mod tests {
    use super::{Asset, ProductionTask, Reservation, ScheduleError, ScheduledTask, schedule};

    fn task(
        id: &str,
        assets: &[&str],
        depends_on: &[&str],
        resource: &str,
        duration: u64,
        deadline: u64,
    ) -> ProductionTask {
        ProductionTask {
            id: id.into(),
            asset_ids: assets.iter().map(|asset| (*asset).into()).collect(),
            depends_on: depends_on
                .iter()
                .map(|dependency| (*dependency).into())
                .collect(),
            resource: resource.into(),
            duration,
            deadline,
        }
    }

    #[test]
    fn schedules_assets_dependencies_and_deadlines() {
        let result = schedule(
            &[
                task("edit", &["graphics"], &["ingest"], "suite-a", 2, 14),
                task("ingest", &["footage"], &[], "ingest-1", 3, 20),
            ],
            &[
                Asset {
                    id: "footage".into(),
                    available_at: 2,
                },
                Asset {
                    id: "graphics".into(),
                    available_at: 8,
                },
            ],
            &[],
            0,
        )
        .expect("valid production plan");
        assert_eq!(
            result.tasks,
            vec![
                ScheduledTask {
                    id: "ingest".into(),
                    resource: "ingest-1".into(),
                    start: 2,
                    end: 5
                },
                ScheduledTask {
                    id: "edit".into(),
                    resource: "suite-a".into(),
                    start: 8,
                    end: 10
                },
            ]
        );
    }

    #[test]
    fn fills_resource_gaps_around_existing_reservations() {
        let result = schedule(
            &[
                task("short", &["a"], &[], "suite", 4, 20),
                task("late", &["a"], &[], "suite", 3, 20),
            ],
            &[Asset {
                id: "a".into(),
                available_at: 0,
            }],
            &[Reservation {
                resource: "suite".into(),
                start: 5,
                end: 10,
            }],
            0,
        )
        .expect("reservations can be scheduled around");
        assert_eq!(result.tasks[0].start, 0);
        assert_eq!(result.tasks[1].start, 10);
    }

    #[test]
    fn rejects_conflicts_and_deadline_misses() {
        let assets = [Asset {
            id: "a".into(),
            available_at: 0,
        }];
        assert_eq!(
            schedule(
                &[],
                &assets,
                &[
                    Reservation {
                        resource: "suite".into(),
                        start: 1,
                        end: 4
                    },
                    Reservation {
                        resource: "suite".into(),
                        start: 3,
                        end: 5
                    },
                ],
                0
            ),
            Err(ScheduleError::ReservationConflict("suite".into()))
        );
        assert_eq!(
            schedule(&[task("render", &["a"], &[], "gpu", 5, 4)], &assets, &[], 0),
            Err(ScheduleError::DeadlineMissed {
                task: "render".into(),
                finish: 5,
                deadline: 4
            })
        );
    }

    #[test]
    fn rejects_missing_assets_dependencies_and_cycles() {
        let asset = [Asset {
            id: "a".into(),
            available_at: 0,
        }];
        assert!(matches!(
            schedule(&[task("x", &["unknown"], &[], "r", 1, 5)], &asset, &[], 0),
            Err(ScheduleError::MissingAsset { .. })
        ));
        assert!(matches!(
            schedule(
                &[task("x", &["a"], &["missing"], "r", 1, 5)],
                &asset,
                &[],
                0
            ),
            Err(ScheduleError::MissingDependency { .. })
        ));
        assert_eq!(
            schedule(
                &[
                    task("x", &["a"], &["y"], "r", 1, 5),
                    task("y", &["a"], &["x"], "r", 1, 5),
                ],
                &asset,
                &[],
                0
            ),
            Err(ScheduleError::DependencyCycle)
        );
    }
}
