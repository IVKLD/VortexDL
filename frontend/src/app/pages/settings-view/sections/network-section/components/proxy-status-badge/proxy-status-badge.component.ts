import { booleanAttribute, Component, computed, input } from '@angular/core';
import { MatIcon } from '@angular/material/icon';
import { MatTooltip } from '@angular/material/tooltip';
import { StatusBadgeVariant } from '@shared/components/status-badge/models/status-badge-variant.enum';
import { StatusBadgeComponent } from '@shared/components/status-badge/status-badge.component';
import { type ProxyStatus } from '@app/pages/settings-view/sections/network-section/models/proxy-status.type';
import { PROXY_STATUS_ICONS } from './constants/proxy-status-icons.constant';
import { PROXY_STATUS_LABELS } from './constants/proxy-status-labels.constant';

@Component({
    selector: 'app-proxy-status-badge',
    imports: [MatIcon, MatTooltip, StatusBadgeComponent],
    templateUrl: './proxy-status-badge.component.html',
    styleUrl: './proxy-status-badge.component.scss',
})
export class ProxyStatusBadgeComponent {
    public readonly status = input<ProxyStatus | undefined>(undefined);
    public readonly compact = input(false, { transform: booleanAttribute });

    protected readonly variant = computed<StatusBadgeVariant>(() => {
        const status = this.status();
        if (status?.loading) return StatusBadgeVariant.Checking;
        if (status?.valid === true) return StatusBadgeVariant.Success;
        if (status?.valid === false) return StatusBadgeVariant.Error;
        return StatusBadgeVariant.Idle;
    });

    protected readonly loading = computed(() => Boolean(this.status()?.loading));

    protected readonly icon = computed(() => PROXY_STATUS_ICONS[this.variant()]);

    protected readonly label = computed(() => PROXY_STATUS_LABELS[this.variant()]);

    protected readonly tooltip = computed<string | null>(() => {
        const status = this.status();
        return status?.valid === false ? status.error || 'Verification failed' : null;
    });
}
