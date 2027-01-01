import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { startActivity } from "./activity/store";
import { App } from "./App";
import { startApplicant } from "./applicant/store";
import { startApplications } from "./applications/tracker";
import { startChats } from "./casey/chats";
import { startDiscover } from "./discover/store";
import { startLive } from "./live/store";
import { startChrome } from "./onboarding/chrome";
import { startOnboarding } from "./onboarding/store";
import { startResume } from "./resume/resume";
import { startReferrals } from "./referrals/store";
import { quietScrollBars } from "./scrollBars";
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
quietScrollBars();
const usage = startUsage();
const models = startModels(usage.refresh);
const resume = startResume();
const wanted = startWanted(() => discover.refresh());
const chrome = startChrome();
const applicant = startApplicant();
const live = startLive();
const discover = startDiscover(() => applications.refresh());
const applications = startApplications(discover.refresh);
const shell = startShell(() => {
  wanted.open();
  discover.refresh();
});
const mailbox = startMailbox(applications.refresh);
createRoot(root).render(
  <StrictMode>
    <App
      store={shell}
      activity={startActivity()}
      onboarding={startOnboarding(models, resume, wanted, chrome, mailbox, applicant, discover)}
      chrome={chrome}
      discover={discover}
      applicant={applicant}
      applications={applications}
      live={live}
      resume={resume}
      models={models}
      wanted={wanted}
      mailbox={mailbox}
      usage={usage}
      referrals={startReferrals(() => {
        applications.refresh();
        discover.refresh();
      }, live.open)}
      chats={startChats()}
    />
  </StrictMode>,
);
