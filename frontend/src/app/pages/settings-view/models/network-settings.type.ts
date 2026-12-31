export type NetworkSettings = {
    useProxy: boolean;
    proxyUrl: string;
    fallbackProxies: string[];
    maxConcurrentProxies?: number;
};
