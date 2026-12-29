# The server of OptiEleven

It answers one question: what VirusTotal knows of the fingerprint (SHA-256) of a file. It exists so that people do not need a key of VirusTotal. **It is not on the Internet yet**: until it is, each person can add their own key in the app.

## What it receives, and what it keeps

| | |
|---|---|
| Receives | The fingerprint of the file, a random number of the installation, and the IP address that every connection has |
| Never receives | The file, its name, or anything about the person |
| Keeps | How many questions each installation and each address asked each day, for up to 8 days. The address is kept as a hash with a secret, so it cannot be read back |
| Does not keep | The fingerprints, or the answers of VirusTotal |

## Limits

4 questions a minute and 480 a day for everybody (VirusTotal gives 500), 20 a day for each installation and 60 a day for each address. It uses the free plan of Cloudflare, which stops when it is used up and never sends a bill. When the server does not answer, the app works without it.

## The question

`GET /file/<sha256>` with the header `X-Installation` (32 hexadecimal digits). The answers have the shape of the ones of VirusTotal: `200` with `data.attributes`, `404` with `NotFoundError` when it does not know the file, `429` when there are no questions left, and `503` when it cannot answer.

## Tests

```
node --test server/test/
```

They need Node 24 or newer, and nothing else. They do not connect to anything.

## Before it goes on the Internet

1. VirusTotal gives its permission in writing: the free key is only for uses that are not commercial, and it does not say whether an app can share one. The letter is in `design/virustotal-letter.md`.
2. An account of Cloudflare and one of VirusTotal, only for this.
3. In this folder: `npx wrangler secret put VIRUSTOTAL_KEY`, `npx wrangler secret put IP_SECRET` (any long random text) and `npx wrangler deploy`.
4. The address goes into the app, which then asks for permission once and uses it when there is no own key.
