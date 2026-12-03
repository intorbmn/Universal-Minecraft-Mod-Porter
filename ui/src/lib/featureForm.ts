// Turns the Creator's property inputs (always strings) into the typed JSON the core expects.
// The property table comes from `mod_templates` (core/features/properties.toml).

export interface PropSpec {
  type: string;
  min?: number;
  max?: number;
  default?: unknown;
  values?: string[];
  required?: boolean;
}

export type PropTable = Record<string, Record<string, PropSpec>>;

/** Converts one filled-in field; `undefined` means "leave it out" (use the default). */
export function convertProp(spec: PropSpec, raw: string | boolean): unknown {
  if (spec.type === 'bool') return Boolean(raw);
  const text = String(raw).trim();
  if (text === '') return undefined;
  switch (spec.type) {
    case 'int':
    case 'float': {
      const n = Number(text);
      if (!Number.isFinite(n) || (spec.type === 'int' && !Number.isInteger(n))) {
        throw new Error(`"${text}" is not a ${spec.type === 'int' ? 'whole number' : 'number'}`);
      }
      return n;
    }
    case 'text_list':
      return text.split('\n').map((l) => l.trimEnd()).filter((l) => l !== '');
    case 'ref_list':
      return text.split(/[\n,]/).map((l) => l.trim()).filter((l) => l !== '');
    case 'ref_map': {
      // One "K=item_id" per line or comma.
      const map: Record<string, string> = {};
      for (const part of text.split(/[\n,]/).map((l) => l.trim()).filter((l) => l !== '')) {
        const eq = part.indexOf('=');
        if (eq < 1) throw new Error(`"${part}" must look like K=item_id`);
        map[part.slice(0, eq).trim()] = part.slice(eq + 1).trim();
      }
      return map;
    }
    default:
      return text;
  }
}

/** All filled-in fields of one feature kind, typed. Throws with the property name on bad input. */
export function buildProps(
  specs: Record<string, PropSpec>,
  values: Record<string, string | boolean>,
): Record<string, unknown> {
  const out: Record<string, unknown> = {};
  for (const [name, spec] of Object.entries(specs)) {
    if (!(name in values)) continue;
    try {
      const v = convertProp(spec, values[name]);
      if (v !== undefined) out[name] = v;
    } catch (e) {
      throw new Error(`${name}: ${(e as Error).message}`);
    }
  }
  return out;
}
