// Coalesce requests for the next read. Its callers must not wait for later invalidations.
export function coalesce(load: () => Promise<void>, fail: (reason: unknown) => void) {
  let active = Promise.resolve();
  let next: Promise<void> | undefined;
  return () => {
    if (!next) {
      next = active.then(() => {
        next = undefined;
        return load().catch(fail);
      });
      active = next;
    }
    return next;
  };
}
