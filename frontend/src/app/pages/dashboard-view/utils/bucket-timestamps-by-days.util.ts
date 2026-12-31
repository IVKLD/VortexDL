export const bucketTimestampsByDays = (
    timestamps: (number | undefined | null)[],
    now: Date,
    days = 7
): number[] => {
    const counts = new Array(days).fill(0);
    const nowTime = now.getTime();

    for (const ts of timestamps) {
        if (!ts) continue;
        const date = new Date(ts * 1000);
        date.setHours(0, 0, 0, 0);
        const diffDays = Math.floor((nowTime - date.getTime()) / 86400000);

        if (diffDays >= 0 && diffDays < days) {
            counts[days - 1 - diffDays]++;
        }
    }

    return counts;
};
