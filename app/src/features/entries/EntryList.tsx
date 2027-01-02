import { ArrowLeft, Pencil, TriangleAlert } from "lucide-react";
import { useEffect, useMemo, useState } from "react";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Notice } from "@/components/notice";
import { FolderBadge } from "@/features/folders/looks";
import { FolderCard } from "@/features/folders/FolderCard";
import { useSyncTargets } from "@/features/sync/useSyncTargets";
import { useApi } from "@/ipc/api-context";
import { IpcCallError, type EntryView } from "@/ipc/client";
import { describeError } from "@/ipc/error-message";
import type { FolderView } from "@/ipc/generated/FolderView";
import type { LookAlikesView } from "@/ipc/generated/LookAlikesView";
import { useBack } from "@/lib/use-back";
import { cn } from "@/lib/utils";

import { loadSettings } from "@/features/settings/settings";

import { copyWithAutoClear } from "./clipboard";
import { DROP_ATTRIBUTE, useEntryDrag } from "./drag";
import type { StartWith } from "./EntryForm";
import { EntryRow } from "./EntryRow";
import { allTags, filterEntries, filterFolders } from "./filter";
import { type Doomed, LookAlikesNotice } from "./LookAlikesNotice";
import { SelectionBar } from "./SelectionBar";
import { useMoveConfirmation } from "@/features/sync/useMoveConfirmation";
import { useEntries } from "./useEntries";

function copyWithConfiguredDelay(text: string): Promise<void> {
  return copyWithAutoClear(text, loadSettings().clipboardClearSeconds * 1000);
}

function deletedMessage(accounts: number, folders: number): string {
  const counted = (count: number, noun: string) => count + ' ' + noun + (count === 1 ? '' : 's');
  const parts = [
    accounts > 0 ? counted(accounts, 'account') : null,
    folders > 0 ? counted(folders, 'folder') : null,
  ];
  return 'Deleted ' + parts.filter(Boolean).join(' and ') + '.';
}

export type OpenFolder = [id: string | null, set: (id: string | null) => void];

export function EntryList({
  onEdit,
  onEditFolder,
  copy = copyWithConfiguredDelay,
  openFolder,
}: {
  onEdit: (entry: EntryView, startWith?: StartWith) => void;
  /** Opens the folder editor: for a folder, or `null` for a new one. */
  onEditFolder: (folder: FolderView | null, startMerging?: boolean) => void;
  copy?: (text: string) => Promise<void>;
  /** The open folder, kept by a parent that outlives this list; otherwise the list keeps it. */
  openFolder?: OpenFolder;
}) {
  const api = useApi();
  const { entries, folders, error, reload } = useEntries();
  const targets = useSyncTargets();
  const keptIn = (folder: FolderView) => {
    if (targets.length < 2) {
      return undefined;
    }
    const target = targets.find((candidate) => candidate.id === folder.sync_target);
    return target ? `Kept in ${target.name}` : "Kept on this device only";
  };
  const [query, setQuery] = useState("");
  const [tag, setTag] = useState<string | null>(null);
  const [notice, setNotice] = useState<{ tone: "success" | "error"; text: string } | null>(null);
  const ownFolder = useState<string | null>(null);
  const [openId, setOpenId] = openFolder ?? ownFolder;
  /** The ids chosen so far; `null` when not selecting. */
  const [selection, setSelection] = useState<ReadonlySet<string> | null>(null);
  /** What the doubles lookup found; the marks on the cards and the warning share it. */
  const [doubles, setDoubles] = useState<LookAlikesView | null>(null);
  /** Why the doubles lookup could not run, if it could not; shown so a failure is never silent. */
  const [doublesError, setDoublesError] = useState<string | null>(null);
  /** The account the same-code view is anchored on; `null` when the list shows its usual shape. */
  const [sameKeyCode, setSameKeyCode] = useState<string | null>(null);

  const tags = useMemo(() => allTags(entries ?? []), [entries]);
  const folderNames = useMemo(
    () => new Map(folders.map((folder) => [folder.id, folder.name])),
    [folders],
  );
  const sameCodeGroups = useMemo(() => {
    const groups = new Map<string, string[]>();
    for (const group of doubles?.accounts ?? []) {
      const ids = group.map((member) => member.id);
      for (const id of ids) groups.set(id, ids);
    }
    return groups;
  }, [doubles]);
  /** The anchored account's group, re-derived from the current doubles, so the view heals itself. */
  const sameGroup = sameKeyCode === null ? null : sameCodeGroups.get(sameKeyCode) ?? null;
  // A folder that is gone (deleted on another device) closes itself.
  const open = folders.find((folder) => folder.id === openId) ?? null;
  useBack(open === null ? null : () => setOpenId(null));
  const { hideCodes, twoColumns } = loadSettings();
  const searching = query.trim() !== "" || tag !== null;

  // The list is reloaded every second; the lookup runs again only when something it reads changed.
  const contents = JSON.stringify([
    entries?.map((entry) => [entry.id, entry.updated_at_ms, entry.folder_id]),
    folders.map((folder) => [folder.id, folder.name]),
  ]);

  // One lookup feeds the marks on the cards and the warning, so the two can never disagree.
  useEffect(() => {
    let current = true;
    api.lookAlikes().then(
      (result) => {
        if (current) {
          setDoubles(result);
          setDoublesError(null);
        }
      },
      (failure) => {
        if (current) {
          // The doubles lookup only ever reports names and ids, so its failure text is safe to show.
          setDoublesError(
            failure instanceof IpcCallError
              ? describeError(failure)
              : failure instanceof Error
                ? failure.message
                : String(failure),
          );
        }
      },
    );
    return () => {
      current = false;
    };
  }, [api, contents]);

  const { confirmMove, moveDialog } = useMoveConfirmation();

  async function run(action: () => Promise<unknown>, success?: string) {
    try {
      if ((await action()) === false) {
        return;
      }
      setNotice(success === undefined ? null : { tone: "success", text: success });
      await reload();
    } catch (failure) {
      setNotice({ tone: "error", text: describeError(failure) });
    }
  }

  /** Moves accounts one by one, after asking if any of them would change sync. */
  function move(entryIds: string[], folderId: string | null, success?: string, after?: () => void) {
    void run(async () => {
      if (!(await confirmMove(entryIds, folderId))) {
        return false;
      }
      for (const entryId of entryIds) {
        await api.putEntryInFolder(entryId, folderId);
      }
      after?.();
    }, success);
  }

  const { drag, gripFor } = useEntryDrag(
    (entryId, folderId) => {
      const dropped = entries?.find((entry) => entry.id === entryId);
      if (dropped && dropped.folder_id !== folderId) {
        move([entryId], folderId);
      }
    },
    (entryId, otherId) => {
      const position = entries?.findIndex((entry) => entry.id === otherId) ?? -1;
      if (position >= 0) {
        void run(() => api.moveEntry(entryId, position));
      }
    },
  );
  // Folders use the same gesture; a folder dropped on a folder takes its place.
  const { drag: folderDrag, gripFor: folderGripFor } = useEntryDrag(
    (folderId, otherId) => {
      const position = folders.findIndex((folder) => folder.id === otherId);
      if (position >= 0 && otherId !== folderId) {
        void run(() => api.moveFolder(folderId, position));
      }
    },
    () => undefined,
  );
  const folderOver = folderDrag?.over ?? null;
  const placeOfFolder =
    folderOver && "folderId" in folderOver && folderOver.folderId !== folderDrag?.entryId
      ? folderOver.folderId
      : undefined;
  const over = drag?.over ?? null;
  const overFolder = over && "folderId" in over ? over.folderId : undefined;
  const overEntry = over && "entryId" in over ? over.entryId : undefined;

  if (entries === null) {
    return error ? (
      <Notice tone="error">
        {error}
      </Notice>
    ) : (
      <p className="text-muted-foreground">Loading accounts…</p>
    );
  }

  const found = searching ? filterEntries(entries, query, tag, folderNames) : null;
  const foundFolders = searching && tag === null ? filterFolders(folders, query) : [];
  const visible =
    sameGroup !== null
      ? entries.filter((entry) => sameGroup.includes(entry.id))
      : found ??
        entries.filter((entry) =>
          open === null
            ? entry.folder_id === null || !folderNames.has(entry.folder_id)
            : entry.folder_id === open.id,
        );

  /** The name of the folder an account is in, if that folder exists. */
  const folderOf = (entry: EntryView) =>
    entry.folder_id === null ? undefined : folderNames.get(entry.folder_id);

  /** Shows every account that holds the code of the marked one, wherever the list was. */
  function showSameCode(entryId: string) {
    setSameKeyCode(entryId);
    setQuery("");
    setTag(null);
    setOpenId(null);
  }

  function toggleSelected(id: string) {
    setSelection((current) => {
      const next = new Set(current);
      if (!next.delete(id)) {
        next.add(id);
      }
      return next;
    });
  }

  const moveSelected = (folderId: string | null) => {
    const moving = entries.filter(
      (entry) => selection?.has(entry.id) && entry.folder_id !== folderId,
    );
    const target = folderId === null ? "no folder" : (folderNames.get(folderId) ?? "the folder");
    move(
      moving.map((entry) => entry.id),
      folderId,
      `Moved ${moving.length} ${moving.length === 1 ? "account" : "accounts"} to ${target}.`,
      () => setSelection(null),
    );
  };

  function deleteLookAlikes({ accounts, folders: doomed }: Doomed) {
    void run(async () => {
      for (const id of accounts) {
        await api.deleteEntry(id);
      }
      for (const id of doomed) {
        await api.deleteFolder(id);
      }
    }, deletedMessage(accounts.length, doomed.length));
  }

  function rows() {
    return visible.map((entry) => {
      const group = sameCodeGroups.get(entry.id);
      return (
        <EntryRow
          key={entry.id}
          entry={entry}
          sameCode={
            group === undefined
              ? undefined
              : { count: group.length, onShow: () => showSameCode(entry.id) }
          }
          folderName={
            searching && entry.folder_id !== null ? folderNames.get(entry.folder_id) : undefined
          }
          hideCodes={hideCodes}
          compact={twoColumns}
          grip={
            searching
              ? undefined
              : gripFor(entry.id, `${entry.issuer} · ${entry.account}`)
          }
          selection={
            selection ? {
              selected: selection.has(entry.id),
              onToggle: () => toggleSelected(entry.id),
            } : undefined
          }
          onSelect={() => setSelection(new Set([entry.id]))}
          onMoveOut={
            folderOf(entry) === undefined
              ? undefined
              : () => move([entry.id], null, `Moved out of ${folderOf(entry)}.`)
          }
          onCopy={(code) => void run(() => copy(code), "Code copied. It will be cleared shortly.")}
          onNextCode={() => void run(() => api.advanceCounter(entry.id))}
          onEdit={(startWith) => onEdit(entry, startWith)}
          dropHere={overEntry === entry.id && drag?.entryId !== entry.id}
        />
      );
    });
  }

  function nothing() {
    if (searching) {
      return "No account matches.";
    }
    if (sameGroup !== null) {
      return "No account holds this code any more.";
    }
    if (open !== null) {
      return "No accounts in this folder yet. Open an account and choose this folder for it.";
    }
    return folders.length === 0 ? "No accounts yet." : null;
  }

  const empty =
    visible.length === 0 &&
    foundFolders.length === 0 &&
    (searching || open !== null || sameGroup !== null || folders.length === 0);

  return (
    <section aria-label="Accounts" className="flex flex-col gap-3">
      <div className="flex gap-2">
        <Input
          type="search"
          aria-label="Search accounts"
          placeholder="Search"
          value={query}
          onChange={(event) => {
            setQuery(event.target.value);
            setSameKeyCode(null);
          }}
        />
        <select
          aria-label="Filter by tag"
          className="rounded-md border bg-background px-2"
          value={tag ?? ""}
          onChange={(event) => {
            setTag(event.target.value === "" ? null : event.target.value);
            setSameKeyCode(null);
          }}
        >
          <option value="">All tags</option>
          {tags.map((name) => (
            <option key={name} value={name}>
              {name}
            </option>
          ))}
        </select>
      </div>
      {selection && (
        <SelectionBar
          count={selection.size}
          folders={folders}
          onSelectAll={() => setSelection(new Set(visible.map((entry) => entry.id)))}
          onMove={moveSelected}
          onCancel={() => setSelection(null)}
        />
      )}
      {error && (
        <Notice tone="error">
          {error}
        </Notice>
      )}
      {doublesError && (
        <Notice tone="error">
          Could not check the list for duplicates: {doublesError}
        </Notice>
      )}
      {moveDialog}
      <div className="min-h-7">{notice && <Notice tone={notice.tone} compact>{notice.text}</Notice>}</div>
      {!searching && open !== null && (
        <div
          {...{ [DROP_ATTRIBUTE]: "" }}
          className={cn(
            "flex items-center gap-2 rounded-xl",
            overFolder === null && "ring-2 ring-primary",
          )}
        >
          <Button
            variant="ghost"
            size="icon"
            aria-label="Back to all accounts"
            onClick={() => setOpenId(null)}
          >
            <ArrowLeft />
          </Button>
          <FolderBadge color={open.color} icon={open.icon} image={open.icon_image} />
          <h2 className="min-w-0 flex-1 truncate text-lg font-semibold">{open.name}</h2>
          <Button
            variant="ghost"
            size="icon"
            aria-label={`Edit folder ${open.name}`}
            onClick={() => onEditFolder(open)}
          >
            <Pencil />
          </Button>
        </div>
      )}
      {!searching && open === null && sameGroup === null && (
        <Button variant="outline" className="self-start" onClick={() => onEditFolder(null)}>
          New folder
        </Button>
      )}
      {!searching && open === null && sameGroup === null && (
        <LookAlikesNotice
          found={doubles}
          onDelete={deleteLookAlikes}
          onMerge={(id) => {
            const folder = folders.find((candidate) => candidate.id === id);
            if (folder) onEditFolder(folder, true);
          }}
        />
      )}
      {sameGroup !== null && (
        <div className="flex flex-wrap items-center gap-2 rounded-md border border-amber-600 p-3 text-sm">
          <TriangleAlert className="size-4 shrink-0 text-amber-600" />
          <p className="min-w-0 flex-1">
            Showing {sameGroup.length} accounts that hold the same code.
          </p>
          <Button size="sm" variant="outline" onClick={() => setSameKeyCode(null)}>
            Show all accounts
          </Button>
        </div>
      )}
      {empty ? (
        <p className="text-muted-foreground">{nothing()}</p>
      ) : (
        <ul className={twoColumns ? "grid grid-cols-2 gap-2" : "flex flex-col gap-2"}>
          {searching
            ? foundFolders.map((folder) => (
                <FolderCard
                  key={folder.id}
                  folder={folder}
                  onOpen={() => {
                    setQuery("");
                    setTag(null);
                    setOpenId(folder.id);
                  }}
                  onEdit={() => onEditFolder(folder)}
                  keptIn={keptIn(folder)}
                />
              ))
            : open === null &&
              sameGroup === null &&
              folders.map((folder) => (
                <FolderCard
                  key={folder.id}
                  folder={folder}
                  onOpen={() => setOpenId(folder.id)}
                  onEdit={() => onEditFolder(folder)}
                  dropHere={overFolder === folder.id || placeOfFolder === folder.id}
                  grip={folderGripFor(folder.id, folder.name)}
                  keptIn={keptIn(folder)}
                />
              ))}
          {rows()}
        </ul>
      )}
      {(drag ?? folderDrag) && (
        <div
          aria-hidden
          style={{ left: (drag ?? folderDrag)?.x, top: (drag ?? folderDrag)?.y }}
          className="pointer-events-none fixed z-50 max-w-60 -translate-x-1/2 -translate-y-full truncate rounded-lg border bg-background px-3 py-2 text-sm font-semibold shadow-lg"
        >
          {(drag ?? folderDrag)?.label}
        </div>
      )}
    </section>
  );
}
