/**
 * @vitest-environment jsdom
 * @vitest-environment-options {"url": "https://vortex.example/settings"}
 */
import { TestBed } from '@angular/core/testing';
import { WebSocketService } from './websocket.service';

interface MockWs {
    url: string;
    onopen: (() => void) | null;
    onmessage: ((e: { data: string }) => void) | null;
    onclose: (() => void) | null;
    onerror: ((e: unknown) => void) | null;
    send: (data: string) => void;
    close: () => void;
}

describe('WebSocketService (https page)', () => {
    let instances: MockWs[];

    beforeEach(() => {
        instances = [];
        const FakeWebSocket = function (this: unknown, url: string): MockWs {
            const inst: MockWs = {
                url,
                onopen: null,
                onmessage: null,
                onclose: null,
                onerror: null,
                send: () => {},
                close: () => {},
            };
            instances.push(inst);
            return inst;
        };
        vi.stubGlobal('WebSocket', FakeWebSocket);
        TestBed.configureTestingModule({});
    });

    afterEach(() => {
        vi.unstubAllGlobals();
        TestBed.resetTestingModule();
    });

    it('uses wss:// scheme when the page is served over HTTPS', () => {
        expect(window.location.protocol).toBe('https:');
        const service = TestBed.inject(WebSocketService);

        const sub1 = service.connect('/api/download/events').subscribe({ error: () => {} });
        const sub2 = service.requestStream('/api/settings/test/proxy/ws', ['socks5://1.2.3.4:1080'], 1).subscribe({ error: () => {} });

        expect(instances[0]?.url).toBe('wss://vortex.example/api/download/events');
        expect(instances[1]?.url).toBe('wss://vortex.example/api/settings/test/proxy/ws');

        sub1.unsubscribe();
        sub2.unsubscribe();
    });
});
