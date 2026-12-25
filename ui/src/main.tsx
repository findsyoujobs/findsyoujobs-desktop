import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { startApplications } from "./applications/tracker";
import { startDiscover } from "./discover/store";
import { startResume } from "./resume/resume";
import { startModels } from "./settings/models";
import { startShell } from "./shell";
import "./index.css";

const root = document.getElementById("root");
if (!root) {
  throw new Error("ui/index.html has no element with the id root");
}
createRoot(root).render(
  <StrictMode>
    <App store={startShell()} discover={startDiscover()} applications={startApplications()} resume={startResume()} models={startModels()} />
  </StrictMode>,
);
