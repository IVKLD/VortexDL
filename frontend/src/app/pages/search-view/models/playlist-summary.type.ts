export interface PlaylistSummary {
    id: string;
    title: string;
    author: string;
    artworkUrl?: string | null;
    trackCount: number;
    durationMs?: number | null;
    permalinkUrl: string;
}
