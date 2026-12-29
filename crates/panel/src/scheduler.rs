//! Takes the daily backups.

use std::{sync::Arc, time::Duration};

use protocol::{BackupTarget, Command};

use crate::{api::AppState, store::now};

const DAY: u64 = 24 * 3600;
const CHECK_EVERY: Duration = Duration::from_secs(15 * 60);

/// Everything with daily backups on whose last one is at least a day old.
pub fn due(app: &AppState, at: u64) -> Vec<BackupTarget> {
    let sites = app.store.sites().unwrap_or_default().into_iter();
    let databases = app.store.databases().unwrap_or_default().into_iter();
    let late = |daily: bool, last: u64| daily && at.saturating_sub(last) >= DAY;
    sites
        .filter(|s| late(s.backup_daily, s.last_backup))
        .filter_map(|s| {
            Some(BackupTarget::Site {
                domain: s.domain.try_into().ok()?,
            })
        })
        .chain(
            databases
                .filter(|d| late(d.backup_daily, d.last_backup))
                .filter_map(|d| {
                    Some(BackupTarget::Database {
                        name: d.name.try_into().ok()?,
                    })
                }),
        )
        .collect()
}

pub async fn run(app: Arc<AppState>) {
    loop {
        for target in due(&app, now()) {
            let name = target.name().to_owned();
            let command = Command::BackupCreate {
                target: target.clone(),
            };
            let outcome = match app.backup(command, &target).await {
                Ok(()) => "ok",
                Err(key) => key,
            };
            // A failure shows in the activity list and is retried next round.
            let _ = app.store.audit("schedule", "backup_create", &name, outcome);
        }
        tokio::time::sleep(CHECK_EVERY).await;
    }
}
