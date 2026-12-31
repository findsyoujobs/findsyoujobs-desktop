import { Failure } from "../Failure";
import { Promises } from "../referrals/Off";
import type { ReferralsState, ReferralsStore } from "../referrals/store";
import { Card } from "../settings/Card";
import { Account } from "../settings/Referrals";
import type { Ready } from "../shell";

type Props = { shell: Ready; store: ReferralsStore; people: ReferralsState["people"] };

/** The account on the site where the app asks for referrals, or what a candidate agrees to before they connect one. */
export function PeopleBody({ shell, store, people }: Props) {
  const { t } = shell;
  if (people.phase === "loading") return <div aria-busy="true" className="h-[180px] rounded-xl bg-fill" />;
  if (people.phase === "unopened") return <Failure t={t} title={t("referrals.unopened")} error={people.error} again={t("failed.retry")} retry={store.refresh} />;
  const { account } = people.list;
  if (account.state === "off") return <Promises shell={shell} account={account} wayOut={t("onboarding.people.way_out")} />;
  return (
    <Card>
      <Account shell={shell} store={store} account={account} />
    </Card>
  );
}
