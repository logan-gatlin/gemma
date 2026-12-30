# Execute

Gemma calls `execute` once with a list of input records.
The node returns a list of output records.
The field names in each record are the port names.

```plan ts
type Row = { value: number | null; factor: number | null };
type Result = { result: number | null };

export default class Scale {
  static meta = { name: "Scale" };
  factor = 2;
  execute(given: readonly Row[]): Result[] {
    return given.map(({ value, factor }) => ({  | One result per input record
      result: value === null || factor === null ? null : value * factor,
    }));
  }
}
```

With a cable supplying 3 to Value and Factor set to 2, Scale receives `[{ value: 3, factor: 2 }]` and returns `[{ result: 6 }]`.
The Result cable carries `[6]`.
`this.factor` holds the [local value](io.md#inputs) of 2.
With a cable supplying 4 to Factor, `given[0].factor` is 4 and `this.factor` is still 2.

### execute(given)

`given` is the only argument.
Each [record](io.md#inputs) in `given` contains the input values for one position in the list.
A single set of inputs gives a one-element list.
An empty input list gives `[]`.
A node with no input ports receives `[{}]`.

The list and its records are read-only.
Operations that modify a list or [typed array](types.md#typed-arrays) require a copy, as in `[...list].sort((a, b) => a - b)`.

## Empty inputs

An input record can contain an empty value.
An optional input such as `size?: number | null` can distinguish a missing cable from a cable that carries nothing.

| Input state | Value in the record |
| --- | --- |
| Required port without a cable or local value | `null` |
| Connected cable with no value | `null`, even when the port has a local value |
| Optional port without a cable or local value | `undefined` |
| Empty list at a list input | `[]` |

A parameter default such as `{ size = 12 }` applies only to `undefined`.
The expression `size ?? 12` also covers `null`.
Both preserve 0, `false`, and `""`.

## Results

Gemma collects each output field into a list in the order of the returned records.
Each record must contain exactly the declared output names.
A missing field, an extra field, or an `undefined` value causes a [fault](exceptions.md#effects-of-a-fault).
A node with no results returns `[]`.
Instance fields hold [memory](#memory), and [`warn()`](exceptions.md#warn) reports a problem without interrupting the call.

| Return value | Result cable |
| --- | --- |
| `[{ result: 6 }, { result: 10 }]` | `[6, 10]` |
| `[{ result: 0 }]` | `[0]` |
| `[{ result: null }]` | `[null]` |
| `[]` | `[]` |

An empty list has no positions.
A [gap](#gaps) occupies one position.
A node can return fewer or more records than it receives.

When an input and output share a name, the field in `given` holds the input, and the field in the returned record supplies the output.
A port named `duration` also supplies the suggested length for a film.

## Memory

Instance fields hold values between calls.
Use `private` for memory that has no control on the face.
Each instance has its own fields, and one instance handles the entire list.

```ts
type Row = { trigger: boolean | null; reset: boolean | null };
type Result = { total: number };

export default class Counter {
  static meta = { name: "Counter" };
  trigger = false;
  reset = false;
  private totals: number[] = [];
  private triggers: (boolean | null)[] = [];

  execute(given: readonly Row[]): Result[] {
    this.totals = given.map(({ trigger, reset }, i) => {
      if (reset) return 0;
      const rise = trigger && this.triggers[i] === false;
      return (this.totals[i] ?? 0) + (rise ? 1 : 0);
    });
    this.triggers = given.map(({ trigger }) => trigger);
    return this.totals.map(total => ({ total }));
  }
}
```

Counter increments on a transition from `false` to `true`.
A held trigger counts once.
Reset takes precedence, so releasing Reset while Trigger stays on leaves the count at zero.

| Trigger cable | Total cable with Reset off |
| --- | --- |
| `[false, false, false]` | `[0, 0, 0]` |
| `[true, false, true]` | `[1, 0, 1]` |
| `[false, true, true]` | `[1, 1, 1]` |
| `[true, true, false]` | `[2, 1, 1]` |

Counter keeps a total and the previous trigger at each index.
If the list shrinks, the two assignments discard the trailing entries.
A node that tracks records by identity can instead store its history in a `Map` keyed by an ID.

Below peak keeps one running maximum across all positions and calls.

```ts
type Row = { level: number | null };
type Result = { difference: number | null };

export default class BelowPeak {
  static meta = { name: "Below peak" };
  private peak: number | null = null;

  execute(given: readonly Row[]): Result[] {
    return given.map(({ level }) => {
      if (level === null) return { difference: null };
      this.peak = Math.max(this.peak ?? level, level);
      return { difference: this.peak - level };
    });
  }
}
```

For levels `[5, 3, null, 4]`, the differences are `[0, 2, null, 1]`.
The gap leaves `this.peak` at 5.

The [project](workspace.md#title-and-saved-values) stores values entered in the editor.
Assignments to `this.peak` in Below peak or `this.factor` in Scale last only for the running instance.
[`keep`](io.md#keep) stores values on the computer for reuse across projects.

## When it runs again

Gemma tracks the inputs read by `execute` and `display` separately.
Changing Trigger or Reset runs Counter again.
An input read only by `display` redraws the face without running `execute`.
Rest destructuring (`...rest`) and `Object.keys(record)` read every field of a record.

Reading a [clock](time.md) schedules the next tick.
[`read(address)`](io.md#read) tracks changes to a file or device.
[Deferred pixel functions](textures.md#deferred-pixels) depend on values captured during `execute`.

A generator can [yield a list of results](time.md#several-answers) and resume on a later tick.
Gemma stops a synchronous call after two seconds.
[`async execute`](time.md#one-answer) supports longer operations and promises.

## Lists

The node controls iteration.
Scale uses `map` to preserve the length of its input list.
Mean combines all the input records into a single result.

```ts drawn
type Row = { value: number | null };
type Result = { mean: number | null };

export default class Mean {
  static meta = { name: "Mean" };
  value = 6;
  execute(given: readonly Row[]): Result[] {
    let sum = 0, count = 0;
    for (const { value } of given) {
      if (value === null) continue;
      sum += value;
      count++;
    }
    return [{ mean: count ? sum / count : null }];
  }
}
```

Only non-null items contribute to the sum and the divisor.
For `[3, null, 9]`, Mean receives `[{ value: 3 }, { value: null }, { value: 9 }]` and returns `[{ mean: 6 }]`.
Both `[]` and `[null]` produce `[{ mean: null }]`.

## Lists at an input

The [port type](types.md) describes a field of one record.
The same cable carrying `[3, 5]` can give the node two records or one.

| Property of `Row` | Value of `given` |
| --- | --- |
| `value: number | null` | `[{ value: 3 }, { value: 5 }]` |
| `value: unknown` | `[{ value: 3 }, { value: 5 }]` |
| `value: (number | null)[] | null` | `[{ value: [3, 5] }]` |
| `value: unknown[] | null` | `[{ value: [3, 5] }]` |
| `value: T | null` | `[{ value: [3, 5] }]` |

A [type variable](io.md#connected-types) such as `T` takes the whole list and keeps its type.
An input that accepts one number or a list receives a single number on its own and several numbers together in one record.
An empty list at a list input gives `[{ value: [] }]`.

## Pairing inputs

Gemma pairs values from multiple cables by position.
A local value applies to every record.
Lists of equal length supply one record per position.
On an ordinary cable, a single item applies to every record and any other difference in length causes a fault.
[Delayed cables](time.md#lists-in-a-loop) can also supply a shorter or longer list.

| Value cable | Factor | Result cable |
| --- | --- | --- |
| `[3, 5]` | Local value `2` | `[6, 10]` |
| `[3, 5]` | Cable `[2, 4]` | `[6, 20]` |
| `[3, 5]` | Cable `[2]` | `[6, 10]` |

In the second case, Scale receives `[{ value: 3, factor: 2 }, { value: 5, factor: 4 }]`.

## Gaps

A gap is a `null` item.
It occupies a position in the list.
Scale with a factor of 2 maps `[3, null, 5]` to `[6, null, 10]`.

In a [numeric column of points](scenes.md#points-in-columns) or a [shader list](textures.md#gaps-in-a-shader-list), `NaN` marks a gap.

### dense(value)

Checks lists and records recursively for gaps.
A gap causes a fault.
Otherwise `dense` returns the original value without copying it and excludes gaps from its TypeScript type.

```ts
import { dense, type Vector2 } from "@gemma/core";
import { measure, polyline } from "@gemma/graphics";

type Row = { stops: readonly (Vector2 | null)[] | null };
type Result = { length: number | null };

export default class RouteLength {
  static meta = { name: "Route length" };
  stops: Vector2[] = [[0, 0], [30, 40], [30, 100]];
  execute(given: readonly Row[]): Result[] {
    return given.map(({ stops }) => ({
      length: stops === null ? null : measure(polyline(dense(stops))).length,
    }));
  }
}
```

`polyline` requires a position at every index.
The route has two segments of lengths 50 and 60, for a total of 110.
A missing middle point causes the fault “This list needs a value in every place”.
Filtering with `stops.filter(stop => stop !== null)` would connect the two remaining points directly.

A top-level `null` passes through `dense` unchanged.
Typed arrays are outside the check.

## Lists on the face

The [face](display_and_fields.md#display) shows one item at a time and has controls for paging through the list.
Changing the selection changes which values `display` receives.
The output cable still carries the entire list.

### all<ClassName>()

In `display`, `const { inputs, outputs, index } = all<Scale>()` gives the two lists of records and the zero-based index of the displayed item.
The lists are read-only and can have different lengths.
For Scale with values 3 and 5 and a factor of 2, `inputs` is `[{ value: 3, factor: 2 }, { value: 5, factor: 2 }]`, and `outputs` is `[{ result: 6 }, { result: 10 }]`.
On the second item, `index` is 1, and `outputs[index].result` is 10.

```ts drawn
import { all } from "@gemma/core";
import { plate, readout } from "@gemma/ui";

type Row = { value: number | null };
type Result = { item: number | null };

export default class Item {
  value = 3;
  execute(given: readonly Row[]): Result[] {
    return given.map(({ value }) => ({ item: value }));
  }
  display() {
    const { outputs, index } = all<Item>();
    return plate(readout(outputs[index]?.item ?? null));
  }
}
```

`all<Item>()` gets the record types from Item’s `execute` method.
Before the first result or beyond the end of the output list, `outputs[index]` is `undefined`.
