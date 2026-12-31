# Execute

Gemma calls `execute` at most once per tick with one input record.
A node can call another node in a [slot](slots.md) several times in the same tick.
A node with outputs returns one result record or `undefined`.
The field names in each record are the port names.

```plan ts
type Row = { value: number; factor: number };
type Result = { result: number };

export default class Scale {
  static meta = { name: "Scale" };
  factor = 2;
  execute({ value, factor }: Row): Result {
    return { result: value * factor };  | One value on Result
  }
}
```

With a cable supplying 3 to Value and Factor set to 2, Scale receives `{ value: 3, factor: 2 }` and returns `{ result: 6 }`.
The Result cable carries 6.
`this.factor` holds the [local value](io.md#inputs) of 2.
With a cable supplying 4 to Factor, `factor` is 4 and `this.factor` is still 2.

### execute(row)

`row` is the [record](io.md#inputs) of input values.
Scale takes the two fields directly with `{ value, factor }`.
A node with no input ports receives `{}` and can omit the argument.

The record and its values are read-only.
Operations that modify a list or [typed array](types.md#typed-arrays) require a copy, as in `[...list].sort((a, b) => a - b)`.

## Empty inputs

An input with neither a cable nor a local value gets `undefined`.
A connected cable with no value gives `undefined` even when the input has a local value.

If any input gets `undefined` and its type doesn't allow it, Gemma skips `execute` for that tick.
The node keeps its fields and all its outputs give `undefined`.
Gemma still [draws the face](display_and_fields.md#display).
Skipping a node causes no fault.

| Input type | What happens without a value |
| --- | --- |
| `size: number` | Gemma skips the node. |
| `size: number | null` | Gemma skips the node. |
| `size?: number` or `size: number | undefined` | The node receives `undefined`. |
| `size: unknown` | The node receives `undefined`. |

A parameter default such as `{ size = 12 }` applies only to `undefined`.
The expression `size ?? 12` also covers `null`.
Both preserve 0, `false`, and `""`.

## Results

Each output carries the value of its field in the result.
For a node with several outputs, use an optional field such as `label?: string` to leave one out.
Omitting the field or setting it to `undefined` leaves that output empty.
An extra field causes a [fault](exceptions.md#effects-of-a-fault).

Return `undefined` to leave all outputs empty without a fault.
Throwing an exception leaves them empty and shows the fault on the card.
A node without outputs can return nothing.
Instance fields hold [memory](#memory), and [`warn()`](exceptions.md#warn) reports a problem without interrupting the call.

| Output type | Return value | Result cable |
| --- | --- | --- |
| `number` | `{ result: 6 }` | `6` |
| `number[]` | `{ result: [6, 10] }` | `[6, 10]` |
| `number[]` | `{ result: [] }` | An empty list |
| `number | null` | `{ result: null }` | `null` |
| `number` | `undefined` | No value |

When an input and output share a name, the field in `row` holds the input, and the field in the returned record supplies the output.
A port named `duration` also supplies the suggested length for a film.

## Memory

Instance fields hold values between calls.
Use `private` for memory that has no control on the face.
Each instance has its own fields.

```ts
type Row = { trigger: boolean; reset: boolean };
type Result = { total: number };

export default class Counter {
  static meta = { name: "Counter" };
  trigger = false;
  reset = false;
  private total = 0;
  private previous = false;

  execute({ trigger, reset }: Row): Result {
    if (reset) this.total = 0;
    else if (trigger && !this.previous) this.total++;
    this.previous = trigger;
    return { total: this.total };
  }
}
```

Counter increments on a transition from `false` to `true`.
A held trigger counts once.
Reset takes precedence, so releasing Reset while Trigger stays on leaves the count at zero.

| Trigger | Reset | Total |
| --- | --- | --- |
| `false` | `false` | 0 |
| `true` | `false` | 1 |
| `true` | `false` | 1 |
| `true` | `true` | 0 |
| `true` | `false` | 0 |

The [project](workspace.md#title-and-saved-values) stores values entered in the editor.
Assignments to `this.total` in Counter or `this.factor` in Scale last only for the running instance.
[`keep`](io.md#keep) stores values on the computer for reuse across projects.

## When it runs again

Gemma tracks the inputs read by `execute` and `display` separately.
Changing Trigger or Reset runs Counter again.
An input read only by `display` redraws the face without running `execute`.
Rest destructuring (`...rest`) and `Object.keys(record)` read every field of a record.

Reading a [clock](time.md) schedules the next tick.
[`read(address)`](io.md#read) tracks changes to a file or device.
[Deferred pixel functions](textures.md#deferred-pixels) depend on values captured during `execute`.

A generator can [yield a result](time.md#several-answers) and resume on a later tick.
Gemma stops a synchronous call after two seconds.
[`async execute`](time.md#one-answer) supports longer operations and promises.

## Lists

A [list](types.md#lists-and-records) travels over a cable as one value.
The node controls iteration.
Use [Map](slots.md#map) to run a node on each item.
Mean combines the numbers in a list into a single result.

```ts drawn
type Row = { values: readonly number[] };
type Result = { mean: number };

export default class Mean {
  static meta = { name: "Mean" };
  values = [3, 9];
  execute({ values }: Row): Result | undefined {
    if (!values.length) return;
    const sum = values.reduce((a, b) => a + b);
    return { mean: sum / values.length };
  }
}
```

Mean receives `{ values: [3, 9] }` and returns `{ mean: 6 }`.
With an empty list, Mean runs and returns `undefined`.
With no value on a connected cable, Gemma skips Mean.

A `number[]` output cannot connect to a `number` input, even for a list of one.
A `number` output cannot connect to a `number[]` input either.
Use the List node to put one number in a list.
An input that accepts either can declare `number | readonly number[]`.
