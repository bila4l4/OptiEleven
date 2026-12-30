// The shape of every answer, and who asks without knowing who it is.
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
