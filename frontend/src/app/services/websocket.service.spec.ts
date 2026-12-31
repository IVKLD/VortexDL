import { TestBed } from '@angular/core/testing';
import { WebSocketService } from './websocket.service';

interface MockWebSocketInstance {
    url: string;
    sent: string[];
    closed: boolean;
    onopen: (() => void) | null;
    onmessage: ((e: { data: string }) => void) | null;
    onclose: (() => void) | null;
    onerror: ((e: unknown) => void) | null;
    send: (data: string) => void;
    close: () => void;
    emitOpen: () => void;
    emitMessage: (data: string) => void;
    emitClose: () => void;
}

const installFakeWebSocket = () => {
    const instances: MockWebSocketInstance[] = [];

    const FakeWebSocket = function (this: unknown, url: string) {
        const inst: MockWebSocketInstance = {
            url,
            sent: [],
            closed: false,
            onopen: null,
            onmessage: null,
            onclose: null,
            onerror: null,
            send(data: string) {
                inst.sent.push(data);
            },
            close() {
                inst.closed = true;
            },
            emitOpen() {
                inst.onopen?.();
            },
            emitMessage(data: string) {
                inst.onmessage?.({ data });
            },
            emitClose() {
                inst.onclose?.();
            },
        };
        instances.push(inst);
        return inst;
    };

    vi.stubGlobal('WebSocket', FakeWebSocket);
    return instances;
};

describe('WebSocketService (http page)', () => {
    let instances: MockWebSocketInstance[];

    beforeEach(() => {
        instances = installFakeWebSocket();
        TestBed.configureTestingModule({});
    });

    afterEach(() => {
        vi.unstubAllGlobals();
        TestBed.resetTestingModule();
    });

    it('connect builds ws:// URL and ignores malformed JSON frames without dying', () => {
        const service = TestBed.inject(WebSocketService);
        const received: unknown[] = [];

        const sub = service.connect<{ a: number }>('/api/download/events').subscribe(v => received.push(v));
        expect(instances.length).toBe(1);
        const ws = instances[0]!;
        expect(ws.url).toBe(`ws://${window.location.host}/api/download/events`);

        expect(() => ws.emitMessage('{"broken"')).not.toThrow();
        expect(received).toEqual([]);

        ws.emitMessage('{"a": 5}');
        expect(received).toEqual([{ a: 5 }]);

        sub.unsubscribe();
        expect(ws.closed).toBe(true);
    });

    it('connect retries with exponential backoff, caps at 30s and resets after open', () => {
        vi.useFakeTimers();

        try {
            const service = TestBed.inject(WebSocketService);
            const sub = service.connect('/api/download/events').subscribe();
            const delays = [1000, 2000, 4000, 8000, 16000, 30000, 30000];

            for (const delay of delays) {
                const ws = instances[instances.length - 1]!;
                ws.emitClose();
                const count = instances.length;
                vi.advanceTimersByTime(delay - 1);
                expect(instances.length).toBe(count);
                vi.advanceTimersByTime(1);
                expect(instances.length).toBe(count + 1);
            }

            const last = instances[instances.length - 1]!;
            last.emitOpen();
            last.emitClose();
            const count = instances.length;
            vi.advanceTimersByTime(1000);
            expect(instances.length).toBe(count + 1);

            sub.unsubscribe();
        } finally {
            vi.useRealTimers();
        }
    });

    it('requestStream ignores malformed frames, completes after expectedCount and sends payload', () => {
        const service = TestBed.inject(WebSocketService);
        const received: { url: string; valid: boolean }[] = [];
        let completed = false;

        service
            .requestStream<string[], { url: string; valid: boolean }>('/api/settings/test/proxy/ws', ['socks5://1.2.3.4:1080'], 1)
            .subscribe({
                next: v => received.push(v),
                complete: () => (completed = true),
            });

        const ws = instances[0]!;
        expect(ws.url).toBe(`ws://${window.location.host}/api/settings/test/proxy/ws`);

        ws.emitOpen();
        expect(ws.sent).toEqual([JSON.stringify(['socks5://1.2.3.4:1080'])]);

        ws.emitMessage('not-json');
        expect(completed).toBe(false);

        ws.emitMessage(JSON.stringify({ url: 'socks5://1.2.3.4:1080', valid: true }));
        expect(received.length).toBe(1);
        expect(completed).toBe(true);
        expect(ws.closed).toBe(true);
    });

    it('requestStream reports premature close as error', () => {
        const service = TestBed.inject(WebSocketService);
        let error: unknown;
        service.requestStream('/api/settings/test/proxy/ws', ['socks5://1.2.3.4:1080'], 2).subscribe({
            error: e => (error = e),
        });

        const ws = instances[0]!;
        ws.emitOpen();
        ws.emitClose();
        expect(error).toBeInstanceOf(Error);
        expect((error as Error).message).toBe('Connection closed prematurely');
    });
});
