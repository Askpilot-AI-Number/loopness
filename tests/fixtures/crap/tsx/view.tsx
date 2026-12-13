// A fixture of loopness: the CC of a TSX file (SC255).
export function Badge(props: { count: number; label?: string }) {
  return props.count > 0 && <span>{props.label ?? "new"}</span>;
}

export const first = <T,>(items: T[]): T | null => (items.length ? items[0] : null);
