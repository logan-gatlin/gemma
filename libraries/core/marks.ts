declare const details: unique symbol;
type Mark<T> = { readonly [details]?: T };

export type Range<Min extends number, Max extends number | undefined = undefined> = number & Mark<{ min: Min; max: Max }>;
export type Unit<Name extends string> = number & Mark<{ unit: Name }>;
export type Step<Size extends number> = number & Mark<{ step: Size }>;
export type Span<From extends number, To extends number> = number & Mark<{ span: [From, To] }>;
export type Address<Prefix extends string, For extends "save" | undefined = undefined> = string & Mark<{ address: Prefix; save: For }>;
export type Text<Language extends "wgsl" | "javascript" | "json"> = string & Mark<{ language: Language }>;
export type Names<Parts extends readonly string[]> = Mark<{ names: Parts }>;
export type Several<T, Min extends number = 0> = readonly T[] & Mark<{ several: Min }>;

type Measure<Name extends string, Min extends number | undefined, Max extends number | undefined> =
  Unit<Name> & (Min extends number ? Range<Min, Max> : unknown);

export type Percent<Min extends number | undefined = undefined, Max extends number | undefined = undefined> =
  Min extends number ? Measure<"%", Min, Max> : Measure<"%", 0, 1>;
export type Seconds<Min extends number | undefined = undefined, Max extends number | undefined = undefined> = Measure<"s", Min, Max>;
export type Degrees<Min extends number | undefined = undefined, Max extends number | undefined = undefined> = Measure<"°", Min, Max>;
export type Pixels<Min extends number | undefined = undefined, Max extends number | undefined = undefined> = Measure<"px", Min, Max>;
export type Hertz<Min extends number | undefined = undefined, Max extends number | undefined = undefined> = Measure<"Hz", Min, Max>;
export type Decibels<Min extends number | undefined = undefined, Max extends number | undefined = undefined> = Measure<"dB", Min, Max>;
