// What Cloudflare runs. It asks VirusTotal for the fingerprint of a file with our key, so that the people who use
// OptiEleven do not need one. It never sees a file, a name or a person.
import { DurableObject } from "cloudflare:workers";

import { answer } from "./answer.js";
import { forget, open, take } from "./limits.js";

export default {
    fetch: (request, env) => answer(request, env),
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
        if ((await storage.getAlarm()) === null) await this.#tomorrow();
        return full;
    }

    /** Once a day, while there is something to forget. */
    async alarm() {
        if (forget(this.ctx.storage.sql, Date.now()) > 0) await this.#tomorrow();
    }

    #tomorrow() {
        return this.ctx.storage.setAlarm(Date.now() + 24 * 60 * 60 * 1000);
    }
}
