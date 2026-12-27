import type { Project } from "./api.js";

export function opened(ask: (name: "sheet", source: string) => Project | null, source: string) {
  const project = ask("sheet", source)!;
  const homes = new Map(project.groups.flatMap(({ id, members }) => members.map(member => [member, id])));
  const path = (id: string): string[] => homes.has(id) ? [...path(homes.get(id)!), "nodes", id] : ["nodes", id];
  for (const item of [...project.nodes, ...project.groups]) item.path = path(item.id);
  return project;
}
