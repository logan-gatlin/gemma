const marks: readonly (readonly [string, readonly number[]])[] = [["utf-8", [0xef, 0xbb, 0xbf]], ["utf-16le", [0xff, 0xfe]], ["utf-16be", [0xfe, 0xff]]];

const reader = (charset: string) => new TextDecoder(charset as Bun.Encoding);
export function decode(bytes: Uint8Array, charset?: string, strict = false) {
  const mark = marks.find(([, start]) => start.every((byte, i) => bytes[i] === byte));
  if (mark) return reader(mark[0]).decode(bytes);
  if (bytes.subarray(0, 4096).includes(0)) throw strict ? "The answer isn't text." : "This is not a text";
  const head = Buffer.from(bytes.subarray(0, 200)).toString("latin1");
  const name = charset ?? head.match(/^\s*<\?xml[^>]*\bencoding=["']([\w.:-]+)/)?.[1];
  if (name && !/^(utf-?8|us-ascii)$/i.test(name)) try { return reader(name).decode(bytes); } catch {}
  try { return new TextDecoder("utf-8", { fatal: true }).decode(bytes); }
  catch {
    if (strict) throw "The answer isn't text.";
    return new TextDecoder("windows-1252").decode(bytes);
  }
}

export const isAddress = (source: string) => /^https?:\/\//i.test(source);

export function shortAddress(source: string) {
  const { host, pathname } = new URL(source), path = pathname.length > 1 ? pathname : "";
  return host + (path.length > 50 ? "/…" + path.slice(-48) : path);
}

const secret = /(^|[^a-z])(key|apikey|appid|token|secret|pass|password|pwd|auth|sig|signature)$/i;

export function holdsKey(source: string) {
  if (!isAddress(source) || !URL.canParse(source)) return false;
  const { username, password, searchParams } = new URL(source);
  return !!(username || password) || [...searchParams].some(([name, value]) => value && secret.test(name));
}
