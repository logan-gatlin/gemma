export function source({ output = "value", value, shape = typeof value, holds = shape, config, validate, read, ...metadata }) {
  return {
    config: { ...config, [output]: value },
    validate: { ...validate, [output]: holds },
    outputs: { [output]: shape },
    execute: context => ({ [output]: read ? read(context) : context.config[output] }),
    ...metadata,
  };
}
