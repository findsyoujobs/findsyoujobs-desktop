import { useEffect, useRef, useState } from "react";

export function UrlBar({ pageUrl }: { pageUrl: string }) {
  const [url, setUrl] = useState("");
  const editingRef = useRef(false);
  useEffect(() => {
    if (pageUrl && !editingRef.current) setUrl(pageUrl);
  }, [pageUrl]);
  return <input value={url} onChange={(e) => setUrl(e.target.value)} />;
}
