// A fixture of loopness: the CC of a JavaScript file (SC255).
export function grade(score) {
  if (score >= 90) {
    return "A";
  } else if (score >= 80) {
    return "B";
  }
  return "C";
}

export const handlers = {
  save: function (value) {
    return value || null;
  },
};

export class Store {
  load(key) {
    try {
      return this.cache[key] ?? null;
    } catch {
      return null;
    }
  }
}

export function each(items) {
  return items.map((item) => (item ? 1 : 0));
}
