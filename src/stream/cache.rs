use std::{
    collections::HashMap,
    hash::Hash,
    sync::{Arc, Mutex},
    time::Instant,
};

use soundcloud_rs::{STREAM_CACHE_CAP, STREAM_CACHE_TTL};
use yt_audio_downloader::AudioStreamResponse;

use crate::infra::MutexExt;

const MAX_CACHED_WAVEFORMS: usize = 64;

#[derive(Clone, Debug)]
pub enum StreamTarget {
    YouTube {
        info: Box<AudioStreamResponse>,
        proxy_url: Option<String>,
    },
    SoundCloud(soundcloud_rs::StreamSource),
}

#[derive(Clone, Debug)]
pub struct CachedStream {
    pub target: StreamTarget,
    pub instant: Instant,
}

#[derive(Clone)]
struct CachedWaveform {
    samples: Vec<f32>,
    instant: Instant,
}

#[derive(Default, Clone)]
pub struct StreamCache {
    streams: Arc<Mutex<HashMap<i64, CachedStream>>>,
    waveforms: Arc<Mutex<HashMap<i64, CachedWaveform>>>,
}

impl StreamCache {
    pub fn get(&self, id: i64) -> Option<CachedStream> {
        self.get_at(id, Instant::now())
    }

    fn get_at(&self, id: i64, now: Instant) -> Option<CachedStream> {
        let streams = self.streams.lock_unpoisoned();
        let entry = streams.get(&id)?;
        is_fresh(entry.instant, now).then(|| entry.clone())
    }

    pub fn insert(&self, id: i64, stream: CachedStream) {
        self.insert_at(id, stream, Instant::now());
    }

    fn insert_at(&self, id: i64, mut stream: CachedStream, now: Instant) {
        stream.instant = now;
        let mut streams = self.streams.lock_unpoisoned();
        streams.retain(|_, entry| is_fresh(entry.instant, now));
        streams.insert(id, stream);
        enforce_cap(&mut streams, STREAM_CACHE_CAP, |entry| entry.instant);
    }

    pub fn remove(&self, id: i64) {
        self.streams.lock_unpoisoned().remove(&id);
    }

    pub fn get_waveform(&self, id: i64) -> Option<Vec<f32>> {
        self.get_waveform_at(id, Instant::now())
    }

    fn get_waveform_at(&self, id: i64, now: Instant) -> Option<Vec<f32>> {
        let waveforms = self.waveforms.lock_unpoisoned();
        let entry = waveforms.get(&id)?;
        is_fresh(entry.instant, now).then(|| entry.samples.clone())
    }

    pub fn insert_waveform(&self, id: i64, samples: Vec<f32>) {
        self.insert_waveform_at(id, samples, Instant::now());
    }

    fn insert_waveform_at(&self, id: i64, samples: Vec<f32>, now: Instant) {
        let mut waveforms = self.waveforms.lock_unpoisoned();
        waveforms.retain(|_, entry| is_fresh(entry.instant, now));
        waveforms.insert(
            id,
            CachedWaveform {
                samples,
                instant: now,
            },
        );
        enforce_cap(&mut waveforms, MAX_CACHED_WAVEFORMS, |entry| entry.instant);
    }
}

fn is_fresh(instant: Instant, now: Instant) -> bool {
    now.saturating_duration_since(instant) < STREAM_CACHE_TTL
}

/// Enforces a hard entry cap after expired entries have been purged, evicting
/// the oldest entry (smallest insertion `Instant`) when a single insert pushes
/// the map past the cap.
fn enforce_cap<K, V>(map: &mut HashMap<K, V>, cap: usize, instant: impl Fn(&V) -> Instant)
where
    K: Copy + Eq + Hash,
{
    if map.len() > cap
        && let Some(oldest) = map
            .iter()
            .min_by_key(|(_, entry)| instant(entry))
            .map(|(key, _)| *key)
    {
        map.remove(&oldest);
    }
}
