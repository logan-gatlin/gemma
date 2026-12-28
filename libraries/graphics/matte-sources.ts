import type { Fetched } from "./model-card.ts";
import { folder, type Part } from "./onnx-files.ts";
import { fetched, parts } from "./onnx-runtime.ts";

export interface Models { needed(masked: boolean, edge: number): Fetched; parts(): readonly Part[]; readonly module: string }

const hub = (repository: string, revision: string) => `https://huggingface.co/${repository}/resolve/${revision}/model.safetensors`;
export const files = {
  subject: {
    resume: true, url: hub("ZhengPeng7/BiRefNet_HR-matting", "235c7cfcaf922db398d9ef61365f7709dea159f0"),
    size: 444473596, sha256: "a5a4de698739ea5e0e8bbab28e1b293dde95092b87a442d566cbc585c53cef55",
    file: folder("models", "birefnet-hr-matting-235c7cf.safetensors"),
  },
  edges: {
    resume: true, url: hub("hustvl/vitmatte-base-distinctions-646", "b58373f8dbbfbeb58157456e2e4949f9f872aa18"),
    size: 386782180, sha256: "0d1e43962bfc6daecec29a76b90194b51902ad0286dfaaf91e1b8a4f17d15348",
    file: folder("models", "vitmatte-base-distinctions-646-b58373f.safetensors"),
  },
};

const { subject, edges } = files, needs = [[], [edges], [subject], [subject, edges]].map(files => fetched("Remove Background", files));
export const models: Models = {
  needed: (masked, edge) => needs[2 * Number(!masked) + Number(edge > 0)], parts: () => parts(Object.values(files)), module: new URL("./matte-models.ts", import.meta.url).href,
};
