import { historyWorkMetrics as work } from "./historyWorkMetrics";

type Node<T> = { text: string; hasMatch?: boolean; uniformKey?: string | null | undefined } & ({ empty: true } | { values: T[] } | { left: Node<T>; right: Node<T> });
type Projection<T> = {
  textOf?: ((value: T) => string) | undefined;
  keyOf?: ((value: T) => string | null) | undefined;
  matches?: ((value: T) => boolean) | undefined;
};
type Vector<T> = Projection<T> & { root: Node<T>; capacity: number; length: number };
const vectors = new WeakMap<unknown[], Vector<unknown>>();
const WIDTH = 32;
function build<T>(source: T[], start: number, capacity: number, projection: Projection<T>): Node<T> {
  if (start >= source.length) return { empty: true, text: "" };
  if (capacity === WIDTH) {
    const values: T[] = [];
    for (let i = start; i < Math.min(source.length, start + WIDTH); i++) {
      work.slotsRead++; work.slotsCopied++;
      values.push(source[i]!);
    }
    return leaf(values, projection);
  }
  return branch(build(source, start, capacity / 2, projection), build(source, start + capacity / 2, capacity / 2, projection));
}
function get<T>(node: Node<T>, capacity: number, index: number): T | undefined {
  work.slotsRead++;
  if ("empty" in node) return undefined;
  if ("values" in node) return node.values[index];
  const half = capacity / 2;
  return index < half ? get(node.left, half, index) : get(node.right, half, index - half);
}
function set<T>(node: Node<T>, capacity: number, index: number, value: T, projection: Projection<T>): Node<T> {
  if ("empty" in node) return set(capacity === WIDTH ? { values: [], text: "" }
    : branch({ empty: true, text: "" }, { empty: true, text: "" }), capacity, index, value, projection);
  if ("values" in node) {
    work.slotsRead += node.values.length;
    work.slotsCopied += node.values.length + 1;
    const values = Object.assign(node.values.slice(), { [index]: value });
    return leaf(values, projection);
  }
  work.slotsCopied += 2;
  const half = capacity / 2;
  return index < half ? branch(set(node.left, half, index, value, projection), node.right, node)
    : branch(node.left, set(node.right, half, index - half, value, projection), node);
}
function branch<T>(left: Node<T>, right: Node<T>, previous?: Node<T>): Node<T> {
  work.slotsRead += 2; work.slotsCopied++;
  const text = previous && "left" in previous && previous.left.text === left.text && previous.right.text === right.text
    ? previous.text : left.text + right.text;
  const uniformKey = "empty" in left ? right.uniformKey : "empty" in right || left.uniformKey === right.uniformKey
    ? left.uniformKey : undefined;
  return { left, right, text, uniformKey, hasMatch: left.hasMatch === true || right.hasMatch === true };
}
function leaf<T>(values: T[], { textOf, keyOf, matches }: Projection<T>): Node<T> {
  let text = "";
  let uniformKey = values.length ? keyOf?.(values[0]!) : undefined;
  let hasMatch = false;
  if (textOf || keyOf || matches) {
    for (const value of values) {
      work.slotsRead++;
      text += textOf?.(value) ?? "";
      if (!hasMatch && matches?.(value)) hasMatch = true;
      if (uniformKey !== undefined && keyOf?.(value) !== uniformKey) uniformKey = undefined;
    }
  }
  return { values, text, uniformKey, hasMatch };
}
function truncate<T>(node: Node<T>, capacity: number, length: number, projection: Projection<T>): Node<T> {
  work.slotsRead++;
  if (length >= capacity || "empty" in node) return node;
  if (length === 0) return { empty: true, text: "" };
  if ("values" in node) {
    const values = node.values.slice(0, length);
    work.slotsRead += values.length; work.slotsCopied += values.length;
    return leaf(values, projection);
  }
  work.slotsCopied += 2;
  const half = capacity / 2;
  return length <= half ? branch(truncate(node.left, half, length, projection), { empty: true, text: "" }, node)
    : branch(node.left, truncate(node.right, half, length - half, projection), node);
}
const numeric = (key: string | symbol) => typeof key === "string" && /^(0|[1-9]\d*)$/.test(key) ? Number(key) : null;
function view<T>(vector: Vector<T>): T[] {
  const target: T[] = []; target.length = vector.length;
  const result = new Proxy(target, {
    get(array, key, receiver) {
      const index = numeric(key);
      if (index === null) return Reflect.get(array, key, receiver);
      work.slotsRead++;
      return index < vector.length ? get(vector.root, vector.capacity, index) : undefined;
    },
    has(array, key) { const index = numeric(key); return index === null ? Reflect.has(array, key) : index < vector.length; },
    ownKeys() { return [...Array.from({ length: vector.length }, (_, i) => String(i)), "length"]; },
    getOwnPropertyDescriptor(array, key) {
      const index = numeric(key);
      if (index === null) return Reflect.getOwnPropertyDescriptor(array, key);
      work.slotsRead++;
      return index < vector.length ? { value: get(vector.root, vector.capacity, index), writable: false, enumerable: true, configurable: true } : undefined;
    },
    set() { throw new Error("Display snapshots are immutable"); },
    deleteProperty() { throw new Error("Display snapshots are immutable"); },
  });
  vectors.set(result, vector as Vector<unknown>);
  return result;
}
export function primeDisplayArray<T>(source: T[], textOf?: (value: T) => string, keyOf?: (value: T) => string | null, matches?: (value: T) => boolean): void {
  const existing = vectors.get(source);
  if (existing && (!textOf || existing.textOf === textOf) && (!keyOf || existing.keyOf === keyOf)
    && (!matches || existing.matches === matches)) return;
  let capacity = WIDTH;
  while (capacity < source.length) capacity *= 2;
  vectors.set(source, { root: build(source, 0, capacity, { textOf, keyOf, matches }), capacity, length: source.length, textOf, keyOf, matches } as Vector<unknown>);
}
export function updateDisplayArray<T>(source: T[], index: number, value: T, length = source.length): T[] {
  primeDisplayArray(source);
  const vector = vectors.get(source)! as Vector<T>;
  let { root, capacity } = vector;
  while (capacity <= index) {
    work.slotsCopied++;
    root = branch(root, { empty: true, text: "" }); capacity *= 2;
  }
  return view({ ...vector, root: set(root, capacity, index, value, vector), capacity, length });
}
export function truncateDisplayArray<T>(source: T[], length: number): T[] {
  primeDisplayArray(source);
  const vector = vectors.get(source)! as Vector<T>;
  return view({ ...vector, root: truncate(vector.root, vector.capacity, length, vector), length });
}

export function displayArrayText<T>(source: T[]): string {
  work.slotsRead++;
  return vectors.get(source)!.root.text;
}

export function displayArrayUniformKey<T>(source: T[]): string | null | undefined {
  return vectors.get(source)?.root.uniformKey;
}

export function displayArrayHasMatch<T>(source: T[], matches: (value: T) => boolean): boolean {
  const vector = vectors.get(source);
  return vector?.matches === matches ? vector.root.hasMatch === true : source.some(matches);
}
