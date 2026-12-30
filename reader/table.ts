import type { NodeSignature, ValueType } from "../src/signatures.ts";

export interface Entry {
  kind: string;
  digest: string;
  signature: NodeSignature;
  source?: string;
  preset?: string;
}
export interface Listing { digest: string; dependencies: string[]; entries: Record<string, Entry> }

export function pack({ entries, ...rest }: Listing) {
  const shared: Record<string, ValueType>[] = [], ids = new Map<string, number>();
  const data = JSON.stringify(entries, (_, value) => {
    if (value?.type !== "drawing" && value?.type !== "path") return value;
    const key = JSON.stringify(value.fields);
    let fields = ids.get(key);
    if (fields === undefined) {
      fields = shared.push(value.fields) - 1;
      ids.set(key, fields);
    }
    return { ...value, fields };
  });
  return { ...rest, entries: JSON.parse(data), shared };
}

export function unpack({ shared, entries, ...rest }: ReturnType<typeof pack>): Listing {
  const data = JSON.parse(JSON.stringify(entries), (_, value) => {
    if ((value?.type === "drawing" || value?.type === "path") && typeof value.fields === "number") {
      const fields = shared[value.fields];
      if (!fields) throw new Error("Missing shared fields for " + value.type + ".");
      return { ...value, fields };
    }
    return value;
  });
  return { ...rest, entries: data };
}
