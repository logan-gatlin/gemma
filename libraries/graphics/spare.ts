import type { Table } from "@gemma/core";

type Pointer = import("bun:ffi").Pointer;

const BUDGET = 1000237000, MEMORY = 1000059006, API = 1 << 22 | 1 << 12, DISCRETE = 2, NEAR = 1, HEAPS = 35;
const libraries: Table<string> = { linux: "libvulkan.so.1", win32: "vulkan-1.dll" };
const plain = (name: string) => name.toLowerCase().replace(/[^a-z0-9]+/g, "-");

export function spare(card: string) {
  try {
    const { dlopen, ptr, CFunction } = process.getBuiltinModule("bun:ffi") as typeof import("bun:ffi");
    const { symbols } = dlopen(libraries[process.platform], { vkGetInstanceProcAddr: { args: ["ptr", "ptr"], returns: "ptr" } });
    const call = (instance: Pointer | null, name: string, count: number) =>
      CFunction({ ptr: symbols.vkGetInstanceProcAddr(instance, Buffer.from(name + "\0")) ?? 0n, args: Array(count).fill("ptr"), returns: "i32" });
    const order = new BigUint64Array(14), words = new Uint32Array(order.buffer), made = new BigUint64Array(1);
    [words[0], order[3], words[27]] = [1, BigInt(ptr(order) + 64), API];
    if (call(null, "vkCreateInstance", 3)(order, null, made)) return null;
    const instance = Number(made[0]) as Pointer, count = new Uint32Array(1), list = call(instance, "vkEnumeratePhysicalDevices", 3);
    list(instance, count, null);
    const found = new BigUint64Array(count[0]), describe = call(instance, "vkGetPhysicalDeviceProperties", 2);
    list(instance, count, found);
    const cards = [...found].map(Number).map(device => {
      const about = Buffer.alloc(1024);
      describe(device, about);
      return { device, discrete: about.readUInt32LE(16) === DISCRETE, name: about.toString("utf8", 20, about.indexOf(0, 20)) };
    });
    const own = cards.find(({ name }) => plain(name) === plain(card)) ?? cards.find(({ discrete }) => discrete) ?? cards[0];
    const answer = new BigUint64Array(114), numbers = new Uint32Array(answer.buffer), ask = call(instance, "vkGetPhysicalDeviceMemoryProperties2", 2);
    [numbers[0], answer[1], numbers[160]] = [MEMORY, BigInt(ptr(answer) + 640), BUDGET];
    const look = () => {
      ask(own.device, answer);
      const heaps = Array.from({ length: numbers[HEAPS * 2 - 1] }, (_, i) => ({
        total: Number(answer[HEAPS + 2 * i]), near: numbers[2 * (HEAPS + 2 * i) + 2] & NEAR, free: Number(answer[82 + i]) - Number(answer[98 + i]),
      }));
      return heaps.filter(({ near }) => near).reduce((most, heap) => heap.total > most.total ? heap : most);
    };
    look();
    return answer[82] ? look : null;
  } catch {
    return null;
  }
}
