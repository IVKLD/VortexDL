use crate::{
    library::sync::{LibrarySyncService, SyncApplyRequest},
    settings::LibrarySyncSettings,
};

pub(super) fn auto_git_enabled(settings: &LibrarySyncSettings) -> bool {
    settings.enabled && settings.auto_sync
}

pub(super) async fn run_auto_git_sync(
    service: &LibrarySyncService,
    context: &str,
    on_conflicts: impl FnOnce(usize),
) {
    match service.apply_git(&SyncApplyRequest::default()).await {
        Ok(outcome) if outcome.is_conflicts() => on_conflicts(outcome.conflicts.len()),
        Ok(outcome) => tracing::info!("{context} git library sync: {}", outcome.message),
        Err(e) => tracing::warn!("{context} git library sync failed: {e}"),
    }
}
