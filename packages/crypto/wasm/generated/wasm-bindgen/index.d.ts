/* tslint:disable */
/* eslint-disable */

export class RustCallStatus {
  free(): void;
  [Symbol.dispose](): void;
  constructor();
  code: number;
  get errorBuf(): Uint8Array | undefined;
  set errorBuf(value: Uint8Array | number[] | null | undefined);
}

export class WebClientRuntime {
  private constructor();
  free(): void;
  [Symbol.dispose](): void;
  beginVaultImageAcceptance(
    account_id: string,
    operation_id: string,
  ): Promise<void>;
  begin_vault_export_output(observation_id: string): string;
  cancel(request_id: string): void;
  close(): Promise<void>;
  endVaultImageAcceptance(
    account_id: string,
    operation_id: string,
  ): Promise<void>;
  finish_vault_export_output(
    observation_id: string,
    output_lease_id: string,
  ): void;
  static normalizeAccountEmail(input: string): string;
  observe_json(
    observation_id: string,
    request_json: string,
    callback: Function,
    control_callback?: Function | null,
  ): void;
  open(): Promise<void>;
  prepareVaultImageForOperation(
    runtime_incarnation: string,
    account_id: string,
    operation_id: string,
    vault_id: string,
    capability_id: string,
    content_type: string,
    byte_length: bigint,
  ): Promise<string>;
  request_json(request_id: string, request_json: string): Promise<string>;
  setRecoveryExecutor(invoke: Function, cancel: Function): void;
  unobserve(observation_id: string): void;
  static withConfiguredAttachmentMovePreparation(
    replica_invoke: Function,
    platform_storage_invoke: Function,
    http_invoke: Function,
    http_cancel: Function,
    artifact_executor: any,
    binary_executor: any,
    lease_executor: any,
    client_id: string,
    platform: string,
    version: string,
    lifecycle_error: Function,
    download_sink_executor: any,
    upload_source_executor: any,
    take_upload_source_binary: Function,
    vault_image_artifact_executor: any,
    vault_image_source_executor: any,
    runtime_incarnation: string,
  ): WebClientRuntime;
}

export function ubrn_ffi_bittery_crypto_api_rust_future_cancel_f32(
  handle: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_cancel_f64(
  handle: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_cancel_i16(
  handle: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_cancel_i32(
  handle: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_cancel_i64(
  handle: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_cancel_i8(
  handle: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_cancel_rust_buffer(
  handle: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_cancel_u16(
  handle: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_cancel_u32(
  handle: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_cancel_u64(
  handle: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_cancel_u8(
  handle: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_cancel_void(
  handle: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_complete_f32(
  handle: bigint,
  f_status_: RustCallStatus,
): number;

export function ubrn_ffi_bittery_crypto_api_rust_future_complete_f64(
  handle: bigint,
  f_status_: RustCallStatus,
): number;

export function ubrn_ffi_bittery_crypto_api_rust_future_complete_i16(
  handle: bigint,
  f_status_: RustCallStatus,
): number;

export function ubrn_ffi_bittery_crypto_api_rust_future_complete_i32(
  handle: bigint,
  f_status_: RustCallStatus,
): number;

export function ubrn_ffi_bittery_crypto_api_rust_future_complete_i64(
  handle: bigint,
  f_status_: RustCallStatus,
): bigint;

export function ubrn_ffi_bittery_crypto_api_rust_future_complete_i8(
  handle: bigint,
  f_status_: RustCallStatus,
): number;

export function ubrn_ffi_bittery_crypto_api_rust_future_complete_rust_buffer(
  handle: bigint,
  f_status_: RustCallStatus,
): Uint8Array;

export function ubrn_ffi_bittery_crypto_api_rust_future_complete_u16(
  handle: bigint,
  f_status_: RustCallStatus,
): number;

export function ubrn_ffi_bittery_crypto_api_rust_future_complete_u32(
  handle: bigint,
  f_status_: RustCallStatus,
): number;

export function ubrn_ffi_bittery_crypto_api_rust_future_complete_u64(
  handle: bigint,
  f_status_: RustCallStatus,
): bigint;

export function ubrn_ffi_bittery_crypto_api_rust_future_complete_u8(
  handle: bigint,
  f_status_: RustCallStatus,
): number;

export function ubrn_ffi_bittery_crypto_api_rust_future_complete_void(
  handle: bigint,
  f_status_: RustCallStatus,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_free_f32(
  handle: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_free_f64(
  handle: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_free_i16(
  handle: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_free_i32(
  handle: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_free_i64(
  handle: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_free_i8(
  handle: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_free_rust_buffer(
  handle: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_free_u16(
  handle: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_free_u32(
  handle: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_free_u64(
  handle: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_free_u8(
  handle: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_free_void(
  handle: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_poll_f32(
  handle: bigint,
  callback: any,
  callback_data: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_poll_f64(
  handle: bigint,
  callback: any,
  callback_data: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_poll_i16(
  handle: bigint,
  callback: any,
  callback_data: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_poll_i32(
  handle: bigint,
  callback: any,
  callback_data: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_poll_i64(
  handle: bigint,
  callback: any,
  callback_data: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_poll_i8(
  handle: bigint,
  callback: any,
  callback_data: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_poll_rust_buffer(
  handle: bigint,
  callback: any,
  callback_data: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_poll_u16(
  handle: bigint,
  callback: any,
  callback_data: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_poll_u32(
  handle: bigint,
  callback: any,
  callback_data: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_poll_u64(
  handle: bigint,
  callback: any,
  callback_data: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_poll_u8(
  handle: bigint,
  callback: any,
  callback_data: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_rust_future_poll_void(
  handle: bigint,
  callback: any,
  callback_data: bigint,
): void;

export function ubrn_ffi_bittery_crypto_api_uniffi_contract_version(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_constructor_srpclient_new(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_constructor_srpserver_new(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_build_passkey_attestation_object(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_clone_key(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_decrypt(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_decrypt_many(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_decrypt_master_key(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_decrypt_rsa_wrapped_key(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_derive_client_session(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_derive_keys(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_derive_keys_from_master_key(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_derive_master_key(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_derive_srp_password(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_destroy_key(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_encrypt(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_encrypt_master_key(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_encrypt_vault_key_for_member(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_encrypt_vault_key_with_muk(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_export_key(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_generate_client_ephemeral(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_generate_encryption_key(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_generate_passkey_credential_id(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_generate_passkey_keypair(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_generate_recovery_key(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_generate_rsa_key_pair(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_generate_secret_key(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_generate_srp_registration(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_generate_totp(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_generate_totp_at(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_generate_uuid(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_import_key(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_initialize(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_re_encrypt_item(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_rewrap_attachment_key(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_rsa_decrypt(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_rsa_encrypt(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_sign_passkey_assertion(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_unwrap_key(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_validate_recovery_key(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_validate_secret_key(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_verify_server_session(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_func_wrap_key(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_method_srpclient_derive_safe_private_key(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_method_srpclient_derive_verifier(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_method_srpclient_generate_salt(): number;

export function ubrn_uniffi_bittery_crypto_api_checksum_method_srpserver_generate_ephemeral(): number;

export function ubrn_uniffi_bittery_crypto_api_fn_clone_keyhandle(
  handle: bigint,
  f_status_: RustCallStatus,
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_clone_srpclient(
  handle: bigint,
  f_status_: RustCallStatus,
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_clone_srpserver(
  handle: bigint,
  f_status_: RustCallStatus,
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_constructor_srpclient_new(
  f_status_: RustCallStatus,
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_constructor_srpserver_new(
  f_status_: RustCallStatus,
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_free_keyhandle(
  handle: bigint,
  f_status_: RustCallStatus,
): void;

export function ubrn_uniffi_bittery_crypto_api_fn_free_srpclient(
  handle: bigint,
  f_status_: RustCallStatus,
): void;

export function ubrn_uniffi_bittery_crypto_api_fn_free_srpserver(
  handle: bigint,
  f_status_: RustCallStatus,
): void;

export function ubrn_uniffi_bittery_crypto_api_fn_func_build_passkey_attestation_object(
  rp_id: Uint8Array | number[],
  credential_id_base64: Uint8Array | number[],
  cose_public_key_base64: Uint8Array | number[],
  sign_count: number,
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_clone_key(
  key: bigint,
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_decrypt(
  data: Uint8Array | number[],
  key: bigint,
  context: Uint8Array | number[],
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_decrypt_many(
  requests: Uint8Array | number[],
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_decrypt_master_key(
  data: Uint8Array | number[],
  recovery_key: Uint8Array | number[],
  email: Uint8Array | number[],
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_decrypt_rsa_wrapped_key(
  ciphertext: Uint8Array | number[],
  encrypted_private_key: Uint8Array | number[],
  private_key_wrapping_key: bigint,
  private_key_context: Uint8Array | number[],
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_derive_client_session(
  client_ephemeral_secret: Uint8Array | number[],
  challenge: Uint8Array | number[],
  password: Uint8Array | number[],
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_derive_keys(
  account_password: Uint8Array | number[],
  secret_key: Uint8Array | number[],
  email: Uint8Array | number[],
  profile: Uint8Array | number[],
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_derive_keys_from_master_key(
  master_key: bigint,
  email: Uint8Array | number[],
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_derive_master_key(
  account_password: Uint8Array | number[],
  secret_key: Uint8Array | number[],
  email: Uint8Array | number[],
  profile: Uint8Array | number[],
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_derive_srp_password(
  auth_key: bigint,
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_destroy_key(
  key: bigint,
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_encrypt(
  plaintext: Uint8Array | number[],
  key: bigint,
  context: Uint8Array | number[],
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_encrypt_master_key(
  master_key: bigint,
  recovery_key: Uint8Array | number[],
  email: Uint8Array | number[],
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_encrypt_vault_key_for_member(
  vault_key: bigint,
  member_public_key_pem: Uint8Array | number[],
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_encrypt_vault_key_with_muk(
  vault_key: bigint,
  master_unlock_key: bigint,
  vault_id: Uint8Array | number[],
  user_id: Uint8Array | number[],
  key_version: bigint,
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_export_key(
  key: bigint,
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_generate_client_ephemeral(): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_generate_encryption_key(): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_generate_passkey_credential_id(): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_generate_passkey_keypair(): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_generate_recovery_key(): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_generate_rsa_key_pair(): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_generate_secret_key(): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_generate_srp_registration(
  password: Uint8Array | number[],
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_generate_totp(
  secret: Uint8Array | number[],
  algorithm: Uint8Array | number[],
  digits: number,
  period: bigint,
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_generate_totp_at(
  secret: Uint8Array | number[],
  algorithm: Uint8Array | number[],
  digits: number,
  period: bigint,
  timestamp: bigint,
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_generate_uuid(): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_import_key(
  key: Uint8Array | number[],
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_initialize(): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_re_encrypt_item(
  item: Uint8Array | number[],
  old_vault_key: bigint,
  new_vault_key: bigint,
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_rewrap_attachment_key(
  encrypted_attachment_key: Uint8Array | number[],
  old_vault_key: bigint,
  new_vault_key: bigint,
  old_context: Uint8Array | number[],
  new_context: Uint8Array | number[],
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_rsa_decrypt(
  ciphertext: Uint8Array | number[],
  private_key_pem: Uint8Array | number[],
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_rsa_encrypt(
  plaintext: Uint8Array | number[],
  public_key_pem: Uint8Array | number[],
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_sign_passkey_assertion(
  private_key_base64: Uint8Array | number[],
  rp_id: Uint8Array | number[],
  client_data_hash_base64: Uint8Array | number[],
  sign_count: number,
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_unwrap_key(
  data: Uint8Array | number[],
  wrapping_key: bigint,
  context: Uint8Array | number[],
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_validate_recovery_key(
  recovery_key: Uint8Array | number[],
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_validate_secret_key(
  secret_key: Uint8Array | number[],
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_verify_server_session(
  client_public_ephemeral: Uint8Array | number[],
  session: Uint8Array | number[],
  server_session_proof: Uint8Array | number[],
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_func_wrap_key(
  key: bigint,
  wrapping_key: bigint,
  context: Uint8Array | number[],
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_method_srpclient_derive_safe_private_key(
  ptr: bigint,
  salt: Uint8Array | number[],
  password: Uint8Array | number[],
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_method_srpclient_derive_verifier(
  ptr: bigint,
  private_key: Uint8Array | number[],
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_method_srpclient_generate_salt(
  ptr: bigint,
): bigint;

export function ubrn_uniffi_bittery_crypto_api_fn_method_srpserver_generate_ephemeral(
  ptr: bigint,
  verifier: Uint8Array | number[],
): bigint;

export type InitInput =
  RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
  readonly memory: WebAssembly.Memory;
  readonly uniffi_bittery_crypto_api_fn_clone_keyhandle: (
    a: bigint,
    b: number,
  ) => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_derive_srp_password: (
    a: bigint,
  ) => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_destroy_key: (a: bigint) => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_encrypt: (
    a: number,
    b: bigint,
    c: number,
  ) => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_generate_rsa_key_pair: () => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_generate_secret_key: () => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_generate_srp_registration: (
    a: number,
  ) => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_generate_totp: (
    a: number,
    b: number,
    c: number,
    d: bigint,
  ) => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_generate_totp_at: (
    a: number,
    b: number,
    c: number,
    d: bigint,
    e: bigint,
  ) => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_generate_uuid: () => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_import_key: (a: number) => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_initialize: () => bigint;
  readonly uniffi_bittery_crypto_api_fn_free_keyhandle: (
    a: bigint,
    b: number,
  ) => void;
  readonly uniffi_bittery_crypto_api_fn_func_encrypt_master_key: (
    a: bigint,
    b: number,
    c: number,
  ) => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_encrypt_vault_key_for_member: (
    a: bigint,
    b: number,
  ) => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_encrypt_vault_key_with_muk: (
    a: bigint,
    b: bigint,
    c: number,
    d: number,
    e: bigint,
  ) => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_export_key: (a: bigint) => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_generate_client_ephemeral: () => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_generate_encryption_key: () => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_generate_passkey_credential_id: () => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_generate_passkey_keypair: () => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_generate_recovery_key: () => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_re_encrypt_item: (
    a: number,
    b: bigint,
    c: bigint,
  ) => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_rewrap_attachment_key: (
    a: number,
    b: bigint,
    c: bigint,
    d: number,
    e: number,
  ) => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_rsa_decrypt: (
    a: number,
    b: number,
  ) => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_rsa_encrypt: (
    a: number,
    b: number,
  ) => bigint;
  readonly ffi_bittery_crypto_api_rust_future_free_u8: (a: bigint) => void;
  readonly ffi_bittery_crypto_api_rust_future_complete_u8: (
    a: bigint,
    b: number,
  ) => number;
  readonly ffi_bittery_crypto_api_rust_future_poll_i8: (
    a: bigint,
    b: number,
    c: bigint,
  ) => void;
  readonly ffi_bittery_crypto_api_rust_future_cancel_i8: (a: bigint) => void;
  readonly ffi_bittery_crypto_api_rust_future_free_i8: (a: bigint) => void;
  readonly ffi_bittery_crypto_api_rust_future_complete_i8: (
    a: bigint,
    b: number,
  ) => number;
  readonly ffi_bittery_crypto_api_rust_future_poll_u16: (
    a: bigint,
    b: number,
    c: bigint,
  ) => void;
  readonly ffi_bittery_crypto_api_rust_future_cancel_u16: (a: bigint) => void;
  readonly ffi_bittery_crypto_api_rust_future_free_u16: (a: bigint) => void;
  readonly uniffi_bittery_crypto_api_fn_func_sign_passkey_assertion: (
    a: number,
    b: number,
    c: number,
    d: number,
  ) => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_unwrap_key: (
    a: number,
    b: bigint,
    c: number,
  ) => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_validate_recovery_key: (
    a: number,
  ) => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_validate_secret_key: (
    a: number,
  ) => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_verify_server_session: (
    a: number,
    b: number,
    c: number,
  ) => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_wrap_key: (
    a: bigint,
    b: bigint,
    c: number,
  ) => bigint;
  readonly ffi_bittery_crypto_api_rust_future_poll_u8: (
    a: bigint,
    b: number,
    c: bigint,
  ) => void;
  readonly ffi_bittery_crypto_api_rust_future_cancel_u8: (a: bigint) => void;
  readonly ffi_bittery_crypto_api_rust_future_complete_u16: (
    a: bigint,
    b: number,
  ) => number;
  readonly ffi_bittery_crypto_api_rust_future_poll_i16: (
    a: bigint,
    b: number,
    c: bigint,
  ) => void;
  readonly ffi_bittery_crypto_api_rust_future_cancel_i16: (a: bigint) => void;
  readonly ffi_bittery_crypto_api_rust_future_complete_i32: (
    a: bigint,
    b: number,
  ) => number;
  readonly ffi_bittery_crypto_api_rust_future_poll_u64: (
    a: bigint,
    b: number,
    c: bigint,
  ) => void;
  readonly ffi_bittery_crypto_api_rust_future_cancel_u64: (a: bigint) => void;
  readonly ffi_bittery_crypto_api_rust_future_free_u64: (a: bigint) => void;
  readonly ffi_bittery_crypto_api_rust_future_complete_u64: (
    a: bigint,
    b: number,
  ) => bigint;
  readonly ffi_bittery_crypto_api_rust_future_poll_i64: (
    a: bigint,
    b: number,
    c: bigint,
  ) => void;
  readonly ffi_bittery_crypto_api_rust_future_cancel_i64: (a: bigint) => void;
  readonly ffi_bittery_crypto_api_rust_future_free_i64: (a: bigint) => void;
  readonly ffi_bittery_crypto_api_rust_future_complete_i64: (
    a: bigint,
    b: number,
  ) => bigint;
  readonly ffi_bittery_crypto_api_rust_future_free_i16: (a: bigint) => void;
  readonly ffi_bittery_crypto_api_rust_future_complete_i16: (
    a: bigint,
    b: number,
  ) => number;
  readonly ffi_bittery_crypto_api_rust_future_poll_u32: (
    a: bigint,
    b: number,
    c: bigint,
  ) => void;
  readonly ffi_bittery_crypto_api_rust_future_cancel_u32: (a: bigint) => void;
  readonly ffi_bittery_crypto_api_rust_future_free_u32: (a: bigint) => void;
  readonly ffi_bittery_crypto_api_rust_future_complete_u32: (
    a: bigint,
    b: number,
  ) => number;
  readonly ffi_bittery_crypto_api_rust_future_poll_i32: (
    a: bigint,
    b: number,
    c: bigint,
  ) => void;
  readonly ffi_bittery_crypto_api_rust_future_cancel_i32: (a: bigint) => void;
  readonly ffi_bittery_crypto_api_rust_future_free_i32: (a: bigint) => void;
  readonly ffi_bittery_crypto_api_rust_future_poll_f32: (
    a: bigint,
    b: number,
    c: bigint,
  ) => void;
  readonly ffi_bittery_crypto_api_rust_future_cancel_f32: (a: bigint) => void;
  readonly ffi_bittery_crypto_api_rust_future_free_f32: (a: bigint) => void;
  readonly ffi_bittery_crypto_api_rust_future_poll_void: (
    a: bigint,
    b: number,
    c: bigint,
  ) => void;
  readonly ffi_bittery_crypto_api_rust_future_cancel_void: (a: bigint) => void;
  readonly ffi_bittery_crypto_api_rust_future_free_void: (a: bigint) => void;
  readonly ffi_bittery_crypto_api_rust_future_complete_void: (
    a: bigint,
    b: number,
  ) => void;
  readonly uniffi_bittery_crypto_api_checksum_func_build_passkey_attestation_object: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_clone_key: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_decrypt: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_decrypt_many: () => number;
  readonly uniffi_bittery_crypto_api_fn_clone_srpclient: (
    a: bigint,
    b: number,
  ) => bigint;
  readonly ffi_bittery_crypto_api_rust_future_complete_f32: (
    a: bigint,
    b: number,
  ) => number;
  readonly ffi_bittery_crypto_api_rust_future_poll_f64: (
    a: bigint,
    b: number,
    c: bigint,
  ) => void;
  readonly ffi_bittery_crypto_api_rust_future_cancel_f64: (a: bigint) => void;
  readonly ffi_bittery_crypto_api_rust_future_free_f64: (a: bigint) => void;
  readonly ffi_bittery_crypto_api_rust_future_complete_f64: (
    a: bigint,
    b: number,
  ) => number;
  readonly ffi_bittery_crypto_api_rust_future_poll_rust_buffer: (
    a: bigint,
    b: number,
    c: bigint,
  ) => void;
  readonly ffi_bittery_crypto_api_rust_future_cancel_rust_buffer: (
    a: bigint,
  ) => void;
  readonly ffi_bittery_crypto_api_rust_future_free_rust_buffer: (
    a: bigint,
  ) => void;
  readonly ffi_bittery_crypto_api_rust_future_complete_rust_buffer: (
    a: number,
    b: bigint,
    c: number,
  ) => void;
  readonly uniffi_bittery_crypto_api_checksum_func_decrypt_master_key: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_decrypt_rsa_wrapped_key: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_derive_client_session: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_derive_keys: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_export_key: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_generate_client_ephemeral: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_generate_encryption_key: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_generate_passkey_credential_id: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_generate_passkey_keypair: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_generate_recovery_key: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_generate_rsa_key_pair: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_generate_secret_key: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_generate_srp_registration: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_derive_keys_from_master_key: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_derive_master_key: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_derive_srp_password: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_destroy_key: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_encrypt: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_encrypt_master_key: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_encrypt_vault_key_for_member: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_encrypt_vault_key_with_muk: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_generate_totp: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_generate_totp_at: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_generate_uuid: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_validate_secret_key: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_verify_server_session: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_wrap_key: () => number;
  readonly uniffi_bittery_crypto_api_checksum_method_srpclient_derive_safe_private_key: () => number;
  readonly uniffi_bittery_crypto_api_checksum_method_srpclient_derive_verifier: () => number;
  readonly uniffi_bittery_crypto_api_checksum_method_srpclient_generate_salt: () => number;
  readonly uniffi_bittery_crypto_api_checksum_method_srpserver_generate_ephemeral: () => number;
  readonly uniffi_bittery_crypto_api_checksum_constructor_srpclient_new: () => number;
  readonly uniffi_bittery_crypto_api_checksum_constructor_srpserver_new: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_import_key: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_initialize: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_re_encrypt_item: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_rewrap_attachment_key: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_rsa_decrypt: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_rsa_encrypt: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_sign_passkey_assertion: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_unwrap_key: () => number;
  readonly uniffi_bittery_crypto_api_checksum_func_validate_recovery_key: () => number;
  readonly ffi_bittery_crypto_api_uniffi_contract_version: () => number;
  readonly uniffi_bittery_crypto_api_fn_free_srpclient: (
    a: bigint,
    b: number,
  ) => void;
  readonly uniffi_bittery_crypto_api_fn_func_clone_key: (a: bigint) => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_decrypt: (
    a: number,
    b: bigint,
    c: number,
  ) => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_decrypt_many: (
    a: number,
  ) => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_decrypt_master_key: (
    a: number,
    b: number,
    c: number,
  ) => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_decrypt_rsa_wrapped_key: (
    a: number,
    b: number,
    c: bigint,
    d: number,
  ) => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_derive_client_session: (
    a: number,
    b: number,
    c: number,
  ) => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_derive_keys: (
    a: number,
    b: number,
    c: number,
    d: number,
  ) => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_derive_keys_from_master_key: (
    a: bigint,
    b: number,
  ) => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_derive_master_key: (
    a: number,
    b: number,
    c: number,
    d: number,
  ) => bigint;
  readonly uniffi_bittery_crypto_api_fn_constructor_srpclient_new: (
    a: number,
  ) => bigint;
  readonly uniffi_bittery_crypto_api_fn_method_srpclient_derive_safe_private_key: (
    a: bigint,
    b: number,
    c: number,
  ) => bigint;
  readonly uniffi_bittery_crypto_api_fn_method_srpclient_derive_verifier: (
    a: bigint,
    b: number,
  ) => bigint;
  readonly uniffi_bittery_crypto_api_fn_method_srpclient_generate_salt: (
    a: bigint,
  ) => bigint;
  readonly uniffi_bittery_crypto_api_fn_clone_srpserver: (
    a: bigint,
    b: number,
  ) => bigint;
  readonly uniffi_bittery_crypto_api_fn_free_srpserver: (
    a: bigint,
    b: number,
  ) => void;
  readonly uniffi_bittery_crypto_api_fn_constructor_srpserver_new: (
    a: number,
  ) => bigint;
  readonly uniffi_bittery_crypto_api_fn_method_srpserver_generate_ephemeral: (
    a: bigint,
    b: number,
  ) => bigint;
  readonly uniffi_bittery_crypto_api_fn_func_build_passkey_attestation_object: (
    a: number,
    b: number,
    c: number,
    d: number,
  ) => bigint;
  readonly __wbg_get_rustcallstatus_code: (a: number) => number;
  readonly __wbg_rustcallstatus_free: (a: number, b: number) => void;
  readonly __wbg_set_rustcallstatus_code: (a: number, b: number) => void;
  readonly __wbg_webclientruntime_free: (a: number, b: number) => void;
  readonly rustcallstatus_error_buf: (a: number) => [number, number];
  readonly rustcallstatus_new: () => number;
  readonly rustcallstatus_set_error_buf: (
    a: number,
    b: number,
    c: number,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_cancel_f32: (
    a: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_cancel_f64: (
    a: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_cancel_i16: (
    a: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_cancel_i32: (
    a: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_cancel_i64: (
    a: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_cancel_i8: (
    a: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_cancel_rust_buffer: (
    a: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_cancel_u16: (
    a: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_cancel_u32: (
    a: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_cancel_u64: (
    a: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_cancel_u8: (
    a: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_cancel_void: (
    a: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_complete_f32: (
    a: bigint,
    b: number,
  ) => number;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_complete_f64: (
    a: bigint,
    b: number,
  ) => number;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_complete_i16: (
    a: bigint,
    b: number,
  ) => number;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_complete_i32: (
    a: bigint,
    b: number,
  ) => number;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_complete_i64: (
    a: bigint,
    b: number,
  ) => bigint;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_complete_i8: (
    a: bigint,
    b: number,
  ) => number;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_complete_rust_buffer: (
    a: bigint,
    b: number,
  ) => [number, number];
  readonly ubrn_ffi_bittery_crypto_api_rust_future_complete_u16: (
    a: bigint,
    b: number,
  ) => number;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_complete_u32: (
    a: bigint,
    b: number,
  ) => number;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_complete_u64: (
    a: bigint,
    b: number,
  ) => bigint;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_complete_u8: (
    a: bigint,
    b: number,
  ) => number;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_complete_void: (
    a: bigint,
    b: number,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_free_f32: (
    a: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_free_f64: (
    a: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_free_i16: (
    a: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_free_i32: (
    a: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_free_i64: (
    a: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_free_i8: (a: bigint) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_free_rust_buffer: (
    a: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_free_u16: (
    a: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_free_u32: (
    a: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_free_u64: (
    a: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_free_u8: (a: bigint) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_free_void: (
    a: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_poll_f32: (
    a: bigint,
    b: any,
    c: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_poll_f64: (
    a: bigint,
    b: any,
    c: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_poll_i16: (
    a: bigint,
    b: any,
    c: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_poll_i32: (
    a: bigint,
    b: any,
    c: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_poll_i64: (
    a: bigint,
    b: any,
    c: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_poll_i8: (
    a: bigint,
    b: any,
    c: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_poll_rust_buffer: (
    a: bigint,
    b: any,
    c: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_poll_u16: (
    a: bigint,
    b: any,
    c: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_poll_u32: (
    a: bigint,
    b: any,
    c: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_poll_u64: (
    a: bigint,
    b: any,
    c: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_poll_u8: (
    a: bigint,
    b: any,
    c: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_rust_future_poll_void: (
    a: bigint,
    b: any,
    c: bigint,
  ) => void;
  readonly ubrn_ffi_bittery_crypto_api_uniffi_contract_version: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_constructor_srpclient_new: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_constructor_srpserver_new: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_build_passkey_attestation_object: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_clone_key: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_decrypt: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_decrypt_many: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_decrypt_master_key: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_decrypt_rsa_wrapped_key: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_derive_client_session: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_derive_keys: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_derive_keys_from_master_key: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_derive_master_key: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_derive_srp_password: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_destroy_key: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_encrypt: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_encrypt_master_key: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_encrypt_vault_key_for_member: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_encrypt_vault_key_with_muk: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_export_key: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_generate_client_ephemeral: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_generate_encryption_key: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_generate_passkey_credential_id: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_generate_passkey_keypair: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_generate_recovery_key: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_generate_rsa_key_pair: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_generate_secret_key: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_generate_srp_registration: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_generate_totp: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_generate_totp_at: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_generate_uuid: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_import_key: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_initialize: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_re_encrypt_item: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_rewrap_attachment_key: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_rsa_decrypt: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_rsa_encrypt: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_sign_passkey_assertion: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_unwrap_key: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_validate_recovery_key: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_validate_secret_key: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_verify_server_session: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_func_wrap_key: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_method_srpclient_derive_safe_private_key: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_method_srpclient_derive_verifier: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_method_srpclient_generate_salt: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_checksum_method_srpserver_generate_ephemeral: () => number;
  readonly ubrn_uniffi_bittery_crypto_api_fn_clone_keyhandle: (
    a: bigint,
    b: number,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_clone_srpclient: (
    a: bigint,
    b: number,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_clone_srpserver: (
    a: bigint,
    b: number,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_constructor_srpclient_new: (
    a: number,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_constructor_srpserver_new: (
    a: number,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_free_keyhandle: (
    a: bigint,
    b: number,
  ) => void;
  readonly ubrn_uniffi_bittery_crypto_api_fn_free_srpclient: (
    a: bigint,
    b: number,
  ) => void;
  readonly ubrn_uniffi_bittery_crypto_api_fn_free_srpserver: (
    a: bigint,
    b: number,
  ) => void;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_build_passkey_attestation_object: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: number,
    g: number,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_clone_key: (
    a: bigint,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_decrypt: (
    a: number,
    b: number,
    c: bigint,
    d: number,
    e: number,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_decrypt_many: (
    a: number,
    b: number,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_decrypt_master_key: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: number,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_decrypt_rsa_wrapped_key: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: bigint,
    f: number,
    g: number,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_derive_client_session: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: number,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_derive_keys: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: number,
    g: number,
    h: number,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_derive_keys_from_master_key: (
    a: bigint,
    b: number,
    c: number,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_derive_master_key: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: number,
    g: number,
    h: number,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_derive_srp_password: (
    a: bigint,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_destroy_key: (
    a: bigint,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_encrypt: (
    a: number,
    b: number,
    c: bigint,
    d: number,
    e: number,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_encrypt_master_key: (
    a: bigint,
    b: number,
    c: number,
    d: number,
    e: number,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_encrypt_vault_key_for_member: (
    a: bigint,
    b: number,
    c: number,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_encrypt_vault_key_with_muk: (
    a: bigint,
    b: bigint,
    c: number,
    d: number,
    e: number,
    f: number,
    g: bigint,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_export_key: (
    a: bigint,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_generate_client_ephemeral: () => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_generate_encryption_key: () => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_generate_passkey_credential_id: () => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_generate_passkey_keypair: () => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_generate_recovery_key: () => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_generate_rsa_key_pair: () => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_generate_secret_key: () => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_generate_srp_registration: (
    a: number,
    b: number,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_generate_totp: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: bigint,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_generate_totp_at: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: bigint,
    g: bigint,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_generate_uuid: () => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_import_key: (
    a: number,
    b: number,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_initialize: () => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_re_encrypt_item: (
    a: number,
    b: number,
    c: bigint,
    d: bigint,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_rewrap_attachment_key: (
    a: number,
    b: number,
    c: bigint,
    d: bigint,
    e: number,
    f: number,
    g: number,
    h: number,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_rsa_decrypt: (
    a: number,
    b: number,
    c: number,
    d: number,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_rsa_encrypt: (
    a: number,
    b: number,
    c: number,
    d: number,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_sign_passkey_assertion: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: number,
    g: number,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_unwrap_key: (
    a: number,
    b: number,
    c: bigint,
    d: number,
    e: number,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_validate_recovery_key: (
    a: number,
    b: number,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_validate_secret_key: (
    a: number,
    b: number,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_verify_server_session: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: number,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_func_wrap_key: (
    a: bigint,
    b: bigint,
    c: number,
    d: number,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_method_srpclient_derive_safe_private_key: (
    a: bigint,
    b: number,
    c: number,
    d: number,
    e: number,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_method_srpclient_derive_verifier: (
    a: bigint,
    b: number,
    c: number,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_method_srpclient_generate_salt: (
    a: bigint,
  ) => bigint;
  readonly ubrn_uniffi_bittery_crypto_api_fn_method_srpserver_generate_ephemeral: (
    a: bigint,
    b: number,
    c: number,
  ) => bigint;
  readonly webclientruntime_beginVaultImageAcceptance: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
  ) => any;
  readonly webclientruntime_begin_vault_export_output: (
    a: number,
    b: number,
    c: number,
  ) => [number, number, number, number];
  readonly webclientruntime_cancel: (a: number, b: number, c: number) => void;
  readonly webclientruntime_close: (a: number) => any;
  readonly webclientruntime_endVaultImageAcceptance: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
  ) => any;
  readonly webclientruntime_finish_vault_export_output: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
  ) => [number, number];
  readonly webclientruntime_normalizeAccountEmail: (
    a: number,
    b: number,
  ) => [number, number, number, number];
  readonly webclientruntime_observe_json: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: any,
    g: number,
  ) => [number, number];
  readonly webclientruntime_open: (a: number) => any;
  readonly webclientruntime_prepareVaultImageForOperation: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
    f: number,
    g: number,
    h: number,
    i: number,
    j: number,
    k: number,
    l: number,
    m: number,
    n: bigint,
  ) => any;
  readonly webclientruntime_request_json: (
    a: number,
    b: number,
    c: number,
    d: number,
    e: number,
  ) => any;
  readonly webclientruntime_setRecoveryExecutor: (
    a: number,
    b: any,
    c: any,
  ) => [number, number];
  readonly webclientruntime_unobserve: (
    a: number,
    b: number,
    c: number,
  ) => void;
  readonly webclientruntime_withConfiguredAttachmentMovePreparation: (
    a: any,
    b: any,
    c: any,
    d: any,
    e: any,
    f: any,
    g: any,
    h: number,
    i: number,
    j: number,
    k: number,
    l: number,
    m: number,
    n: any,
    o: any,
    p: any,
    q: any,
    r: any,
    s: any,
    t: number,
    u: number,
  ) => [number, number, number];
  readonly ffi_bittery_crypto_api_rustbuffer_alloc: (
    a: number,
    b: bigint,
    c: number,
  ) => void;
  readonly ffi_bittery_crypto_api_rustbuffer_free: (
    a: number,
    b: number,
  ) => void;
  readonly ffi_bittery_crypto_api_rustbuffer_from_bytes: (
    a: number,
    b: number,
    c: number,
  ) => void;
  readonly ffi_bittery_crypto_api_rustbuffer_reserve: (
    a: number,
    b: number,
    c: bigint,
    d: number,
  ) => void;
  readonly wasm_bindgen_5049909734251a57___convert__closures_____invoke___js_sys_e3907983d50e2742___Function_fn_wasm_bindgen_5049909734251a57___JsValue_____wasm_bindgen_5049909734251a57___sys__Undefined___js_sys_e3907983d50e2742___Function_fn_wasm_bindgen_5049909734251a57___JsValue_____wasm_bindgen_5049909734251a57___sys__Undefined_______true_: (
    a: number,
    b: number,
    c: any,
    d: any,
  ) => void;
  readonly wasm_bindgen_5049909734251a57___convert__closures_____invoke___wasm_bindgen_5049909734251a57___JsValue__core_6a51abefd5362b2___result__Result_____wasm_bindgen_5049909734251a57___JsError___true_: (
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
