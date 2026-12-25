import { useEffect, useMemo, useState } from "react";

import { ArrowUp, ChevronDown, ChevronRight } from "lucide-react";

import { Button } from "@/components/ui/button";
import { Notice } from "@/components/notice";
import { FolderBadge } from "@/features/folders/looks";
import { ChooseSyncFile } from "@/features/sync/ChooseSyncFile";
import { useApi } from "@/ipc/api-context";
import type {
  ImportDecision,
  ImportItemView,
  ImportPreview,
  ImportResult,
  ImportStatus,
  ImportSyncView,
} from "@/ipc/client";
import { describeError } from "@/ipc/error-message";

const STATUS_TEXT: Record<ImportStatus, string> = {
  new: "New",
  duplicate_in_vault: "Already in the vault",
  duplicate_in_file: "Repeated in this file",
  conflict: "Same name, different key",
  already_under_other_name: "Already in the vault under another name",
};

/** The at-a-glance mark on a card that is not new; the full wording stays under the title. */
const STATUS_MARK: Partial<Record<ImportStatus, { label: string; className: string }>> = {
  duplicate_in_vault: {
    label: "Duplicate",
    className: "bg-amber-500/15 text-amber-700 dark:text-amber-300",
  },
  duplicate_in_file: {
    label: "Repeated in file",
    className: "bg-amber-500/15 text-amber-700 dark:text-amber-300",
  },
  conflict: { label: "Conflict", className: "bg-red-500/15 text-red-700 dark:text-red-300" },
  already_under_other_name: {
    label: "Other name",
    className: "bg-amber-500/15 text-amber-700 dark:text-amber-300",
  },
};

function itemTitle(item: ImportItemView): string {
  return item.issuer === "" ? item.account : `${item.issuer} · ${item.account}`;
}

/** Shows what importing would do, lets the user change it per account, and applies it. */
export function ImportPreviewStep({
  preview,
  onApplied,
  onCancel,
}: {
  preview: ImportPreview;
  onApplied: (result: ImportResult) => void;
  onCancel: () => void;
}) {
  const api = useApi();
  const suggested = useMemo(
    () => Object.fromEntries(preview.items.map((item) => [item.item_id, item.default_decision])),
    [preview],
  );
  const [decisions, setDecisions] = useState<Record<number, ImportDecision>>(suggested);
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [collapsed, setCollapsed] = useState<Record<number, boolean>>({});
  const [scrolled, setScrolled] = useState(false);
  // Whether each sync target the file carries is adopted; a target left out reads as adopted.
  const [syncDecisions, setSyncDecisions] = useState<Record<string, boolean>>({});

  // A long folder list scrolls the page; the to-top button appears once it does.
  useEffect(() => {
    const onScroll = () => setScrolled(window.scrollY > 300);
    window.addEventListener("scroll", onScroll, { passive: true });
    return () => window.removeEventListener("scroll", onScroll);
  }, []);

  const chosen = Object.values(decisions);
  const adding = chosen.filter((decision) => decision === "add").length;
  const replacing = chosen.filter((decision) => decision === "replace").length;

  async function apply() {
    setBusy(true);
    try {
      onApplied(
        await api.importApply(
          preview.items.map((item) => ({ item_id: item.item_id, decision: decisions[item.item_id] })),
          preview.syncs.map((target) => ({
            sync_id: target.sync_id,
            adopt: syncDecisions[target.sync_id] ?? true,
          })),
        ),
      );
    } catch (error) {
      setProblem(describeError(error));
      setBusy(false);
    }
  }

  const set = (id: number, decision: ImportDecision) =>
    setDecisions((current) => ({ ...current, [id]: decision }));

  // The export file shows its folders as sections (ADR-0052); the other formats have none.
  const itemsByFolder = useMemo(() => {
    const map = new Map<number, ImportItemView[]>();
    for (const item of preview.items) {
      if (item.folder !== null) {
        const list = map.get(item.folder) ?? [];
        list.push(item);
        map.set(item.folder, list);
      }
    }
    return map;
  }, [preview]);
  const outsideFolders = preview.items.filter((item) => item.folder === null);
  const depthOf = (index: number): number => {
    const seen = new Set<number>([index]);
    let depth = 0;
    let parent = preview.folders[index]?.parent ?? null;
    while (parent !== null && preview.folders[parent] !== undefined && !seen.has(parent)) {
      depth += 1;
      seen.add(parent);
      parent = preview.folders[parent].parent ?? null;
    }
    return depth;
  };

  return (
    <section aria-label="Import preview" className="flex flex-col gap-4">
      <h2 className="text-lg font-semibold">Review the import</h2>
      <p>
        {preview.items.length} {preview.items.length === 1 ? "account" : "accounts"} found
        {preview.skipped.length > 0 && `, ${preview.skipped.length} lines could not be read`}.
      </p>

      {preview.skipped.length > 0 && (
        <details>
          <summary className="cursor-pointer">Lines that could not be read</summary>
          <ul className="mt-2 list-disc pl-5 text-sm">
            {preview.skipped.map((line) => (
              <li key={line.position}>
                Line {line.position}: {line.reason}
              </li>
            ))}
          </ul>
        </details>
      )}

      {preview.items.length > 0 && (
        <>
          <div className="flex gap-2">
            <Button
              variant="outline"
              size="sm"
              onClick={() =>
                setDecisions(Object.fromEntries(preview.items.map((item) => [item.item_id, "skip"])))
              }
            >
              Skip all
            </Button>
            <Button variant="outline" size="sm" onClick={() => setDecisions(suggested)}>
              Suggested choices
            </Button>
          </div>
          {preview.folders.length > 0 ? (
            <div className="flex flex-col gap-3">
              {preview.folders.map((folder, index) => {
                const items = itemsByFolder.get(index) ?? [];
                return (
                  <details
                    key={`folder-${index}`}
                    className="rounded-lg border"
                    open={!collapsed[index]}
                    style={{ marginLeft: `${depthOf(index) * 16}px` }}
                  >
                    <summary
                      className="flex cursor-pointer list-none items-center gap-2 p-3 font-medium [&::-webkit-details-marker]:hidden"
                      onClick={(event) => {
                        event.preventDefault();
                        setCollapsed((current) => ({ ...current, [index]: !current[index] }));
                      }}
                    >
                      {collapsed[index] ? (
                        <ChevronRight className="size-4 shrink-0" aria-hidden />
                      ) : (
                        <ChevronDown className="size-4 shrink-0" aria-hidden />
                      )}
                      <FolderBadge color={folder.color} icon={folder.icon} />
                      <span>
                        {folder.name} — {items.length} {items.length === 1 ? "account" : "accounts"}
                      </span>
                    </summary>
                    <ul className="flex flex-col gap-2 px-3 pb-3">
                      {items.map((item) => (
                        <ItemCard
                          key={item.item_id}
                          item={item}
                          value={decisions[item.item_id]}
                          onChange={(d) => set(item.item_id, d)}
                        />
                      ))}
                    </ul>
                  </details>
                );
              })}
              {outsideFolders.length > 0 && (
                <div className="rounded-lg border">
                  <h3 className="p-3 font-medium">
                    Outside folders — {outsideFolders.length}{" "}
                    {outsideFolders.length === 1 ? "account" : "accounts"}
                  </h3>
                  <ul className="flex flex-col gap-2 px-3 pb-3">
                    {outsideFolders.map((item) => (
                      <ItemCard
                        key={item.item_id}
                        item={item}
                        value={decisions[item.item_id]}
                        onChange={(d) => set(item.item_id, d)}
                      />
                    ))}
                  </ul>
                </div>
              )}
            </div>
          ) : (
            <ul className="flex flex-col gap-2">
              {preview.items.map((item) => (
                <ItemCard
                  key={item.item_id}
                  item={item}
                  value={decisions[item.item_id]}
                  onChange={(d) => set(item.item_id, d)}
                />
              ))}
            </ul>
          )}
        </>
      )}

      {preview.syncs.length > 0 && (
        <div className="flex flex-col gap-3">
          <h3 className="font-medium">
            Sync targets — {preview.syncs.length}{" "}
            {preview.syncs.length === 1 ? "target" : "targets"}
          </h3>
          {preview.syncs.map((target) => (
            <SyncTargetRow
              key={target.sync_id}
              target={target}
              adopted={syncDecisions[target.sync_id] ?? true}
              onAdoptedChange={(adopt) =>
                setSyncDecisions((current) => ({ ...current, [target.sync_id]: adopt }))
              }
            />
          ))}
        </div>
      )}

      <Notice tone="info">
        Will add {adding}, replace {replacing}, skip {preview.items.length - adding - replacing}.
      </Notice>
      {problem && (
        <Notice tone="error">
          {problem}
        </Notice>
      )}
      <div className="flex gap-2">
        <Button disabled={busy || adding + replacing === 0} onClick={() => void apply()}>
          Import {adding + replacing} {adding + replacing === 1 ? "account" : "accounts"}
        </Button>
        <Button variant="outline" onClick={onCancel} disabled={busy}>
          Cancel
        </Button>
      </div>
      {scrolled && (
        <Button
          variant="outline"
          className="fixed bottom-4 right-4 z-10"
          onClick={() => window.scrollTo({ top: 0, behavior: "smooth" })}
        >
          <ArrowUp className="size-4" aria-hidden />
          To top
        </Button>
      )}
    </section>
  );
}

function ItemCard({
  item,
  value,
  onChange,
}: {
  item: ImportItemView;
  value: ImportDecision;
  onChange: (decision: ImportDecision) => void;
}) {
  const mark = STATUS_MARK[item.status];
  return (
    <li className="flex flex-col gap-1 rounded-lg border p-3">
      <div className="flex items-center gap-2">
        <p className="font-medium">{itemTitle(item)}</p>
        {mark !== undefined && (
          <span
            className={`rounded-full px-2 py-0.5 text-xs font-medium ${mark.className}`}
          >
            {mark.label}
          </span>
        )}
      </div>
      <p className="text-sm text-muted-foreground">
        {STATUS_TEXT[item.status]}
        {item.matches !== null && ` (${item.matches})`}
      </p>
      <Choice item={item} value={value} onChange={onChange} />
    </li>
  );
}

function Choice({
  item,
  value,
  onChange,
}: {
  item: ImportItemView;
  value: ImportDecision;
  onChange: (decision: ImportDecision) => void;
}) {
  const title = itemTitle(item);
  if (item.status === "new") {
    return (
      <label className="flex items-center gap-2 text-sm">
        <input
          type="checkbox"
          checked={value === "add"}
          onChange={(event) => onChange(event.target.checked ? "add" : "skip")}
        />
        Import {title}
      </label>
    );
  }
  return (
    <select
      aria-label={`Action for ${title}`}
      className="rounded-md border bg-background px-2 py-1 text-sm"
      value={value}
      onChange={(event) => onChange(event.target.value as ImportDecision)}
    >
      <option value="skip">Skip</option>
      <option value="add">Keep both (add as new)</option>
      {item.can_replace && <option value="replace">Replace the existing one</option>}
    </select>
  );
}

/**
 * One sync target the export file carries (ADR-0052): adopted or skipped, and — when this device
 * cannot reach the file's own place — pointed at a file chosen here, kept for the target.
 */
function SyncTargetRow({
  target,
  adopted,
  onAdoptedChange,
}: {
  target: ImportSyncView;
  adopted: boolean;
  onAdoptedChange: (adopt: boolean) => void;
}) {
  const api = useApi();
  const [chosen, setChosen] = useState<string | null>(null);
  return (
    <div className="flex flex-col gap-2 rounded-lg border p-3">
      <div className="flex items-center gap-2">
        <p className="font-medium">{target.name}</p>
        {target.held && (
          <span className="rounded-full bg-slate-500/15 px-2 py-0.5 text-xs font-medium text-slate-700 dark:text-slate-300">
            Already in this vault
          </span>
        )}
      </div>
      {target.held ? (
        <p className="text-sm text-muted-foreground">
          This vault already has this target, so it is kept as it is and adopting changes nothing.
        </p>
      ) : (
        <>
          <p className="text-sm text-muted-foreground">
            {target.reachable
              ? `Syncs with the file at ${target.location}.`
              : "The file is not where the other device kept it."}
          </p>
          <label className="flex items-center gap-2 text-sm">
            <input
              type="checkbox"
              checked={adopted}
              onChange={(event) => onAdoptedChange(event.target.checked)}
            />
            Adopt {target.name}
          </label>
          {adopted && !target.reachable && (
            <div className="flex flex-col gap-1">
              <ChooseSyncFile
                purpose="open"
                label="Choose the file…"
                chooseFile={(purpose) => api.chooseImportSyncFile(target.sync_id, purpose)}
                onChosen={setChosen}
              />
              {chosen !== null && (
                <p className="text-sm text-muted-foreground">Will use: {chosen}</p>
              )}
            </div>
          )}
        </>
      )}
    </div>
  );
}
