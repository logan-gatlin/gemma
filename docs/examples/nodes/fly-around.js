import { input, number, output, ui } from "@gemma/core";
import { cameraShape, createCamera } from "@gemma/scene";

export default {
  name: "Fly Around",
  description: "A camera that goes around the middle",
  accent: "#8cc8ff",
  inputs: { angle: input(number(), 30, "Where on the circle the camera is, in degrees.") },
  outputs: { camera: output(cameraShape, "The camera, for Render.") },
  execute({ inputs: { angle } }) {
    if (angle === null) return null;
    const turn = (angle * Math.PI) / 180;
    const position = [600 * Math.sin(turn), 300, 600 * Math.cos(turn)];
    return {
      camera: createCamera({
        position, target: [0, 80, 0], up: [0, 1, 0],
        lens: "Perspective", angle: 40, height: 600, frame: [1280, 720], clip: [10, 10000],
      }),
    };
  },
  display: () => [
    ui.ports(ui.number("angle", { unit: "°", step: 1 }), { input: "angle", output: "camera" }),
  ],
};
