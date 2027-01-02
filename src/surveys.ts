import type { Lists, Media, Results, Shared, Values } from "./types.ts";

export function surveys() {
  let active = false;
  const mixed = Object.freeze({ mixed: true, scale: 1, center: Object.freeze([0, 0, 0]) });
  const pointOrigins = new WeakMap<object, object>();
  function hasPositions(lists: Lists, value: object) {
    if (lists.isTable(value)) return value.length && lists.short(value).points.position;
    if (lists.isPacked(value) && !value.layout.rows) return value.length && value.layout.fields.some(([name]) => name === "position");
    const rows = lists.isPacked(value) ? value.rows : Array.isArray(value) ? value : null;
    const first = rows ? rows.find(item => item != null) : value;
    return first && typeof first === "object" && Object.hasOwn(first, "position");
  }

  function carrySurvey(api: Shared & Values & Media, inputs: Results | undefined, outputs: Record<string, unknown>): void {
    if (!active || !inputs) return;
    const { lists, sameValue } = api;
    let origin: object | undefined;
    for (const key in inputs) {
      const item = inputs[key];
      if (!item || typeof item !== "object") continue;
      const survey = lists.extraOf(item)?.survey ?? pointOrigins.get(item);
      if (!survey || typeof survey !== "object" || !hasPositions(lists, item)) continue;
      if (origin && !sameValue(origin, survey)) origin = mixed;
      else origin = survey;
    }
    if (!origin) return;
    for (const key in inputs) {
      const item = inputs[key];
      if (item && typeof item === "object" && !lists.extraOf(item)?.survey && !pointOrigins.has(item) && hasPositions(lists, item)) origin = mixed;
    }
    for (const key in outputs) {
      const item = outputs[key];
      if (!item || typeof item !== "object" || lists.extraOf(item)?.survey || !hasPositions(lists, item)) continue;
      if (Array.isArray(item) || lists.isPacked(item) || lists.isTable(item))
        outputs[key] = api.withFields(item, Object.freeze({ ...lists.extraOf(item), survey: origin }));
      else pointOrigins.set(item, origin);
    }
  }

  return { carrySurvey, notice(fields: Results) { active ||= !!fields.survey; } };
}
