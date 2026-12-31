use std::sync::Arc;

use soundcloud_rs::Client as SoundcloudClient;
use yt_audio_downloader::Client as YoutubeClient;

use crate::{
    devices::DeviceService,
    downloader::{DownloadQueue, DownloadService, TrackDownloader},
    infra::{EventBus, net::HttpClientPool},
    library::{LibraryService, sync::LibrarySyncService},
    providers::{SoundCloudProvider, YouTubeProvider},
    search::{SearchCache, SearchService},
    settings::SettingsManager,
    stream::{StreamCache, StreamService},
};

#[derive(Clone)]
pub struct AppState {
    pub soundcloud: Arc<SoundcloudClient>,
    pub youtube: Arc<YoutubeClient>,
    pub library: LibraryService,
    pub download_queue: Arc<DownloadQueue>,
    pub events: EventBus,
    pub settings: SettingsManager,
    pub search_cache: SearchCache,
    pub stream_cache: StreamCache,
    pub http_clients: HttpClientPool,
    pub soundcloud_provider: SoundCloudProvider,
    pub youtube_provider: YouTubeProvider,
    pub track_downloader: TrackDownloader,
    pub download_service: DownloadService,
    pub device_service: DeviceService,
    pub library_sync_service: LibrarySyncService,
    pub search_service: SearchService,
    pub stream_service: StreamService,
}

impl AppState {
    pub fn new(
        soundcloud: SoundcloudClient,
        youtube: YoutubeClient,
        library: LibraryService,
        settings: SettingsManager,
    ) -> Self {
        let soundcloud = Arc::new(soundcloud);
        let youtube = Arc::new(youtube);
        let events = EventBus::default();
        let download_queue = Arc::new(DownloadQueue::new(events.clone()));
        let search_cache = SearchCache::default();
        let stream_cache = StreamCache::default();
        let http_clients = HttpClientPool::default();
        let soundcloud_provider =
            SoundCloudProvider::new(soundcloud.clone(), settings.clone(), http_clients.clone());
        let youtube_provider = YouTubeProvider::new(youtube.clone(), settings.clone());
        let track_downloader =
            TrackDownloader::new(soundcloud_provider.clone(), youtube_provider.clone());
        let library_sync_service =
            LibrarySyncService::new(library.clone(), settings.clone(), events.clone());
        let device_service = DeviceService::new(settings.clone(), library_sync_service.clone());
        let download_service = DownloadService::new(
            library.clone(),
            track_downloader.clone(),
            download_queue.clone(),
            settings.clone(),
            device_service.clone(),
        );
        let search_service = SearchService::new(
            soundcloud_provider.clone(),
            youtube_provider.clone(),
            search_cache.clone(),
        );
        let stream_service = StreamService::new(
            library.clone(),
            stream_cache.clone(),
            search_cache.clone(),
            soundcloud_provider.clone(),
            youtube_provider.clone(),
        );

        Self {
            soundcloud,
            youtube,
            library,
            download_queue,
            events,
            settings,
            search_cache,
            stream_cache,
            http_clients,
            soundcloud_provider,
            youtube_provider,
            track_downloader,
            download_service,
            device_service,
            library_sync_service,
            search_service,
            stream_service,
        }
    }
}
