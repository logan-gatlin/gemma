export function partsOf(host: string) {
  const [, names] = /make: \{ ([^}]*), pictures: /.exec(host) ?? [];
  if (!names) throw new Error("bun.ts doesn't name its modules in the way that page/parts.ts reads them");
  return names.split(", ");
}
