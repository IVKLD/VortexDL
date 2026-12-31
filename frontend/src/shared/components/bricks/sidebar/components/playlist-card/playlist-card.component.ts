import { Component, input, output } from '@angular/core';
import { MatIcon } from '@angular/material/icon';
import { MatIconButton } from '@angular/material/button';
import { MatTooltip } from '@angular/material/tooltip';
import { RouterLink, RouterLinkActive } from '@angular/router';
import { LastPlaylist } from '@app/services/models/last-playlist.type';

@Component({
    selector: 'app-sidebar-playlist-card',
    imports: [RouterLink, RouterLinkActive, MatIcon, MatIconButton, MatTooltip],
    templateUrl: './playlist-card.component.html',
    styleUrl: './playlist-card.component.scss',
})
export class SidebarPlaylistCardComponent {
    public readonly playlist = input.required<LastPlaylist>();
    public readonly dismiss = output<void>();
}
