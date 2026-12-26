import { afterEach, expect, test } from "bun:test";
import { loadRuntimeWasm } from "./runtime";

const realFetch = globalThis.fetch;
afterEach(() => {
  globalThis.fetch = realFetch;
});

test("the WASM is loaded once, and again after a failure", async () => {
  let requests = 0;
  globalThis.fetch = Object.assign(
    (...request: Parameters<typeof fetch>) => {
      requests += 1;
      return requests === 1
        ? Promise.reject(new Error("offline"))
        : realFetch(...request);
    },
    { preconnect: realFetch.preconnect },
  );
  await expect(loadRuntimeWasm()).rejects.toThrow("offline");
  const [first, second] = await Promise.all([
    loadRuntimeWasm(),
    loadRuntimeWasm(),
  ]);
  expect(second.WebClientRuntime).toBe(first.WebClientRuntime);
  expect(typeof first.openSharedItem).toBe("function");
  expect(requests).toBe(2);
});
