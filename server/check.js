// One report of Check my PC, or one question about it, for an AI: the one of Cloudflare, and the one of Groq in reserve. Nothing
// of it is kept.
import { down, hidden, installationOf, json, wrong } from "./answer.js";
import { INSTRUCTIONS } from "./instructions.js";

const MODEL = "@cf/openai/gpt-oss-120b";
/** The same model, in another place. */
const SPARE_MODEL = "openai/gpt-oss-120b";
const SPARE = "https://api.groq.com/openai/v1/chat/completions";
/**
 * The most that one answer may take. Without it Cloudflare stops at 256, which the model uses up by thinking.
 * Groq counts it, whole, in the 8,000 tokens that it gives each minute.
 */
const LONGEST = 3000;
/** One JSON, and little thinking: more of it uses half as much again. */
const HOW = { reasoning_effort: "low", response_format: { type: "json_object" } };
/** In bytes, and the same as in the app. */
const MOST = 32 * 1024;
/** For both together: the app does not wait much more. */
const WAIT_MS = 90_000;

// what the app sends, and nothing else: this is not a door to an AI for other things
const text = (most) => (value) => typeof value === "string" && [...value].length <= most;
const number = (value) => Number.isSafeInteger(value) && value >= 0;
const one = (...all) => (value) => all.includes(value);
const list = (most, each) => (value) => Array.isArray(value) && value.length <= most && value.every(each);
const object = (fields) => (value) =>
    value !== null && typeof value === "object" && !Array.isArray(value) &&
    Object.keys(value).length === Object.keys(fields).length &&
    Object.entries(fields).every(([name, is]) => Object.hasOwn(value, name) && is(value[name]));
const orNull = (is) => (value) => value === null || is(value);

const isReport = object({
    language: one("es", "en", "fr", "ar"),
    question: text(500),
    pc: object({
        shape: one("tower", "laptop", "other"),
        windows: text(80),
        cpu: text(80),
        graphics: list(8, text(80)),
        memory_gb: number,
        disks: list(8, text(500)),
        screens: list(8, text(80)),
        days_on: orNull(number),
        starts_with_windows: list(30, text(80)),
    }),
    points: list(40, object({
        key: (value) => typeof value === "string" && /^[a-z0-9-]{1,60}$/.test(value),
        level: one("risk", "better", "fine"),
        part: one("cpu", "ram", "gpu", "disk", "screen", "windows"),
        title: text(300),
        text: text(1000),
        can_fix: one(true, false),
    })),
});

const isAnswer = (value) => typeof value?.summary === "string" && value.summary.trim() !== "";

export async function check(request, env) {
    if (request.method !== "POST") return wrong(405, "MethodNotAllowedError", "only POST");
    const installation = installationOf(request);
    if (!installation) return wrong(400, "InvalidArgumentError", "no installation");
    // a page of the web cannot send this without asking first, and nobody answers it
    if (request.headers.get("content-type") !== "application/json") {
        return wrong(400, "InvalidArgumentError", "not JSON");
    }
    const report = await read(request);
    if (!report || !isReport(report)) return wrong(400, "InvalidArgumentError", "not a report");
    if (!env.AI || !env.IP_SECRET) return down();
    const kind = report.question.trim() ? "questions" : "reports";
    try {
        const address = await hidden(request.headers.get("CF-Connecting-IP") ?? "", env.IP_SECRET);
        const limits = env.LIMITS.get(env.LIMITS.idFromName("all"));
        const { full, left, by } = await limits.takeAi(kind, installation, address, Boolean(env.GROQ_KEY));
        if (full) return wrong(429, "TooManyRequestsError", full);
        const late = AbortSignal.timeout(WAIT_MS);
        const messages = [
            { role: "system", content: INSTRUCTIONS },
            { role: "user", content: JSON.stringify(report) },
        ];
        let { answer, over } = by === "first" ? await ask(messages, env, late) : await askSpare(messages, env, late);
        if (!answer && by === "first" && env.GROQ_KEY && !late.aborted && (await limits.takeSpare())) {
            ({ answer } = await askSpare(messages, env, late));
        }
        if (answer) return json(200, { answer, left });
        await limits.giveBack(kind, installation, address);
        return over ? wrong(429, "TooManyRequestsError", "day") : down();
    } catch {
        return down();
    }
}

/** The JSON of the body, or null: too long, or not JSON. */
async function read(request) {
    const parts = [];
    let size = 0;
    for await (const part of request.body ?? []) {
        size += part.length;
        if (size > MOST) return null;
        parts.push(part);
    }
    try {
        return JSON.parse(await new Blob(parts).text());
    } catch {
        return null;
    }
}

/** { answer }, or { over: true } when the free part of the day is used up. */
async function ask(messages, env, late) {
    try {
        const stop = new Promise((_, no) => late.addEventListener("abort", () => no(late.reason), { once: true }));
        const said = await Promise.race([env.AI.run(env.MODEL ?? MODEL, { messages, max_tokens: LONGEST, ...HOW }), stop]);
        return answerOf(said?.choices?.[0]?.message?.content ?? said?.response);
    } catch (error) {
        // the number that Cloudflare gives to "daily free allocation used"
        return { answer: null, over: /\b3036\b/.test(`${error?.code} ${error?.message}`) };
    }
}

/** The same with Groq. Its 429 can also be for the minute, and nobody has to wait a day for that. */
async function askSpare(messages, env, late) {
    try {
        const response = await fetch(SPARE, {
            method: "POST",
            headers: { authorization: `Bearer ${env.GROQ_KEY}`, "content-type": "application/json" },
            body: JSON.stringify({
                model: env.SPARE_MODEL ?? SPARE_MODEL,
                messages,
                max_completion_tokens: LONGEST,
                ...HOW,
            }),
            signal: late,
        });
        if (!response.ok) return { answer: null, over: false };
        return answerOf((await response.json())?.choices?.[0]?.message?.content);
    } catch {
        return { answer: null, over: false };
    }
}

function answerOf(said) {
    const answer = parse(said);
    return { answer: isAnswer(answer) ? answer : null, over: false };
}

/** Models like to put a fence around the JSON. */
function parse(said) {
    if (said !== null && typeof said === "object") return said;
    const text = String(said ?? "");
    try {
        return JSON.parse(text.slice(text.indexOf("{"), text.lastIndexOf("}") + 1));
    } catch {
        return null;
    }
}
