use std::{
    collections::{HashMap, HashSet},
    sync::Mutex,
};

use tokio::sync::watch;
use url::Url;

use crate::{
    domain::{AudioFormat, DiscoveredTrack},
    events::{DownloadItem, DownloadStatus, ServerEvent},
    infra::{EventBus, MutexExt},
};

const MAX_RECENT_TASKS: usize = 32;

#[derive(Default)]
struct QueueState {
    tasks: HashMap<i64, DownloadItem>,
    recent: Vec<DownloadItem>,
    reserved_urls: HashSet<String>,
    cancel_senders: HashMap<i64, watch::Sender<bool>>,
    canceled_ids: HashSet<i64>,
}

pub struct DownloadQueue {
    state: Mutex<QueueState>,
    events: EventBus,
}

impl DownloadQueue {
    pub fn new(events: EventBus) -> Self {
        Self {
            state: Mutex::new(QueueState::default()),
            events,
        }
    }

    pub fn publish(&self, event: ServerEvent) {
        self.events.publish(event);
    }

    pub fn events(&self) -> &EventBus {
        &self.events
    }

    fn publish_track_update(&self, item: DownloadItem) {
        self.events.publish(ServerEvent::TrackUpdate {
            item: Box::new(item),
        });
    }

    fn update_and_publish(&self, id: i64, update: impl FnOnce(&mut DownloadItem) -> bool) {
        let item = {
            let mut state = self.state.lock_unpoisoned();
            let Some(item) = state.tasks.get_mut(&id) else {
                return;
            };
            if !update(item) {
                return;
            }
            item.clone()
        };
        self.publish_track_update(item);
    }

    fn take_and_publish(
        &self,
        id: i64,
        before_take: impl FnOnce(&mut QueueState),
        update: impl FnOnce(&mut DownloadItem),
    ) {
        let item = {
            let mut state = self.state.lock_unpoisoned();
            before_take(&mut state);
            let Some(mut item) = state.tasks.remove(&id) else {
                return;
            };
            update(&mut item);
            state.recent.retain(|entry| entry.id != id);
            state.recent.push(item.clone());
            if state.recent.len() > MAX_RECENT_TASKS {
                state.recent.remove(0);
            }
            item
        };
        self.publish_track_update(item);
    }

    pub fn reserve_url(&self, url: &Url) -> bool {
        self.state
            .lock_unpoisoned()
            .reserved_urls
            .insert(url.to_string())
    }

    pub fn release_url(&self, url: &Url) {
        self.state
            .lock_unpoisoned()
            .reserved_urls
            .remove(url.as_str());
    }

    pub fn get_reserved_urls(&self) -> Vec<String> {
        self.state
            .lock_unpoisoned()
            .reserved_urls
            .iter()
            .cloned()
            .collect()
    }

    pub fn add_task(&self, task: DiscoveredTrack) {
        let id = task.id;
        let item = DownloadItem::from(task);
        let mut state = self.state.lock_unpoisoned();
        state.canceled_ids.remove(&id);
        state.recent.retain(|entry| entry.id != id);
        let (tx, _rx) = watch::channel(false);
        state.cancel_senders.insert(id, tx);
        state.tasks.insert(id, item.clone());
        drop(state);

        self.publish_track_update(item);
    }

    pub fn get_cancel_receiver(&self, id: i64) -> Option<watch::Receiver<bool>> {
        let state = self.state.lock_unpoisoned();
        if state.canceled_ids.contains(&id) {
            let (_tx, rx) = watch::channel(true);
            return Some(rx);
        }
        state.cancel_senders.get(&id).map(|tx| tx.subscribe())
    }

    pub fn update_downloading(&self, id: i64) {
        self.update_and_publish(id, |item| {
            item.status = DownloadStatus::Downloading;
            item.progress = Some(0.0);
            true
        });
    }

    pub fn update_progress(&self, id: i64, current: u64, total: Option<u64>) {
        let progress = total
            .filter(|&t| t > 0)
            .map(|t| ((current as f64 / t as f64) * 100.0).min(100.0));
        self.update_and_publish(id, |item| {
            let should_update = match (progress, item.progress) {
                (Some(p), Some(prev)) => (p - prev).abs() >= 0.5,
                (Some(_), None) => true,
                (None, Some(_)) => true,
                (None, None) => item.status != DownloadStatus::Downloading,
            };
            if !should_update {
                return false;
            }
            item.progress = progress;
            item.status = DownloadStatus::Downloading;
            true
        });
    }

    pub fn update_finished(
        &self,
        id: i64,
        format: AudioFormat,
        created_at: u64,
        source_url: Option<&Url>,
        size: u64,
    ) {
        self.take_and_publish(
            id,
            |state| {
                state.cancel_senders.remove(&id);
                state.canceled_ids.remove(&id);
            },
            |item| {
                item.status = DownloadStatus::Finished;
                item.format = Some(format);
                item.created_at = Some(created_at);
                item.source_url = source_url.cloned();
                item.progress = Some(100.0);
                item.size = Some(size);
            },
        );
    }

    pub fn update_failed(&self, id: i64, error_message: &str) {
        self.take_and_publish(
            id,
            |state| {
                state.cancel_senders.remove(&id);
                state.canceled_ids.remove(&id);
            },
            |item| {
                item.status = DownloadStatus::Failed;
                item.error = Some(error_message.to_string());
            },
        );
    }

    pub fn remove_task(&self, id: i64) {
        self.take_and_publish(
            id,
            |state| {
                state.canceled_ids.insert(id);
                if let Some(tx) = state.cancel_senders.remove(&id) {
                    let _ = tx.send(true);
                }
            },
            |item| {
                item.status = DownloadStatus::Canceled;
                item.error = None;
            },
        );
    }

    pub fn get_queue(&self) -> Vec<DownloadItem> {
        self.state
            .lock_unpoisoned()
            .tasks
            .values()
            .filter(|t| t.is_active())
            .cloned()
            .collect()
    }

    pub fn snapshot(&self) -> Vec<DownloadItem> {
        let state = self.state.lock_unpoisoned();
        let mut items: Vec<DownloadItem> = state
            .tasks
            .values()
            .filter(|task| task.is_active())
            .cloned()
            .collect();
        items.extend(state.recent.iter().cloned());
        items
    }

    pub fn is_idle(&self) -> bool {
        let s = self.state.lock_unpoisoned();
        s.tasks.is_empty() && s.reserved_urls.is_empty()
    }
}
