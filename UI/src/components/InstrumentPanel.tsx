import { useEffect, useRef, type ReactNode } from "react";
import * as styles from "../styles/panel.css";

const corners = [
  "top-[2.4%] left-[2.6%] compact:top-2 compact:left-2",
  "top-[2.4%] right-[2.6%] compact:top-2 compact:right-2",
  "bottom-[2.4%] left-[2.6%] compact:bottom-2 compact:left-2",
  "bottom-[2.4%] right-[2.6%] compact:bottom-2 compact:right-2",
];

/** Tailwind places the three control banks and the screen-printed branding.
 * Vanilla Extract supplies their shared metal finish and scalable hardware. */
export function InstrumentPanel({ children }: { children: ReactNode }) {
  const shell = useRef<HTMLElement>(null);
  useEffect(() => {
    // Listen at the document because Tab can enter the panel from the browser
    // or host. Shift alone must leave a pointer's fine-adjustment gesture alone.
    function keyboard(event: KeyboardEvent) {
      if (shell.current && !["Shift", "Control", "Alt", "Meta"].includes(event.key))
        delete shell.current.dataset.pointerFocus;
    }
    document.addEventListener("keydown", keyboard, true);
    return () => document.removeEventListener("keydown", keyboard, true);
  }, []);
  return (
    <main
      ref={shell}
      className={`app-shell relative isolate flex flex-col select-none compact:px-3 compact:py-4 ${styles.shell}`}
      aria-label="Electro-Bow instrument"
      // Programmatic focus on a range can match :focus-visible even during a drag.
      onPointerDownCapture={(event) => {
        event.currentTarget.dataset.pointerFocus = "";
      }}
    >
      {corners.map((corner) => (
        <i
          key={corner}
          className={`pointer-events-none absolute ${styles.screw} ${corner}`}
          aria-hidden="true"
        />
      ))}
      <header className="mx-auto flex h-[8.8%] w-[56%] shrink-0 items-center justify-center gap-[3cqw] compact:h-auto compact:w-4/5 compact:pb-5">
        <i className={`flex-1 ${styles.rule}`} aria-hidden="true" />
        <h1 className={`relative whitespace-nowrap ${styles.wordmark}`}>
          <span role="img" aria-label="Electro-Bow">
            Electro-Bow
          </span>
          <svg
            className={`pointer-events-none absolute -bottom-[.17em] left-[16%] h-[.28em] w-4/5 ${styles.flourish}`}
            aria-hidden="true"
            viewBox="0 0 240 12"
            preserveAspectRatio="none"
          >
            <path d="M0 12 Q76 -7 240 3 Q83 0 0 12Z" fill="currentColor" />
          </svg>
        </h1>
        <i className={`flex-1 ${styles.rule}`} aria-hidden="true" />
      </header>
      {children}
      <footer className="mx-[9%] flex h-[5.7%] shrink-0 items-center justify-center gap-[2cqw] compact:mt-3 compact:h-6">
        <i className={`flex-1 ${styles.rule}`} aria-hidden="true" />
        <span className={styles.signature} role="img" aria-label="by Unholy People">
          by Unholy People
        </span>
        <i className={`flex-1 ${styles.rule}`} aria-hidden="true" />
      </footer>
    </main>
  );
}
