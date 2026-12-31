import type { Literal, Writing } from "../libraries/core/types.ts";

type Types = Record<string, ValueType>;
export type TypeForm =
  | { type: "any" | "undefined" | "number" | "string" | "boolean" | "sound" | "texture" }
  | { type: "date" | "bigint" }
  | { type: "buffer"; shared: boolean }
  | { type: "typed"; array: string; parts: ValueType[] }
  | { type: "map" | "set"; parts: ValueType[]; readonly?: boolean }
  | { type: "tuple"; parts: ValueType[]; rest?: number; variadic?: boolean; readonly?: boolean }
  | { type: "template"; texts: readonly string[]; parts: ValueType[] }
  | { type: "recursive"; id: number; body: ValueType }
  | { type: "reference"; id: number }
  | { type: "address"; address: string; save?: boolean }
  | { type: "literal"; literal: Literal }
  | { type: "variable"; id: number }
  | { type: "conditional"; id: number; extends: ValueType; yes: ValueType; no: ValueType }
  | { type: "array" | "vector" | "color" | "points"; items: ValueType; length?: number }
  | { type: "mesh"; mesh: Types }
  | { type: "struct" | "transform" | "drawing" | "path"; fields: Types; index?: ValueType }
  | { type: "choice" | "union"; union: ValueType[] }
  | { type: "optional"; optional: ValueType };

export type ValueType = TypeForm & Writing & {
  nullable?: boolean;
  name?: string;
  min?: number;
  max?: number;
  step?: number;
  unit?: string;
  span?: readonly [number, number];
  names?: readonly string[];
};

export interface Declaration {
  kind: ValueType;
  optional?: boolean;
  absent?: boolean;
  initialized?: boolean;
  field?: string;
  several?: { min: number; id?: number };
  help?: string;
  label?: string;
}
export type Declarations = Record<string, Declaration>;
export type Side = { ports: Declarations } | { row: number };
export interface SlotDecl { rack: boolean; inputs: Side; outputs: Side }
export interface NodeSignature {
  slots: Record<string, SlotDecl>;
  inputRow?: number;
  outputRow?: number;
  args: Declarations;
  fields: Declarations;
  inputs: Declarations;
  outputs: Declarations;
  execute: "none" | "sync" | "async" | "generator";
  variables: { name: string; bound?: ValueType; fallback?: ValueType }[];
}
