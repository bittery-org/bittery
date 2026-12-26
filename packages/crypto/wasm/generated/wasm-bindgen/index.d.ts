/* tslint:disable */
/* eslint-disable */

export class WebClientRuntime {
  private constructor();
  free(): void;
  [Symbol.dispose](): void;
  cancel(request_id: string): void;
  close(): Promise<void>;
  installLocalDatabases(databases: any): void;
  observe_json(
    observation_id: string,
    request_json: string,
    callback: Function,
  ): void;
  open(): Promise<void>;
  /**
   * `source` is the file that comes along, and without one the answer may put a file into `target`.
   */
  request_json(
    request_id: string,
    request_json: string,
    source: any | null | undefined,
    target: any,
  ): Promise<string>;
  unobserve(observation_id: string): void;
  static withConfiguredHost(
    replica_invoke: Function,
    platform_storage_invoke: Function,
    http_invoke: Function,
    http_cancel: Function,
    object_storage: any,
    client_id: string,
    platform: string,
    version: string,
    client_tab?: string | null,
  ): WebClientRuntime;
}

/**
 * Opens what a share link carries, or answers with nothing. The page of a link calls this without a
 * Runtime, because whoever opens one has no Account.
 */
export function openSharedItem(
  share_key: string,
  encrypted_item_data: string,
  encryption_iv: string,
): string | undefined;

export type InitInput =
  RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
  readonly memory: WebAssembly.Memory;
  readonly __wbg_webclientruntime_free: (a: number, b: number) => void;
  readonly openSharedItem: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: number,
  ) => [number, number];
  readonly webclientruntime_cancel: (a: number, b: number, c: number) => void;
  readonly webclientruntime_close: (a: number) => any;
  readonly webclientruntime_installLocalDatabases: (a: number, b: any) => void;
  readonly webclientruntime_observe_json: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: any,
  ) => [number, number];
  readonly webclientruntime_open: (a: number) => any;
  readonly webclientruntime_request_json: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: number,
    g: any,
  ) => any;
  readonly webclientruntime_unobserve: (
    a: number,
    b: number,
    c: number,
  ) => void;
  readonly webclientruntime_withConfiguredHost: (
    a: any,
    b: any,
    c: any,
    d: any,
    e: any,
    f: number,
    g: number,
    h: number,
    i: number,
    j: number,
    k: number,
    l: number,
    m: number,
  ) => [number, number, number];
  readonly wasm_bindgen___convert__closures_____invoke___core_6a51abefd5362b2___option__Option_js_sys___Uint8Array___core_6a51abefd5362b2___result__Result_____wasm_bindgen___JsError___true_: (
    a: number,
    b: number,
    c: number,
  ) => [number, number];
  readonly wasm_bindgen___convert__closures_____invoke___js_sys___Function_fn_wasm_bindgen___JsValue_____wasm_bindgen___sys__Undefined___js_sys___Function_fn_wasm_bindgen___JsValue_____wasm_bindgen___sys__Undefined_______true_: (
    a: number,
    b: number,
    c: any,
    d: any,
  ) => void;
  readonly wasm_bindgen___convert__closures_____invoke___js_sys___Uint8Array__core_6a51abefd5362b2___result__Result_____wasm_bindgen___JsError___true_: (
    a: number,
    b: number,
    c: any,
  ) => [number, number];
  readonly wasm_bindgen___convert__closures_____invoke___js_sys___Uint8Array__core_6a51abefd5362b2___result__Result_____wasm_bindgen___JsError___true__12: (
    a: number,
    b: number,
    c: any,
  ) => [number, number];
  readonly wasm_bindgen___convert__closures_____invoke___wasm_bindgen___JsValue__core_6a51abefd5362b2___result__Result_____wasm_bindgen___JsError___true_: (
    a: number,
    b: number,
    c: any,
  ) => [number, number];
  readonly __wbindgen_malloc: (a: number, b: number) => number;
  readonly __wbindgen_realloc: (
    a: number,
    b: number,
    c: number,
    d: number,
  ) => number;
  readonly __wbindgen_free: (a: number, b: number, c: number) => void;
  readonly __wbindgen_exn_store: (a: number) => void;
  readonly __externref_table_alloc: () => number;
  readonly __wbindgen_externrefs: WebAssembly.Table;
  readonly __wbindgen_destroy_closure: (a: number, b: number) => void;
  readonly __externref_table_dealloc: (a: number) => void;
  readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(
  module: { module: SyncInitInput } | SyncInitInput,
): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init(
  module_or_path:
    | { module_or_path: InitInput | Promise<InitInput> }
    | InitInput
    | Promise<InitInput>,
): Promise<InitOutput>;
