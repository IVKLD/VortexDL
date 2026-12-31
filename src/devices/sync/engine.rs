use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{
    downloader::{OperationKind, ServerEvent},
    infra::EventBus,
};

mod local_rel_key;
mod pull;

pub(super) struct ProgressEmitter<'a> {
    events: &'a EventBus,
    kind: OperationKind,
    id: String,
    label: String,
}

impl<'a> ProgressEmitter<'a> {
    pub(super) fn new(
        events: &'a EventBus,
        kind: OperationKind,
        id: String,
        label: String,
    ) -> Self {
        Self {
            events,
            kind,
            id,
            label,
        }
    }

    pub(super) fn update(&self, phase: impl Into<String>, current: u64, total: Option<u64>) {
        self.events.publish(ServerEvent::operation_updated(
            self.kind,
            self.id.clone(),
            self.label.clone(),
            phase,
            current,
            total,
        ));
    }

    pub(super) fn finish(&self, phase: impl Into<String>, current: u64, total: Option<u64>) {
        self.events.publish(ServerEvent::operation_finished(
            self.kind,
            self.id.clone(),
            self.label.clone(),
            phase,
            current,
            total,
        ));
    }

    pub(super) fn fail(&self, error: impl Into<String>) {
        self.events.publish(ServerEvent::operation_failed(
            self.kind,
            self.id.clone(),
            self.label.clone(),
            error,
        ));
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
pub struct PullSyncResult {
    pub pulled: u64,
    pub deleted: u64,
    pub failed: u64,
}

pub use pull::pull_from_device;
