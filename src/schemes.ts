import { collection, contents, date, isCollection, restoredView, storedView } from "./native.ts";
import { digest, origin as locationOf } from "../libraries/core/transfer.ts";
import type { Dirent } from "node:fs";
import { cacheFolder, escapeName, fileAddress, fileFault, fileName, unescapeName } from "../libraries/core/internal.ts";
import type { Picture, Sound } from "../libraries/core/index.ts";
import type { Binding } from "./visitors.ts";
import { schemes } from "./reach.ts";
import type { Draft, Given, Mode, Values } from "./types.ts";

type Outlet = "sound" | "microphone" | "camera" | "midi" | "midiInput" | "serial" | "pad" | "screen" | "screenOutput" | "window";
export type Kind = "sound" | "file" | "folder" | "kept" | "web" | "news" | "state" | "list" | "sight" | "channel" | "page" | "crowd";
export type Message = Buffer | string;
export type Value = Buffer | readonly Message[] | Picture | Sound;
export type Piece = readonly [value: Uint8Array | null, more: boolean];
export type Raw = Uint8Array | readonly Dirent[];
export interface Source { readonly pair?: number; readonly name: string; readonly kind: Kind; readonly label?: string; readonly whole?: boolean; readonly most?: number; readonly socket?: boolean; readonly own?: boolean; readonly binding?: Binding; readonly page?: Source }
export interface Held { readonly issue?: string; readonly charset?: string; readonly value?: unknown; readonly fault?: string }
type Parsed = Source & { readonly more: boolean };
export type Picker = Outlet | "channel" | "line" | "single";

export default (api: Pick<Given, "deserialize" | "resolve" | "serialize" | "addressed" | "inputs"> & Pick<Values, "fail" | "mediaIn"> & { picture(value: unknown): Picture; sound(value: unknown): Sound }) => {
  "use strict";
  const { deserialize, resolve, serialize } = api, fail: Values["fail"] = api.fail;
  const { join } = process.getBuiltinModule("node:path");
  const table = process.env?.GEMMA_READS;
  const carried: Record<string, string> | undefined = table && JSON.parse(process.getBuiltinModule("node:fs").readFileSync(table, "utf8"));

  function picker(address: string, save = false, path = "address") {
    const scheme = schemes[address] ?? fail(path, 'unknown address beginning "' + address + '"');
    return (save ? scheme.write : scheme.read) ?? fail(path, address + " can only be " + (save ? "read" : "written"));
  }

  function entered(prefix: string, text: string) {
    if (!prefix.endsWith(":")) return /^[a-z]+:\/\//i.test(text) ? text : fileAddress(text, prefix === "/");
    const scheme = schemes[prefix], name = text.trim();
    if (!name) return "";
    if (scheme?.kind === "web" || scheme?.socket) return name.startsWith(prefix) ? name : prefix + (name.startsWith("//") ? "" : "//") + name;
    if (scheme?.read === "single") return prefix;
    return prefix + escapeName(name);
  }

  function printed(address: string, file = false) {
    if (file) return /^[a-z]+:\/\//i.test(address) ? address : unescapeName(address);
    const prefix = address.slice(0, address.indexOf(":") + 1), scheme = schemes[prefix];
    if (!scheme) return address;
    if (scheme.kind === "web" || scheme.socket) return address.slice(prefix.length + 2);
    if (scheme.read === "single") return prefix.slice(0, -1);
    if (scheme.kind === "sound" && address.includes("?")) {
      const [name, first, endpoint] = address.slice(prefix.length).split("?", 3);
      if (endpoint && /^\d+$/.test(first)) return first + "–" + (+first + 1) + "  " + unescapeName(name);
    }
    return unescapeName(address.slice(prefix.length));
  }

  const { compare } = new Intl.Collator("en", { numeric: true, sensitivity: "base" });

  const isOne = (...kinds: readonly Kind[]) => ({ kind }: Pick<Source, "kind">) => kinds.includes(kind);
  const line = isOne("news", "state", "list", "page", "crowd"), local = isOne("file", "folder", "kept"), sight = isOne("sight");
  const keyOf = ({ name, kind }: Pick<Source, "name" | "kind">) => local({ kind }) ? kind === "folder" ? join(resolve(name), "/") : resolve(name) : name;
  const weigh = (value: unknown) => 64 + (typeof value === "string" ? Buffer.byteLength(value) : (value as Partial<Message> | null)?.length ?? 0);
  const keptAt = (name: string): Source => ({ name: join(cacheFolder("kept"), digest(name)), kind: "kept", label: name });

  function speaker(device: string, id: string, mode: Mode): Source {
    const [address, first, ...rest] = device.split("?");
    const goal = parse(address + "?append", id, "write", mode);
    if (goal?.kind !== "sound") return fail("Speaker", "Choose a sound output");
    if (first === undefined) return goal;
    const pair = (+first - 1) / 2, endpoint = rest.join("?");
    if (!endpoint || !Number.isInteger(pair) || pair < 0 || pair > 31)
      return fail("Speaker", "Choose an output pair");
    return { kind: "sound", name: goal.name + "\0" + endpoint, pair };
  }

  function parse(address: unknown, id: string, what: "read"): Parsed;
  function parse(address: unknown, id: string, what: "write", mode: Mode): Parsed | null;
  function parse(address: unknown, id: string, what: "read" | "write", mode?: Mode): Parsed | null {
    if (typeof address !== "string" || !address.trim()) fail(what, "expected an address");
    const [, scheme = "", rest = ""] = /^\s*([a-z]+):(.*)$/is.exec(address) ?? [], begin = scheme.toLowerCase() + ":", known = schemes[begin], writes = what === "write";
    const { kind, read, write, speed, most, socket, own } = known ?? {}, alone = (read ?? write) === "single";
    if (known) api.addressed?.(id, begin, writes ? address : undefined);
    const [path, ...ways] = (kind ? rest.trim() : address).split("?"), way = ways.join("?"), words = ways.length ? way.split("&") : [], added = writes && words.includes("append"), head = kind ? begin : "";
    if (added && (kind === "sight" || kind === "channel" || kind === "page"))
      throw `This address holds one value. Remove ?append from ${address.trim()}`;
    if (mode === "rehearsal" && kind !== "channel" && kind !== "sight" && kind !== "sound" && !(kind === "page" && api.inputs)) return null;
    if (known && !kind) throw `Nothing can be ${writes ? "written" : "read"} at ${begin} here`;
    if (known && !(writes ? write : read)) throw `This address can only be ${writes ? "read" : "written"}: ${address.trim()}`;
    if (kind && (kind === "web" || socket)) {
      const plain = writes ? address.trim().replace(/[?&]append$/, "") : address.trim(), name = URL.parse(plain)?.href.split("#")[0];
      if (!name) throw `This is no web address: ${plain}`;
      return { name, kind, socket, more: plain !== address.trim() };
    }
    if (kind === "crowd") {
      const at = rest.indexOf("?"), endpoint = (at < 0 ? rest : rest.slice(0, at)).trim();
      const [, host, number, visitor] = /^(?:((?:\d{1,3}\.){3}\d{1,3}):)?([1-9]\d{0,4})(?:\/([1-9]\d*))?$/.exec(endpoint) ?? [];
      if (!number || +number > 65535) throw "Choose a port from 1 to 65535, for example server:8080";
      if (host && (host === "0.0.0.0" || host.split(".").some(part => +part > 255 || String(+part) !== part))) throw "Choose an IPv4 address of this computer";
      if (writes && at >= 0) throw "Choose the page when reading from the server";
      if (!writes && (visitor || at < 0)) throw "Choose a page or folder, for example server:8080?vote.html";
      const page = writes || api.inputs ? undefined : parse(rest.slice(at + 1), id, "read");
      if (page && page.kind !== "file" && page.kind !== "folder") throw "Choose a file or a folder to serve";
      return { name: begin + number + (visitor ? "/" + visitor : ""), kind, binding: { host, port: +number }, page, more: !!visitor };
    }
    if (added) words.splice(words.indexOf("append"), 1);
    if (kind === "channel" && !path && !writes) return { name: head, kind, more: false };
    if (head === "screen:" && !writes && !path) return { name: head, kind: "list", more: false };
    if (speed && !words.length) words.push(String(speed));
    const rate = speed && words.length === 1 && /^[1-9]\d*$/.test(words[0]) ? "?" + words.pop() : "";
    if (kind === "sound" && path.includes("\0")) throw "Invalid sound device name";
    if (kind && kind !== "sound" && !path !== !!alone) throw alone ? `Nothing stands behind ${head} in an address` : `The name of a device is missing behind ${head}`;
    if (speed && words.length) throw `The speed of a line is a number: ${head}${path}?${speed}`;
    if (words.length) throw `A question mark in the name of a ${kind ? "device" : "file"} is written %3F: ${head}${path}%3F${way}`;
    if (most && !writes && !(Number(path) > 0 && Number(path) < 65_536)) throw `Packets come in at a number: ${head}8000`;
    if (most && writes && !/^.+:\d+$/.test(path)) throw `Packets go to a computer and a number: ${head}10.0.0.7:8000`;
    const folder = !kind && path.endsWith("/");
    if (folder && writes) throw `This is a folder: ${path}`;
    const name = kind ? head + unescapeName(path) + rate : fileName(path), inside = !kind && !writes && carried?.[digest(name)];
    return { name: inside || name, whole: !!speed, most, own, kind: kind ?? (folder ? "folder" : "file"), more: added };
  }

  function cast(source: Source, value: unknown): Value | null {
    if (value === null && source.kind !== "crowd") return null;
    if (sight(source)) return api.picture(value);
    if (source.kind === "sound") return api.sound(value);
    if (local(source)) {
      if (typeof value !== "string" && !(value instanceof Uint8Array)) fail("write", "expected a text or bytes for a file");
      return Buffer.from(value as Uint8Array);
    }
    if (source.kind === "crowd") {
      let custom = false;
      const medium = api.mediaIn(value, true, () => { custom = true; });
      const text = medium && medium !== "points" ? undefined : custom || medium
        ? JSON.stringify(value, (_, part) => ArrayBuffer.isView(part) ? Array.from(part as Uint8Array) : part)
        : JSON.stringify(value);
      if (text === undefined) return fail("write", "expected a text, a number, a list, or a record for the visitors");
      return source.binding?.host ? [text, source.binding.host] : [text];
    }
    const { whole, socket, most = Infinity } = source, messages = (Array.isArray(value) ? value : [value]).filter(message => message !== null).map(message => whole && typeof message === "string" ? Buffer.from(message) : message);
    if (!messages.every(message => message instanceof Uint8Array || socket && typeof message === "string")) fail("write", whole ? "expected a text or bytes" : `expected a message as ${socket ? "a text or " : ""}bytes, or a list of them`);
    if (messages.some(({ length }) => length > most)) throw `A packet holds at most ${most} bytes`;
    return messages.map(message => typeof message === "string" ? message : Buffer.from(message));
  }

  function still<T>(value: T): T {
    if (value === null || typeof value !== "object" || ArrayBuffer.isView(value)) return value;
    for (const item of contents(value)) still(item);
    return Object.freeze(value);
  }

  function shaped(kind: Kind, raw: Raw): Held {
    if (kind !== "folder") return { value: raw };
    const names: string[] = [];
    for (const entry of raw as readonly Dirent[]) {
      if (entry.name.startsWith(".")) continue;
      const about = entry.isSymbolicLink() ? process.getBuiltinModule("node:fs").statSync(join(entry.parentPath, entry.name), { throwIfNoEntry: false }) : entry;
      if (about?.isDirectory()) names.push(entry.name + "/");
      else if (about?.isFile()) names.push(entry.name);
    }
    return { value: Object.freeze(names.sort(compare)) };
  }

  const refused = ({ name, kind }: Source, error: unknown): Held => kind === "kept" ? { value: null } : { fault: fileFault(error, name, kind) };

  const readStamp = (kind: Kind, held: Held, stamp: string) => kind === "kept" && held.value === null ? "" : stamp;

  function laid(held: Held, pieces: readonly Piece[] = []): Held {
    if (!pieces.length) return held;
    const from = pieces.findLastIndex(([, more]) => !more), parts = pieces.slice(Math.max(0, from)).map(([value]) => value);
    if (parts.length === 1 && from >= 0) return { value: parts[0] };
    return { value: Buffer.concat([...from < 0 && held.value ? [held.value as Buffer] : [], ...parts.filter(part => part !== null)]) };
  }

  function kept(value: unknown, reading: boolean): unknown {
    if (!value || typeof value !== "object" || date(value)) return value;
    if (ArrayBuffer.isView(value)) return reading ? value : storedView(value);
    const visit = (item: unknown) => kept(item, reading);
    if (Array.isArray(value)) return (reading && restoredView(value)) || value.map(visit);
    if (isCollection(value)) return collection(value, visit);
    return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, visit(item)]));
  }

  function lent({ kind, whole }: Pick<Source, "kind" | "whole">, value: unknown): unknown {
    if (kind === "kept") return value && still(kept(deserialize(value as Uint8Array), true));
    if (Array.isArray(value) && kind === "news") return whole ? Buffer.concat(value) : Object.freeze(value.map(part => typeof part === "string" ? part : Buffer.from(part)));
    return value instanceof Uint8Array ? Buffer.from(value) : value;
  }

  function packed(value: unknown) {
    if (value === null) return null;
    try {
      return Buffer.from(serialize(kept(value, false)) as unknown as Uint8Array);
    } catch {
      return fail("keep", "only plain data can be kept");
    }
  }

  function labelled(name: unknown) {
    if (typeof name !== "string" || !name) fail("keep", "expected a name");
    return keptAt(name);
  }

  function origin(address: unknown) {
    const url = typeof address === "string" ? URL.parse(address) : null;
    if (!url || !/^https?:$/.test(url.protocol)) return fail("download", "expected an address that begins with https://");
    return locationOf(address as string, url);
  }

  const answerTo = (address: string) => keptAt(JSON.stringify([resolve("."), address]));

  function observed(draft: Draft, source: Source, key: string, stamp: string) {
    const effects = draft.effects ??= {};
    (effects.files ??= new Map()).set(key, stamp);
    if (source.kind === "file") (effects.paths ??= new Set()).add(source.name);
    if (source.page?.kind === "folder") (effects.paths ??= new Set()).add(source.page.name);
  }

  return { picker, entered, printed, parse, speaker, observed, cast, still, shaped, refused, readStamp, laid, lent, packed, labelled, origin, answerTo, keyOf, weigh, line, local, sight };
};
