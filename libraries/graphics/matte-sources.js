import { folder } from "./onnx-files.js";
import { missing, parts } from "./onnx-runtime.js";

const hub = (repository, revision) => `https://huggingface.co/${repository}/resolve/${revision}/model.safetensors`;
export const files = {
  subject: {
    url: hub("ZhengPeng7/BiRefNet_HR-matting", "235c7cfcaf922db398d9ef61365f7709dea159f0"),
    size: 444473596, sha256: "a5a4de698739ea5e0e8bbab28e1b293dde95092b87a442d566cbc585c53cef55",
    file: folder("models", "birefnet-hr-matting-235c7cf.safetensors"),
  },
  edges: {
    url: hub("hustvl/vitmatte-base-distinctions-646", "b58373f8dbbfbeb58157456e2e4949f9f872aa18"),
    size: 386782180, sha256: "0d1e43962bfc6daecec29a76b90194b51902ad0286dfaaf91e1b8a4f17d15348",
    file: folder("models", "vitmatte-base-distinctions-646-b58373f.safetensors"),
  },
};

export const listed = names => names.map(name => files[name]);
export const models = { missing: names => missing(listed(names)), parts: () => parts(Object.values(files)), module: new URL("./matte-models.js", import.meta.url).href };
