import type { Meshing, Own } from "./mesh-worker.ts";
import type { Stored } from "./pass-worker.ts";

export interface Plan extends Partial<Pick<Meshing<unknown>, "codes" | "parts" | "own" | "samples" | "gather" | "layers">> {
  readonly code?: string; readonly entry?: string; readonly buffers?: readonly unknown[]; readonly groups?: number; readonly tables?: readonly unknown[];
  readonly mipmaps?: boolean; readonly smooth?: boolean | "across"; readonly corners?: string | number | null; readonly targets: readonly { readonly id: number; readonly format?: Stored }[];
}

export const sizesOf = ({ images, lists }: Own<unknown>) => images.length + "," + lists.length;

export function planOf({ code, codes = [], entry, buffers, groups, tables, mipmaps, smooth, targets, samples, gather, corners, layers, own = [], parts }: Plan, images: number) {
  const kinds = new Set<string>();
  for (const { code, vertex, ahead, solid, over, lay, peel, blend, thin, constants, own: mine, columns, wide, each, copied } of parts ?? []) {
    let bits = (wide ? 1 : 0) + (each ? 2 : 0) + (copied ? 4 : 0);
    for (const column of columns) bits = 2 * bits + (column ? 1 : 0);
    kinds.add(`${code} ${vertex} ${ahead} ${solid} ${over} ${lay} ${peel} ${blend} ${thin} ${columns.length} ${bits} ${mine === undefined ? "" : sizesOf(own[mine])} ${constants ? JSON.stringify(constants) : ""}`);
  }
  return [
    entry, buffers?.length, groups && tables?.length, mipmaps, smooth, parts ? "" : images, targets.map(({ format }) => format ?? "column"), samples, !!layers,
    ...[...kinds].sort(), code, ...codes, gather, typeof corners === "string" ? corners : "",
  ].join("\n");
}
