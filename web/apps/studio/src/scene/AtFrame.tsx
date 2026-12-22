/**
 * `AtFrame` for the studio: `@vitavision/three-react`'s, mounted anew whenever its frame is another
 * object. Every edit that moves something bakes, and every bake builds a new frame tree. React Three
 * Fiber's portal (9.8.1) given another container mounts its content into the *previous* one, so
 * without the key a moved cell loses everything but its robot. Import `AtFrame` from here; it goes
 * when lab-ui's own is keyed.
 */

import { type AtFrameProps, AtFrame as Portal, useFrameTree } from "@vitavision/three-react";

export function AtFrame({ name, children }: AtFrameProps) {
  return (
    <Portal key={useFrameTree().frame(name)?.uuid} name={name}>
      {children}
    </Portal>
  );
}
