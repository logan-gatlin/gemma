import { predict } from "./hub-model.ts";
import { attend } from "./onnx-job.ts";

attend(async (order: Parameters<typeof predict>[0]) => predict(order));
