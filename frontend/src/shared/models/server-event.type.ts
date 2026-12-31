import { ServerEventType } from '@shared/models/server-event-type.enum';
import { DownloadItem } from '@shared/models/download-item.type';
import { OperationProgress } from '@shared/models/operation-progress.type';
import { MessageLevel } from '@shared/models/message-level.enum';

export type ServerEvent =
    | { type: ServerEventType.TrackUpdate; item: DownloadItem }
    | { type: ServerEventType.SyncStarted; url: string }
    | { type: ServerEventType.SyncFinished; url: string | null }
    | { type: ServerEventType.OperationProgress; operation: OperationProgress }
    | { type: ServerEventType.Error; message: string }
    | { type: ServerEventType.Message; message: string; level: MessageLevel };
