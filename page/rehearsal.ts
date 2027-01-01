import { batch } from "./cable.ts";
import type { Gift } from "../src/ferry.ts";
import type { Kind, Table } from "../libraries/core/index.ts";
import { kindsOf } from "../libraries/core/internal.ts";
import type { Canvas, Given } from "../src/types.ts";
import { served } from "../src/reach.ts";
import { feigned } from "./feigned.ts";
import { bare, type Told } from "./gpu.ts";
import type sound from "../src/sound.ts";
import type { Asset } from "./shims.ts";
import { worlds, type Decode, type Kit, type Scene, type World } from "./world.ts";

type Port = readonly [node: string, port: string];
interface Shown { readonly release?: Uint8Array; readonly devices: ReadonlyMap<string, ReadonlySet<string>>; readonly draws: boolean | null; readonly audible: boolean; readonly reads: ReadonlyMap<string, ReadonlySet<string>>; readonly codes: ReadonlySet<string>; readonly faults: Table<string>; readonly shaders: Told; readonly plain: Told; readonly broke?: string; readonly lacks: Table<string> }

const areas = [[390, 844], [844, 390], [768, 1024], [1920, 1080], [3840, 2160], [1440, 900]].map(([width, height]) => [width, height, 0, 0, width, height, 1]);
const keys = ["Space", "Enter", ...["Up", "Down", "Left", "Right"].map(way => `Arrow${way}`), ...[..."ABCDEFGHIJKLMNOPQRSTUVWXYZ"].map(letter => `Key${letter}`), ...Array.from({ length: 10 }, (_, i) => `Digit${i}`)];
function isPicture(type: Kind) {
  const kinds = kindsOf(type.type === "array" ? type.items! : type);
  return kinds.length > 0 && kinds.every(({ type }) => type === "texture");
}

export const rehearsal = ({ nodes, helpers }: Omit<Kit, "weave">) => async (asset: Asset, weave: Kit["weave"], decode: Decode, scene: Scene, recorded: Table<Uint8Array>, files: typeof sound, using?: Given["using"]): Promise<Shown> => {
  const reads = new Map<string, Set<string>>(), devices = new Map<string, Set<string>>(), sounds = new Map<string, string>();
  const controls = new Set<string>(), released = new Map<string, readonly [Gift, Uint8Array]>();
  let plays = false;
  function give(gifts: readonly Gift[], blocks: readonly Uint8Array[]) {
    gifts.forEach((gift, i) => {
      if (gift[2] || gift[5]) return;
      const [id, port] = JSON.parse(gift[0]);
      if (controls.has(id) && (port === "pressed" || port === "value")) released.set(gift[0], [gift, blocks[i]]);
    });
  }
  const audible = (id: string, address: string) => {
    if (!address) return;
    using?.(id);
    plays = true;
    if (address.trim().split("?")[0].toLowerCase() !== "sound:") sounds.set(id, "The page plays sound on the browser’s usual output.");
  };
  for (const { id, interface: { speakers } } of scene.live[1]) for (const address of speakers ?? []) audible(id, address);
  function addressed(id: string, prefix: string, written?: string) {
    if (prefix === "mouse:" || prefix === "key:") controls.add(id);
    if (written !== undefined) {
      if (prefix === "page:") using?.(id);
      if (prefix === "sound:") audible(id, written);
    }
    if (using && !served(prefix) && (written === undefined || prefix === "server:")) {
      if (!devices.has(id)) devices.set(id, new Set());
      devices.get(id)!.add(prefix);
    }
  }
  function opened(id: string, paths: Iterable<string>) {
    let seen = reads.get(id);
    if (!seen) reads.set(id, seen = new Set());
    for (const path of paths) seen.add(path);
  }
  const [node, port] = scene.shown;
  const pictures = scene.live[1].flatMap(({ id, interface: { outputs } }) => Object.keys(outputs).filter(name => isPicture(outputs[name]) || id === node && name === port).map((name): Port => [id, name]));
  let draws: boolean | null = null;
  async function play(world: World, onto: Canvas, whole: boolean) {
    await world.awake();
    if (scene.away && !whole) {
      world.touch("mouse:", [0, 0, 0, 1000, 1000, 0]);
      world.touch("key:", []);
    }
    for (let tick = 0; tick < (whole ? 600 : 12); tick++) {
      if (whole && tick % 12 === 0) {
        if (tick >= 120 && tick <= 360) world.touch("page:Scroll", [(tick - 120) / 240 * 4000, 4000, 1000, 1000, 3000, 1000, 1000, 0, 1000]);
        if (tick >= 24 && areas[tick / 12 - 2]) world.touch("page:Area", areas[tick / 12 - 2]);
        if (tick >= 432 && tick < 480) world.touch("page:Preferences", [tick % 24 === 0, tick < 456]);
        if (tick === 420) world.touch("mouse:", [0, 0, 1, 1000, 1000, 0]);
        if (tick === 420 || tick === 432) world.touch("key:", tick === 420 ? keys : []);
      }
      await world.advance((tick + 0.5) / world.hz, true);
      if (!draws) draws = world.draws ?? draws;
      if (!whole) await world.rehearse(onto);
      else {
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
    const foresee = Object.assign((more: readonly string[]) => { for (const code of more) codes.add(code); }, { live: !!scene.away });
    const world = worlds(path => path.startsWith("/made/") ? asset(path) : null, decode, card, "rehearsal")(structuredClone(scene), { asset, sound: files, recorded, foresee, using, addressed, opened, give: scene.away && !whole ? give : undefined, parts: { nodes, helpers, weave } });
    let broke: string | undefined, lacks: Table<string> = {};
    try {
      lacks = await play(world, onto, whole);
    } catch (error) {
      if (!whole) throw error;
      broke = String(error);
    } finally {
      await world.close();
    }
    return { broke, told: whole ? { ...told, codes: [...new Set([...told.codes, ...[...codes].map(bare)])] } : told, codes, lacks };
  }
  const { told: shaders, lacks: faults } = await noted("bgra8unorm"), { told: plain, broke, lacks, codes } = await noted("rgba8unorm", { maxStorageBuffersInFragmentStage: 0 });
  const up = [...released.values()];
  const release = up.length ? new Uint8Array(batch(up.map(([gift, bytes]) => [gift, bytes.length]), up.map(([, bytes]) => bytes))) : undefined;
  return { release, devices, draws, audible: plays, faults: { ...Object.fromEntries(sounds), ...faults }, shaders, plain, broke, lacks, codes, reads };
};
