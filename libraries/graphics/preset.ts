import { all, type Picture, type Table, type Vector2 } from "@gemma/core";
import { plugged } from "@gemma/core/internal.ts";
import { field, plate, readout, screen } from "@gemma/ui";
import { isPicture } from "./pass.ts";
import { foresee } from "./foresee.ts";
import { arrived, controls } from "./program.ts";
import { codeOf, program, shaded, type Inputs } from "./shading.ts";
import { extent, pixels } from "./size.ts";

export function preset(source: string) {
  const made = program(source), { textures, inputs, outputs } = made;
  const main = inputs[0]?.type === "texture" ? inputs[0].name : undefined;
  const first = (row: Table<unknown>) => textures.map(({ name }) => row[name]).find(isPicture);

  function run({ size, ...row }: { size: Vector2 | Picture | null; [name: string]: unknown }, resize: boolean) {
    foresee(() => [codeOf(made)]);
    for (const { name } of textures) if (!Object.hasOwn(row, name)) row[name] = undefined;
    const given = arrived(made, row);
    const own = plugged("size") || resize || !first(given);
    return shaded(source, { ...given, size: own ? pixels(size) : undefined } as Inputs);
  }

  function display(row: Table<unknown>, resize: boolean) {
    const { outputs: results, index } = all(), now = results[index] as Table<Picture | null> | undefined;
    return plate(
      screen(now?.image ?? null, { width: 266, height: 154 }).ports({ input: main, output: "image" }),
      ...controls(inputs, main),
      ...outputs.map(({ name }) => readout(extent(now?.[name]), { color: "cable" }).ports({ output: name })),
      textures.some(({ name }) => plugged(name)) && !plugged("size") && field("resize", { label: "", names: ["Image size", "Own size"] }).ports({ input: "size" }),
      (resize || !first(row) || plugged("size")) && field("size"),
    );
  }

  return { run, display };
}
