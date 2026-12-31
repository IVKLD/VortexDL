import { PlayerService } from '@app/services/player/player.service';

export function handleDialKeydown(
    player: PlayerService,
    event: KeyboardEvent,
    loading: boolean
): void {
    if (loading || (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight')) return;

    const duration = player.seekDuration();
    if (duration <= 0) return;

    const delta = event.key === 'ArrowRight' ? 5 : -5;
    player.seek(Math.max(0, Math.min(duration, player.progress() + delta)));
    event.preventDefault();
}
