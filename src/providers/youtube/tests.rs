use serde_json::json;

use super::playlist::{
    extract_continuation_page, extract_initial_data, extract_playlist_author,
    extract_playlist_continuation, extract_playlist_title, extract_playlist_videos,
};

#[test]
fn extracts_html_initial_data_and_lockup_videos() {
    let data = json!({
        "metadata": { "playlistMetadataRenderer": { "title": "Test Playlist" } },
        "header": {
            "pageHeaderRenderer": {
                "content": {
                    "pageHeaderViewModel": {
                        "metadata": {
                            "contentMetadataViewModel": {
                                "metadataRows": [{
                                    "metadataParts": [{
                                        "avatarStack": {
                                            "avatarStackViewModel": {
                                                "text": { "content": "Playlist Owner" }
                                            }
                                        }
                                    }]
                                }]
                            }
                        }
                    }
                }
            }
        },
        "contents": {
            "twoColumnBrowseResultsRenderer": {
                "tabs": [{
                    "tabRenderer": {
                        "content": {
                            "sectionListRenderer": {
                                "contents": [{
                                    "itemSectionRenderer": {
                                        "contents": [{
                                            "lockupViewModel": {
                                                "contentId": "abc12345678",
                                                "contentType": "LOCKUP_CONTENT_TYPE_VIDEO",
                                                "contentImage": {
                                                    "thumbnailViewModel": {
                                                        "image": {
                                                            "sources": [
                                                                { "url": "https://i.ytimg.com/vi/abc12345678/hqdefault.jpg" }
                                                            ]
                                                        },
                                                        "overlays": [{
                                                            "thumbnailBottomOverlayViewModel": {
                                                                "badges": [{
                                                                    "thumbnailBadgeViewModel": { "text": "3:55" }
                                                                }]
                                                            }
                                                        }]
                                                    }
                                                },
                                                "metadata": {
                                                    "lockupMetadataViewModel": {
                                                        "title": { "content": "Track Title" },
                                                        "metadata": {
                                                            "contentMetadataViewModel": {
                                                                "metadataRows": [{
                                                                    "metadataParts": [{
                                                                        "text": { "content": "Artist Name" }
                                                                    }]
                                                                }]
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }]
                                    }
                                }]
                            }
                        }
                    }
                }]
            }
        }
    });
    let html = format!("<script>var ytInitialData = {data};</script>");
    let parsed = extract_initial_data(&html).expect("initial data");
    assert_eq!(
        extract_playlist_title(&parsed).as_deref(),
        Some("Test Playlist")
    );
    assert_eq!(
        extract_playlist_author(&parsed).as_deref(),
        Some("Playlist Owner")
    );

    let videos = extract_playlist_videos(&parsed);
    assert_eq!(videos.len(), 1);
    assert_eq!(videos[0].id, "abc12345678");
    assert_eq!(videos[0].title, "Track Title");
    assert_eq!(videos[0].author, "Artist Name");
    assert_eq!(videos[0].duration_seconds, 235);
    assert_eq!(
        videos[0].thumbnail_url.as_deref(),
        Some("https://i.ytimg.com/vi/abc12345678/hqdefault.jpg")
    );
}

#[test]
fn extracts_playlist_continuation_token_and_page() {
    let initial = json!({
        "contents": {
            "twoColumnBrowseResultsRenderer": {
                "tabs": [{
                    "tabRenderer": {
                        "content": {
                            "sectionListRenderer": {
                                "contents": [{
                                    "itemSectionRenderer": {
                                        "contents": [{
                                            "continuationItemViewModel": {
                                                "continuationCommand": {
                                                    "innertubeCommand": {
                                                        "continuationCommand": { "token": "PLAYLIST_CONT_TOKEN" }
                                                    }
                                                }
                                            }
                                        }]
                                    }
                                }]
                            }
                        }
                    }
                }]
            }
        }
    });
    assert_eq!(
        extract_playlist_continuation(&initial).as_deref(),
        Some("PLAYLIST_CONT_TOKEN")
    );

    let response = json!({
        "onResponseReceivedActions": [{
            "appendContinuationItemsAction": {
                "continuationItems": [{
                    "lockupViewModel": {
                        "contentId": "next1234567",
                        "contentType": "LOCKUP_CONTENT_TYPE_VIDEO",
                        "metadata": {
                            "lockupMetadataViewModel": {
                                "title": { "content": "Next Track" },
                                "metadata": {
                                    "contentMetadataViewModel": {
                                        "metadataRows": [{
                                            "metadataParts": [{ "text": { "content": "Next Artist" } }]
                                        }]
                                    }
                                }
                            }
                        }
                    }
                }, {
                    "continuationItemViewModel": {
                        "continuationCommand": {
                            "innertubeCommand": {
                                "continuationCommand": { "token": "NEXT_TOKEN" }
                            }
                        }
                    }
                }]
            }
        }]
    });
    let (videos, next_token) = extract_continuation_page(&response);
    assert_eq!(videos.len(), 1);
    assert_eq!(videos[0].id, "next1234567");
    assert_eq!(videos[0].title, "Next Track");
    assert_eq!(videos[0].author, "Next Artist");
    assert_eq!(next_token.as_deref(), Some("NEXT_TOKEN"));
}

#[test]
fn extracts_legacy_playlist_video_renderer() {
    let data = json!({
        "contents": {
            "singleColumnBrowseResultsRenderer": {
                "tabs": [{
                    "tabRenderer": {
                        "content": {
                            "sectionListRenderer": {
                                "contents": [{
                                    "itemSectionRenderer": {
                                        "contents": [{
                                            "playlistVideoRenderer": {
                                                "videoId": "legacy12345",
                                                "title": { "runs": [{ "text": "Legacy Track" }] },
                                                "shortBylineText": { "runs": [{ "text": "Legacy Artist" }] },
                                                "lengthSeconds": "61",
                                                "thumbnail": {
                                                    "thumbnails": [{ "url": "https://i.ytimg.com/vi/legacy12345/default.jpg" }]
                                                }
                                            }
                                        }]
                                    }
                                }]
                            }
                        }
                    }
                }]
            }
        }
    });

    let videos = extract_playlist_videos(&data);
    assert_eq!(videos.len(), 1);
    assert_eq!(videos[0].id, "legacy12345");
    assert_eq!(videos[0].title, "Legacy Track");
    assert_eq!(videos[0].author, "Legacy Artist");
    assert_eq!(videos[0].duration_seconds, 61);
}
