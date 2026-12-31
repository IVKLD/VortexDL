use std::path::{Path, PathBuf};

use crate::domain::{DiscoveredTrack, SourcePlatform, clean_filename};

pub struct DownloadTask {
    pub track: DiscoveredTrack,
    pub file_path: PathBuf,
    pub platform: SourcePlatform,
}

impl DownloadTask {
    pub fn display_name(&self) -> String {
        format!("{} - {}", self.track.artist, self.track.title)
    }

    pub fn new(track: &DiscoveredTrack, naming_template: &str, output_dir: &Path) -> Self {
        let formatted = naming_template
            .replace("{artist}", &track.artist)
            .replace("{title}", &track.title);
        let filename = format!("{}.mp3", clean_filename(&formatted));

        Self {
            track: track.clone(),
            file_path: output_dir.join(filename),
            platform: track.platform,
        }
    }
}
