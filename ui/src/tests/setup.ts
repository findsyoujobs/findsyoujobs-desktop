import { configure } from "@testing-library/dom";
import { vi } from "vitest";

/** The end of a wait that hangs. Vitest has no setting for it: https://vitest.dev/api/vi.html#vi-waitfor */
const WAIT_MS = 10_000;

const { waitFor } = vi;
vi.waitFor = (check, options = WAIT_MS) => waitFor(check, options);
configure({ asyncUtilTimeout: WAIT_MS });

vi.setSystemTime(Date.UTC(2026, 11, 31, 10));
