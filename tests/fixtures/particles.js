export default class {
  static meta = { name: "Particles" };
  static test = 'out particles:{"type":"array","items":{"type":"struct","fields":{"position":{"type":"vector","items":{"type":"number"},"length":3},"velocity":{"type":"vector","items":{"type":"number"},"length":3},"mass":{"type":"number"},"active":{"type":"boolean"},"tag":{"type":"optional","optional":{"type":"array","items":{"type":"union","union":[{"type":"literal","literal":"A"},{"type":"literal","literal":"hot"},{"type":"literal","literal":"cold"}]},"length":2}}}},"length":2}';
  execute() { return [{
    particles: [
      { position: [0, 1, 0], velocity: [1, 0, 0], mass: 2, active: true, tag: ["A", "hot"] },
      { position: [1, 2, 3], velocity: [0, 1, 0], mass: 5, active: false },
    ],
  }]; }
}
