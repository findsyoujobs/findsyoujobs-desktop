import { sendReady } from "./ready";

export function App() {
  return <main ref={sendReady} className="h-screen" />;
}
