import { Pipe, PipeTransform } from '@angular/core';
import { formatDurationSeconds } from '@shared/utils/format-duration-seconds.util';

@Pipe({ name: 'duration', standalone: true })
export class DurationPipe implements PipeTransform {
    transform(ms: number | null | undefined): string {
        if (ms === null || ms === undefined) return '—';
        return formatDurationSeconds(Math.floor(ms / 1000));
    }
}
