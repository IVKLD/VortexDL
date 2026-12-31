import { Component, computed, input } from '@angular/core';
import { MatIcon } from '@angular/material/icon';
import { MatTooltip } from '@angular/material/tooltip';
import { TrackRestriction } from '@shared/models/track-restriction.enum';
import { trackRestrictionIcon } from '@shared/utils/track-restriction-icon.util';
import { trackRestrictionLabel } from '@shared/utils/track-restriction-label.util';
import { trackRestrictionTooltip } from '@shared/utils/track-restriction-tooltip.util';

@Component({
    selector: 'app-track-restriction-badge',
    imports: [MatIcon, MatTooltip],
    templateUrl: './track-restriction-badge.component.html',
    styleUrl: './track-restriction-badge.component.scss',
    host: {
        '[class.drm]': 'isDrm()',
        '[class.go-plus]': 'isGoPlus()',
    },
})
export class TrackRestrictionBadgeComponent {
    public readonly restriction = input.required<TrackRestriction>();

    protected readonly label = computed(() => trackRestrictionLabel(this.restriction()));
    protected readonly tooltip = computed(() => trackRestrictionTooltip(this.restriction()));
    protected readonly icon = computed(() => trackRestrictionIcon(this.restriction()));
    protected readonly isDrm = computed(() => this.restriction() === TrackRestriction.Drm);
    protected readonly isGoPlus = computed(() => this.restriction() === TrackRestriction.GoPlus);
}
