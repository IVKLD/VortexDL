use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum OperationKind {
    AdbPull,
    AdbLibrarySync,
    GitLibrarySync,
    BackupExport,
    BackupImport,
    LibraryReindex,
    SendToPlayer,
}

impl OperationKind {
    pub const fn id(self) -> &'static str {
        match self {
            Self::AdbPull => "adb-pull",
            Self::AdbLibrarySync => "adb-library-sync",
            Self::GitLibrarySync => "git-library-sync",
            Self::BackupExport => "backup-export",
            Self::BackupImport => "backup-import",
            Self::LibraryReindex => "library-reindex",
            Self::SendToPlayer => "send-to-player",
        }
    }

    pub fn scoped_id(self, scope: &str) -> String {
        format!("{}:{scope}", self.id())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OperationStatus {
    Running,
    Done,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationProgress {
    pub kind: OperationKind,
    pub id: String,
    pub label: String,
    pub phase: String,
    pub current: u64,
    pub total: Option<u64>,
    pub status: OperationStatus,
    pub error: Option<String>,
}

impl OperationProgress {
    pub fn new(
        kind: OperationKind,
        id: impl Into<String>,
        label: impl Into<String>,
        phase: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            id: id.into(),
            label: label.into(),
            phase: phase.into(),
            current: 0,
            total: None,
            status: OperationStatus::Running,
            error: None,
        }
    }

    pub(super) fn with_progress(mut self, current: u64, total: Option<u64>) -> Self {
        self.current = current;
        self.total = total;
        self
    }

    pub(super) fn finished(mut self) -> Self {
        self.status = OperationStatus::Done;
        self
    }

    pub(super) fn failed(mut self, error: String) -> Self {
        self.phase = error.clone();
        self.error = Some(error);
        self.status = OperationStatus::Failed;
        self
    }
}
