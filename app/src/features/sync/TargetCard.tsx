import { useState, type FormEvent } from "react";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { useApi } from "@/ipc/api-context";
import { describeError } from "@/ipc/error-message";
import type { SyncTargetView } from "@/ipc/generated/SyncTargetView";

import { ChangeSyncPassword } from "./ChangeSyncPassword";
import { ChosenFile } from "./ChosenFile";
import { FileFingerprint } from "./FileFingerprint";
import { STATE_COLOR, STATE_ICON, targetAttention } from "./auto-status";
import { KeeperNote } from "./KeeperNote";
import { Problem } from "./Problem";
import { ShowSyncSecret } from "./ShowSyncSecret";
import { TurnOffSync } from "./TurnOffSync";

/** One sync target: where its file is, and what can be done with it (ADR-0034). */
export function TargetCard({
  target,
  canChooseDefault,
  onChanged,
}: {
  target: SyncTargetView;
  /** There is more than one target, so naming a default means something. */
  canChooseDefault: boolean;
  onChanged: () => void;
}) {
  const api = useApi();
  const [problem, setProblem] = useState<string | null>(null);
  const [syncing, setSyncing] = useState(false);
  const { kind, text } = targetAttention(target);
  const StatusIcon = STATE_ICON[kind];

  async function syncThis() {
    setSyncing(true);
    setProblem(null);
    try {
      await api.syncTargetNow(target.id);
    } catch (error) {
      setProblem(describeError(error));
    }
    setSyncing(false);
    onChanged();
  }

  async function makeDefault() {
    try {
      await api.syncSetDefault(target.id);
      onChanged();
    } catch (error) {
      setProblem(describeError(error));
    }
  }

  return (
    <section
      aria-label={`Sync ${target.name}`}
      className="flex flex-col gap-3 rounded-md border p-3"
    >
      <div className="flex items-baseline gap-2">
        <h3 className="font-medium">{target.name}</h3>
        {target.is_default && canChooseDefault && (
          <span className="text-xs text-muted-foreground">Default</span>
        )}
      </div>
      <ChosenFile file={target.location} />
      <p className="flex items-center gap-2 text-sm" aria-label={`Status of ${target.name}`}>
        <StatusIcon className={`size-4 shrink-0 ${STATE_COLOR[kind]}`} />
        {text}
      </p>
      <Button
        variant="outline"
        className="self-start"
        disabled={syncing}
        aria-label={`Sync ${target.name} now`}
        onClick={() => void syncThis()}
      >
        {syncing ? "Syncing…" : "Sync now"}
      </Button>
      <KeeperNote target={target} />
      <Problem text={problem} />
      <RenameTarget target={target} onRenamed={onChanged} />
      {canChooseDefault && !target.is_default && (
        <Button
          variant="outline"
          className="self-start"
          onClick={() => void makeDefault()}
          aria-label={`Make ${target.name} the default`}
        >
          Make default
        </Button>
      )}
      <ShowSyncSecret target={target} />
      <ChangeSyncPassword target={target} onChanged={onChanged} />
      <FileFingerprint target={target} />
      <TurnOffSync target={target} onTurnedOff={onChanged} />
    </section>
  );
}

function RenameTarget({
  target,
  onRenamed,
}: {
  target: SyncTargetView;
  onRenamed: () => void;
}) {
  const api = useApi();
  const [name, setName] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);

  async function save(event: FormEvent) {
    event.preventDefault();
    try {
      await api.syncRename(target.id, name ?? target.name);
      setName(null);
      setProblem(null);
      onRenamed();
    } catch (error) {
      setProblem(describeError(error));
    }
  }

  if (name === null) {
    return (
      <Button
        variant="outline"
        className="self-start"
        aria-label={`Rename ${target.name}`}
        onClick={() => setName(target.name)}
      >
        Rename…
      </Button>
    );
  }
  return (
    <form className="flex flex-col gap-2" onSubmit={(event) => void save(event)}>
      <label className="text-sm font-medium" htmlFor={`rename-${target.id}`}>
        Name of this sync
      </label>
      <Input
        id={`rename-${target.id}`}
        autoComplete="off"
        maxLength={64}
        value={name}
        onChange={(event) => setName(event.target.value)}
      />
      <Problem text={problem} />
      <div className="flex gap-2">
        <Button type="submit">Save name</Button>
        <Button type="button" variant="outline" onClick={() => setName(null)}>
          Cancel
        </Button>
      </div>
    </form>
  );
}
