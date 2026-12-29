// What Cloudflare runs, so that the people who use OptiEleven do not need keys of their own: it asks VirusTotal for the
// fingerprint of a file, and an AI about the report of Check my PC. It never sees a file or the name of a person.
import { DurableObject } from "cloudflare:workers";

import { answer } from "./answer.js";
import { check } from "./check.js";
import { forget, giveBack, open, take, takeAi, takeSpare } from "./limits.js";

export default {
    fetch(request, env) {
        const { pathname } = new URL(request.url);
        return pathname === "/check" ? check(request, env) : answer(request, env);
    },
};

/** The only counter, for everybody. */
export class Limits extends DurableObject {
    constructor(ctx, env) {
        super(ctx, env);
        open(ctx.storage.sql);
    }

    /** What the limit is that does not let the question go on, or null. */
    async take(installation, address) {
        const { storage } = this.ctx;
        const full = take(storage.sql, installation, address, Date.now());
        await this.#remember();
        return full;
    }

    /** The same for the AI: { full, left, by }. `kind` is "reports" or "questions". */
    async takeAi(kind, installation, address, hasSpare) {
        const taken = takeAi(this.ctx.storage.sql, kind, installation, address, hasSpare, Date.now());
        await this.#remember();
        return taken;
    }

    /** The first AI did not answer. Whether the one in reserve can. */
    async takeSpare() {
        return takeSpare(this.ctx.storage.sql, Date.now());
    }

    /** No AI answered: it does not count for the person. */
    async giveBack(kind, installation, address) {
        giveBack(this.ctx.storage.sql, kind, installation, address, Date.now());
    }

    /** Once a day, while there is something to forget. */
    async alarm() {
        if (forget(this.ctx.storage.sql, Date.now()) > 0) await this.#tomorrow();
    }

    async #remember() {
        if ((await this.ctx.storage.getAlarm()) === null) await this.#tomorrow();
    }

    #tomorrow() {
        return this.ctx.storage.setAlarm(Date.now() + 24 * 60 * 60 * 1000);
    }
}
