import { ServerEventType } from '@app/services/models/server-event-type.enum';
import { DownloadItem } from '@app/services/models/download-item.type';
import { OperationProgress } from '@app/services/models/operation-progress.type';
import { MessageLevel } from '@app/services/models/message-level.enum';

export type ServerEvent =
    | { type: ServerEventType.TrackUpdate; item: DownloadItem }
    | { type: ServerEventType.SyncStarted; url: string }
    | { type: ServerEventType.SyncFinished; url: string | null }
    | { type: ServerEventType.OperationProgress; operation: OperationProgress }
    | { type: ServerEventType.Error; message: string }
    | { type: ServerEventType.Message; message: string; level: MessageLevel };
