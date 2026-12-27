import pages from "../../target/website-online-pages/pages.js";

export interface Context { waitUntil(task: Promise<unknown>): void }
const BREATH = 60;
async function pour(out: WritableStream<Uint8Array>, body: ArrayBuffer, cuts: number[]) {
  const pen = out.getWriter(), ends = [...cuts, body.byteLength];
  for (const [i, end] of ends.entries()) {
    if (i) await scheduler.wait(BREATH);
    await pen.write(new Uint8Array(body, ends[i - 1] ?? 0, end - (ends[i - 1] ?? 0)));
  }
  await pen.close();
}

export function page({ headers: asked, method }: Request, path: string, later: Context) {
  const found = pages[path], whole = path.replace(/(\/index\.html)?$/, "/");
  if (!found) return pages[whole] ? new Response(null, { status: 308, headers: { Location: whole, "Cache-Control": "public, max-age=3600" } }) : null;
  const { body, cuts, headers } = found, same = asked.get("If-None-Match")?.includes(headers.ETag), options = { status: same ? 304 : 200, encodeBody: "manual", headers };
  if (same || method === "HEAD") return new Response(null, options);
  if (!cuts.length) return new Response(body, options);
  const { readable, writable } = new FixedLengthStream(body.byteLength);
  later.waitUntil(pour(writable, body, cuts).catch(() => {}));
  return new Response(readable, options);
}
