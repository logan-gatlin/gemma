import RemoveBackground from "../../libraries/graphics/remove-background.ts";
import { models } from "../../tests/fixtures/matte-standin.ts";

export default class extends RemoveBackground {
  get models() { return models; }
}
