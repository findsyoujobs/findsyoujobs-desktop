import * as React from "react";

export function Tracker({ apps }: { apps: { id: string }[] }) {
  const [menu, setMenu] = React.useState<string | null>(null);
  const menuApp = apps.find((a) => a.id === menu);
  React.useEffect(() => {
    if (menu && !menuApp) setMenu(null);
  }, [menu, menuApp]);
  return <button onClick={() => setMenu(apps[0]?.id ?? null)}>{menuApp?.id}</button>;
}
