/**
 * Which messages the G-code worker acts on.
 *
 * A dedicated worker is reachable only through the Worker object of the page
 * that created it, and the messages that page posts arrive with an empty
 * origin. A message that carries any origin other than the worker's own did
 * not come from that page, so the worker ignores it.
 */
export function fromOwnerPage(origin: string, ownOrigin: string): boolean {
  return origin === '' || origin === ownOrigin;
}
