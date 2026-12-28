import type { Meshing } from "./mesh-worker.ts";
import type { Data } from "./pass.ts";

export function meshJob({ tables, parts, own, ...rest }: Meshing<Data>, idOf: (data: Data) => number) {
  const idFor = (data: Data | null | undefined) => data ? idOf(data) : null;
  const columns = [...parts.flatMap(part => [...part.columns, ...part.levels?.map(({ index }) => index) ?? [], part.spots, part.args, ...part.wires ?? []]).filter(data => !!data), ...own.flatMap(({ lists }) => lists)];
  const job: Meshing = {
    ...rest, tables: tables.map(idOf), parts: parts.map(part => ({ ...part, columns: part.columns.map(idFor), levels: part.levels?.map(({ index, count }) => ({ index: idOf(index), count })), spots: idFor(part.spots), args: idFor(part.args), wires: part.wires?.map(idFor) })),
    own: own.map(item => ({ ...item, lists: item.lists.map(idOf) })),
  };
  return { job, inputs: [...new Set([...tables, ...columns])] };
}
