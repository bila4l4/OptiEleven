// How many questions are left. VirusTotal gives 4 a minute and 500 a day for each account.
const A_MINUTE = 4;
const A_DAY = 480;
const EACH_INSTALLATION = 20;
const EACH_ADDRESS = 60;

const MINUTE = 60 * 1000;
const DAY = 24 * 60 * MINUTE;
/** With the day that is running, nothing stays more than eight. */
const KEPT_DAYS = 7;

const day = (now) => new Date(now).toISOString().slice(0, 10);

export function open(sql) {
    sql.exec("CREATE TABLE IF NOT EXISTS recent (at INTEGER)");
    sql.exec("CREATE TABLE IF NOT EXISTS counts (day TEXT, who TEXT, n INTEGER, PRIMARY KEY (day, who))");
}

/**
 * Counts one question if it can be asked. `address` comes already hidden.
 * Gives null, "minute", "day" (both for everybody) or "yours".
 */
export function take(sql, installation, address, now) {
    const today = day(now);
    sql.exec("DELETE FROM recent WHERE at <= ?", now - MINUTE);
    const count = (who) =>
        sql.exec("SELECT n FROM counts WHERE day = ? AND who = ?", today, who).toArray()[0]?.n ?? 0;
    const all = { who: "all", most: A_DAY };
    const own = [
        { who: `installation ${installation}`, most: EACH_INSTALLATION },
        { who: `address ${address}`, most: EACH_ADDRESS },
    ];
    if (own.some(({ who, most }) => count(who) >= most)) return "yours";
    if (count(all.who) >= all.most) return "day";
    if (sql.exec("SELECT COUNT(*) AS n FROM recent").one().n >= A_MINUTE) return "minute";
    sql.exec("INSERT INTO recent VALUES (?)", now);
    for (const { who } of [all, ...own]) {
        sql.exec("INSERT INTO counts VALUES (?, ?, 1) ON CONFLICT DO UPDATE SET n = n + 1", today, who);
    }
    return null;
}

/** Deletes what is old, and gives how many are left. */
export function forget(sql, now) {
    sql.exec("DELETE FROM counts WHERE day <= ?", day(now - KEPT_DAYS * DAY));
    return sql.exec("SELECT COUNT(*) AS n FROM counts").one().n;
}
