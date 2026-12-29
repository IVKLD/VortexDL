use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use yt_audio_downloader::AudioStreamResponse;

use crate::{infra::MutexExt, providers::HlsPlaylist};

const STREAM_TTL: Duration = Duration::from_secs(3 * 3600);

#[derive(Clone, Debug)]
pub enum StreamTarget {
    YouTube(Box<AudioStreamResponse>),
    SoundCloud(HlsPlaylist),
    SoundCloudProgressive { url: String },
}

#[derive(Clone, Debug)]
pub struct CachedStream {
    pub target: StreamTarget,
    pub proxy: Option<String>,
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
        let streams = self.streams.lock_unpoisoned();
        let entry = streams.get(&id)?;
        (entry.instant.elapsed() < STREAM_TTL).then(|| entry.clone())
    }

    pub fn insert(&self, id: i64, stream: CachedStream) {
        let mut streams = self.streams.lock_unpoisoned();
        if streams.len() > 128 {
            streams.retain(|_, v| v.instant.elapsed() < STREAM_TTL);
        }
        streams.insert(id, stream);
    }

    pub fn remove(&self, id: i64) {
        self.streams.lock_unpoisoned().remove(&id);
    }

    pub fn get_waveform(&self, id: i64) -> Option<Vec<f32>> {
        let waveforms = self.waveforms.lock_unpoisoned();
        let entry = waveforms.get(&id)?;
        (entry.instant.elapsed() < STREAM_TTL).then(|| entry.samples.clone())
    }

    pub fn insert_waveform(&self, id: i64, samples: Vec<f32>) {
        let mut waveforms = self.waveforms.lock_unpoisoned();
        if waveforms.len() > 64 {
            waveforms.retain(|_, v| v.instant.elapsed() < STREAM_TTL);
        }
        waveforms.insert(
            id,
            CachedWaveform {
                samples,
                instant: Instant::now(),
            },
        );
    }
}
