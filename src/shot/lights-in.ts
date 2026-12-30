import LightsIn from "../../libraries/devices/lights-in.ts";

export default class extends LightsIn {
  bank = 7;

  execute(given: Parameters<LightsIn["execute"]>[0]) {
    return given.map(({ universe }) => {
      const levels = universe === 7 ? Array.from({ length: 512 }, (_, i) => (i * 37 % 79) / 78) : [0, 0.4, 1, 0.7, 0.3, 0.1, 0.5, 0.8, 0.9, 0.5, 0.3, 0];
      return { live: this.protocol === "sACN", levels };
    });
  }
}
