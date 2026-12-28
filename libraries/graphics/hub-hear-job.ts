import { hear, type Clip } from "./hub-hear.ts";
import { attend } from "./onnx-job.ts";

attend(async (clip: Clip) => hear(clip));
