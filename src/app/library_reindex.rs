use crate::{
    events::{OperationEmitter, OperationKind},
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
    let operation =
        OperationEmitter::for_kind(events, OperationKind::LibraryReindex, "Reindexing library");
    operation.start("Scanning music directory...");
    let count = library.reindex().await;
    let summary = match sync_service.reconcile_local().await {
        Ok(summary) => summary,
        Err(error) => {
            on_reconcile_error(error);
            ReconcileSummary::default()
        }
    };
    let indexed = count as u64;
    operation.finish(format!("Indexed {count} tracks"), indexed, Some(indexed));
    summary
}
