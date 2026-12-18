// Tests of the report relay: node --test relay/
// "cloudflare:email" only exists inside Cloudflare, so a stand-in is registered for it first.
import { register } from "node:module";
import assert from "node:assert/strict";
import { test } from "node:test";

register(
  "data:text/javascript," +
    encodeURIComponent(`
export async function resolve(specifier, context, next) {
  if (specifier === "cloudflare:email") return { url: "data:text/javascript,export class EmailMessage { constructor(from, to, raw) { this.raw = raw } }", shortCircuit: true };
  return next(specifier, context);
}`),
);
const { default: relay } = await import("./worker.js");
console.log = () => {}; // the relay logs each report it passes on

function kv() {
  const map = new Map();
  return { map, get: async (k) => map.get(k) ?? null, put: async (k, v) => void map.set(k, v) };
}

function setup(extra = {}) {
  const sent = [];
  const env = { REPORT_TO: "me@example.org", REPORT_FROM: "reports@burin.test", MAIL: { send: async (m) => void sent.push(m) }, ...extra };
  return { env, sent };
}

function post({ ip = "203.0.113.5", type = "application/json", headers = {}, body = { title: "Essai", text: "Hello" } } = {}) {
  const h = { ...(type ? { "Content-Type": type } : {}), ...headers };
  if (ip) h["CF-Connecting-IP"] = ip;
  return new Request("https://burin.test/api/report", { method: "POST", headers: h, body: JSON.stringify(body) });
}

test("a plain report is passed on, and no page may read the answer", async () => {
  const { env, sent } = setup();
  const r = await relay.fetch(post(), env);
  assert.equal(r.status, 200);
  assert.equal(sent.length, 1);
  assert.equal(r.headers.get("Access-Control-Allow-Origin"), null);
});

test("a browser's question before a cross-site post gets no permission", async () => {
  const { env } = setup();
  const r = await relay.fetch(new Request("https://burin.test/api/report", { method: "OPTIONS", headers: { Origin: "https://evil.example" } }), env);
  assert.equal(r.status, 405);
  assert.equal(r.headers.get("Access-Control-Allow-Origin"), null);
  assert.equal(r.headers.get("Access-Control-Allow-Methods"), null);
});

test("a report from another site is refused, one from Burin's own pages is taken", async () => {
  const { env, sent } = setup();
  assert.equal((await relay.fetch(post({ headers: { Origin: "https://evil.example" } }), env)).status, 403);
  assert.equal((await relay.fetch(post({ headers: { Origin: "null" } }), env)).status, 403);
  assert.equal((await relay.fetch(post({ headers: { "Sec-Fetch-Site": "cross-site" } }), env)).status, 403);
  assert.equal(sent.length, 0);
  assert.equal((await relay.fetch(post({ headers: { Origin: "https://burin.test", "Sec-Fetch-Site": "same-origin" } }), env)).status, 200);
});

test("the body must say it is JSON", async () => {
  const { env, sent } = setup();
  for (const type of ["text/plain", "application/x-www-form-urlencoded", "multipart/form-data", null]) {
    assert.equal((await relay.fetch(post({ type }), env)).status, 415, String(type));
  }
  assert.equal((await relay.fetch(post({ type: "application/json; charset=utf-8" }), env)).status, 200);
  assert.equal(sent.length, 1);
});

test("a whole IPv6 /64 counts as one network, an IPv4 address as itself", async () => {
  const { env, sent } = setup({ LIMITS: kv() });
  // Six addresses of one /64, written differently: five go through, the sixth is stopped.
  const sameNetwork = ["2001:db8:1:2::1", "2001:db8:1:2:aaaa:bbbb:cccc:dddd", "2001:DB8:1:2::", "2001:db8:1:2:0:0:0:9", "2001:0db8:0001:0002::ffff", "2001:db8:1:2:1::1"];
  const answers = [];
  for (const ip of sameNetwork) answers.push((await relay.fetch(post({ ip }), env)).status);
  assert.deepEqual(answers, [200, 200, 200, 200, 200, 429]);
  assert.equal(sent.length, 5);
  // Another /64, and IPv4 clients, are not held up by it.
  assert.equal((await relay.fetch(post({ ip: "2001:db8:1:3::1" }), env)).status, 200);
  assert.equal((await relay.fetch(post({ ip: "198.51.100.7" }), env)).status, 200);
  // An IPv4 address written as an IPv6 one is the same IPv4 client.
  const { env: env2 } = setup({ LIMITS: kv() });
  for (let i = 0; i < 5; i++) await relay.fetch(post({ ip: "198.51.100.7" }), env2);
  assert.equal((await relay.fetch(post({ ip: "::ffff:198.51.100.7" }), env2)).status, 429);
});

test("one network has a limit for the day too", async () => {
  const store = kv();
  const { env } = setup({ LIMITS: store });
  // Ten reports already today, spread over the hours: the next is stopped.
  const day = Math.floor(Date.now() / 1000 / 86400);
  store.map.set(`v4:203.0.113.5:d:${day}`, "10");
  assert.equal((await relay.fetch(post(), env)).status, 429);
});

test("everybody together has a limit per hour and per day, whatever their addresses", async () => {
  const { env, sent } = setup({ LIMITS: kv() });
  const codes = [];
  for (let i = 0; i < 25; i++) codes.push((await relay.fetch(post({ ip: `2001:db8:${i.toString(16)}::1` }), env)).status);
  assert.equal(codes.filter((c) => c === 200).length, 20);
  assert.equal(codes.filter((c) => c === 429).length, 5);
  assert.equal(sent.length, 20);
  const { env: day } = setup({ LIMITS: kv() });
  day.LIMITS.map.set(`all:d:${Math.floor(Date.now() / 1000 / 86400)}`, "100");
  assert.equal((await relay.fetch(post({ ip: "192.0.2.1" }), day)).status, 429);
});

test("the counts are shared through the binding, not kept by one copy", async () => {
  const store = kv();
  const a = setup({ LIMITS: store });
  const b = setup({ LIMITS: store });
  for (let i = 0; i < 5; i++) assert.equal((await relay.fetch(post(), a.env)).status, 200);
  // Another copy of the relay with the same KV sees the same counts.
  assert.equal((await relay.fetch(post(), b.env)).status, 429);
  assert.ok([...store.map.keys()].some((k) => k.startsWith("v4:203.0.113.5:h:")));
});

test("the rate limiting binding, when there is one, cuts a burst short", async () => {
  const { env, sent } = setup({ BURST: { limit: async ({ key }) => ({ success: key !== "v4:203.0.113.5" }) } });
  assert.equal((await relay.fetch(post(), env)).status, 429);
  assert.equal((await relay.fetch(post({ ip: "203.0.113.6" }), env)).status, 200);
  assert.equal(sent.length, 1);
});

test("an address that can't be read goes in the shared 'unknown' network", async () => {
  const { env } = setup({ LIMITS: kv() });
  for (const ip of ["", "not an address", "999.1.1.1", "1:2:3", "::1::2"]) {
    const r = await relay.fetch(post({ ip: ip || null }), env);
    assert.ok([200, 429].includes(r.status), ip);
  }
  assert.ok([...env.LIMITS.map.keys()].some((k) => k.startsWith("unknown:h:")));
});
