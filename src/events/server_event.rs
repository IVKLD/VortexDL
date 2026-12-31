use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::{DownloadItem, OperationKind, OperationProgress};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum MessageLevel {
    Info,
    Warn,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum ServerEvent {
    TrackUpdate {
        item: Box<DownloadItem>,
    },
    SyncFinished {
        url: Option<String>,
    },
    SyncStarted {
        url: String,
    },
    OperationProgress {
        operation: OperationProgress,
    },
    Error {
        message: String,
    },
    Message {
        message: String,
        level: MessageLevel,
    },
}

impl ServerEvent {
    pub fn operation_started(
        kind: OperationKind,
        id: impl Into<String>,
        label: impl Into<String>,
        phase: impl Into<String>,
    ) -> Self {
        Self::OperationProgress {
            operation: OperationProgress::new(kind, id, label, phase),
        }
    }

    pub fn operation_updated(
        kind: OperationKind,
        id: impl Into<String>,
        label: impl Into<String>,
        phase: impl Into<String>,
        current: u64,
        total: Option<u64>,
    ) -> Self {
        Self::OperationProgress {
            operation: OperationProgress::new(kind, id, label, phase).with_progress(current, total),
        }
    }

    pub fn operation_finished(
        kind: OperationKind,
        id: impl Into<String>,
        label: impl Into<String>,
        phase: impl Into<String>,
        current: u64,
        total: Option<u64>,
    ) -> Self {
        Self::OperationProgress {
            operation: OperationProgress::new(kind, id, label, phase)
                .with_progress(current, total)
                .finished(),
        }
    }

    pub fn operation_failed(
        kind: OperationKind,
        id: impl Into<String>,
        label: impl Into<String>,
        error: impl Into<String>,
    ) -> Self {
        let error = error.into();
        Self::OperationProgress {
            operation: OperationProgress::new(kind, id, label, error.clone()).failed(error),
        }
    }
}
