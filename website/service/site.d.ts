declare module "*.sh" {
  const text: string;
  export default text;
}
declare module "*/website-online-pages/pages.js" {
  const pages: Record<string, { body: ArrayBuffer; cuts: number[]; headers: Record<string, string> }>;
  export default pages;
}
interface Scheduler { wait(ms: number): Promise<void> }
declare class FixedLengthStream extends TransformStream<Uint8Array, Uint8Array> {
  constructor(length: number);
}
