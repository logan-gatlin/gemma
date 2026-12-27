import { stat } from "node:fs/promises";

export const stampOf = (file: string) => stat(file).then(({ mtimeMs, size }) => mtimeMs + " " + size, () => "");
