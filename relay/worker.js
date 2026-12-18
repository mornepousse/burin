// Burin's report relay: takes a report Burin posts (JSON: kind, title, text, version, language)
// and passes it on by mail to the author, through Cloudflare Email Routing. The author's address
// is a secret of the Worker (REPORT_TO), never in this file. Sends only to that one address.
//
// The relay is open to the whole internet, so it is careful: it answers only Burin's own pages (no
// CORS, a cross-site Origin is refused, the body must be JSON), and counts reports by network (an
// IPv4 address, an IPv6 /64) per hour and per day, plus a total for everybody per hour and per day.
// The counts are shared by every copy of the relay when the Worker has the KV binding LIMITS
// (relay/deploy.sh makes it); without it they are kept per running copy, which is only a fallback.
// An optional Rate Limiting binding BURST (a few reports a minute for one network) cuts a burst short.
import { EmailMessage } from "cloudflare:email";

const LONGEST_BODY = 40000; // bytes of JSON taken in
const LONGEST_TITLE = 200;
const LONGEST_TEXT = 30000;
const PER_NETWORK_PER_HOUR = 5; // reports from one network in an hour
const PER_NETWORK_PER_DAY = 10; // reports from one network in a day
const ALL_PER_HOUR = 20; // reports from everybody in an hour
const ALL_PER_DAY = 100; // reports from everybody in a day
const HOUR = 3600; // seconds
const DAY = 86400; // seconds
const KINDS = ["Problem", "Idea", "Question", "Crash"];

// The counts when the Worker has no KV binding: per running copy of the relay only.
const kept = new Map();

function answer(status, body, more = {}) {
  return new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json", ...more } });
}

// The network a client address belongs to: the IPv4 address itself, or the first 64 bits of an IPv6
// one (whoever has an IPv6 line has a whole /64 of addresses). An address that can't be read is
// "unknown", which all such clients share.
function networkOf(address) {
  const text = String(address || "").trim().toLowerCase().split("%")[0];
  const four = (a, b, c, d) => [a, b, c, d].every((n) => n >= 0 && n <= 255) ? `v4:${a}.${b}.${c}.${d}` : "unknown";
  let match = text.match(/^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/);
  if (match) return four(...match.slice(1).map(Number));
  if (!text.includes(":")) return "unknown";
  let v6 = text;
  match = text.match(/^(.*:)(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/);
  if (match) {
    const [a, b, c, d] = match.slice(2).map(Number);
    if ([a, b, c, d].some((n) => n > 255)) return "unknown";
    v6 = match[1] + ((a << 8) | b).toString(16) + ":" + ((c << 8) | d).toString(16);
  }
  const halves = v6.split("::");
  if (halves.length > 2) return "unknown";
  const head = halves[0] ? halves[0].split(":") : [];
  const tail = halves.length === 2 && halves[1] ? halves[1].split(":") : [];
  let groups = head;
  if (halves.length === 2) {
    const fill = 8 - head.length - tail.length;
    if (fill < 1) return "unknown";
    groups = [...head, ...Array(fill).fill("0"), ...tail];
  }
  if (groups.length !== 8 || !groups.every((g) => /^[0-9a-f]{1,4}$/.test(g))) return "unknown";
  const n = groups.map((g) => parseInt(g, 16));
  // ::ffff:a.b.c.d is an IPv4 client.
  if (n.slice(0, 5).every((x) => x === 0) && n[5] === 0xffff) return four(n[6] >> 8, n[6] & 255, n[7] >> 8, n[7] & 255);
  return "v6:" + n.slice(0, 4).map((x) => x.toString(16).padStart(4, "0")).join(":");
}

// Where the counts are kept: the KV namespace shared by every copy of the relay, else this copy's memory.
function countsOf(env) {
  if (env.LIMITS) {
    return {
      async get(key) {
        return parseInt((await env.LIMITS.get(key)) || "0", 10) || 0;
      },
      async put(key, value, seconds) {
        await env.LIMITS.put(key, String(value), { expirationTtl: Math.max(seconds, 60) });
      },
    };
  }
  return {
    async get(key) {
      return kept.get(key)?.n || 0;
    },
    async put(key, value) {
      if (kept.size > 5000) kept.clear();
      kept.set(key, { n: value });
    },
  };
}

// Counts one more report from this network, unless one of the four limits is reached: false then.
// Each count is for the hour or the day it started in, so it starts again at the next one.
async function allowed(env, network, now = Date.now()) {
  const counts = countsOf(env);
  const hour = Math.floor(now / 1000 / HOUR);
  const day = Math.floor(now / 1000 / DAY);
  const limits = [
    [`all:h:${hour}`, ALL_PER_HOUR, HOUR],
    [`all:d:${day}`, ALL_PER_DAY, DAY],
    [`${network}:h:${hour}`, PER_NETWORK_PER_HOUR, HOUR],
    [`${network}:d:${day}`, PER_NETWORK_PER_DAY, DAY],
  ];
  const seen = [];
  for (const [key, most, seconds] of limits) {
    const n = await counts.get(key);
    if (n >= most) return false;
    seen.push([key, n, seconds]);
  }
  for (const [key, n, seconds] of seen) await counts.put(key, n + 1, seconds);
  return true;
}

// The pages that may send a report: Burin's own site, from the domain mail leaves from.
function ownPages(env) {
  const domain = String(env.REPORT_FROM || "").split("@")[1];
  return domain ? [`https://${domain}`, `https://www.${domain}`] : [];
}

// Text as base64 of its UTF-8, in lines of 76 for a mail body.
function base64(text) {
  const bytes = new TextEncoder().encode(text);
  let binary = "";
  for (let i = 0; i < bytes.length; i += 0x8000) {
    binary += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  }
  return btoa(binary);
}

// A header text as encoded words of at most 75 characters each, folded onto lines of their own.
function encodedWords(text) {
  const words = [];
  let part = "";
  for (const ch of text) {
    if (new TextEncoder().encode(part + ch).length > 42) {
      words.push(`=?UTF-8?B?${base64(part)}?=`);
      part = "";
    }
    part += ch;
  }
  if (part) words.push(`=?UTF-8?B?${base64(part)}?=`);
  return words.join("\r\n ");
}

export default {
  async fetch(request, env) {
    // No CORS: Burin's web version is on the same site, the program posts without a page. A browser's
    // question before a cross-site post (OPTIONS) gets no permission.
    if (request.method !== "POST") return answer(405, { ok: false, error: "POST a report" }, { Allow: "POST" });
    const origin = request.headers.get("Origin");
    const site = request.headers.get("Sec-Fetch-Site");
    if ((origin !== null && !ownPages(env).includes(origin)) || (site !== null && site !== "same-origin" && site !== "none")) {
      return answer(403, { ok: false, error: "not from here" });
    }
    const type = (request.headers.get("Content-Type") || "").split(";")[0].trim().toLowerCase();
    if (type !== "application/json") return answer(415, { ok: false, error: "send application/json" });
    if (Number(request.headers.get("Content-Length") || 0) > LONGEST_BODY) return answer(413, { ok: false, error: "too long" });
    const raw = await request.text();
    if (raw.length > LONGEST_BODY) return answer(413, { ok: false, error: "too long" });
    let report;
    try {
      report = JSON.parse(raw);
    } catch {
      return answer(400, { ok: false, error: "not JSON" });
    }
    const kind = KINDS.includes(report.kind) ? report.kind : "Problem";
    const title = String(report.title || "").replace(/[\r\n]+/g, " ").trim().slice(0, LONGEST_TITLE);
    const text = String(report.text || "").slice(0, LONGEST_TEXT);
    const version = String(report.version || "?").replace(/[^0-9A-Za-z.+-]/g, "").slice(0, 32);
    const language = report.language === "fr" ? "fr" : "en";
    if (!title) return answer(400, { ok: false, error: "no title" });
    if (!env.REPORT_TO || !env.REPORT_FROM || !env.MAIL) return answer(503, { ok: false, error: "relay not set up" });
    const network = networkOf(request.headers.get("CF-Connecting-IP"));
    if (env.BURST && !(await env.BURST.limit({ key: network })).success) return answer(429, { ok: false, error: "too many reports" });
    if (!(await allowed(env, network))) return answer(429, { ok: false, error: "too many reports" });

    const domain = env.REPORT_FROM.split("@")[1] || "localhost";
    const id = `<${crypto.randomUUID()}@${domain}>`;
    const subject = `Burin ${version}: [${kind}] ${title}`;
    const body = `${text}\n\n--\nBurin ${version}, ${language}\n`;
    const mime = [
      `From: Burin <${env.REPORT_FROM}>`,
      `To: <${env.REPORT_TO}>`,
      `Subject: ${encodedWords(subject)}`,
      `Message-ID: ${id}`,
      `Date: ${new Date().toUTCString()}`,
      "MIME-Version: 1.0",
      "Content-Type: text/plain; charset=utf-8",
      "Content-Transfer-Encoding: base64",
      "",
      base64(body).replace(/(.{76})/g, "$1\r\n"),
      "",
    ].join("\r\n");
    try {
      await env.MAIL.send(new EmailMessage(env.REPORT_FROM, env.REPORT_TO, mime));
    } catch (e) {
      // Cloudflare's reason, for whoever sets the relay up; the address itself is never said.
      const reason = String((e && e.message) || e).split(env.REPORT_TO).join("<to>").split(env.REPORT_FROM).join("<from>");
      console.error("send failed:", reason);
      return answer(502, { ok: false, error: "could not pass it on", reason: reason.slice(0, 300) });
    }
    // A line in the Worker's logs (Workers > burin-relay > Logs), never the address or the text.
    console.log("report passed on", JSON.stringify({ kind, version, language, bytes: text.length, id }));
    return answer(200, { ok: true, id });
  },
};
