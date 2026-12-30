import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { DatabaseSync } from "node:sqlite";
import { beforeEach, test } from "node:test";

// what Cloudflare gives to the program
registerHooks({
    resolve(name, context, next) {
        if (name !== "cloudflare:workers") return next(name, context);
        const text = "export class DurableObject { constructor(ctx, env) { this.ctx = ctx; this.env = env } }";
        return { url: `data:text/javascript,${encodeURIComponent(text)}`, shortCircuit: true };
    },
});
const { default: worker, Limits } = await import("../worker.js");

const DAY = 24 * 60 * 60 * 1000;
const START = Date.UTC(2026, 11, 29, 12);

/** The small part of the storage of Cloudflare that the server uses, on a real SQLite. */
class Storage {
    #db = new DatabaseSync(":memory:");
    alarm = null;
    sql = {
        exec: (text, ...values) => {
            const rows = this.#db.prepare(text).all(...values);
            return { toArray: () => rows, one: () => rows[0] };
        },
    };
    async getAlarm() {
        return this.alarm;
    }
    async setAlarm(time) {
        this.alarm = time;
    }
}

let now, storage, asked, answers, env, said, model;

beforeEach(() => {
    now = START;
    storage = new Storage();
    asked = [];
    answers = () => json(200, {});
    const limits = new Limits({ storage }, {});
    env = {
        IP_SECRET: "another-secret",
        LIMITS: { idFromName: (name) => name, get: () => limits },
        AI: {
            run: async (name, input) => {
                said.push({ name, input });
                return model();
            },
        },
    };
    said = [];
    model = () => ({ choices: [{ message: { content: JSON.stringify(good_answer) } }] });
    Date.now = () => now;
    globalThis.fetch = async (url, options) => {
        asked.push({ url: String(url), options });
        return answers();
    };
});

const good_answer = { summary: "Va bien.", answer: "", points: [] };
const json = (status, body) => new Response(JSON.stringify(body), { status });
const wrong = (status, code) => () => json(status, { error: { code, message: "x" } });

const hex = (number) => number.toString(16).padStart(32, "0");

const report = (more = {}) => ({
    language: "es",
    question: "",
    pc: {
        shape: "tower", windows: "25H2", cpu: "Example", graphics: ["Example"], memory_gb: 32, disks: ["Example (SSD)"],
        screens: ["1920x1080 60 Hz"], days_on: null, starts_with_windows: [],
    },
    points: [{ key: "disk-0", level: "risk", part: "disk", title: "a", text: "b", can_fix: true }],
    ...more,
});

async function tell(body = report(), { who = "0".repeat(32), ip = "1.2.3.4", type = "application/json", method = "POST" } = {}) {
    const headers = { "CF-Connecting-IP": ip, "content-type": type };
    if (who) headers["X-Installation"] = who;
    const text = typeof body === "string" ? body : JSON.stringify(body);
    const init = { method, headers, body: method === "GET" ? undefined : text };
    const response = await worker.fetch(new Request("https://server.test/check", init), env);
    return { status: response.status, body: await response.json() };
}

test("gives the report to the AI, and its answer back", async () => {
    const { status, body } = await tell();
    assert.equal(status, 200);
    assert.deepEqual(body, { answer: good_answer, left: { reports: 0, questions: 3 } });
    assert.equal(said.length, 1);
    const [system, user] = said[0].input.messages;
    // without room for it, the model thinks and says nothing
    assert.equal(said[0].input.max_tokens, 3000);
    assert.equal(said[0].input.reasoning_effort, "low");
    assert.equal(system.role, "system");
    assert.ok(system.content.includes("You are the assistant inside OptiEleven"));
    assert.deepEqual(JSON.parse(user.content), report());
    assert.equal(asked.length, 0, "it goes nowhere else");
});

test("only a report goes through", async () => {
    const point = report().points[0];
    const bad = [
        "", "Hola", "[]", "null", {}, { ...report(), more: 1 }, report({ language: "de" }), report({ question: "a".repeat(501) }),
        report({ question: 5 }), report({ points: Array(41).fill(point) }), report({ points: [{ ...point, key: "A b" }] }),
        report({ points: [{ ...point, level: "worst" }] }), report({ points: [{ ...point, system: "x" }] }),
        report({ pc: { ...report().pc, note: "x" } }), report({ pc: { ...report().pc, cpu: "a".repeat(81) } }),
        report({ pc: null }), `${JSON.stringify(report())}${" ".repeat(33 * 1024)}`,
    ];
    for (const body of bad) assert.equal((await tell(body)).status, 400, JSON.stringify(body).slice(0, 80));
    for (const type of ["text/plain", "application/x-www-form-urlencoded"]) assert.equal((await tell(report(), { type })).status, 400);
    for (const who of [null, "abc"]) assert.equal((await tell(report(), { who })).status, 400);
    assert.equal((await tell(report(), { method: "GET" })).status, 405);
    assert.equal(said.length, 0);
    // and it did not count
    assert.equal((await tell()).body.left.reports, 0);
});

test("one report and three questions a week for each installation", async () => {
    const question = report({ question: "¿Por qué?" });
    assert.equal((await tell()).status, 200);
    const full = await tell();
    assert.deepEqual([full.status, full.body.error.message], [429, "yours"]);
    for (let i = 2; i >= 0; i--) assert.deepEqual((await tell(question)).body.left, { reports: 0, questions: i });
    assert.equal((await tell(question)).status, 429);
    now = START + 6 * DAY;
    assert.equal((await tell()).status, 429);
    now = START + 7 * DAY;
    assert.deepEqual((await tell()).body.left, { reports: 0, questions: 3 });
});

test("three times that for each address, though the installation changes", async () => {
    for (let i = 0; i < 3; i++) assert.equal((await tell(report(), { who: hex(i) })).status, 200);
    const { status, body } = await tell(report(), { who: hex(7) });
    assert.deepEqual([status, body.error.message], [429, "yours"]);
});

test("a total for the day", async () => {
    const each = (i) => tell(report(), { who: hex(i), ip: `10.0.0.${i}` });
    let count = 0;
    while (count < 100 && (await each(count)).status === 200) count++;
    assert.equal(count, 100);
    assert.equal((await each(count)).body.error.message, "day");
    now += DAY;
    assert.equal((await each(count)).status, 200);
});

test("an answer that is not one does not count for the person", async () => {
    const cases = [
        [() => ({ choices: [{ message: { content: "Hola" } }] }), 503],
        [() => ({ choices: [{ message: { content: '{"summary": ""}' } }] }), 503],
        [() => ({}), 503],
        [() => null, 503],
        [() => { throw new Error("3040: Capacity temporarily exceeded") }, 503],
        [() => { throw new Error("3036: You have used up your daily free allocation of 10,000 neurons") }, 429],
    ];
    for (const [answer, status] of cases) {
        model = answer;
        const found = await tell();
        assert.equal(found.status, status);
        if (status === 429) assert.equal(found.body.error.message, "day");
    }
    model = () => ({ response: `\`\`\`json\n${JSON.stringify(good_answer)}\n\`\`\`` });
    assert.deepEqual(await tell(), { status: 200, body: { answer: good_answer, left: { reports: 0, questions: 3 } } });
});

const spare = (content) => () => json(200, { choices: [{ message: { content } }] });
const used_up = () => { throw new Error("3036: You have used up your daily free allocation of 10,000 neurons") };

test("the AI in reserve answers when the first one cannot", async () => {
    env.GROQ_KEY = "groq-key";
    answers = spare(JSON.stringify(good_answer));
    for (const bad of [used_up, () => null, () => { throw new Error("3040: Capacity temporarily exceeded") }]) {
        model = bad;
        const { status, body } = await tell(report({ question: "¿Por qué?" }));
        assert.deepEqual([status, body.answer], [200, good_answer]);
    }
    assert.equal(asked.length, 3);
    const { url, options } = asked[0];
    assert.equal(url, "https://api.groq.com/openai/v1/chat/completions");
    assert.equal(options.headers.authorization, "Bearer groq-key");
    const sent = JSON.parse(options.body);
    assert.equal(sent.model, "openai/gpt-oss-120b");
    assert.deepEqual(sent.messages, said[0].input.messages);
    // neither who asks nor from where
    assert.ok(!options.body.includes("1.2.3.4") && !options.body.includes("0".repeat(32)));
});

test("the one in reserve is not asked when the first one answers, or without its key", async () => {
    env.GROQ_KEY = "groq-key";
    assert.equal((await tell()).status, 200);
    delete env.GROQ_KEY;
    model = used_up;
    assert.equal((await tell(report({ question: "¿Por qué?" }))).body.error.message, "day");
    assert.equal(asked.length, 0);
});

test("when neither answers it does not count for the person", async () => {
    env.GROQ_KEY = "groq-key";
    for (const bad of [() => json(429, {}), () => json(200, {}), spare("Hola"), () => { throw new Error("offline") }]) {
        answers = bad;
        model = () => null;
        assert.equal((await tell()).status, 503);
        model = used_up;
        const { status, body } = await tell();
        assert.deepEqual([status, body.error.message], [429, "day"]);
    }
    model = () => ({ response: good_answer });
    assert.deepEqual((await tell()).body.left, { reports: 0, questions: 3 });
});

test("the reserve has its own total for the day, after the one of the first", async () => {
    env.GROQ_KEY = "groq-key";
    answers = spare(JSON.stringify(good_answer));
    const each = (i) => tell(report(), { who: hex(i), ip: `10.0.0.${i}` });
    let count = 0;
    while (count < 200 && (await each(count)).status === 200) count++;
    assert.deepEqual([count, said.length, asked.length], [140, 100, 40]);
    assert.equal((await each(count)).body.error.message, "day");
    now += DAY;
    assert.equal((await each(count)).status, 200);
});

test("keeps no address, and forgets everything in eight days", async () => {
    await tell(report(), { ip: "203.0.113.7" });
    const rows = () => storage.sql.exec("SELECT * FROM counts").toArray();
    assert.ok(rows().length > 0 && !JSON.stringify(rows()).includes("203.0.113.7"));
    const limits = new Limits({ storage }, {});
    for (let day = 0; day < 9; day++) {
        assert.ok(storage.alarm > now && storage.alarm <= now + DAY, `day ${day}`);
        now = storage.alarm;
        storage.alarm = null;
        await limits.alarm();
        if (rows().length === 0) break;
    }
    assert.equal(rows().length, 0);
    assert.ok(now <= START + 8 * DAY);
    // with nothing to forget it sleeps
    assert.equal(storage.alarm, null);
});

test("keeps nothing of the report", async () => {
    await tell(report({ question: "a secret question" }));
    const rows = JSON.stringify(storage.sql.exec("SELECT * FROM counts").toArray());
    assert.ok(rows.includes("ai questions") && !rows.includes("secret question") && !rows.includes("1.2.3.4"));
    assert.ok(storage.alarm > now);
});

test("only the AI is here", async () => {
    // the files are asked with the key of each person, from their own PC
    for (const path of ["/", "/file/", `/file/${"ab".repeat(32)}`, "/check/x"]) {
        const headers = { "X-Installation": "0".repeat(32) };
        const response = await worker.fetch(new Request(`https://server.test${path}`, { headers }), env);
        assert.equal(response.status, 404, path);
    }
    assert.equal(asked.length, 0);
});

test("without the AI, its secret or the counter it says that it does not work", async () => {
    const { AI } = env;
    delete env.AI;
    assert.equal((await tell()).status, 503);
    env.AI = AI;
    const { IP_SECRET } = env;
    delete env.IP_SECRET;
    assert.equal((await tell()).status, 503);
    env.IP_SECRET = IP_SECRET;
    env.LIMITS.get = () => ({ takeAi: async () => { throw new Error("over the free limit") } });
    assert.equal((await tell()).status, 503);
    assert.equal(said.length, 0);
});
