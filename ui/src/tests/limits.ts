import { configure } from "@testing-library/dom";

/** Ends a test whose page never shows what it waits for. The library's own limit of 1 s ended tests on a busy Mac that stood still that long. */
configure({ asyncUtilTimeout: 20_000 });
