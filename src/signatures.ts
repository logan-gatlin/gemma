import type { Literal, Writing } from "../libraries/core/types.ts";

type Types = Record<string, ValueType>;
export type TypeForm =
  | { type: "any" | "number" | "string" | "boolean" | "sound" | "texture" }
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
  initialized?: boolean;
  field?: string;
  several?: { min: number };
  help?: string;
  label?: string;
}
export type Declarations = Record<string, Declaration>;
export interface NodeSignature {
  args: Declarations;
  fields: Declarations;
  inputs: Declarations;
  outputs: Declarations;
  execute: "none" | "sync" | "async" | "generator";
  variables: { name: string; bound?: ValueType }[];
}
