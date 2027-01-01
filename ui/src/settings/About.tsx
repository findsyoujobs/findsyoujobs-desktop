import type { Ready } from "../shell";
import { Wordmark } from "../Wordmark";
import { Card, Row } from "./Card";
import { foot, rowName } from "./controls";

export function About({ shell: { t, info, system } }: { shell: Ready }) {
  const chip = system === "macos" && info.arch === "aarch64" ? "Apple silicon" : info.arch;
  return (
    <div>
      <Card>
        <Row icon="info" accent title={<Wordmark />} line={`${t(`about.build.${info.build}`)} ${t(`about.system.${system}`, { chip })}`}>
          <p className={rowName}>{t("about.version", { version: info.version })}</p>
        </Row>
        <Row icon="doc" title={t("about.licence")} line={t("about.licence_name")} />
        <Row icon="people" title={t("about.sources")} line={`${t("about.fonts")} ${t("about.data")}`} />
      </Card>
      <p className={`px-0.5 pt-2 ${foot}`}>{t("about.no_server")}</p>
    </div>
  );
}
