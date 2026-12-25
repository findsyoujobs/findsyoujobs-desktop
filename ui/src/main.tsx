import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { startApplications } from "./applications/tracker";
import { startDiscover } from "./discover/store";
import { startOnboarding } from "./onboarding/store";
import { startResume } from "./resume/resume";
import { startModels } from "./settings/models";
import { startShell } from "./shell";
import { startWanted } from "./wanted/store";
import "./index.css";

const root = document.getElementById("root");
if (!root) {
  throw new Error("ui/index.html has no element with the id root");
}
const models = startModels();
const wanted = startWanted();
createRoot(root).render(
  <StrictMode>
    <App
      store={startShell()}
      onboarding={startOnboarding(models, wanted)}
      discover={startDiscover()}
      applications={startApplications()}
      resume={startResume()}
      models={models}
      wanted={wanted}
    />
  </StrictMode>,
);
