import { type CSSProperties, useState } from "react";

/** "working for 6s", which the page's style counts on, so no timer runs. `words` has a line break where the seconds go. */
export function Working({ words, since }: { words: string; since: number }) {
  const [delay] = useState(() => `${(since - Date.now()) / 1000}s`);
  const [before, after] = words.split("\n");
  return (
    <span>
      {before}
      <span className="seconds" style={{ "--since": delay } as CSSProperties} />
      {after}
    </span>
  );
}
