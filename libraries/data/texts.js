const marks = [["utf-8", [0xef, 0xbb, 0xbf]], ["utf-16le", [0xff, 0xfe]], ["utf-16be", [0xfe, 0xff]]];

export function decode(bytes, charset) {
  const mark = marks.find(([, start]) => start.every((byte, i) => bytes[i] === byte));
  if (mark) return new TextDecoder(mark[0]).decode(bytes);
  if (bytes.subarray(0, 4096).includes(0)) throw "This is not a text";
  const head = Buffer.from(bytes.subarray(0, 200)).toString("latin1");
  const name = charset ?? head.match(/^\s*<\?xml[^>]*\bencoding=["']([\w.:-]+)/)?.[1];
  if (name && !/^(utf-?8|us-ascii)$/i.test(name)) try { return new TextDecoder(name).decode(bytes); } catch {}
  try { return new TextDecoder("utf-8", { fatal: true }).decode(bytes); }
  catch { return new TextDecoder("windows-1252").decode(bytes); }
}

export const isAddress = source => /^https?:\/\//i.test(source);

export function shortAddress(source) {
  const { host, pathname } = new URL(source), path = pathname.length > 1 ? pathname : "";
  return host + (path.length > 50 ? "/…" + path.slice(-48) : path);
}

const secret = /(^|[^a-z])(key|apikey|appid|token|secret|pass|password|pwd|auth|sig|signature)$/i;

export function holdsKey(source) {
  if (!isAddress(source) || !URL.canParse(source)) return false;
  const { username, password, searchParams } = new URL(source);
  return !!(username || password) || [...searchParams].some(([name, value]) => value && secret.test(name));
}
