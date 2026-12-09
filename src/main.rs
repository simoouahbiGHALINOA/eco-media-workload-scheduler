use eco_media_workload_scheduler::{Asset, ProductionTask, schedule};

fn main() {
    let assets = [
        Asset {
            id: "episode-42-footage".into(),
            available_at: 0,
        },
        Asset {
            id: "episode-42-score".into(),
            available_at: 15,
        },
    ];
    let tasks = [
        ProductionTask {
            id: "ingest".into(),
            asset_ids: vec!["episode-42-footage".into()],
            depends_on: vec![],
            resource: "ingest-bay-1".into(),
            duration: 10,
            deadline: 120,
        },
        ProductionTask {
            id: "final-mix".into(),
            asset_ids: vec!["episode-42-score".into()],
            depends_on: vec!["ingest".into()],
            resource: "audio-suite-a".into(),
            duration: 20,
            deadline: 180,
        },
    ];
    match schedule(&tasks, &assets, &[], 0) {
        Ok(plan) => {
            for task in plan.tasks {
                println!(
                    "{} | {} | {}..{}",
                    task.id, task.resource, task.start, task.end
                );
            }
        }
        Err(error) => {
            eprintln!("unable to schedule production: {error}");
            std::process::exit(1);
        }
    }
}
