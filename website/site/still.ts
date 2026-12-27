declare global { interface Navigator { connection?: { saveData?: boolean } } }
export const still = typeof globalThis.matchMedia === "function" ? matchMedia("(prefers-reduced-motion: reduce)").matches || navigator.connection?.saveData === true : typeof self !== "undefined" && self.name === "still";
