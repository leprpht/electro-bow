import { mark } from "./profile";
import { flushSync } from "react-dom";
import { hasNativeBridge } from "./juce";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
import "./styles.css";

mark("application-entry");
const root = createRoot(document.getElementById("root")!);
mark("root-created");
const app = (
  <StrictMode>
    <App />
  </StrictMode>
);
// Start the native subscription and request during module entry. This first
// commit contains no controls. The synchronized panel renders asynchronously.
if (hasNativeBridge()) flushSync(() => root.render(app));
else root.render(app);
