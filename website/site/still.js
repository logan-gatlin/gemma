export const still = globalThis.matchMedia ? matchMedia("(prefers-reduced-motion: reduce)").matches || navigator.connection?.saveData === true : globalThis.name === "still";
