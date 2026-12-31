import { max, min, required, schema, validate } from '@angular/forms/signals';
import { DownloadSettings } from '@app/pages/settings-view/models/download-settings.type';
import { SystemSettings } from '@app/pages/settings-view/models/system-settings.type';
import { namingTemplateValidator } from '@app/pages/settings-view/sections/downloads-section/utils/naming-template-validator.util';

export const downloadsSchema = schema<DownloadSettings>((f) => {
    required(f.outputPath, { message: 'Output path is required' });
    required(f.maxConcurrent, { message: 'Concurrent downloads count is required' });
    min(f.maxConcurrent, 1, { message: 'Must have at least 1 concurrent download' });
    max(f.maxConcurrent, 100, { message: 'Maximum 100 concurrent downloads allowed' });
    required(f.namingTemplate, { message: 'Naming template is required' });
    validate(f.namingTemplate, namingTemplateValidator);
});

export const systemSchema = schema<SystemSettings>((f) => {
    required(f.limitPerPage, { message: 'Items per page is required' });
    min(f.limitPerPage, 1, { message: 'Limit must be at least 1' });
    max(f.limitPerPage, 500, { message: 'Limit cannot exceed 500' });
    required(f.maxRetries, { message: 'Max retry attempts is required' });
    min(f.maxRetries, 0, { message: 'Max retries cannot be negative' });
    max(f.maxRetries, 20, { message: 'Max retries cannot exceed 20' });
});
