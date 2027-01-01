import { SupportedPlatform } from '@shared/models/supported-platform.enum';

export const isSupportedPlatform = (value: string | null): value is SupportedPlatform =>
    value === SupportedPlatform.YouTube || value === SupportedPlatform.SoundCloud;
