# The server of OptiEleven

It answers one question, so that people do not need a key of their own: what an AI says of the report of **Check my PC**. It is at `https://api.optieleven.app` since 2026-12-29, for now only with the AI of Cloudflare: without `GROQ_KEY` there is no AI in reserve. Each person can also add their own key in the app.

It does not ask VirusTotal. On 2026-12-30 they answered that one key must not be shared through a server, and that their reports must not be kept for others, so the app asks them from each PC with the key of its person.

## What it receives, and what it keeps

| | |
|---|---|
| Receives | The report of the PC with the question; a random number of the installation; and the IP address that every connection has |
| In the report | The parts of the PC, the version of Windows, the names of the programs that open with it, and the points that the app found. The app shows it word for word before the first time |
| Never receives | A file or its fingerprint, or the names of the person, of the PC or of its folders |
| Keeps | How many questions each installation and each address asked each day, for up to 8 days. The address is kept as a hash with a secret, so it cannot be read back |
| Does not keep | The reports, the questions, or any answer |
| Who else sees it | The AI of Cloudflare, or the one of Groq in reserve, the report and the question: neither who asks nor from where |

## Limits

1 report and 3 questions in 7 days for each installation, three times that for each address, and 140 answers a day for everybody: 100 of Cloudflare and 40 of Groq. Cloudflare gives 10,000 free neurons a day, and an answer used 62 to 74 when it was measured with an example report. Groq gives 200,000 tokens and 100 questions a day, and an answer uses about 5,000. The use of Groq is an estimate, and a real report can be longer: look at the real use of the first days. An answer that fails is not counted.

Groq answers when Cloudflare has used up its day or fails, and only if its key is there. It also has a limit of 8,000 tokens a minute, so a very long report may not fit.

It uses the free plans of Cloudflare and Groq, without a card, which stop when they are used up and never send a bill. When the server does not answer, the app works without it.

## The question

`POST /check` with the header `X-Installation` (32 hexadecimal digits) and a JSON body of 32 KB at most: the report, as `rs/core/src/check/ai.rs` writes it. Anything with another shape is refused, so it cannot be used as an AI for other things. The instructions for the AI are in `instructions.js`, the same text as in the app; a test compares them. `200` with `answer` and what is `left` of the week, `429` with whose limit it is, and `503` when the AI cannot answer.

The model is `gpt-oss-120b` in both places. The variables `MODEL` (Cloudflare) and `SPARE_MODEL` (Groq) of the Worker change it without touching the code.

## Tests

```
node --test server/test/
```

They need Node 24 or newer, and nothing else. They do not connect to anything.

## Before it goes on the Internet

1. An account of Cloudflare and one of Groq, only for this. In Groq, turn on zero data retention (Settings, Data Controls).
2. In this folder: `npx wrangler secret put GROQ_KEY`, `npx wrangler secret put IP_SECRET` (any long random text) and `npx wrangler deploy`.
3. The address goes into the app, which then asks for permission once and uses it when there is no own key.
