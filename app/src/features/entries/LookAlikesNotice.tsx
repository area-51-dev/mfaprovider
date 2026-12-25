import { ChevronDown, TriangleAlert } from "lucide-react";
import { useState } from "react";

import { Button } from "@/components/ui/button";
import { STATE_COLOR } from "@/features/sync/auto-status";
import type { LookAlikesView } from "@/ipc/generated/LookAlikesView";
import { timeAgo } from "@/lib/time-ago";
import { Notice } from "@/components/notice";

export interface Doomed {
  accounts: string[];
  folders: string[];
}

interface Member {
  id: string;
  kind: "account" | "folder";
  name: string;
  detail: string;
  editedMs: number;
  olderCopy: boolean;
}

interface Group {
  title: string;
  /** What deleting every member of the group would mean. */
  losingAll: string;
  members: Member[];
}

const sourceText = (source: string | null) =>
  source === null ? "this device only" : `sync: ${source}`;

function groupsOf(found: LookAlikesView): Group[] {
  return [
    ...found.folders.map((group) => ({
      title: `${group.length} folders are called ${group[0]?.name}`,
      losingAll: `This removes all ${group.length} folders called ${group[0]?.name}. Their accounts stay, without a folder.`,
      members: group.map((folder) => ({
        id: folder.id,
        kind: "folder" as const,
        name: folder.name,
        detail: [`${folder.account_count} accounts`, sourceText(folder.source)].join(", "),
        editedMs: folder.edited_ms,
        olderCopy: false,
      })),
    })),
    ...found.accounts.map((group) => ({
      title: `${group.length} accounts hold the same code`,
      losingAll: `This removes all ${group.length} accounts that hold this code. You would lose the account.`,
      members: group.map((account) => ({
        id: account.id,
        kind: "account" as const,
        name: account.name,
        detail: [
          account.folder ? `in ${account.folder}` : "in no folder",
          sourceText(account.source),
        ].join(", "),
        editedMs: account.edited_ms,
        olderCopy: account.older_copy,
      })),
    })),
  ];
}

function doomedBy(members: Member[]): Doomed {
  const ids = (kind: Member["kind"]) =>
    members.filter((member) => member.kind === kind).map((member) => member.id);
  return { accounts: ids("account"), folders: ids("folder") };
}

/** The merge offer of a folder group: its last folder goes into the others of its name. */
function mergeAction(group: Group, onMerge: (folderId: string) => void) {
  const last = group.members.at(-1);
  if (last === undefined || last.kind !== "folder") return null;
  return (
    <Button size="sm" variant="outline" onClick={() => onMerge(last.id)}>
      Merge these folders…
    </Button>
  );
}

/**
 * Warns when the vault holds the same code or the same folder name more than once, as after a
 * sync that brought in what was already here. The entry list owns the lookup and passes what it
 * found, so the marks on the cards and this notice describe the same doubles. Closed until
 * opened; gone when the doubles are. Doubles can be deleted one at a time or, in select mode,
 * several at once after one question; folders that share a name can be merged instead.
 */
export function LookAlikesNotice({
  found,
  onDelete,
  onMerge,
}: {
  /** What the look-alikes lookup found; `null` until it answers. */
  found: LookAlikesView | null;
  onDelete: (doomed: Doomed) => void;
  /** Opens the merge flow for one of a doubled folder group's folders. */
  onMerge: (folderId: string) => void;
}) {
  const [ticked, setTicked] = useState<ReadonlySet<string>>(new Set());
  const [confirming, setConfirming] = useState(false);

  if (!found || (found.accounts.length === 0 && found.folders.length === 0)) return null;

  const groups = groupsOf(found);
  const everyMember = groups.flatMap((group) => group.members);
  const chosen = everyMember.filter((member) => ticked.has(member.id));
  const wholeGroups = groups.filter((group) => group.members.every((m) => ticked.has(m.id)));

  function toggle(id: string) {
    setConfirming(false);
    setTicked((current) => {
      const next = new Set(current);
      if (!next.delete(id)) next.add(id);
      return next;
    });
  }

  function untickAll() {
    setTicked(new Set());
    setConfirming(false);
  }

  function deleteChosen() {
    onDelete(doomedBy(chosen));
    untickAll();
  }

  const selectionBar = (
    <div className="flex flex-wrap items-center gap-2">
      <Button
        size="sm"
        variant="outline"
        disabled={!everyMember.some((member) => member.olderCopy)}
        onClick={() => {
          setConfirming(false);
          setTicked(new Set(everyMember.filter((m) => m.olderCopy).map((m) => m.id)));
        }}
      >
        Tick the older exact copies
      </Button>
      <Button
        size="sm"
        variant="destructive"
        disabled={chosen.length === 0}
        onClick={() => setConfirming(true)}
      >
        Delete selected ({chosen.length})
      </Button>
      <Button size="sm" variant="outline" disabled={chosen.length === 0} onClick={untickAll}>
        Untick all
      </Button>
    </div>
  );

  const question = confirming && chosen.length > 0 && (
    <Notice tone="error">
      <div className="flex flex-col gap-2">
        {wholeGroups.length > 0 ? (
          wholeGroups.map((group) => <p key={group.title}>{group.losingAll}</p>)
        ) : (
          <p>
            Delete {chosen.length} {chosen.length === 1 ? "thing" : "things"}?
          </p>
        )}
        <div className="flex gap-2">
          <Button size="sm" variant="destructive" onClick={deleteChosen}>
            {wholeGroups.length > 0 ? "Delete all copies" : `Yes, delete ${chosen.length}`}
          </Button>
          <Button size="sm" variant="outline" onClick={() => setConfirming(false)}>
            Keep them
          </Button>
        </div>
      </div>
    </Notice>
  );

  function memberRow(member: Member) {
    const label = `${member.name} (${member.detail})`;
    return (
      <div key={member.id} className="flex flex-wrap items-center gap-2">
        <input
          type="checkbox"
          aria-label={`Select ${label}`}
          checked={ticked.has(member.id)}
          onChange={() => toggle(member.id)}
        />
        <span className="mr-auto">
          {member.name} <span className="text-muted-foreground">({member.detail})</span>{" "}
          <span
            className="text-muted-foreground"
            title={new Date(member.editedMs).toLocaleString()}
          >
            edited {timeAgo(member.editedMs)}
          </span>
        </span>
      </div>
    );
  }

  return (
    <details
      aria-label="Look-alikes"
      className="group rounded-md border border-amber-600 p-3 text-sm"
    >
      <summary
        className={`flex cursor-pointer items-center gap-2 font-medium ${STATE_COLOR.warning}`}
      >
        <TriangleAlert className="size-4" /> Some items appear more than once ({groups.length})
        <ChevronDown className="ml-auto size-4 transition-transform group-open:rotate-180" />
      </summary>
      <div className="mt-2 flex flex-col gap-3">
        {selectionBar}
        {question}
        {groups.map((group) => (
          <div key={group.members.map((m) => m.id).join()} className="flex flex-col gap-1">
            <div className="flex flex-wrap items-center gap-2">
              <p className="font-medium">{group.title}</p>
              {mergeAction(group, onMerge)}
            </div>
            {group.members.map(memberRow)}
          </div>
        ))}
      </div>
    </details>
  );
}
