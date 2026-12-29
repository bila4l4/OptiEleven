// One question and its answer. The answers have the shape of the ones of VirusTotal, so the app reads both alike.
const WAIT_MS = 10_000;

/** The numbers of the answer that the app reads. */
const STATS = [
    "malicious", "suspicious", "harmless", "undetected", "timeout", "confirmed-timeout", "failure",
    "type-unsupported",
];

export const json = (status, body) =>
    new Response(JSON.stringify(body), {
        status,
        headers: {
            "content-type": "application/json",
            "cache-control": "no-store",
            "x-content-type-options": "nosniff",
        },
    });
export const wrong = (status, code, message) => json(status, { error: { code, message } });
// nothing about the reason goes out: it could say something of the key
export const down = () => wrong(503, "TransientError", "try later");

export async function answer(request, env) {
    if (request.method !== "GET") return wrong(405, "MethodNotAllowedError", "only GET");
    const { pathname } = new URL(request.url);
    // not "NotFoundError": for the app it means that VirusTotal does not know the file
    if (!pathname.startsWith("/file/")) return wrong(404, "UnknownPathError", "GET /file/<sha256>");
    const sha256 = pathname.slice("/file/".length).toLowerCase();
    if (!/^[0-9a-f]{64}$/.test(sha256)) return wrong(400, "InvalidArgumentError", "not a SHA-256");
    const installation = installationOf(request);
    if (!installation) return wrong(400, "InvalidArgumentError", "no installation");
    if (!env.VIRUSTOTAL_KEY || !env.IP_SECRET) return down();
    try {
        const address = await hidden(request.headers.get("CF-Connecting-IP") ?? "", env.IP_SECRET);
        const limits = env.LIMITS.get(env.LIMITS.idFromName("all"));
        const full = await limits.take(installation, address);
        if (full) return wrong(429, "TooManyRequestsError", full);
        return await ask(sha256, env.VIRUSTOTAL_KEY);
    } catch {
        return down();
    }
}

/** The random number of the installation, or null. */
export function installationOf(request) {
    const installation = request.headers.get("X-Installation") ?? "";
    return /^[0-9a-f]{32}$/.test(installation) ? installation : null;
}

/** The address cannot be known from this, and without the secret it cannot be tried either. */
export async function hidden(address, secret) {
    const bytes = new TextEncoder();
    const kind = { name: "HMAC", hash: "SHA-256" };
    const key = await crypto.subtle.importKey("raw", bytes.encode(secret), kind, false, ["sign"]);
    const sum = await crypto.subtle.sign("HMAC", key, bytes.encode(house(address)));
    return [...new Uint8Array(sum, 0, 16)].map((byte) => byte.toString(16).padStart(2, "0")).join("");
}

/** With the new addresses, each house has millions: the first four of the eight groups are the ones of the house. */
function house(address) {
    if (!address.includes(":")) return address;
    const [first, last] = address.split("::");
    const groups = first.split(":").filter(Boolean);
    if (last !== undefined) {
        const end = last.split(":").filter(Boolean);
        while (groups.length + end.length < 8) groups.push("0");
        groups.push(...end);
    }
    return groups.slice(0, 4).map((group) => parseInt(group, 16).toString(16)).join(":");
}

async function ask(sha256, key) {
    const response = await fetch(`https://www.virustotal.com/api/v3/files/${sha256}`, {
        headers: { "x-apikey": key, accept: "application/json" },
        redirect: "manual",
        signal: AbortSignal.timeout(WAIT_MS),
    });
    const body = await response.json();
    if (response.status === 200) {
        const { last_analysis_stats: all, first_submission_date } = body.data.attributes;
        // without names or anything else that people sent with the file
        const stats = Object.fromEntries(STATS.filter((name) => name in all).map((name) => [name, all[name]]));
        return json(200, {
            data: { attributes: { last_analysis_stats: stats, first_submission_date } },
        });
    }
    const code = body.error?.code;
    if (code === "NotFoundError") return wrong(404, code, "not known");
    if (response.status === 429) return wrong(429, "QuotaExceededError", "day");
    return down();
}
