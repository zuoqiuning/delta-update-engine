export const STATE_EVENT = 'delta-update://state';

export const STATE_NAMES = [
  'Idle',
  'UpdateRequired',
  'Checking',
  'Downloading',
  'Preparing',
  'Prepared',
  'Cancelled',
  'Committing',
  'Committed',
  'RollingBack',
  'RolledBack',
  'Failed',
] as const;

export type UpdateStateName = (typeof STATE_NAMES)[number];

export interface UpdateProgress {
  total: number;
  completed: number;
  /** Meaning of total/completed. `Prepared` payloads omit it. */
  unit?: 'bytes' | 'files' | 'ops';
  /** File currently being downloaded or verified, when the plugin reports one. */
  file?: string | null;
}

export type ErrorAction =
  | 'retry'
  | 'wait'
  | 'check_update'
  | 'contact_support'
  | 'grant_permission'
  | 'free_space'
  | 'update_client'
  | 'report_security'
  | 'recover_backup'
  | 'fix_config'
  | 'unsupported'
  | 'restart';

export type ErrorCategory =
  | 'network'
  | 'signature'
  | 'manifest'
  | 'security'
  | 'disk'
  | 'permission'
  | 'patch'
  | 'journal'
  | 'rollback'
  | 'config'
  | 'platform'
  | 'apply'
  | 'internal';

export interface UpdateError {
  code: string;
  category: ErrorCategory;
  message: string;
  retryable: boolean;
  action: ErrorAction;
  user_action: string;
  detail: string;
}

export interface UpdateStatePayload {
  v: number;
  state: UpdateStateName;
  version: string | null;
  progress: UpdateProgress | null;
  error: UpdateError | null;
  /** Set only in `UpdateRequired`: the oldest version the publisher supports. */
  min_supported_version?: string | null;
  /** Version offered by the last check; lets a late window render without re-checking. */
  target_version?: string | null;
  /** Version hidden by `skipVersion()` or recorded by a rollback. */
  skipped_version?: string | null;
  /** Last failure, kept after leaving `Failed` for a settings page to show. Null = none; absent = old plugin. */
  last_error?: UpdateError | null;
  timestamp: string;
}

/**
 * Whether a failure is transient and safe to retry silently in the background.
 * Network timeouts, rate limits and temporary locks are transient; signature,
 * config and manifest failures need a human. Mirrors EngineError::retryable.
 */
export function isTransientError(error: UpdateError | null | undefined): boolean {
  if (!error) return false;
  if (error.retryable) return true;
  return error.category === 'network';
}

export interface CheckResult {
  available: boolean;
  version: string | null;
  current_version: string;
  files_changed: number;
  files_staged: number;
  download_bytes: number;
  total_bytes: number;
  notes: string | null;
  mandatory: boolean;
  /** The running version is below the publisher's `min_supported_version`. */
  update_required?: boolean;
  /** Oldest version the publisher still supports; absent when unset. */
  min_supported_version?: string | null;
  /**
   * Files skipped because they are cloud placeholders (OneDrive/Files
   * On-Demand). If the manifest lists them, they are downloaded in full.
   * Older plugin versions omit this field; treat a missing value as 0.
   */
  cloud_placeholders_skipped?: number;
  /**
   * Set when the manifest was suppressed because the user skipped this exact
   * version (`skipVersion()`). `available` stays `false`; call
   * `clearSkippedVersion()` to surface the update again.
   */
  skipped_version?: string | null;
}

export interface PrepareResult {
  /** `"Prepared"` on completion; the current state name when a prepare is already running. */
  state: UpdateStateName;
  version: string;
}

export interface CancelResult {
  state: 'Cancelled';
}

export interface ConfirmResult {
  acknowledged: boolean;
}

export interface RestartResult {
  state: 'Committing';
  version: string;
}

export interface DiagnosticsResult {
  /** Absolute path of the JSON support bundle written next to the app logs. */
  path: string;
}

export interface ClearSkipResult {
  /** Whether a rollback skip marker existed and was removed. */
  cleared: boolean;
}

export interface SkipResult {
  /** Version now hidden from `check` until a newer release appears. */
  skipped: string;
}

/** One terminal update outcome from `get_update_history`. */
export interface UpdateRecord {
  v: number;
  version: string;
  from_version?: string | null;
  started_at_unix?: number | null;
  finished_at_unix: number;
  result: 'completed' | 'rolled_back' | 'failed';
  duration_ms?: number | null;
  reason?: string | null;
  error_code?: string | null;
}

export function isPrepared(
  payload: UpdateStatePayload,
): payload is UpdateStatePayload & { state: 'Prepared'; version: string } {
  return payload.state === 'Prepared' && payload.version !== null;
}

export const isCommitted = (
  payload: UpdateStatePayload | null,
): payload is UpdateStatePayload & { state: 'Committed'; version: string } =>
  payload?.state === 'Committed' && payload.version !== null;

export const isRolledBack = (
  payload: UpdateStatePayload | null,
): payload is UpdateStatePayload & { state: 'RolledBack' } =>
  payload?.state === 'RolledBack';

export const isFailed = (
  payload: UpdateStatePayload | null,
): payload is UpdateStatePayload & { state: 'Failed'; error: UpdateError } =>
  payload?.state === 'Failed' && payload.error !== null;

export const isUpdateRequired = (
  payload: UpdateStatePayload | null,
): payload is UpdateStatePayload & {
  state: 'UpdateRequired';
  min_supported_version: string;
} => payload?.state === 'UpdateRequired' && !!payload.min_supported_version;

const BUSY_STATES: ReadonlySet<UpdateStateName> = new Set([
  'Checking',
  'Downloading',
  'Preparing',
  'Committing',
  'RollingBack',
]);

/** The plugin is doing work; commands that need the same gate will fail. */
export const isBusy = (payload: UpdateStatePayload | null): boolean =>
  payload !== null && BUSY_STATES.has(payload.state);

/**
 * Everything a UI needs to decide what to render, derived once so every
 * framework agrees on the same rules.
 */
export interface UpdateView {
  isChecking: boolean;
  isDownloading: boolean;
  isReady: boolean;
  isCommitted: boolean;
  isRolledBack: boolean;
  isFailed: boolean;
  isBusy: boolean;
  isUpdateRequired: boolean;
  /** `check()` will be accepted (the plugin is not busy with another command). */
  canCheck: boolean;
  canPrepare: boolean;
  canRestart: boolean;
  /** A prepare is in flight and `cancel_prepare` will actually stop it. */
  canCancel: boolean;
  /** `skipVersion()` will be accepted: an offer exists and nothing is locked in. */
  canSkip: boolean;
  error: UpdateError | null;
  /** Last failure even after leaving `Failed`, for a settings page to show. */
  lastError: UpdateError | null;
  /** True for network/timeouts/locks: safe to retry silently in the background. */
  errorIsTransient: boolean;
  /** 0-100 while downloading/preparing/committing; null when no progress. Handles total=0. */
  progressPercent: number | null;
}

export function describeUpdate(state: UpdateStatePayload | null): UpdateView {
  // `target_version` is absent on plugins before 1.2; only an explicit null
  // means "a check ran and found nothing", so old payloads keep the old rules.
  const hasOffer =
    state !== null &&
    (state.state === 'UpdateRequired' ||
      state.target_version === undefined ||
      state.target_version !== null);
  // Cancelled is recoverable: calling prepare() again resumes the download.
  const prepareState =
    state?.state === 'Idle' ||
    state?.state === 'UpdateRequired' ||
    state?.state === 'Cancelled' ||
    (isFailed(state) && state.error.retryable);
  return {
    isChecking: state?.state === 'Checking',
    isDownloading: state?.state === 'Downloading' || state?.state === 'Preparing',
    isReady: state !== null && isPrepared(state),
    isCommitted: isCommitted(state),
    isRolledBack: isRolledBack(state),
    isFailed: isFailed(state),
    isBusy: isBusy(state),
    isUpdateRequired: isUpdateRequired(state),
    canCheck: state !== null && !isBusy(state),
    // A failed check is only retryable when the error says so: offering
    // "prepare" for a signature/config failure just repeats the same failure.
    canPrepare: hasOffer && prepareState,
    canRestart: state !== null && isPrepared(state),
    canCancel:
      state?.state === 'Downloading' || state?.state === 'Preparing',
    canSkip:
      !!state?.target_version &&
      (state?.state === 'Idle' ||
        state?.state === 'Cancelled' ||
        state?.state === 'Failed'),
    error: state?.error ?? null,
    lastError: state?.last_error ?? null,
    errorIsTransient: isTransientError(state?.error ?? state?.last_error),
    progressPercent: progressPercent(state),
  };
}

/** Duration-independent percentage; never NaN/Infinity, total<=0 → null. */
export function progressPercent(state: UpdateStatePayload | null): number | null {
  const progress = state?.progress;
  if (!progress || progress.total <= 0) return null;
  const ratio = progress.completed / progress.total;
  if (!Number.isFinite(ratio)) return null;
  return Math.max(0, Math.min(100, Math.round(ratio * 100)));
}
