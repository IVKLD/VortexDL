import { HttpErrorResponse } from '@angular/common/http';
import { PlayableTrack } from '@shared/models/playable-track.type';
import { parseErrorMessage } from '@shared/utils/parse-error-message.util';
import { PlaybackFailure } from '../models/playback-failure.type';
import { isDrmProtectionError } from './is-drm-protection-error.util';
import { PlayerStreamProbeService } from '../stream-probe.service';

export async function resolvePlaybackFailure(
    probe: PlayerStreamProbeService,
    track: PlayableTrack,
    error: unknown
): Promise<PlaybackFailure> {
    const message = parseErrorMessage(error, 'Unknown error');

    if (isDrmProtectionError(error)) {
        return { drm: true, detail: message };
    }

    try {
        await probe.probe(track);
        return { drm: false, detail: message };
    } catch (probeError) {
        if (isDrmProtectionError(probeError)) {
            return { drm: true, detail: parseErrorMessage(probeError, message) };
        }

        if (probeError instanceof HttpErrorResponse && probeError.status > 0) {
            return { drm: false, detail: parseErrorMessage(probeError, message) };
        }

        return { drm: false, detail: message };
    }
}
