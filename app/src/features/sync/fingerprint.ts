import type { FileFingerprintView } from "@/ipc/generated/FileFingerprintView";

export function describeFingerprint({ fingerprint, size_bytes }: FileFingerprintView): string {
  return `${fingerprint}, ${size_bytes.toLocaleString("en")} bytes`;
}
