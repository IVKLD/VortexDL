use std::sync::{Arc, Mutex};

use tokio::sync::broadcast;

use crate::{
    events::{OperationProgress, ServerEvent},
    infra::MutexExt,
};

const MAX_SNAPSHOT_OPERATIONS: usize = 32;

#[derive(Clone, Debug)]
pub struct EventBus {
    sender: broadcast::Sender<ServerEvent>,
    operations: Arc<Mutex<Vec<OperationProgress>>>,
}

impl Default for EventBus {
    fn default() -> Self {
        let (sender, _) = broadcast::channel(10240);
        Self {
            sender,
            operations: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

impl EventBus {
    pub fn publish(&self, event: ServerEvent) {
        if let ServerEvent::OperationProgress { operation } = &event {
            let mut operations = self.operations.lock_unpoisoned();
            operations.retain(|item| item.id != operation.id);
            operations.push(operation.clone());
            if operations.len() > MAX_SNAPSHOT_OPERATIONS {
                operations.remove(0);
            }
        }
        let _ = self.sender.send(event);
    }

    pub fn subscribe(&self) -> broadcast::Receiver<ServerEvent> {
        self.sender.subscribe()
    }

    pub fn snapshot_operations(&self) -> Vec<OperationProgress> {
        self.operations.lock_unpoisoned().clone()
    }
}
