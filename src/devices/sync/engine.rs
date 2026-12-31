use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{downloader::ServerEvent, infra::EventBus};

mod pull;

pub(super) struct ProgressEmitter<'a> {
    events: &'a EventBus,
    id: String,
    label: String,
}

impl<'a> ProgressEmitter<'a> {
    pub(super) fn new(events: &'a EventBus, id: String, label: String) -> Self {
        Self { events, id, label }
    }

    pub(super) fn update(&self, phase: impl Into<String>, current: u64, total: Option<u64>) {
        self.events.publish(ServerEvent::operation(
            self.id.clone(),
            self.label.clone(),
            phase,
            current,
            total,
            false,
            None,
        ));
    }

    pub(super) fn finish(&self, phase: impl Into<String>, current: u64, total: Option<u64>) {
        self.events.publish(ServerEvent::operation(
            self.id.clone(),
            self.label.clone(),
            phase,
            current,
            total,
            true,
            None,
        ));
    }

    pub(super) fn fail(&self, error: impl Into<String>) {
        let error = error.into();
        self.events.publish(ServerEvent::operation(
            self.id.clone(),
            self.label.clone(),
            error.clone(),
            0,
            None,
            true,
            Some(error),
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
