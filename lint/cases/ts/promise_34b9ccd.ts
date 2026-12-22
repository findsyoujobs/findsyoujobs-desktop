export function start(promise: Promise<void>): Promise<void> {
  promise.catch(() => {});
  return promise;
}
