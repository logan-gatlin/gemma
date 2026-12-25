import { readFile, stat } from "node:fs/promises";
import { recall, remember } from "./last.js";
import { decode, isAddress } from "./texts.js";

const most = 100e6, room = 200e6, silence = 30_000, soon = 1_000, first = 5, longest = 300, pace = 200, crowd = 60, hurry = 1_000, minute = 60_000;
const large = "This is larger than 100 MB";
const sources = new Map(), servers = new Map();

const reasons = {
  ENOTFOUND: "No network, or a wrong address",
  ECONNREFUSED: "The server does not answer",
  ERR_INVALID_URL: "This is no valid address",
};

async function read(source) {
  const about = await stat(source);
  if (!about.isFile() && !about.isDirectory()) throw "This is not a file";
  if (about.size > most) throw large;
  return decode(await readFile(source));
}

const refusals = { 401: "This needs a key or a login", 403: "The server refuses this", 404: "The server has nothing here", 410: "The server has nothing here", 429: "Too many requests" };

function refusal(entry, { status, headers }) {
  const after = headers.get("retry-after"), seconds = after === null ? 0 : /^\d+$/.test(after) ? Number(after) : (Date.parse(after) - Date.now()) / 1000;
  entry.wait = Math.min(86400, Math.max(0, seconds || 0));
  return `${refusals[status] ?? (status >= 500 ? "The server has a fault" : "The server gives no text")} (${status})`;
}

async function turn(source) {
  const { host } = new URL(source), now = Date.now(), free = Math.max(now, servers.get(host) ?? 0) + pace;
  servers.set(host, free);
  await Bun.sleep(Math.max(0, free - now - crowd * pace));
}

async function request(entry, source) {
  const stop = new AbortController(), { text, etag, modified } = entry, parts = [];
  let timer, size = 0;
  const wait = () => {
    clearTimeout(timer);
    timer = setTimeout(() => stop.abort(), silence);
  };
  wait();
  try {
    const known = text !== null && { ...etag && { "if-none-match": etag }, ...modified && { "if-modified-since": modified } };
    const response = await fetch(source, { headers: { "user-agent": "Gemma", ...known }, signal: stop.signal });
    if (response.status === 304 && text !== null) return text;
    if (!response.ok) throw refusal(entry, response);
    for await (const part of response.body ?? []) {
      wait();
      size += part.length;
      if (size > most) throw large;
      parts.push(part);
    }
    const fresh = decode(Buffer.concat(parts), response.headers.get("content-type")?.match(/charset="?([^\s;"]+)/i)?.[1]);
    entry.etag = response.headers.get("etag");
    entry.modified = response.headers.get("last-modified");
    return fresh;
  } catch (error) {
    if (stop.signal.aborted && typeof error !== "string") throw `No answer for ${silence / 1000} seconds`;
    throw error;
  } finally {
    clearTimeout(timer);
    stop.abort();
  }
}

async function load(entry, source) {
  entry.wait = 0;
  try {
    if (isAddress(source)) await turn(source);
    entry.text = await (isAddress(source) ? request(entry, source) : read(source));
    Object.assign(entry, { at: Date.now(), trouble: null, since: null, tries: 0 });
    if (isAddress(source) && entry.at - entry.kept >= minute) {
      entry.kept = entry.at;
      remember(source, entry.text);
    }
  } catch (error) {
    entry.trouble = typeof error === "string" ? error : reasons[error.code] ?? { code: error.code, message: error.message };
    entry.since ??= Date.now();
    entry.tries++;
  }
  entry.asked = Date.now();
}

function pause({ trouble, tries, wait }, every) {
  if (!trouble) return every === null ? Infinity : every;
  return Math.max(wait, Math.min(first * 2 ** (tries - 1), Math.max(every ?? 0, longest)));
}

function shed(kept) {
  let size = 0;
  for (const [source, entry] of [...sources].sort(([, a], [, b]) => b.used - a.used)) {
    size += 2 * (entry.text?.length ?? 0) + 1000;
    if (size > room && entry !== kept && !entry.loading) sources.delete(source);
  }
}

async function answer({ source, every, again, exporting }) {
  if (!sources.has(source)) sources.set(source, { text: null, at: null, trouble: null, since: null, tries: 0, wait: 0, asked: -Infinity, kept: -Infinity, etag: null, modified: null });
  const entry = sources.get(source), web = isAddress(source), left = () => entry.asked + 1000 * pause(entry, every) - Date.now();
  entry.used = Date.now();
  if (!web) await load(entry, source);
  else if (entry.loading || left() <= 0 || again && Date.now() - entry.asked > soon) {
    if (entry.text === null) Object.assign(entry, recall(source));
    entry.loading ??= load(entry, source).finally(() => { entry.loading = null; });
    await (!exporting && entry.text !== null && entry.asked === -Infinity ? Promise.race([entry.loading, Bun.sleep(hurry)]) : entry.loading);
  }
  shed(entry);
  const { text, at, trouble, since } = entry, next = left() / 1000;
  return { text, at, trouble, since, now: Date.now(), next: web && next < Infinity ? Math.max(0, next) : null };
}

function listen(port) {
  port.onmessage = async ({ data }) => {
    if (data.port) return listen(data.port);
    port.postMessage({ id: data.id, ...await answer(data) });
  };
}
listen(self);
