import type { Kind, Table } from "../libraries/core/index.ts";
import { kindsOf } from "../libraries/core/internal.ts";
import type { Canvas } from "../src/types.ts";
import { feigned } from "./feigned.ts";
import { bare, type Told } from "./gpu.ts";
import type { Asset } from "./shims.ts";
import { worlds, type Decode, type Kit, type Scene, type World } from "./world.ts";

export type Port = readonly [node: string, port: string];
interface Heard { readonly said: readonly ReadonlySet<string>[]; readonly codes: ReadonlySet<string> }
interface Shown { readonly faults: Table<string>; readonly shaders: Told; readonly plain: Told; readonly broke?: string; readonly lacks: Table<string> }

const areas = [[390, 844], [844, 390], [768, 1024], [1920, 1080], [3840, 2160], [1440, 900]].map(([width, height]) => [width, height, 0, 0, width, height, 1]);
function isPicture(type: Kind) {
  const kinds = kindsOf(type);
  return kinds.length > 0 && kinds.every(({ type }) => type === "texture");
}
function listen(value: unknown, into: Set<string>) {
  const all = new Set([value]);
  for (const one of all) {
    if (typeof one === "string") into.add(one);
    else if (one && typeof one === "object" && !ArrayBuffer.isView(one)) for (const item of Object.values(one)) if (item && typeof item === "object" || typeof item === "string") all.add(item);
  }
}

export const rehearsal = ({ nodes, helpers }: Omit<Kit, "weave">) => async (asset: Asset, weave: Kit["weave"], decode: Decode, scene: Scene, recorded: Table<Uint8Array>, texts: readonly Port[]): Promise<Heard & Shown> => {
  const said = texts.map(() => new Set<string>()), last: unknown[] = [];
  const pictures = scene.live[1].flatMap(({ id, interface: { outputs } }) => Object.keys(outputs).filter(port => isPicture(outputs[port])).map((port): Port => [id, port]));
  async function play(world: World, onto: Canvas, whole: boolean) {
    await world.awake();
    for (let tick = 0; tick < (whole ? 600 : 12); tick++) {
      if (whole && tick % 12 === 0) {
        if (tick >= 120 && tick <= 360) world.touch("Scroll", [(tick - 120) / 240 * 4000, 4000, 1000, 1000, 3000, 1000, 1000, 0, 1000]);
        if (tick >= 24 && areas[tick / 12 - 2]) world.touch("Page area", areas[tick / 12 - 2]);
        if (tick >= 432 && tick < 480) world.touch("Preferences", [tick % 24 === 0, tick < 456]);
        if (tick === 420) world.touch("Pointer", [0, 0, true, 1000, 1000]);
      }
      await world.advance((tick + 0.5) / world.hz, true);
      if (!whole) world.hang(onto);
      else {
        texts.forEach(([id, port], i) => {
          const value = world.gave(id, port);
          if (value !== last[i]) listen(last[i] = value, said[i]);
        });
        if (tick % 12 < 2) for (const picture of pictures) {
          world.dim();
          try { world.hang(onto, picture); } catch {}
        }
      }
    }
    return world.faults;
  }
  async function noted(...given: Parameters<typeof feigned>) {
    const { webgpu: card, onto, told, codes } = feigned(...given), whole = given.length > 1;
    const foresee = (more: readonly string[]) => { for (const code of more) codes.add(code); };
    const world = worlds(path => path.startsWith("/made/") ? asset(path) : null, decode, card)(structuredClone(scene), { asset, recorded, foresee, parts: { nodes, helpers, weave } });
    let broke: string | undefined, lacks: Table<string> = {};
    try {
      lacks = await play(world, onto, whole);
    } catch (error) {
      if (!whole) throw error;
      broke = String(error);
    } finally {
      world.close();
    }
    return { broke, told: whole ? { ...told, codes: [...new Set([...told.codes, ...[...codes].map(bare)])] } : told, codes, lacks };
  }
  const { told: shaders, lacks: faults } = await noted("bgra8unorm"), { told: plain, broke, lacks, codes } = await noted("rgba8unorm", { maxStorageBuffersInFragmentStage: 0 });
  return { faults, shaders, plain, broke, lacks, codes, said };
};
