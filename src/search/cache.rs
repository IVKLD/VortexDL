use std::{
    collections::HashMap,
    hash::Hash,
    sync::{Arc, Mutex},
};

use soundcloud_rs::Track;

use crate::infra::MutexExt;

const MAX_IDS: usize = 2000;
const MAX_TRACKS: usize = 2000;
const MAX_CONTINUATIONS: usize = 200;

fn insert_bounded<K: Eq + Hash, V>(map: &mut HashMap<K, V>, key: K, value: V, cap: usize) {
    if map.len() >= cap {
        let mut keep = false;
        map.retain(|_, _| {
            keep = !keep;
            keep
        });
    }
    map.insert(key, value);
}

#[derive(Default)]
struct SearchCacheInner {
    youtube_ids: HashMap<i64, String>,
    soundcloud_tracks: HashMap<i64, Track>,
    continuations: HashMap<String, String>,
}

#[derive(Default, Clone)]
pub struct SearchCache {
    inner: Arc<Mutex<SearchCacheInner>>,
}

impl SearchCache {
    pub fn get_youtube_id(&self, id: i64) -> Option<String> {
        self.inner.lock_unpoisoned().youtube_ids.get(&id).cloned()
    }

    pub fn insert_youtube_id(&self, id: i64, vid: String) {
        let mut inner = self.inner.lock_unpoisoned();
        insert_bounded(&mut inner.youtube_ids, id, vid, MAX_IDS);
    }

    pub fn get_soundcloud_track(&self, id: i64) -> Option<Track> {
        self.inner
            .lock_unpoisoned()
            .soundcloud_tracks
            .get(&id)
            .cloned()
    }

    pub fn insert_soundcloud_track(&self, id: i64, track: Track) {
        let mut inner = self.inner.lock_unpoisoned();
        insert_bounded(&mut inner.soundcloud_tracks, id, track, MAX_TRACKS);
    }

    pub fn continuation(&self, key: &str) -> Option<String> {
        self.inner
            .lock_unpoisoned()
            .continuations
            .get(&key.to_lowercase())
            .cloned()
    }

    pub fn set_continuation(&self, key: &str, token: Option<String>) {
        let mut inner = self.inner.lock_unpoisoned();
        let key = key.to_lowercase();
        if let Some(token) = token {
            insert_bounded(&mut inner.continuations, key, token, MAX_CONTINUATIONS);
        } else {
            inner.continuations.remove(&key);
        }
    }

    pub fn clear_continuations(&self, key_prefix: &str) {
        let prefix = key_prefix.to_lowercase();
        self.inner
            .lock_unpoisoned()
            .continuations
            .retain(|key, _| !key.starts_with(&prefix));
    }
}
