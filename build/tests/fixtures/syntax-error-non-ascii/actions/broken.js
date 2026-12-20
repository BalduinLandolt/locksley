/** Naïve, ✓. */
export function ok(_) {}

export function broken({ el }) {
  const label = "naïve ✓ 🙂"; el.focus(;
}
