import type { NodeSignature } from "./signatures.ts";
import type { deserialize, serialize } from "bun:jsc";
import type { Ends, Format, Kind, Mesh, Picture, Samples as Formats, Size, Sound, Table, Toward } from "../libraries/core/index.ts";
import type { Curve, Saver } from "../libraries/core/internal.ts";
import type { Column } from "../libraries/graphics/pass.ts";
import type { Slot as Crate, Stored } from "../libraries/graphics/pass-worker.ts";
import type { Place } from "../libraries/graphics/shared.ts";
import type { Intake } from "./audio.ts";
import type addresses from "./addresses.ts";
import type background from "./background.ts";
import type cameras from "./cameras.ts";
import type cards from "./cards.ts";
import type clock from "./clock.ts";
import type doors from "./doors.ts";
import type ferry from "./ferry.ts";
import type film from "./film.ts";
import type groups from "./groups.ts";
import type helper from "./helper.ts";
import type kinds from "./kinds.ts";
import type late from "./late.ts";
import type lists from "./lists.ts";
import type live from "./live.ts";
import type media from "./media.ts";
import type nodes from "./nodes.ts";
import type pace from "./pace.ts";
import type pages from "./pages.ts";
import type pictures from "./pictures.ts";
import type radio from "./radio.ts";
import type rows from "./rows.ts";
import type saver from "./saver.ts";
import type schemes from "./schemes.ts";
import type { Held, Piece, Source as Address, Value } from "./schemes.ts";
import type simulation from "./simulation.ts";
import type { Options } from "./simulation.ts";
import type sound from "./sound.ts";
import type steps from "./steps.ts";
import type telling from "./telling.ts";
import type toolkit from "./ui.ts";
import type values from "./values.ts";

export type Core = typeof import("../libraries/core/index.ts");
export type Background = ReturnType<typeof background>;
export type Cameras = ReturnType<typeof cameras>;
export type Cards = ReturnType<typeof cards>;
export type Clocks = ReturnType<typeof clock>;
export type Doors = ReturnType<typeof doors>;
export type Films = ReturnType<typeof film>;
export type Helper = ReturnType<typeof helper>;
export type Kinds = ReturnType<typeof kinds>;
export type Lists = ReturnType<typeof lists>;
export type Media = ReturnType<typeof media>;
export type Pages = ReturnType<typeof pages>;
export type Pictures = ReturnType<ReturnType<typeof pictures>>;
export type Savers = ReturnType<typeof saver>;
export type Addresses = ReturnType<typeof addresses>;
export type Radio = ReturnType<typeof radio>;
export type Schemes = ReturnType<typeof schemes>;
export interface Leaf { readonly file: number; readonly path: string }
export interface Sharing { page(size: number): Leaf; lend(): Leaf; drop(leaf: Leaf, keep?: boolean): void; read(place: Place, shared?: boolean): Uint8Array | null; write(place: Place, data: ArrayBufferView): void }
export interface Sheet { take(size: number): Place; give(place: Place): void }
export type Simulation = InstanceType<ReturnType<typeof simulation>>;
export type Steps = ReturnType<typeof steps>;
export type Telling = ReturnType<typeof telling>;
export type Values = ReturnType<typeof values>;

export interface Files {
  readonly "develop.ts": typeof import("../libraries/graphics/develop.ts");
  readonly "drawing.ts": typeof import("../libraries/graphics/drawing.ts");
  readonly "pass.ts": typeof import("../libraries/graphics/pass.ts");
  readonly "resize.ts": typeof import("../libraries/graphics/resize.ts");
}
export type Graphics = <F extends keyof Files>(file: F) => Files[F];
export type Fail = (path: string, message: string) => never;
export type RanAt = (id: string) => number | undefined;
export type Spot = readonly [id: string, ...rest: (string | number)[]];
export type Mode = "live" | "exact" | "rehearsal";
export interface Outside extends Pick<Core, "read" | "write" | "keep" | "download"> {
  releaseChild?(id: string): void;
  speaker(device: string, block: Sound): void;
  fits(path: string, stamp: string): boolean; saw(id: string, files?: Iterable<readonly [path: string, stamp: string]>, paths?: Iterable<string>): void; lost(fault?: string): void;
}
export type Told = { readonly path: string; readonly fault?: undefined } | { readonly path?: undefined; readonly fault: string };
export type Packet = Pick<Reply, "value" | "media">;
export interface Receipt { readonly packet?: Packet; readonly key?: string; readonly value?: boolean; readonly fault?: string; readonly held?: Held; readonly stamp?: string; readonly pieces?: readonly Piece[] }
export interface Office {
  has(program: string): boolean; news<News extends readonly unknown[]>(): Iterable<News>;
  post(order: string, ...words: readonly unknown[]): void; pause(patience: number): unknown;
}
export type Programs = Readonly<Record<"live" | "film" | "save", string>> & { readonly readPicture?: typeof import("./still.ts").readPicture };
export interface Reels {
  readonly fail: Fail; readonly freezeTree: Lists["freezeTree"]; readonly graphics: Graphics; readonly makeReaders: Helper["makeReaders"];
  resolve(path: string): string; useDevice(): void; note(act: () => void): void; need(act: () => void): void; wall(): number; place(): Spot | null | undefined;
}
export type Desk = Remote["desk"];
export interface Derived { readonly desk: Desk; readonly sources: readonly Picture[]; make(): Picture }
export type Remote = ReturnType<Files["pass.ts"]["pictureOf"]>;
export type Ticket = NonNullable<ReturnType<Remote["glance"]>>;
export interface Flight { readonly image: Picture | null; readonly ticket: Ticket; done(): unknown }
export interface Door {
  readonly width: number; readonly height: number; given?: Picture | null; made: { readonly image: Picture; readonly remote: Remote } | null; flight?: Flight | null; fault?: string | null; readonly listens?: boolean;
  take(image: Picture | null): { readonly place: Place; done(): unknown; black(): unknown } | null;
}
export interface Shown { readonly image: Picture | null }
export interface Viewer { readonly name: string; readonly program: string; readonly missing: string; readonly alone: string }

export type Packed = Parameters<Lists["send"]>[0];
export type List = Parameters<Lists["tell"]>[0];
export type Columnar = ReturnType<Lists["table"]>;
export type Cells = Float64Array | unknown[];
export type Far = Column;
export type Near = Cells & { readonly byteLength?: number };
export type Strip = Near | Far;
export type Field = readonly [name: string | null, width: number];
export interface Access {
  read(c: readonly Cells[], i: number): unknown;
  write(c: readonly Cells[], i: number, x: unknown): boolean;
  open(c: readonly Cells[], length: number): unknown[];
  fill(c: readonly Cells[], list: readonly unknown[], skip: (i: number, value: unknown) => boolean): boolean;
  holds(c: readonly Cells[], list: readonly unknown[], from?: number, to?: number): boolean;
}
export interface Layout extends Access {
  readonly key: string; readonly fields: readonly Field[]; readonly cols: number; readonly loose: boolean; readonly bare: boolean; readonly widths: readonly number[];
  readonly rows?: Kind;
}
export interface Walk { list(x: unknown): x is readonly unknown[]; take(x: unknown): unknown; clone(a: unknown): unknown; same(a: unknown, b: unknown): boolean }
export type Pixels = Formats[Format];
export interface Pixel<T extends Pixels = Pixels> { new (length: number): T; new (room: ArrayBufferLike, start?: number, length?: number): T; readonly BYTES_PER_ELEMENT: number; readonly name: string }
export type Columns = Table<Float32Array | Far>;
export interface Late<T> {
  samples: T | null; readFault?: Fault; readonly remote: Remote | null; readonly size: number; readonly layered: boolean; readonly origin: unknown; readonly failed?: InstanceType<Telling["Retold"]>;
  read(): T; keep(): void; send(): Crate | undefined; turned(format: Stored): Uint8Array | Float32Array | undefined; expire(error: string): void; failure(): string | null;
  glance: Remote["glance"];
}
export interface Buffers extends WeakMap<object, Late<Pixels> | Pixels | Late<Picture> | Late<Columns> | Columns | Glimpse> {
  has(value: unknown): value is Picture | Mesh;
  get(handle: Picture): Late<Pixels> | Pixels | undefined;
  get(handle: Mesh): Late<Columns> | Columns | undefined;
  get(handle: Picture | Mesh): Late<Pixels> | Pixels | Late<Columns> | Columns | undefined;
}
export interface Drawn { readonly texture: Size & { readonly format: Format }; readonly resourceId: number }
export interface Built extends Pick<Mesh, "box" | "closed"> {
  readonly mesh: Table<Kind>; readonly vertices: number; readonly faces: NonNullable<Mesh["faces"]>; readonly resourceId: number;
}
export interface About extends WeakMap<object, Drawn | Built> {
  get(handle: Picture): Drawn;
  get(handle: Mesh): Built;
  get(handle: Picture | Mesh): Drawn | Built;
  get(handle: object): Drawn | Built | undefined;
}
export type Glimpse = InstanceType<Pictures["Seen"]>;
interface Shot { handle: Picture; room: string }
export interface Sight extends Shot { readonly width: number; readonly height: number; readonly format: Format | "bgra8"; readonly data?: Pixels | Place | null; readonly number?: number; print?: InstanceType<Values["Print"]>; readonly error?: undefined; readonly passing?: undefined; readonly by?: undefined }
export interface Flaw extends Shot { readonly error: string; readonly passing: boolean; readonly by?: string; readonly data?: undefined }
export type View = Sight | Flaw;
export interface Weaver {
  readonly all?: boolean;
  weave<F extends Function>(names: readonly string[], text: string): F | undefined;
  cells?(about: { dictionary(): Record<string, unknown>; readonly fields: readonly Field[]; readonly cols: number; readonly loose: boolean; isRecord(x: object): boolean; sizeOf(width: number): number }): Access;
  rows?(about: { dictionary(): Record<string, unknown>; readonly spec: Kind; readonly walk: Walk; isRecord(x: object): boolean; kindOf(spec: Kind): "scalar" | "record" | "list" | null; readonly SHORT: number }): Access;
}

export type Config = Table<unknown>;
export type Role = "optional" | "override";
export type Reading = InstanceType<Values["Reading"]>;
export type Way = Parameters<Lists["turn"]>[0];
export type Conversion = Way | { choose: { union: Kind[]; ways: (Conversion | null)[] } } | { each: Conversion };
export interface Source { readonly node: string; readonly port: string; readonly late?: boolean; readonly via?: readonly (readonly [owner: string, late: boolean])[] | null }
export type Wire = readonly [name: string, from: Source];
export interface Group { readonly beside?: readonly string[]; readonly shape: Kind; readonly words?: string; readonly members: readonly string[]; readonly row: number; readonly stays?: boolean; readonly min?: number; readonly role?: Role }
export interface FileSlot {
  readonly key: string; readonly at: string; readonly role: "file" | "model" | "folder" | "target"; readonly fed: boolean; readonly endings: readonly string[];
}
export interface Binding { readonly node: string; readonly inputs?: Table<string>; readonly outputs?: Table<string> }
export interface SlotView {
  readonly rack: boolean; readonly offers: Table<Kind>; readonly wants: Table<Kind>; readonly items: readonly Binding[]; readonly errors: Table<string>;
}
export interface Spec {
  readonly variables?: readonly (readonly Kind[])[];
  readonly slots?: Table<SlotView>;
  readonly outputGroups?: Table<Group>;
  readonly args?: Config;
  readonly values?: Config;
  readonly channels?: Table<boolean>;
  readonly speakers?: readonly string[];
  readonly files?: readonly FileSlot[];
  readonly wgsl?: readonly (readonly [key: string, at: string])[];
  readonly config: Config; readonly inputs: Table<Kind>; readonly outputs: Table<Kind>; readonly groups: Table<Group>;
  readonly locals?: Config; readonly roles?: Table<Role>; readonly unused?: readonly string[]; readonly vacant?: readonly string[]; readonly stray?: readonly string[]; readonly refused?: Table<Refused>; readonly labels: { readonly title?: string; readonly inputs: Table<string>; readonly outputs?: Table<string> }; readonly words?: object;
}
export interface Enclosed {
  readonly members: readonly string[];
  readonly inputs: Table<readonly Source[]>;
  readonly outputs: Table<Source>;
}
export interface Entry {
  readonly enclosed?: Table<Enclosed>;
  readonly clips?: readonly string[];
  readonly portError?: string;
  readonly title?: string | null;
  readonly sourceGroups?: Table<string>;
  readonly owner?: string;
  readonly signature?: string; readonly id: string; readonly kind: string; readonly sources: Table<Source>; readonly actual: Table<Kind>; readonly held?: readonly string[];
  readonly typed: Table<Kind>; readonly unsure?: readonly string[]; readonly turns?: Table<Conversion | undefined>; readonly doors?: readonly string[];
  readonly interface: Spec;
}

export interface Slot { readonly kind: Kind; readonly port?: Kind; readonly value: unknown; readonly words: string; readonly label?: string; readonly free: boolean; readonly held: boolean }
export type Facts = Pick<Step, "types" | "wired"> & { readonly def: Pick<Instance, "names"> };
export interface NodeInstance {
  readonly mode: { readonly generator: boolean; readonly background: boolean };
  readonly node: Record<string, unknown>;
  readonly rejected: Table<Refused>;
  readonly args: Config;
  values: Config;
  changed?: Set<string>;
  running?: number;
  install?: () => void;
  readonly initial: Config;
  lengths?: Table<number>;
  readonly defaults: Table<Slot>;
  revision: number;
  readonly hidden: boolean;
  memory: boolean;
  edited?: boolean;
  turn?: Owner;
  execute?(given: Results): unknown;
  display?(given: Results, result?: Results): unknown;
}
interface NamedRow {
  readonly key: string; readonly label?: string; readonly words?: string; readonly value?: unknown; readonly control?: Kind;
}
export interface Def {
  rows?(config: Config): Table<readonly NamedRow[]>;
  readonly signature: NodeSignature;
  readonly defaults: Table<Slot>;
  compileWGSL?(text: string): "pending" | null | { readonly message: string; readonly place?: readonly number[] };
  readonly receiver: object;
  readonly args: Table<Kind>;
  create(saved: Config, previous?: NodeInstance, config?: Config): NodeInstance;
  readonly assets: readonly { readonly file: string; readonly size: number }[];
  readonly title?: string; readonly accent: string;
  readonly error?: string;
  readonly ahead?: string; readonly request: Registering;
  readonly plays: boolean | readonly string[]; readonly saves: boolean;
}
export interface Instance extends Def { readonly outlets?: Table<Group>; readonly background: boolean; readonly generator: boolean; readonly names: Table<readonly string[]>; readonly connected: readonly string[]; readonly local?: NodeInstance }

export type Results = Table<unknown>;
export type Gesture = Results | ((event: object) => unknown);
export type FrameRate = readonly [number, number];
export interface Clock {
  readonly last?: boolean;
  readonly rate?: FrameRate;
  readonly tick: number; readonly hz: number; readonly ms: number; readonly due?: number; readonly delta: number;
  readonly elapsed?: { readonly tick: number; readonly time: number; readonly from: number; readonly steps: number; readonly lead: number; readonly listenFrom?: number };
  readonly rehearsal?: number;
  readonly look?: number;
}
export interface Fault { readonly message: string; readonly passing?: Passes; readonly by?: string }
export type Trouble = { readonly message?: string; readonly passing?: Passes; readonly by?: string; readonly code?: string; readonly place?: readonly number[]; readonly alone?: boolean };
export type Passes = "late" | "gone" | "full" | "crowded" | true;
export interface Passing { readonly error?: string; readonly busy?: boolean; readonly until: number }
export interface Handoff { kind: string; notes: ReturnType<Addresses["notes"]> }
export interface Memory { readonly inputs: Results; readonly outputs: Results }
export interface Until { readonly paths?: readonly string[]; readonly files: readonly (readonly [path: string, stamp: string])[] }
export interface Effects {
  files?: Map<string, string>; paths?: Set<string>; drawn?: unknown; passing?: Passing; late?: boolean;
}
export interface Owner {
  expire?(): void; expired?: boolean;
  iterator?: AsyncGenerator<unknown, unknown, Results>; readonly controller: AbortController;
  written?: { source: Address; value: Value | null; more: boolean; answer: Receipt }[]; writeAt?: number;
  readonly key: number; readonly names: Set<string>; readonly files: Map<string, string>; readonly paths: Set<string>; file?: string; clock?: Clock | null; draft: Draft; inputs: Results; heeds?: boolean; changed?: boolean;
}
export interface Calls {
  readonly edited?: boolean;
  values?: Map<string, Results | undefined>;
  feeds?: Map<string, Results>;
  readonly clock: Clock;
  read(step: Step): readonly unknown[];
  readonly samples: Samples;
  readonly changed?: Set<string>;
  readonly finish: Map<string, () => Set<string> | undefined>;
}
export interface Draft {
  child?: { turn?: Owner; last?: boolean };
  calls?: Calls;
  requests?: Map<string, string>;
  errand?: Errand;
  reconnected?: readonly string[];
  place?: readonly number[];
  diagram?: object;
  play?: number;
  route?: string;
  answered?: boolean;
  threw?: boolean;
  offered?: Set<string>;
  accept?(): void; audio?: (() => void)[]; dependency?: Fault;
  scope?: string;
  close?: (() => void)[];
  waitLate?(message: string): Promise<void>;
  turn?: Owner; cleanup?: string[]; skipped?: boolean; draining?(active: boolean): void; using?(turn: Owner): void;
  effects?: Effects;
  first?: number; chosen?: number; curve?: Curve;
  runner?: Runner; step?: Step; inputs?: Results; error?: string;
  every?: number; response?: { readonly issue?: string; readonly charset?: string };
  report?: (value: Results) => void; told?: Results; signal?: AbortSignal; again?: boolean; heard?: (name: string) => void; read?: Iterable<string>; film?: Clock | null;
  plan?: Plan; ticking?: boolean; required?: boolean; reported?: Results; fresh?: boolean; idle?: boolean; timed?: number; readonly notes?: (() => void)[];
  recorded?: () => unknown; saver?: Saver; fault?: string;
}
export type Run = (inputs: Results, previous: Memory | null, draft: Draft) => Results | Promise<Results>;
export interface Runner {
  readonly id: string; readonly def: Instance; readonly config: Config; readonly slots: Table<Slot>; readonly wants: Table<Kind>; readonly outputs: Table<Kind>; readonly media: Step["media"]; readonly hands: ReturnType<Steps["handing"]>;
}
export interface Active {
  readonly key: number; readonly files: Map<string, string>; expired?: boolean; read?: Reading; stopped?: boolean; writes?: { file: string };
}
export interface Errand {
  readonly controller: AbortController; work?: Promise<void>;
  readonly step: Step; readonly inputs: Results; readonly clock: Clock; readonly mode: Mode; readonly film: boolean; readonly draft: Draft;
  readonly again?: boolean; readonly start: number; readonly number: number; document?: Plan; item?: Active;
  seen: number; closing?: boolean; report?: Results; read: Reading; cancelled?: boolean; reply?: { error?: string; fault?: string };
}
export interface Sample {
  readonly slot?: { readonly tick: number; readonly elapsed?: number };
  readonly reconnected?: readonly string[];
  readonly place?: readonly number[];
  readonly diagram?: object;
  readonly route?: string;
  readonly answered?: boolean;
  readonly offered?: ReadonlySet<string>;
  readonly files?: ReadonlyMap<string, string>; readonly fault?: string; readonly curve?: Draft["curve"]; readonly report?: Results;
  readonly value: Results; readonly raw?: readonly unknown[]; readonly now?: readonly unknown[]; readonly inputs?: Results; readonly previous?: Memory | null;
  readonly error?: string | null; readonly delayed?: number; readonly refused?: boolean; readonly late?: boolean; readonly passing?: Passing; readonly timeout?: Timeout;
  readonly tick?: number; readonly timed?: number;
  readonly recorded?: () => unknown; readonly drawn?: unknown;
}
export type Samples = Map<string, Sample>;
export interface Timeout {
  readonly resume: boolean;
  readonly error: string; raw?: readonly unknown[]; readonly timed?: number; cache?: Seen; readonly wait: number; readonly until: number; readonly tries: number; moving: boolean; waiting: boolean; over?: boolean;
}
export interface Refused { readonly message: string; readonly value: unknown }
export interface Step {
  original?: Step;
  host?: Step;
  inside?: Step[];
  drawChild?(field: string, child: string): unknown;
  claims?: Map<string, Set<string> | undefined>;
  copies?: Set<string>;
  readonly dormant?: NodeInstance;
  readonly id: string; readonly kind: string; readonly held: readonly string[]; readonly doors: readonly string[]; readonly wants: Table<Kind>; readonly labels: Table<string>; readonly roles: Table<Role>;
  readonly bindings: readonly (readonly [name: string, from: Source | null])[]; readonly wires: readonly Wire[]; readonly asks: readonly string[]; readonly asked: Table<string>; readonly fixed: Results; readonly def: Instance; readonly runner: Runner; readonly args: Config; readonly calm: boolean; readonly alone?: Run;
  readonly locals: Config; readonly fields: ReadonlySet<string>; readonly wired: ReadonlySet<string>; readonly cabled: readonly string[]; readonly unsure: ReadonlySet<string>; readonly turns: Table<Conversion | undefined>;
  readonly seen: Record<string, WeakMap<object, { readonly value: unknown; readonly error?: undefined } | { readonly value?: undefined; readonly error: Error }>>; run: Run;
  readonly structure: string; readonly signature: string; readonly sink: boolean; readonly config: Config; readonly values: Config; readonly slots: Table<Slot>; readonly limits: Table<Kind>; readonly types: Table<Kind>; readonly groups: Table<Group>; readonly shapes: Table<Kind>; readonly outputs: Table<Kind>; readonly entry: Entry;
  layout?: Drawing; clockTick?: number; timeout?: Timeout; displayTimeout?: Timeout; past?: { timeout?: Timeout; displayTimeout?: Timeout }; index?: number; listed?: readonly (readonly { key: string; list: Kind }[])[];
  readonly media: { elapsed?: number; lastError?: string; console?: { lines: string[]; omitted: number }; readonly reads: Reading; holds?: boolean; remembers?: boolean; tells?: boolean; names?: boolean; last: Frame | null; proofs?: ReadonlySet<object>; checked?: ReadonlySet<object> };
}
export type Plan = Map<string, Step>;
export interface Seen extends Sample { readonly busy?: boolean; readonly waits?: boolean; readonly memory?: Results | null; readonly counts?: readonly Table<number>[] }
export type State = Simulation["state"];

export type Canvas = Parameters<Files["pass.ts"]["hang"]>[1];
type Sent = ReturnType<Lists["send"]>;
export type Listed = { readonly columns: readonly (Strip | Uint8Array)[]; readonly length: number } & ({ readonly rows?: boolean; readonly table: readonly (readonly [name: string, width: number])[] } | Omit<Sent, "columns"> & { readonly table?: undefined });
export type Parcel = { readonly extra?: unknown } & (
  | { readonly pieces: readonly Uint8Array[]; readonly sizes: readonly number[]; readonly whole: boolean; readonly weight: number; readonly list?: undefined }
  | { readonly list: Listed; readonly pieces?: undefined }
  | { readonly handle: Drawn | Built; readonly failed?: Fault; readonly readFault?: Fault; readonly data?: Pixels | Columns; readonly parcel?: Crate; readonly size?: number; readonly list?: undefined; readonly pieces?: undefined });

export interface Opened { readonly value: unknown; readonly handles: readonly object[]; readonly joined: readonly unknown[] }
export type Registering = ["register", kind: string, source: string, path: string | null, signature: NodeSignature, ...rest: undefined[]];
export interface Reply { readonly value?: unknown; readonly media?: readonly Parcel[] }

export interface Frame {
  readonly waiting?: boolean;
  readonly step: Step; readonly id: string; readonly raw?: readonly unknown[]; clock?: Clock | null; readonly data?: Pick<Late<unknown>, "read" | "expire" | "readFault">; readonly display: boolean; shut: boolean;
  readonly cache?: Seen; draft?: Draft; readonly start: number; inner: number; readonly rested: number; proofs?: Set<object>;
}
export interface Watch {
  closing?(ms: number, files: readonly string[]): void;
  interrupted?(): void;
  blame?(error: InstanceType<Telling["Retold"]>, preparing: boolean): void;
  node: Frame | null; run?: { readFault?: Fault; proofs?: Set<object>; readonly kept?: ReadonlySet<object> | undefined }; finished: number; moment?: Clock; budget: number; limited: boolean; starved: number; rested: number; awaited: (() => number) | null; waits: ((waits: boolean) => void) | null;
  limit<T>(run: () => T, timeout?: number, again?: () => void): T; starving(): () => number; beat(node?: number, wait?: number): void; at?(node: number): void; ending?(): boolean; ready?(): void; landed?(): void; rest?(ms?: number): void; again(): void; hear(heard: boolean): void;
}
export interface Probe {
  on: boolean;
  preview: boolean;
  now(): readonly [elapsed: number, cpu: number, epoch: number];
  add(stage: string, id: string, start: ReturnType<Probe["now"]> | 0): void;
  background(id: string, posted: number): void;
  ran(stage: string, id: string, ms: number): void;
  rest(ms: number): void;
}
export interface Disk { stamp(path: string): string; look(path: string): Promise<string>; opened?(id: string, paths: Iterable<string>): void }
export interface Act { readonly sets?: readonly string[]; readonly type?: string; readonly binding?: string; readonly name?: string; readonly input?: string; readonly action?: string; readonly data?: { readonly binding?: string } }
export interface Mount { readonly field: string; readonly child?: string; readonly mode: "slot" | "box" | "grip" }
export interface Body {
  readonly mount?: Mount;
  readonly id?: string; anchors?: Ends[]; port?: { readonly name: string; readonly toward?: Toward; readonly input?: boolean }; readonly press?: Act; readonly drag?: Act; readonly rightPress?: Act; edit?: Act; readonly children?: readonly Body[];
  readonly image?: { readonly pixels?: unknown }; readonly canvas?: Size & { readonly commands: readonly unknown[]; readonly open?: number }; shows?: { readonly what: string; readonly port?: string; readonly input?: boolean }; readonly [look: string]: unknown;
}
export interface Card { readonly root: Body; readonly face?: Body; readonly ports?: { readonly hidden?: readonly string[][]; readonly dimmed?: readonly string[][]; readonly outlets?: Table<number> } }
export interface FaceRequest { readonly scale?: number; readonly guest?: boolean; readonly gone?: readonly string[]; readonly places?: readonly Size[] }
export interface Line { readonly port: string; readonly surface: Card }
export interface Drawing {
  readonly revision?: number;
  readonly update?: { readonly base: Body; readonly values: readonly string[] };
  readonly refresh?: (face: Body, read: (key: string, output: boolean) => number, changes: { values?: string[] }) => Body;
  readonly serial: number; readonly limits?: Results; readonly hands: ReadonlyMap<string, Gesture>; readonly card: Card; readonly surface?: Card; readonly asked?: FaceRequest; readonly lines?: readonly Line[]; readonly mediaErrors: Set<string>; readonly facts: Results;
  readonly moving?: boolean; readonly until?: number;
  readonly reads: readonly (readonly [string, unknown])[]; readonly results: readonly (readonly [string, unknown])[]; readonly recalls: readonly (readonly [string, unknown])[];
}
export interface Toolkit {
  readonly gp: unknown; readonly fieldActions: Table<(event: object) => unknown>;
  press(type: string, more: object): object; portCap(): unknown; readPath(path?: string): readonly string[]; controlsOf(sets: unknown): readonly string[]; hand(event: object): object; editedNumber(event: object): number; editedWords(event: object): string; editField(event: object): Config; openEdit(element: Body, config: Config, refused: Table<Refused>): void;
  slotBox(field: string, child: string): unknown;
  standard(): unknown; whole(face: unknown): Card | null; lineIn(card: Card, port: string): Card & { readonly plain?: undefined }; showing(port: string, value: unknown): Card & { readonly plain?: boolean } | null;
}
export interface Makes {
  readonly groups: typeof groups; readonly background: typeof background; readonly cameras: typeof cameras; readonly cards: typeof cards; readonly doors: typeof doors; readonly addresses: typeof addresses; readonly ferry: typeof ferry; readonly schemes: typeof schemes; readonly radio: typeof radio; readonly film: typeof film; readonly helper: typeof helper;
  readonly kinds: typeof kinds; readonly late: typeof late; readonly live: typeof live; readonly media: typeof media; readonly pace: typeof pace; readonly pages: typeof pages; readonly pictures: ReturnType<typeof pictures>; readonly rows: typeof rows; readonly saver: typeof saver; readonly simulation: typeof simulation;
  readonly sound: typeof sound; readonly steps: typeof steps; readonly values: typeof values;
}
export interface Given extends Telling {
  readonly inspector?: typeof import("./inspect.ts").default;
  readonly make: Makes; readonly core: Core; readonly weaver: Weaver; readonly lists: Lists; readonly toolkit?: typeof toolkit; readonly watch: Watch; readonly serialize: typeof serialize; readonly deserialize: typeof deserialize; readonly probe: Probe; readonly clocks: Clocks;
  readonly sharing: Sharing; readonly sheet: Sheet; readonly graphics: Graphics; readonly disk: Disk; readonly defaultHz: number; readonly inputs?: ReadonlyMap<string, unknown>; readonly mute: boolean; readonly programs: Programs; readonly office: (name?: string) => Office; readonly denied?: Table<unknown>;
  readonly calm?: boolean;
  using?(id: string, sender?: string): void;
  addressed?(id: string, prefix: string, written?: string): void;
  toolkitText?(): string; resolve(path: string): string; recording?(id?: string): unknown;
}
export type Call<Op extends string, A extends readonly unknown[] = []> = readonly [operation: Op, ...given: A, ...rest: undefined[]];
type Taken<F extends keyof Cards> = Parameters<Cards[F]>;
type Planned<Rate = number> = [order: readonly string[], entries: readonly Entry[], rate: Rate];
export type Order =
  | Call<"letGo" | "rest" | "held" | "faults" | "sizes" | "forget" | "portCap" | "shutdown" | "webcams" | "listens" | "recordings"> | Call<"taken", [ids?: readonly string[]]> | Call<"allow", Parameters<Addresses["allow"]>> | Registering
  | Call<"finish", [whole: boolean]>
  | Call<"playPress", [id: string, value: number]>
  | Call<"reset", []>
  | Call<"installUi", Taken<"installUi">> | Call<"uiAction", [id: string, name: string, values: Taken<"uiAction">[2], screen: Taken<"uiAction">[3]]> | Call<"aim", [id: string, key: string, aim: Taken<"aim">[2], screen: Taken<"aim">[3]]>
  | Call<"spare", [start?: number, target?: number]>
  | Call<"snapshot", Taken<"previewSnapshot">> | Call<"landed", Taken<"landed">> | Call<"page", Taken<"page">>
  | Call<"inspect", [key: number, question: import("./inspect.ts").Question | null]>
  | Call<"disable", [id: string, display: boolean, stops: number]> | Call<"buffer", [id: string, port: string, format?: string | null]> | Call<"filmed" | "pose" | "feeds" | "draws", [id: string, port: string]> | Call<"photo", [pose: number]>
  | Call<"facePorts", [id: string]> | Call<"traceValues", [root: string]>
  | Call<"picture", [ids: readonly string[], wait?: boolean]> | Call<"hang", [id: string, port: string, onto: Canvas, old: unknown]>
  | Call<"compileWGSL", [kind: string, source: string]>
  | Call<"ports", Parameters<Kinds["resolveGraph"]>>
  | Call<"misfits", [kind: string, config: Config]> | Call<"print", [port: string]> | Call<"execute", [kind: string, config: Config, given: Results]>
  | Call<"live", [...Planned, away?: readonly string[]]> | Call<"join", [time: number]> | Call<"memories" | "passNotes", [nodes: readonly string[]]> | Call<"recall", [memories: Table<Handoff>]> | Call<"renew" | "borders" | "reload"> | Call<"thin", [ids: Readonly<Record<string, Readonly<Record<string, number>>>>]> | Call<"withdraw" | "retry", [owners: readonly string[]]> | Call<"arrive", [items: readonly (readonly [id: string, heard: boolean, generation: number, order: number])[], blocks: readonly Uint8Array[]]>
  | Call<"previewPlan", Planned> | Call<"compile", Planned<FrameRate>> | Call<"preview", [entries: readonly Entry[]]> | Call<"refresh", [requested: readonly string[], time: number | null]>
  | Call<"settle", [ms: number]> | Call<"touch", [news: Parameters<Addresses["came"]>[0]]> | Call<"windows", Parameters<Pages["arrange"]>> | Call<"perform", [value: boolean]>
  | Call<"move", Parameters<Savers["move"]>> | Call<"shutter", [degrees: number, looks: number, end: number | null]> | Call<"end", [time: number]> | Call<"save", [id: string, fps: FrameRate]> | Call<"saved" | "loudness", [id: string]>
  | Call<"advance", [time: number | null, options?: Options]> | Call<"play", [time: number, pace: readonly [slice: number, exact: boolean, busy: string | null, seek: boolean], awake: boolean, intake?: Intake, blocks?: readonly Uint8Array[]]>
  | Call<"export", [wanted: Source | null, fps: FrameRate]> | Call<"recording", [id: string]>;
export type Dispatch = ReturnType<typeof nodes>;
export interface Shared extends Given {
  readonly closing: ReturnType<Clocks["closing"]>;
  readonly graph: { live: Simulation; compiled?: Simulation & { wanted?: Source; selected?: string; required?: ReadonlySet<string> } };
  isSound(value: unknown): value is Sound; outside(): Outside; fromRecord(...given: Parameters<Media["fromRecord"]>): ReturnType<Media["fromRecord"]>; readonly enter: Steps["enter"]; readonly leave: Steps["leave"]; readonly locate: Cards["locate"]; readonly wait: Background["wait"]; readonly retire: Background["retire"]; leaveCopy(id: string): void;
}
