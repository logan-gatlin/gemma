export default {
  inputs: { signal: number() },
  outputs: { result: number() },
  display() {
    const face = instruments.screen(80, p => {
      p.line(8, p.input(20), p.width - 8, p.output(60), instruments.mint, 2);
    });
    return [ui.ports(face, { input: "signal", output: "result" })];
  },
};
