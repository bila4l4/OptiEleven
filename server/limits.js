// How many questions are left. VirusTotal gives 4 a minute and 500 a day for each account. The free AI of Cloudflare gives
// 10,000 neurons a day, and one answer took between 62 and 74 when it was measured (2026-12-29).
const A_MINUTE = 4;
const A_DAY = 480;
const EACH_INSTALLATION = 20;
const EACH_ADDRESS = 60;

const AI_A_DAY = 100;
/** Groq gives 200,000 tokens and 100 questions a day, and one answer takes about 5,000 tokens. */
const SPARE_A_DAY = 40;
/** In seven days. In one house there can be several PCs. */
const AI_EACH = { reports: 1, questions: 3 };
const AI_ADDRESS_TIMES = 3;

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
    for (const { who } of [all, ...own]) add(sql, today, who, 1);
    return null;
}

function add(sql, today, who, n) {
    sql.exec("INSERT INTO counts VALUES (?, ?, ?) ON CONFLICT DO UPDATE SET n = n + excluded.n", today, who, n);
}

const aiOwn = (kind, installation, address) => [
    { who: `ai ${kind} installation ${installation}`, most: AI_EACH[kind] },
    { who: `ai ${kind} address ${address}`, most: AI_EACH[kind] * AI_ADDRESS_TIMES },
];

/**
 * Counts one question to the AI if it can be asked. Gives { full, left, by }: `full` is null, "day" (for everybody) or
 * "yours", `left` what this installation still has, and `by` who has to answer: "first", or "spare" if there is one.
 */
export function takeAi(sql, kind, installation, address, hasSpare, now) {
    const today = day(now);
    const ofWeek = (who) =>
        sql.exec("SELECT TOTAL(n) AS n FROM counts WHERE day > ? AND who = ?", day(now - KEPT_DAYS * DAY), who).one().n;
    const left = () => {
        const each = ([name]) => {
            const free = aiOwn(name, installation, address).map(({ who, most }) => most - ofWeek(who));
            return [name, Math.max(0, Math.min(...free))];
        };
        return Object.fromEntries(Object.entries(AI_EACH).map(each));
    };
    if (left()[kind] === 0) return { full: "yours", left: left() };
    const by = takeOne(sql, "ai all", AI_A_DAY, today) ? "first" : hasSpare && takeSpare(sql, now) ? "spare" : null;
    if (!by) return { full: "day", left: left() };
    for (const { who } of aiOwn(kind, installation, address)) add(sql, today, who, 1);
    return { full: null, left: left(), by };
}

/** One more for the AI in reserve, if there are left for today. */
export function takeSpare(sql, now) {
    return takeOne(sql, "ai spare", SPARE_A_DAY, day(now));
}

function takeOne(sql, who, most, today) {
    const n = sql.exec("SELECT n FROM counts WHERE day = ? AND who = ?", today, who).toArray()[0]?.n ?? 0;
    if (n >= most) return false;
    add(sql, today, who, 1);
    return true;
}

/** Not to the counts of everybody: who answers may have counted it. */
export function giveBack(sql, kind, installation, address, now) {
    for (const { who } of aiOwn(kind, installation, address)) add(sql, day(now), who, -1);
}

/** Deletes what is old, and gives how many are left. */
export function forget(sql, now) {
    sql.exec("DELETE FROM counts WHERE day <= ?", day(now - KEPT_DAYS * DAY));
    return sql.exec("SELECT COUNT(*) AS n FROM counts").one().n;
}
