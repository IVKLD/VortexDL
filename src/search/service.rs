use crate::{
    providers::{SoundCloudProvider, YouTubeProvider},
    search::{
        SearchCache, SearchDurationFilter, SearchError, SearchProviderParam, SearchQuery,
        SearchResponse, SearchTrackItem, types::normalize_query_params,
    },
};

const CONTINUATION_KEY_SEPARATOR: char = '\u{1f}';

#[derive(Clone)]
pub struct SearchService {
    pub(super) soundcloud: SoundCloudProvider,
    pub(super) youtube: YouTubeProvider,
    pub(super) cache: SearchCache,
}

impl SearchService {
    pub fn new(
        soundcloud: SoundCloudProvider,
        youtube: YouTubeProvider,
        cache: SearchCache,
    ) -> Self {
        Self {
            soundcloud,
            youtube,
            cache,
        }
    }

    pub async fn search(&self, params: SearchQuery) -> Result<SearchResponse, SearchError> {
        let (query, limit, offset) =
            normalize_query_params(&params.query, params.limit, params.offset)?;
        let provider = params.provider.unwrap_or(SearchProviderParam::Soundcloud);
        let duration = params.duration.unwrap_or(SearchDurationFilter::Any);

        match provider {
            SearchProviderParam::Youtube => {
                self.search_youtube(query, limit, offset, duration).await
            }
            SearchProviderParam::Soundcloud => self.search_soundcloud(query, limit, offset).await,
        }
    }

    async fn search_youtube(
        &self,
        query: &str,
        limit: usize,
        offset: usize,
        duration: SearchDurationFilter,
    ) -> Result<SearchResponse, SearchError> {
        if offset == 0
            && yt_audio_downloader::is_youtube_url(query)
            && let meta = self.youtube.fetch_metadata(query).await?
        {
            let (id, vid, item) = SearchTrackItem::from_youtube_meta(&meta);
            self.cache.insert_youtube_id(id, vid);
            return Ok(SearchResponse {
                tracks: vec![item],
                has_more: false,
            });
        }

        let key_prefix = continuation_prefix(query, duration);
        let continuation = if offset > 0 {
            let key = continuation_key(&key_prefix, offset);
            let Some(token) = self.cache.continuation(&key) else {
                return Ok(SearchResponse::empty());
            };
            Some(token)
        } else {
            self.cache.clear_continuations(&key_prefix);
            None
        };

        let (videos, next_token) = self
            .youtube
            .search_page(query, continuation.as_deref())
            .await?;

        let tracks: Vec<SearchTrackItem> = videos
            .into_iter()
            .filter(|meta| duration.matches(meta.duration_seconds))
            .take(limit)
            .map(|meta| {
                let (id, vid, item) = SearchTrackItem::from_youtube_meta(&meta);
                self.cache.insert_youtube_id(id, vid);
                item
            })
            .collect();

        let next_offset = offset + tracks.len();
        let next_key = continuation_key(&key_prefix, next_offset);
        self.cache.set_continuation(&next_key, next_token);
        let has_more = self.cache.continuation(&next_key).is_some();

        Ok(SearchResponse { tracks, has_more })
    }

    async fn search_soundcloud(
        &self,
        query: &str,
        limit: usize,
        offset: usize,
    ) -> Result<SearchResponse, SearchError> {
        let sc_results = self.soundcloud.search_tracks(query, limit, offset).await?;

        let has_more = sc_results.next_href.is_some();
        let mut tracks = Vec::new();

        for track in sc_results.collection {
            let Some(id) = track.id else { continue };
            self.cache.insert_soundcloud_track(id, track.clone());
            tracks.push(SearchTrackItem::from_soundcloud_track(id, track));
        }

        Ok(SearchResponse { tracks, has_more })
    }
}

fn continuation_prefix(query: &str, duration: SearchDurationFilter) -> String {
    [
        query.trim().to_lowercase(),
        SearchProviderParam::Youtube.as_str().to_string(),
        duration.as_str().to_string(),
    ]
    .join(&CONTINUATION_KEY_SEPARATOR.to_string())
}

fn continuation_key(prefix: &str, offset: usize) -> String {
    format!("{prefix}{CONTINUATION_KEY_SEPARATOR}{offset}")
}
