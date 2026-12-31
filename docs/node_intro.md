# Introduction

A node file is written in TypeScript or [JavaScript](workspace.md#editor-configuration).
Its default export is a class.
Each copy of the node has its own instance of that class.

```ts drawn
type Row = { value: number };
type Result = { twice: number };

export default class Double {
  value = 3;

  execute({ value }: Row): Result {
    return { twice: 2 * value };
  }
}
```

Save this file as `nodes/double.ts` in a project.
Gemma reads the input Value and the output Twice from the types of `execute`.
The field `value = 3` gives Value a control and a starting value.
Change it to 5 and Twice gives 10.
Connect a cable to Value and the numbers come from the cable instead.
If the cable has no value, Gemma skips `execute` and Twice has no value either.

The names `Row` and `Result` are up to you.
This chapter describes how Gemma calls the class and what happens between calls.
