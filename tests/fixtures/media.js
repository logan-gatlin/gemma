export default class {
  static meta = { name: "Media sample" };
  static test = 'out image:texture depth:texture points:mesh(position:vector3,weight:number)';
  execute() { return [{
    image: { width: 2, height: 1, data: new Uint8Array([255, 0, 0, 255, 0, 255, 0, 255]) },
    depth: { width: 2, height: 2, data: new Float32Array([0, 0.25, 0.5, -1]) },
    points: { position: [0, 0, 0, 1, 0, 0, 0, 1, 0], weight: [0.3, 0.7, 1] },
  }]; }
}
