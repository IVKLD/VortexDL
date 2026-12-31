import {Component, input} from '@angular/core';
import {MatIcon} from '@angular/material/icon';
import { SupportedPlatform } from '@shared/models/supported-platform.enum';

@Component({
    selector: 'app-platform-chip',
    imports: [MatIcon],
    templateUrl: './platform-chip.component.html',
    styleUrl: './platform-chip.component.scss',
    host: {
        '[class]': 'platform()',
    },
})
export class PlatformChipComponent {
    public readonly platform = input.required<SupportedPlatform>();
    protected readonly SupportedPlatform = SupportedPlatform;
}


