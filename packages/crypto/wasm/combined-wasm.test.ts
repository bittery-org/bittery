import { readFile } from "node:fs/promises";
import { expect, test } from "bun:test";
import {
  generateUuid,
  uniffiInitAsync,
  validateSecretKey,
} from "./index";

test("the initializer loads the module once", async () => {
  const wasm = await readFile(
    new URL("./generated/wasm-bindgen/index_bg.wasm", import.meta.url),
  );
  const first = uniffiInitAsync({ module_or_path: wasm });
  const second = uniffiInitAsync({ module_or_path: wasm });
  expect(second).toBe(first);
  await first;

  expect(await generateUuid()).toMatch(/^[0-9a-f-]{36}$/);
  expect(await validateSecretKey("not-a-secret-key")).toBe(false);
});
