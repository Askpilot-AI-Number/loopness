// A fixture of loopness: the CC and the coverage of each function (SC255, SC256).
export function grade(score: number): string {
  if (score >= 90) {
    return "A";
  } else if (score >= 80) {
    return "B";
  }
  return "C";
}

export function total(items: Array<{ price?: number } | null>): number {
  const price = (item: { price?: number }) => item.price ?? 0;
  let sum = 0;
  for (const item of items) {
    if (item) sum += price(item);
  }
  return sum;
}

export class Cart {
  add(item: object | null, count: number): number {
    while (count > 0 && item) {
      count -= 1;
    }
    return count;
  }

  kind(value: number): string {
    switch (value) {
      case 1:
        return "one";
      case 2:
        return "two";
      default:
        return "many";
    }
  }
}

export const double = (n: number): number => (n ? n * 2 : 0);

export function unused(flag: boolean): number {
  return flag || false ? 1 : 0;
}
