import { vi } from "vitest";

import type { VaultApi } from "@/ipc/api-context";

import type { AutoSyncView } from "@/ipc/generated/AutoSyncView";
import type { SyncRoundView } from "@/ipc/generated/SyncRoundView";

/** A round that found nothing to do. */
export const NOTHING_NEW: SyncRoundView = {
  wrote: false,
  local_changed: false,
  older_than_seen: false,
  old_password_returned: false,
  renamed: null,
  name_clash: null,
  failed: [],
};

/** Automatic sync on, the last round worked and nothing is waiting. */
export const IN_STEP: AutoSyncView = {
  enabled: true,
  interval_minutes: 5,
  in_step: true,
  needs_attention: false,
  last_good_ms: 1_700_000_000_000,
  problem: null,
  older_than_seen: false,
  old_password_returned: false,
  renamed: null,
  name_clash: null,
};

/** An API whose every call resolves to nothing, unless overridden; calls are recorded by vi.fn. */
export function fakeApi(overrides: Partial<VaultApi> = {}): VaultApi {
  const resolved = () => vi.fn().mockResolvedValue(undefined);
  return {
    vaultStatus: vi.fn().mockResolvedValue({ exists: true, unlocked: false }),
    listOtpTypes: vi.fn().mockResolvedValue([]),
    createVault: resolved(),
    unlock: resolved(),
    ratePassword: vi.fn().mockResolvedValue({ score: 0, warning: null }),
    lock: resolved(),
    recordActivity: resolved(),
    setIdleLock: resolved(),
    listEntries: vi.fn().mockResolvedValue([]),
    addEntry: vi.fn().mockResolvedValue("new-id"),
    editEntry: resolved(),
    deleteEntry: resolved(),
    fetchFavicon: resolved(),
    faviconFetchAvailable: vi.fn().mockResolvedValue(false),
    appVersion: vi.fn().mockResolvedValue("1.2.3"),
    thirdPartyNotices: vi.fn().mockResolvedValue("Third-party software in mfa-provider"),
    openProjectPage: resolved(),
    openReleasesPage: resolved(),
    checkForUpdate: vi.fn().mockResolvedValue({ can_check: true, from_play: false, newer: null }),
    copySecret: vi.fn().mockResolvedValue(undefined),
    deletePreview: vi.fn().mockResolvedValue({ accounts: 0, only_here: 0, syncs: [] }),
    deleteVault: vi.fn().mockResolvedValue(undefined),
    installUpdate: vi.fn().mockResolvedValue(undefined),
    listFolders: vi.fn().mockResolvedValue([]),
    addFolder: vi.fn().mockResolvedValue("new-folder"),
    editFolder: resolved(),
    history: vi.fn().mockResolvedValue([]),
    clearHistory: resolved(),
    lookAlikes: vi.fn().mockResolvedValue({ accounts: [], folders: [] }),
    previewFolderMerge: vi.fn().mockResolvedValue({ accounts_moved: 0, identical: [], similar: [] }),
    mergeFolders: resolved(),
    deleteFolder: resolved(),
    placeFolder: resolved(),
    syncMoves: vi.fn().mockResolvedValue([]),
    putEntryInFolder: resolved(),
    moveEntry: resolved(),
    moveFolder: resolved(),
    advanceCounter: resolved(),
    revealSecret: vi.fn().mockResolvedValue({ secret_base32: "", qr_svg: null }),
    changePassword: vi.fn().mockResolvedValue({ biometric_turned_off: false }),
    draftFromLink: vi.fn().mockResolvedValue([]),
    draftFromImage: vi.fn().mockResolvedValue([]),
    addDraft: vi.fn().mockResolvedValue("new-id"),
    reportBackgrounded: vi.fn().mockResolvedValue(undefined),
    reportForegrounded: vi.fn().mockResolvedValue(undefined),
    expectSystemScreen: vi.fn().mockResolvedValue(undefined),
    biometricStatus: vi
      .fn()
      .mockResolvedValue({ available: false, enabled: false, password_due: false, reprompt_days: 7 }),
    biometricEnable: vi.fn().mockResolvedValue(undefined),
    biometricDisable: vi.fn().mockResolvedValue(undefined),
    unlockWithBiometric: vi.fn().mockResolvedValue(undefined),
    setBiometricRepromptDays: vi.fn().mockResolvedValue(undefined),
    checkDuplicate: vi.fn().mockResolvedValue(null),
    checkDraftDuplicate: vi.fn().mockResolvedValue(null),
    discardDrafts: resolved(),
    listImportFormats: vi
      .fn()
      .mockResolvedValue([{ id: "otpauth-list", label: "Text file of otpauth:// links" }]),
    importPreview: vi.fn().mockResolvedValue({ items: [], skipped: [], folders: [], syncs: [] }),
    importExportPreview: vi.fn().mockResolvedValue({ items: [], skipped: [], folders: [], syncs: [] }),
    importApply: vi.fn().mockResolvedValue({ added: 0, replaced: 0, skipped: 0 }),
    importDiscard: resolved(),
    exportVault: vi.fn().mockResolvedValue(null),
    syncStatus: vi.fn().mockResolvedValue({
      enabled: false,
      location: null,
      targets: [],
      auto: IN_STEP,
    }),
    chooseSyncFile: vi.fn().mockResolvedValue(null),
    chooseImportSyncFile: vi.fn().mockResolvedValue(null),
    syncBeginTurnOn: vi.fn().mockResolvedValue({ sync_secret_text: "", qr_svg: null }),
    syncSecretFromImage: vi.fn().mockResolvedValue(""),
    syncFinishTurnOn: resolved(),
    syncPreviewJoin: vi.fn().mockResolvedValue({ added: 0, duplicates: 0, removed: 0 }),
    syncFinishJoin: resolved(),
    syncCancel: resolved(),
    syncNow: vi.fn().mockResolvedValue(NOTHING_NEW),
    syncLook: vi.fn().mockResolvedValue(false),
    deviceCode: vi.fn().mockResolvedValue(null),
    syncRevealSecret: vi.fn().mockResolvedValue({ sync_secret_text: "", qr_svg: null }),
    syncTurnOff: resolved(),
    syncChangePassword: vi.fn().mockResolvedValue({ ...NOTHING_NEW, wrote: true }),
    syncRename: vi.fn().mockResolvedValue(NOTHING_NEW),
    syncReconnect: resolved(),
    syncFileFingerprint: vi
      .fn()
      .mockResolvedValue({ fingerprint: "AB12-CD34", size_bytes: 12457, name: "Sync" }),
    syncChosenFingerprint: vi
      .fn()
      .mockResolvedValue({ fingerprint: "AB12-CD34", size_bytes: 12457, name: "Sync" }),
    syncOpenKeeper: resolved(),
    syncTargetNow: vi.fn().mockResolvedValue(NOTHING_NEW),
    syncSetDefault: resolved(),
    setAutoSync: resolved(),
    syncWarningsSeen: resolved(),
    ...overrides,
  };
}
