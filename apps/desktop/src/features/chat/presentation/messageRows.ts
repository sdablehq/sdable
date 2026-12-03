import { primeDisplayArray, updateDisplayArray, truncateDisplayArray } from "../../projects/history/persistentDisplayArray";
import { directoryChange } from "./messageDirectory";

export class MessageRows<T> {
  private ids: readonly string[] | null = null;
  private scope: string | null = null;
  private rows: T[] = [];
  update(ids: readonly string[], scope: string, build: (id: string) => T): readonly T[] {
    if (this.ids === ids && this.scope === scope) return this.rows;
    const change = this.ids && this.scope === scope ? directoryChange(this.ids, ids) : null;
    let rows = change === null ? [] : this.rows;
    primeDisplayArray(rows);
    if (change && rows.length > change.from) rows = truncateDisplayArray(rows, change.from);
    for (let position = change?.from ?? 0; position < ids.length; position++) {
      const id = ids[position]!;
      const oldPosition = change?.positions.get(id);
      const row = oldPosition === undefined ? build(id) : this.rows[oldPosition]!;
      rows = updateDisplayArray(rows, position, row, position + 1);
    }
    this.ids = ids; this.scope = scope; this.rows = rows;
    return rows;
  }
}
