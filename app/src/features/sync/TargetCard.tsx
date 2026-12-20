import { Ellipsis } from "lucide-react";
import { useState, type FormEvent } from "react";

import { Notice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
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
import { ReconnectToFile } from "./ReconnectToFile";
import { ShowSyncSecret } from "./ShowSyncSecret";
import { TurnOffSync } from "./TurnOffSync";

/** What the "More" menu of a card opens under it, one at a time. */
type Action = "rename" | "secret" | "password" | "fingerprint" | "reconnect" | "turn-off";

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
  const [action, setAction] = useState<Action | null>(null);
  const close = () => setAction(null);
  const { kind, text } = targetAttention(target);
  const fileNotFound = target.problem?.code === "sync_file_missing";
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
      {fileNotFound && action !== "reconnect" && (
        <>
          <Notice tone="warning" aria-label={`File of ${target.name} not found`}>
            The sync file was not found. If it was deleted or renamed, or this device lost its
            access to it, pick it again: this device then carries on with the same sync.
          </Notice>
          <Button className="self-start" onClick={() => setAction("reconnect")}>
            Reconnect to file…
          </Button>
        </>
      )}
      <div className="flex items-center gap-2">
        <Button
          variant="outline"
          disabled={syncing}
          aria-label={`Sync ${target.name} now`}
          onClick={() => void syncThis()}
        >
          {syncing ? "Syncing…" : "Sync now"}
        </Button>
        <DropdownMenu>
          <DropdownMenuTrigger
            render={
              <Button variant="outline" size="icon" aria-label={`More actions for ${target.name}`} />
            }
          >
            <Ellipsis className="size-4" />
          </DropdownMenuTrigger>
          <DropdownMenuContent>
            <DropdownMenuItem onClick={() => setAction("rename")}>Rename…</DropdownMenuItem>
            {canChooseDefault && !target.is_default && (
              <DropdownMenuItem onClick={() => void makeDefault()}>Make default</DropdownMenuItem>
            )}
            <DropdownMenuItem onClick={() => setAction("secret")}>Show sync secret…</DropdownMenuItem>
            <DropdownMenuItem onClick={() => setAction("password")}>
              Change sync password…
            </DropdownMenuItem>
            <DropdownMenuItem onClick={() => setAction("fingerprint")}>
              Show file fingerprint
            </DropdownMenuItem>
            <DropdownMenuItem onClick={() => setAction("reconnect")}>
              Reconnect to file…
            </DropdownMenuItem>
            <DropdownMenuSeparator />
            <DropdownMenuItem destructive onClick={() => setAction("turn-off")}>
              Turn off sync…
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </div>
      <KeeperNote target={target} />
      <Problem text={problem} />
      {action === "rename" && (
        <RenameTarget target={target} onClose={close} onRenamed={onChanged} />
      )}
      {action === "secret" && <ShowSyncSecret target={target} onClose={close} />}
      {action === "password" && (
        <ChangeSyncPassword target={target} onClose={close} onChanged={onChanged} />
      )}
      {action === "fingerprint" && <FileFingerprint target={target} onClose={close} />}
      {action === "reconnect" && (
        <ReconnectToFile target={target} onClose={close} onReconnected={onChanged} />
      )}
      {action === "turn-off" && (
        <TurnOffSync target={target} onClose={close} onTurnedOff={onChanged} />
      )}
    </section>
  );
}

function RenameTarget({
  target,
  onClose,
  onRenamed,
}: {
  target: SyncTargetView;
  onClose: () => void;
  onRenamed: () => void;
}) {
  const api = useApi();
  const [name, setName] = useState(target.name);
  const [problem, setProblem] = useState<string | null>(null);

  async function save(event: FormEvent) {
    event.preventDefault();
    try {
      await api.syncRename(target.id, name);
      onRenamed();
      onClose();
    } catch (error) {
      setProblem(describeError(error));
    }
  }

  return (
    <form className="flex flex-col gap-2" onSubmit={(event) => void save(event)}>
      <label className="text-sm font-medium" htmlFor={`rename-${target.id}`}>
        Name of this sync
      </label>
      <Input
        id={`rename-${target.id}`}
        autoComplete="off"
        autoFocus
        maxLength={64}
        value={name}
        onChange={(event) => setName(event.target.value)}
      />
      <p className="text-sm text-muted-foreground">
        The new name is written into the sync file. Every device that has joined takes it over
        the next time it syncs, and says so. Your password manager's entries for this sync are
        named after it, so a new name means a new entry there.
      </p>
      <Problem text={problem} />
      <div className="flex gap-2">
        <Button type="submit">Save name</Button>
        <Button type="button" variant="outline" onClick={onClose}>
          Cancel
        </Button>
      </div>
    </form>
  );
}
