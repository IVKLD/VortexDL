use crate::{
    events::{OperationEmitter, OperationKind},
    infra::EventBus,
    library::{
        LibraryError, LibraryService,
        sync::{LibrarySyncService, ReconcileSummary},
    },
};

pub async fn reindex_library_with_events(
    library: &LibraryService,
    sync_service: &LibrarySyncService,
    events: &EventBus,
) -> Result<ReconcileSummary, LibraryError> {
    let operation =
        OperationEmitter::for_kind(events, OperationKind::LibraryReindex, "Reindexing library");
    operation.start("Scanning music directory...");
    let count = match library.reindex().await {
        Ok(count) => count,
        Err(error) => {
            tracing::error!("Library reindex failed: {error}");
            operation.fail(error.to_string());
            return Err(error);
        }
    };
    let summary = match sync_service.reconcile_local().await {
        Ok(summary) => summary,
        Err(error) => {
            let message = error.to_string();
            tracing::error!("Library sync state reconciliation failed: {error}");
            operation.fail(message);
            return Ok(ReconcileSummary::default());
        }
    };
    let indexed = count as u64;
    operation.finish(format!("Indexed {count} tracks"), indexed, Some(indexed));
    Ok(summary)
}
