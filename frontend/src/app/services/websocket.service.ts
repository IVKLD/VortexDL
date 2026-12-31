import { Injectable, NgZone, inject } from '@angular/core';
import { Observable } from 'rxjs';

@Injectable({ providedIn: 'root' })
export class WebSocketService {
    private readonly _zone = inject(NgZone);

    private _wsUrl(path: string): string {
        const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
        return `${protocol}//${window.location.host}${path}`;
    }

    public connect<T>(path: string): Observable<T> {
        return new Observable<T>(sub => {
            let ws: WebSocket;
            let timer: ReturnType<typeof setTimeout>;
            let attempt = 0;

            const run = () => {
                ws = new WebSocket(this._wsUrl(path));

                ws.onopen = () => {
                    attempt = 0;
                };

                ws.onmessage = e => this._zone.run(() => {
                    try {
                        sub.next(JSON.parse(e.data));
                    } catch {
                        // Ignore malformed frames instead of throwing inside onmessage.
                    }
                });

                ws.onclose = () => {
                    const delay = Math.min(30000, 1000 * 2 ** attempt);
                    attempt++;
                    timer = setTimeout(run, delay);
                };

                ws.onerror = () => ws.close();
            };

            run();

            return () => {
                clearTimeout(timer);
                ws.onclose = ws.onerror = ws.onmessage = null;
                ws.close();
            };
        });
    }

    public requestStream<TReq, TRes>(path: string, payload: TReq, expectedCount?: number): Observable<TRes> {
        return new Observable<TRes>(sub => {
            const ws = new WebSocket(this._wsUrl(path));
            let received = 0;

            ws.onopen = () => {
                ws.send(JSON.stringify(payload));
            };

            ws.onmessage = (event) => {
                this._zone.run(() => {
                    let result: TRes;

                    try {
                        result = JSON.parse(event.data) as TRes;
                    } catch {
                        // Ignore malformed frames without aborting the whole stream.
                        return;
                    }

                    sub.next(result);
                    received++;

                    if (expectedCount !== undefined && received >= expectedCount) {
                        ws.close();
                        sub.complete();
                    }
                });
            };

            ws.onerror = (err) => {
                this._zone.run(() => sub.error(err));
            };

            ws.onclose = () => {
                this._zone.run(() => {
                    if (expectedCount !== undefined && received < expectedCount) {
                        sub.error(new Error('Connection closed prematurely'));
                    } else {
                        sub.complete();
                    }
                });
            };

            return () => {
                ws.onclose = ws.onerror = ws.onmessage = null;
                ws.close();
            };
        });
    }
}
