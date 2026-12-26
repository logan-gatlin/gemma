export const partsOf = (host: string) => /make: \{ ([^}]*), pictures: /.exec(host)?.[1].split(", ") ?? [];
