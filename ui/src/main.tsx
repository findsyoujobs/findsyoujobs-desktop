import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { startApplications } from "./applications/tracker";
import { startDiscover } from "./discover/store";
import { startOnboarding } from "./onboarding/store";
import { startResume } from "./resume/resume";
import { startMailbox } from "./settings/mail";
import { startModels } from "./settings/models";
import { startShell } from "./shell";
import { startUsage } from "./usage/store";
import { startWanted } from "./wanted/store";
import "./index.css";

const root = document.getElementById("root");
if (!root) {
  throw new Error("ui/index.html has no element with the id root");
}
const usage = startUsage();
const models = startModels(usage.refresh);
const wanted = startWanted();
const applications = startApplications();
createRoot(root).render(
  <StrictMode>
    <App
      store={startShell()}
      onboarding={startOnboarding(models, wanted)}
      discover={startDiscover()}
      applications={applications}
      resume={startResume()}
      models={models}
      wanted={wanted}
      mailbox={startMailbox(applications.refresh)}
      usage={usage}
    />
  </StrictMode>,
);
