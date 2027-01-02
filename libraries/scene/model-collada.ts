import { DOMParser, XMLSerializer, type Element } from "@xmldom/xmldom";

const numbers = (node: Element) => (node.textContent ?? "").trim().split(/\s+/).map(Number);
const damaged = "This Collada polygon is damaged";

export async function collada(bytes: Uint8Array) {
  const text = new TextDecoder().decode(bytes);
  if (/<!ENTITY|<!DOCTYPE[^>]*\[/i.test(text)) throw "XML declarations with entities are not supported";
  if (!/<ph[\s>]/.test(text)) return bytes;
  const module = "three", { ShapeUtils, Vector2 } = await import(module);
  const doc = new DOMParser().parseFromString(text, "application/xml");
  const source = (node: Element) => doc.getElementById(node.getAttribute("source")!.slice(1))!;
  for (const group of Array.from(doc.getElementsByTagName("polygons"))) {
    const holes = Array.from(group.getElementsByTagName("ph"));
    if (!holes.length) continue;
    const inputs = Array.from(group.getElementsByTagName("input"));
    const vertex = inputs.find(input => input.getAttribute("semantic") === "VERTEX")!;
    const offset = Number(vertex.getAttribute("offset")), width = 1 + Math.max(...inputs.map(input => Number(input.getAttribute("offset"))));
    const positions = source(Array.from(source(vertex).getElementsByTagName("input")).find(input => input.getAttribute("semantic") === "POSITION")!);
    const values = numbers(positions.getElementsByTagName("float_array")[0]);
    const accessor = positions.getElementsByTagName("accessor")[0], stride = Number(accessor?.getAttribute("stride") ?? 3), start = Number(accessor?.getAttribute("offset"));
    if (!Number.isSafeInteger(width) || width <= 0 || offset < 0) throw damaged;
    for (const polygon of holes) {
      const rings = [polygon.getElementsByTagName("p")[0], ...Array.from(polygon.getElementsByTagName("h"))].map(node => {
        const indices = numbers(node);
        if (indices.length % width || indices.length / width < 3) throw damaged;
        const ring = Array.from({ length: indices.length / width }, (_, i) => indices.slice(i * width, (i + 1) * width));
        if (ring[0][offset] === ring.at(-1)![offset]) ring.pop();
        return ring;
      });
      const point = (corner: number[], axis: number) => values[start + corner[offset] * stride + axis];
      const outer = rings[0];
      const area = [0, 1, 2].map(x => {
        const y = (x + 1) % 3;
        return outer.reduce((sum, a, i) => {
          const b = outer[(i + 1) % outer.length];
          return sum + point(a, x) * point(b, y) - point(b, x) * point(a, y);
        }, 0);
      });
      const axis = area.map(Math.abs).indexOf(Math.max(...area.map(Math.abs)));
      if (!area[axis]) throw damaged;
      const projected = rings.map(ring => ring.map(c => new Vector2(point(c, axis), point(c, (axis + 1) % 3))));
      const triangles: number[][] = ShapeUtils.triangulateShape(projected[0], projected.slice(1)), corners = rings.flat();
      if (!triangles.length) throw damaged;
      for (const triangle of triangles) {
        if (area[axis] < 0) triangle.reverse();
        const face = doc.createElement("p");
        face.textContent = triangle.flatMap(i => corners[i]).join(" ");
        group.insertBefore(face, polygon);
      }
      group.removeChild(polygon);
    }
    group.setAttribute("count", String(group.getElementsByTagName("p").length));
  }
  return Buffer.from(new XMLSerializer().serializeToString(doc));
}
