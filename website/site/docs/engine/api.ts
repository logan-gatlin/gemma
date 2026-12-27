import type { Shape } from "../../../../libraries/core/index.ts";
import type { Cards, Config, Order, Refusal, Results } from "../../../../src/types.ts";
import type { Progress } from "../../../../src/simulation.ts";
import type { Picture, Size } from "../monitor.js";
import type { Canvas, CardInfo, Display, Group, Layout, Lead, PanelView, Places, Route, Sign, Wire } from "./view.js";
import type { Trace } from "./trace.js";

export type Gesture = Parameters<Cards["uiAction"]>[2];
export type Windows = NonNullable<NonNullable<Parameters<Cards["uiAction"]>[3]>["windows"]>;
export type Went = Pick<Progress, "time" | "steps" | "tick" | "next" | "reached" | "running"> & { pending: boolean };
export type Files = Record<string, string>;
export interface Node {
  id: string; kind: string; title?: string; config: Record<string, unknown>; given: Record<string, unknown>; path?: string[];
}
export interface Graph { source?: string; nodes: Omit<Node, "given">[]; cables: Wire[] }
export interface Project extends Graph { positions: Places; groups: Group[] }
export interface Example {
  source?: string; nodes: (Pick<Node, "id" | "kind"> & Partial<Node>)[]; cables?: Wire[]; files?: Files; groups?: Group[]; panel?: unknown; across?: number;
}
export type Socket = Shape | { type: "one" };
export interface Spec {
  config: Config; inputs: Record<string, Socket>; outputs: Record<string, Socket>;
  groups?: Record<string, { members: string[] }>;
}
export interface Ports { interfaces: Record<string, Spec>; wrong: Record<string, Files>; signs: Record<string, Sign> }
export type Mode = "live" | "advance" | "step";
export type Note = Pick<Trace, "reads" | "parts" | "fell"> & { got: Files; gave: Files | null };
export interface Outside { pages: string[]; controls: string[]; driven: [string, string][]; files: [string, string][] }
export interface Frame {
  displays: Record<string, Display>; parts: Record<string, unknown>; prints: Record<string, Uint8Array>;
  errors: Files; flowing: [string, string][]; animate: boolean; transitioning: boolean; late: boolean;
}
interface Played extends Frame {
  went: Went; notes: Record<string, Note>; layouts: Record<string, Layout>; panelView?: PanelView;
  windows: Record<string, Picture | null>; outside: Outside;
}
interface Move { event?: Gesture; anew?: boolean; clicks?: boolean }
interface Drawing {
  sheet(source: string): Project;
  write(graph: Graph & { positions?: Places; panel?: unknown }): string;
  hold(id: number, data: { how: string; scale: number; at: number[]; part: number[]; frame?: number[] | null }): null;
  pull(id: number, at: number[], shift: boolean): Move | null;
  drop(id: number, at: number[], shift: boolean): Move | null;
}
type Fitting = { disk: number; ramp: string[] } | { sleeve: number[][]; ramp: string[] } | { lines: number[][][]; color: string; width: number } | { shadow: number[]; color: string };
interface Shared {
  graph(stage: number, graph: Graph): Ports;
  advance(stage: number, time: number, limit: number): Went;
  act(stage: number, id: string, name: string, event: Gesture): Results;
  values(stage: number, ids: string[]): { values: Results; errors: Files };
  reset(stage: number): null;
  fit(pair: { wanted: Socket; given: Socket; taker: string; port: string }): { fits: boolean; how: string; sure: boolean; why?: string };
  word(shape: Socket): string;
  card(stage: number, id: string, title: string): Layout;
  lead(given: Lead): Route;
  panel(stage: number, panel: unknown, across: number | null): null;
  fittings(): { socket: Fitting[]; cap: Fitting[]; boots: Record<string, Fitting[]>; rings: Record<string, Fitting[]> };
  terminals(spec: Spec, name: string, window: number[]): Layout;
}
export interface Commands extends Shared, Drawing {
  open(prelude: string, kinds: [string, string][]): { stage: number; wrong: Files };
  live: Shared["advance"]; step: Shared["advance"];
  settle(stage: number): boolean;
  close(stage: number): null;
  windows(stage: number, given: Windows): null;
  frame(stage: number, ids: string[], whole: boolean): Omit<Frame, "prints"> & { prints: number[] };
  pieces(stage: number, titles: Files): PanelView | null;
}
export interface Calls extends Shared {
  open(kinds: string[], files: Files, graph: Graph): { stage: number; faults: Files; facts?: Record<string, CardInfo> } & Partial<Ports>;
  play(stage: number, time: number, ids: string[], titles: Files, options?: { limit?: number; mode?: Mode; whole?: boolean; patience?: number }): Promise<Played>;
  turn(stage: number, control: string, value: unknown): void;
  check(stage: number, id: string, key: string, text: string): Promise<true | Refusal>;
  knock(stage: number, page: string): Promise<string | undefined>;
  windows(stage: number, told: Windows, sizes: Record<string, Size>): void;
  close(stage: number): null;
  source(kind: string): string | undefined;
  cap(): Canvas;
}
export type Call = <K extends keyof Calls>(name: K, ...given: Parameters<Calls[K]>) => Promise<Awaited<ReturnType<Calls[K]>>>;
export type Request = Order | readonly ["init", { prelude: string; defaultHz: number }];

export type Message = { [K in keyof Calls]: [id: number, name: K, ...args: Parameters<Calls[K]>] }[keyof Calls];
export type Answer = Awaited<ReturnType<Calls[keyof Calls]>> | { endless: string };
export type Reply = boolean | [number, true, Answer] | [number, false, string];
