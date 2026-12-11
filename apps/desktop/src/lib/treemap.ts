// Squarified treemap (Bruls, Huizing, van Wijk): tiles stay close to square, so labels fit.

export interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}

export type Placed<T> = T & Box;

function worst(row: number[], side: number): number {
  const sum = row.reduce((a, b) => a + b, 0);
  const max = Math.max(...row);
  const min = Math.min(...row);
  return Math.max((side * side * max) / (sum * sum), (sum * sum) / (side * side * min));
}

/** Lay `items` out inside `box`. Area is proportional to `value`. Zero values are dropped. */
export function squarify<T extends { value: number }>(items: T[], box: Box): Placed<T>[] {
  const list = items.filter((i) => i.value > 0).sort((a, b) => b.value - a.value);
  const total = list.reduce((a, i) => a + i.value, 0);
  if (!list.length || box.w <= 0 || box.h <= 0 || total <= 0) return [];
  const scale = (box.w * box.h) / total;
  const out: Placed<T>[] = [];
  let { x, y, w, h } = box;
  let i = 0;
  while (i < list.length) {
    const side = Math.min(w, h);
    const row: number[] = [];
    let j = i;
    while (j < list.length) {
      const next = [...row, list[j].value * scale];
      if (row.length && worst(next, side) > worst(row, side)) break;
      row.push(list[j].value * scale);
      j++;
    }
    const sum = row.reduce((a, b) => a + b, 0);
    const thick = sum / side;
    let offset = 0;
    for (let k = 0; k < row.length; k++) {
      const len = row[k] / thick;
      out.push(
        w >= h
          ? { ...list[i + k], x, y: y + offset, w: thick, h: len }
          : { ...list[i + k], x: x + offset, y, w: len, h: thick },
      );
      offset += len;
    }
    if (w >= h) {
      x += thick;
      w -= thick;
    } else {
      y += thick;
      h -= thick;
    }
    i = j;
  }
  return out;
}
