import type { ReactNode } from "react";
import wordmark from "../assets/granular/wordmark.jpg";
import signature from "../assets/granular/signature.jpg";
import * as styles from "../styles/panel.css";

export function InstrumentPanel({ children }: { children: ReactNode }) {
  return (
    <main className={`app-shell ${styles.shell}`} aria-label="Electro-Bow instrument">
      {["tl", "tr", "bl", "br"].map((corner) => (
        <i key={corner} className={`screw ${corner}`} aria-hidden="true" />
      ))}
      <header className="brand">
        <i aria-hidden="true" />
        <h1>
          <img src={wordmark} alt="Electro-Bow" />
        </h1>
        <i aria-hidden="true" />
      </header>
      {children}
      <footer className="signature">
        <i aria-hidden="true" />
        <img src={signature} alt="by Unholy People" />
        <i aria-hidden="true" />
      </footer>
    </main>
  );
}
