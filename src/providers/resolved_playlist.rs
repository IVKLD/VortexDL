/// Provider-agnostic resolved playlist with provider-specific track entries.
#[derive(Debug, Clone)]
pub struct ResolvedPlaylist<T> {
    pub id: String,
    pub title: String,
    pub author: String,
    pub artwork_url: Option<String>,
    pub permalink_url: String,
    pub duration_ms: Option<i64>,
    pub tracks: Vec<T>,
}
