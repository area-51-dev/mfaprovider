import { Notice } from "@/components/notice";

/**
 * Said before a sync is added: the file leaves the device and may be kept, in every version, by
 * a provider. The file alone cannot be guessed at (the sync secret is part of the key), so the
 * warning is about the secret leaking with it and about old versions.
 */
export function SyncFileWarning() {
  return (
    <Notice tone="warning" aria-label="About the sync file">
      <strong>The sync file is a copy of your accounts, outside this device.</strong> Your cloud
      provider may keep every version of it for years, and anyone who gets a copy can try
      guesses at it offline, as often as they like. Without the sync secret they cannot read it.
      With the secret as well, for example from a photographed recovery sheet kept in the same
      cloud account, only your sync password is left. So: choose a long passphrase that you use
      nowhere else, keep the recovery sheet away from the cloud that holds the file, and know that
      changing the password later does not change old copies the provider kept.
    </Notice>
  );
}
