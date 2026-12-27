const table = Uint32Array.from({ length: 256 }, (_, n) => {
  for (let i = 0; i < 8; i++) n = n & 1 ? 0xedb88320 ^ (n >>> 1) : n >>> 1;
  return n >>> 0;
});
const crc = (bytes: Uint8Array) => ~bytes.reduce((sum, byte) => table[(sum ^ byte) & 255] ^ (sum >>> 8), -1) >>> 0;

export function zip(files: Record<string, string>) {
  const encoder = new TextEncoder(), parts = [], index = [];
  let at = 0;
  for (const [name, body] of Object.entries(files)) {
    const title = encoder.encode(name), bytes = encoder.encode(body), head = new DataView(new ArrayBuffer(30)), entry = new DataView(new ArrayBuffer(46));
    const shared = [20, 0x800, 0, 0, 0x5a21], sum = crc(bytes);
    head.setUint32(0, 0x04034b50, true);
    shared.forEach((n, i) => head.setUint16(4 + 2 * i, n, true));
    entry.setUint32(0, 0x02014b50, true);
    entry.setUint16(4, 20, true);
    shared.forEach((n, i) => entry.setUint16(6 + 2 * i, n, true));
    for (const [view, from] of [[head, 14], [entry, 16]] as const) {
      [sum, bytes.length, bytes.length].forEach((n, i) => view.setUint32(from + 4 * i, n, true));
      view.setUint16(from + 12, title.length, true);
    }
    entry.setUint32(42, at, true);
    parts.push(head, title, bytes);
    index.push(entry, title);
    at += 30 + title.length + bytes.length;
  }
  const size = index.reduce((sum, part) => sum + part.byteLength, 0), end = new DataView(new ArrayBuffer(22)), count = index.length / 2;
  end.setUint32(0, 0x06054b50, true);
  end.setUint16(8, count, true);
  end.setUint16(10, count, true);
  end.setUint32(12, size, true);
  end.setUint32(16, at, true);
  return new Blob([...parts, ...index, end], { type: "application/zip" });
}
