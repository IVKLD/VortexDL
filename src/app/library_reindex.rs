use crate::{
    downloader::{OperationKind, ServerEvent},
    infra::EventBus,
    library::{
        LibraryService,
        sync::{LibrarySyncError, LibrarySyncService, ReconcileSummary},
    },
};

pub async fn reindex_library_with_events(
    library: &LibraryService,
    sync_service: &LibrarySyncService,
    events: &EventBus,
    on_reconcile_error: impl FnOnce(LibrarySyncError),
) -> ReconcileSummary {
    events.publish(ServerEvent::operation_started(
        OperationKind::LibraryReindex,
        "library-reindex",
        "Reindexing library",
        "Scanning music directory...",
    ));
    let count = library.reindex().await;
    let summary = match sync_service.reconcile_local().await {
        Ok(summary) => summary,
        Err(error) => {
            on_reconcile_error(error);
            ReconcileSummary::default()
        }
    };
    events.publish(ServerEvent::operation_finished(
        OperationKind::LibraryReindex,
        "library-reindex",
        "Reindexing library",
        format!("Indexed {count} tracks"),
        count as u64,
        Some(count as u64),
    ));
    summary
}
