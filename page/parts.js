export const partsOf = host => /make: \{ ([^}]*), pictures: /.exec(host)[1].split(", ");
