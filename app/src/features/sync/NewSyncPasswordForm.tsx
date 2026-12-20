import { useState, type FormEvent } from "react";

import { PasswordInput } from "@/components/PasswordInput";
import { PasswordStrengthMeter } from "@/components/PasswordStrengthMeter";
import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import { CredentialName } from "@/features/credentials/CredentialName";
import { syncPasswordName } from "@/features/credentials/credential-names";
import { newSyncPasswordProblem } from "@/features/session/password-rules";

import { Problem } from "./Problem";
import { useAttempt } from "./useAttempt";

const TURN_ON_INTRO =
  "Choose a sync password: a long passphrase you use nowhere else. Another device needs it to " +
  "join, together with a secret the app makes next. Aim for \"Strong\".";

export function NewSyncPasswordForm({
  syncName,
  onSubmit,
  onCancel,
  intro = TURN_ON_INTRO,
  passwordLabel = "Sync password",
  repeatLabel = "Repeat sync password",
}: {
  /** The name a password manager files the password under. */
  syncName: string | null;
  onSubmit: (password: string) => Promise<void>;
  onCancel?: () => void;
  intro?: string;
  passwordLabel?: string;
  repeatLabel?: string;
}) {
  const [password, setPassword] = useState("");
  const [confirmation, setConfirmation] = useState("");
  const { busy, problem, setProblem, attempt } = useAttempt();

  function submit(event: FormEvent) {
    event.preventDefault();
    const found = newSyncPasswordProblem(password, confirmation);
    setProblem(found);
    if (!found) {
      void attempt(() => onSubmit(password));
    }
  }

  return (
    <form className="flex flex-col gap-2" onSubmit={submit}>
      <p className="text-sm text-muted-foreground">{intro}</p>
      <CredentialName name={syncPasswordName(syncName)} />
      <Label htmlFor="sync-password">{passwordLabel}</Label>
      <PasswordInput
        id="sync-password"
        name="sync-password"
        autoComplete="new-password"
        autoFocus
        value={password}
        disabled={busy}
        onChange={(event) => setPassword(event.target.value)}
      />
      <PasswordStrengthMeter password={password} />
      <Label htmlFor="repeat-sync-password">{repeatLabel}</Label>
      <PasswordInput
        id="repeat-sync-password"
        name="repeat-sync-password"
        autoComplete="new-password"
        value={confirmation}
        disabled={busy}
        onChange={(event) => setConfirmation(event.target.value)}
      />
      <Problem text={problem} />
      <div className="flex gap-2">
        <Button type="submit" disabled={busy || password === ""}>
          {busy ? "Preparing… this takes a few seconds" : "Continue"}
        </Button>
        {onCancel && (
          <Button type="button" variant="outline" disabled={busy} onClick={onCancel}>
            Cancel
          </Button>
        )}
      </div>
    </form>
  );
}
