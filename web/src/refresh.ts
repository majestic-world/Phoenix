// Collapse overlapping invalidations without dropping the final change.
export function coalesce(load: () => Promise<void>, fail: (reason: unknown) => void) {
  let active: Promise<void> | undefined,
    dirty = false;
  async function drain() {
    try {
      while (dirty) {
        dirty = false;
        try {
          await load();
        } catch (e) {
          fail(e);
        }
      }
    } finally {
      active = undefined;
    }
  }
  return () => {
    dirty = true;
    return (active ??= drain());
  };
}
