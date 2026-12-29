import { playlistUrlFromInput } from './playlist-url';

describe('playlistUrlFromInput', () => {
    it('detects SoundCloud set links with or without scheme', () => {
        expect(playlistUrlFromInput('https://soundcloud.com/artist/sets/mix')).toBe(
            'https://soundcloud.com/artist/sets/mix'
        );
        expect(playlistUrlFromInput('soundcloud.com/artist/sets/mix')).toBe(
            'https://soundcloud.com/artist/sets/mix'
        );
    });

    it('detects YouTube playlist links and themes', () => {
        expect(playlistUrlFromInput('https://www.youtube.com/watch?v=abc&list=PL123')).toBe(
            'https://www.youtube.com/watch?v=abc&list=PL123'
        );
        expect(playlistUrlFromInput('https://www.youtube.com/playlist?list=PL123')).toBe(
            'https://www.youtube.com/playlist?list=PL123'
        );
    });

    it('rejects tracks, foreign hosts and lookalike domains', () => {
        expect(playlistUrlFromInput('https://soundcloud.com/artist/track')).toBeNull();
        expect(playlistUrlFromInput('https://www.youtube.com/watch?v=abc')).toBeNull();
        expect(playlistUrlFromInput('https://soundcloud.com.evil.example/artist/sets/mix')).toBeNull();
        expect(playlistUrlFromInput('https://example.com/?list=PL123')).toBeNull();
        expect(playlistUrlFromInput('')).toBeNull();
    });
});
