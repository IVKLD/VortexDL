use super::{OperationKind, ServerEvent};
use crate::infra::EventBus;

pub struct OperationEmitter<'a> {
    events: &'a EventBus,
    kind: OperationKind,
    id: String,
    label: String,
}

impl<'a> OperationEmitter<'a> {
    pub fn new(
        events: &'a EventBus,
        kind: OperationKind,
        id: impl Into<String>,
        label: impl Into<String>,
    ) -> Self {
        Self {
            events,
            kind,
            id: id.into(),
            label: label.into(),
        }
    }

    pub fn for_kind(events: &'a EventBus, kind: OperationKind, label: impl Into<String>) -> Self {
        Self::new(events, kind, kind.id(), label)
    }

    pub fn for_scope(
        events: &'a EventBus,
        kind: OperationKind,
        scope: &str,
        label: impl Into<String>,
    ) -> Self {
        Self::new(events, kind, kind.scoped_id(scope), label)
    }

    pub fn start(&self, phase: impl Into<String>) {
        self.events.publish(ServerEvent::operation_started(
            self.kind,
            self.id.as_str(),
            self.label.as_str(),
            phase,
        ));
    }

    pub fn update(&self, phase: impl Into<String>, current: u64, total: Option<u64>) {
        self.events.publish(ServerEvent::operation_updated(
            self.kind,
            self.id.as_str(),
            self.label.as_str(),
            phase,
            current,
            total,
        ));
    }

    pub fn finish(&self, phase: impl Into<String>, current: u64, total: Option<u64>) {
        self.events.publish(ServerEvent::operation_finished(
            self.kind,
            self.id.as_str(),
            self.label.as_str(),
            phase,
            current,
            total,
        ));
    }

    pub fn fail(&self, error: impl Into<String>) {
        self.events.publish(ServerEvent::operation_failed(
            self.kind,
            self.id.as_str(),
            self.label.as_str(),
            error,
        ));
    }
}
