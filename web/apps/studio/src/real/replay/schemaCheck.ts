/**
 * A JSON Schema check of the keywords the emitted document schemas use (`schemas/*.schema.json`,
 * schemars' draft 2020-12): `$ref` into `$defs`, `type`, `properties`, `required`,
 * `additionalProperties`, `const`, `enum`, `oneOf`, `anyOf`, `items`, `minItems`, `maxItems`,
 * `minimum`. Enough for the unit tests to check that what the studio writes is what the Rust
 * types read, without a validator dependency. Formats are not checked.
 */

type Schema = Record<string, unknown> | boolean;

const TYPES: Record<string, (v: unknown) => boolean> = {
  null: (v) => v === null,
  boolean: (v) => typeof v === "boolean",
  number: (v) => typeof v === "number" && Number.isFinite(v),
  integer: (v) => typeof v === "number" && Number.isInteger(v),
  string: (v) => typeof v === "string",
  array: (v) => Array.isArray(v),
  object: (v) => typeof v === "object" && v !== null && !Array.isArray(v),
};

const deepEqual = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

/** Where `value` breaks `schema` (`root` resolves `$ref`s), as JSON pointers with a reason; empty if it conforms. */
export function schemaErrors(schema: Schema, value: unknown, root: Schema = schema, at = ""): string[] {
  if (schema === true) return [];
  if (schema === false) return [`${at}: not allowed`];
  const s = schema;
  const errors: string[] = [];
  if (typeof s.$ref === "string") {
    const path = s.$ref.replace(/^#\//, "").split("/");
    let target: unknown = root;
    for (const p of path) target = (target as Record<string, unknown>)[p];
    if (target === undefined) return [`${at}: unresolved ${s.$ref}`];
    errors.push(...schemaErrors(target as Schema, value, root, at));
  }
  if (s.type !== undefined) {
    const types = Array.isArray(s.type) ? (s.type as string[]) : [s.type as string];
    if (!types.some((t) => TYPES[t]?.(value))) return [...errors, `${at}: not ${types.join(" | ")}`];
  }
  if ("const" in s && !deepEqual(s.const, value)) errors.push(`${at}: not ${JSON.stringify(s.const)}`);
  if (Array.isArray(s.enum) && !s.enum.some((e) => deepEqual(e, value))) {
    errors.push(`${at}: not one of ${JSON.stringify(s.enum)}`);
  }
  if (typeof s.minimum === "number" && typeof value === "number" && value < s.minimum) {
    errors.push(`${at}: below ${s.minimum}`);
  }
  if (Array.isArray(s.oneOf)) {
    const passing = (s.oneOf as Schema[]).filter((o) => schemaErrors(o, value, root, at).length === 0).length;
    if (passing !== 1) errors.push(`${at}: matches ${passing} of oneOf`);
  }
  if (Array.isArray(s.anyOf) && !(s.anyOf as Schema[]).some((o) => schemaErrors(o, value, root, at).length === 0)) {
    errors.push(`${at}: matches none of anyOf`);
  }
  if (Array.isArray(value)) {
    if (typeof s.minItems === "number" && value.length < s.minItems) errors.push(`${at}: fewer than ${s.minItems}`);
    if (typeof s.maxItems === "number" && value.length > s.maxItems) errors.push(`${at}: more than ${s.maxItems}`);
    if (s.items !== undefined) {
      value.forEach((v, i) => errors.push(...schemaErrors(s.items as Schema, v, root, `${at}/${i}`)));
    }
  }
  if (TYPES.object!(value)) {
    const obj = value as Record<string, unknown>;
    const props = (s.properties ?? {}) as Record<string, Schema>;
    for (const r of (s.required ?? []) as string[]) if (!(r in obj)) errors.push(`${at}/${r}: required`);
    for (const [k, v] of Object.entries(obj)) {
      if (k in props) errors.push(...schemaErrors(props[k]!, v, root, `${at}/${k}`));
      else if (s.additionalProperties !== undefined) {
        errors.push(...schemaErrors(s.additionalProperties as Schema, v, root, `${at}/${k}`));
      }
    }
  }
  return errors;
}
