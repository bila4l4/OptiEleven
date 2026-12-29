# The server of OptiEleven

It answers two questions, so that people do not need keys of their own: what VirusTotal knows of the fingerprint (SHA-256) of a file, and what an AI says of the report of **Check my PC**. It is at `https://api.optieleven.app` since 2026-12-29, for now only with the AI of Cloudflare: without `VIRUSTOTAL_KEY` it does not answer about files, and without `GROQ_KEY` there is no AI in reserve. Each person can also add their own keys in the app.

## What it receives, and what it keeps

| | |
|---|---|
| Receives | The fingerprint of the file, or the report of the PC with the question; a random number of the installation; and the IP address that every connection has |
| In the report | The parts of the PC, the version of Windows, the names of the programs that open with it, and the points that the app found. The app shows it word for word before the first time |
| Never receives | The file, its name, or the names of the person, of the PC or of its folders |
| Keeps | How many questions each installation and each address asked each day, for up to 8 days. The address is kept as a hash with a secret, so it cannot be read back |
| Does not keep | The fingerprints, the reports, the questions, or any answer |
| Who else sees it | VirusTotal, the fingerprint. The AI of Cloudflare, or the one of Groq in reserve, the report and the question: neither who asks nor from where |

## Limits

Files: 4 questions a minute and 480 a day for everybody (VirusTotal gives 500), 20 a day for each installation and 60 a day for each address.

AI: 1 report and 3 questions in 7 days for each installation, three times that for each address, and 140 answers a day for everybody: 100 of Cloudflare and 40 of Groq. Cloudflare gives 10,000 free neurons a day, and an answer used 62 to 74 when it was measured with an example report. Groq gives 200,000 tokens and 100 questions a day, and an answer uses about 5,000. The use of Groq is an estimate, and a real report can be longer: look at the real use of the first days. An answer that fails is not counted.

Groq answers when Cloudflare has used up its day or fails, and only if its key is there. It also has a limit of 8,000 tokens a minute, so a very long report may not fit.

It uses the free plans of Cloudflare and Groq, without a card, which stop when they are used up and never send a bill. When the server does not answer, the app works without it.

## The questions

`GET /file/<sha256>` with the header `X-Installation` (32 hexadecimal digits). The answers have the shape of the ones of VirusTotal: `200` with `data.attributes`, `404` with `NotFoundError` when it does not know the file, `429` when there are no questions left, and `503` when it cannot answer.

`POST /check` with the same header and a JSON body of 32 KB at most: the report, as `rs/core/src/check/ai.rs` writes it. Anything with another shape is refused, so it cannot be used as an AI for other things. The instructions for the AI are in `instructions.js`, the same text as in the app; a test compares them. `200` with `answer` and what is `left` of the week, `429` with whose limit it is, and `503` when the AI cannot answer.

The model is `gpt-oss-120b` in both places. The variables `MODEL` (Cloudflare) and `SPARE_MODEL` (Groq) of the Worker change it without touching the code.

## Tests

```
node --test server/test/
```

They need Node 24 or newer, and nothing else. They do not connect to anything.

## Before it goes on the Internet

1. VirusTotal gives its permission in writing: the free key is only for uses that are not commercial, and it does not say whether an app can share one. The letter is in `design/virustotal-letter.md`.
2. An account of Cloudflare, one of VirusTotal and one of Groq, only for this. In Groq, turn on zero data retention (Settings, Data Controls).
3. In this folder: `npx wrangler secret put VIRUSTOTAL_KEY`, `npx wrangler secret put GROQ_KEY`, `npx wrangler secret put IP_SECRET` (any long random text) and `npx wrangler deploy`.
4. The address goes into the app, which then asks for permission once and uses it when there is no own key.
