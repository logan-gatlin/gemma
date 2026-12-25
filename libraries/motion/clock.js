import { number } from "@gemma/core";
import { clockFace } from "./clock-face.js";

const seconds = () => performance.now() / 1000;

export default {
  name: "Clock",
  outputs: { elapsed: [number(), "The seconds since the project started."] },
  execute: () => ({ elapsed: seconds() }),
  display: () => [clockFace(seconds())],

  description: "Read the simulation time in seconds",
  tags: ["time", "seconds", "elapsed seconds", "timeline"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <circle cx="9" cy="9" r="7"/><path d="M9 4.8V9l3 1.8"/>
  </svg>`,
  accent: "#7bbcff",
};
