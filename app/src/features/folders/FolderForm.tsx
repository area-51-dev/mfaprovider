import { useState, type FormEvent } from "react";

import { IconUpload } from "@/components/icon";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Notice } from "@/components/notice";
import { useApi } from "@/ipc/api-context";
import { describeError } from "@/ipc/error-message";
import type { FolderView } from "@/ipc/generated/FolderView";
import type { SyncTargetView } from "@/ipc/generated/SyncTargetView";
import { useSyncTargets } from "@/features/sync/useSyncTargets";
import { STORED_ICON_MIME, type IconImage } from "@/lib/icon";

import { countText } from "./count-text";
import { MergeFolder } from "./MergeFolder";
import {
  DEFAULT_COLOR,
  DEFAULT_ICON,
  FOLDER_COLORS,
  FOLDER_ICONS,
  SWATCH,
} from "./look-options";
import { FolderBadge } from "./looks";

const THIS_DEVICE_ONLY = "__this-device-only__";

/** Where a folder is kept now, or, for a new one, where it will be unless told otherwise. */
function currentPlace(folder: FolderView | null, targets: SyncTargetView[]): string {
  if (folder) {
    return folder.sync_target ?? THIS_DEVICE_ONLY;
  }
  return targets.find((target) => target.is_default)?.id ?? THIS_DEVICE_ONLY;
}

/** Making a folder, or changing or deleting one (ADR-0030, ADR-0034). */
export function FolderForm({
  folder,
  startMerging = false,
  onDone,
  onCancel,
}: {
  folder: FolderView | null;
  /** Opens straight on merging this folder into another. */
  startMerging?: boolean;
  onDone: () => void;
  onCancel: () => void;
}) {
  const api = useApi();
  const [name, setName] = useState(folder?.name ?? "");
  const [color, setColor] = useState(folder?.color ?? DEFAULT_COLOR);
  const [icon, setIcon] = useState(folder?.icon ?? DEFAULT_ICON);
  const [iconImage, setIconImage] = useState<IconImage | null>(
    folder?.icon_image ? { base64: folder.icon_image, mime: STORED_ICON_MIME } : null,
  );
  const [clearIconImage, setClearIconImage] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [confirmingDelete, setConfirmingDelete] = useState(false);
  const [merging, setMerging] = useState(startMerging);
  const [confirmingPlace, setConfirmingPlace] = useState(false);
  const targets = useSyncTargets();
  const [chosenPlace, setChosenPlace] = useState<string | null>(null);
  const was = currentPlace(folder, targets);
  const place = chosenPlace ?? was;

  async function perform(action: () => Promise<unknown>) {
    setBusy(true);
    setProblem(null);
    try {
      await action();
      onDone();
    } catch (error) {
      setProblem(describeError(error));
      setBusy(false);
    }
  }

  function save(event: FormEvent) {
    event.preventDefault();
    if (name.trim() === "") {
      setProblem("Give the folder a name.");
      return;
    }
    if (folder && place !== was) {
      setConfirmingPlace(true);
      return;
    }
    store();
  }

  function store() {
    void perform(async () => {
      const id = folder?.id ?? "";
      const saved = folder
        ? await api
            .editFolder(id, {
              name,
              color,
              icon,
              icon_image_base64: clearIconImage ? null : (iconImage?.base64 ?? null),
              clear_icon_image: clearIconImage,
            })
            .then(() => id)
        : await api.addFolder({
            name,
            color,
            icon,
            icon_image_base64: iconImage?.base64 ?? null,
          });
      if (place !== was) {
        await api.placeFolder(saved, place === THIS_DEVICE_ONLY ? null : place);
      }
    });
  }

  if (folder && merging) {
    return <MergeFolder folder={folder} onDone={onDone} onCancel={() => setMerging(false)} />;
  }

  if (folder && confirmingPlace) {
    const name = (id: string) => targets.find((target) => target.id === id)?.name;
    const placeName = (id: string) => (id === THIS_DEVICE_ONLY ? "this device only" : `sync ${name(id)}`);
    return (
      <div role="alertdialog" aria-label="Change where this syncs" className="flex flex-col gap-3">
        <p>
          Move the folder {folder.name} and everything in it from {placeName(was)} to{" "}
          {placeName(place)}? What leaves a sync is deleted from it, on your other devices too.
        </p>
        {problem && <Notice tone="error">{problem}</Notice>}
        <div className="flex gap-2">
          <Button disabled={busy} onClick={store}>
            Move
          </Button>
          <Button variant="outline" onClick={() => setConfirmingPlace(false)}>
            Cancel
          </Button>
        </div>
      </div>
    );
  }

  if (folder && confirmingDelete) {
    return (
      <div role="alertdialog" aria-label="Delete folder" className="flex flex-col gap-3">
        <p>
          Delete the folder {folder.name}? Its {countText(folder.account_count)} are kept, move out
          of the folder and stay in the same sync.
        </p>
        {problem && (
          <Notice tone="error">
            {problem}
          </Notice>
        )}
        <div className="flex gap-2">
          <Button
            variant="destructive"
            disabled={busy}
            onClick={() => void perform(() => api.deleteFolder(folder.id))}
          >
            Delete folder
          </Button>
          <Button variant="outline" disabled={busy} onClick={() => setConfirmingDelete(false)}>
            Keep it
          </Button>
        </div>
      </div>
    );
  }

  return (
    <form className="flex flex-col gap-4" onSubmit={save}>
      <h2 className="text-lg font-semibold">{folder ? "Edit folder" : "New folder"}</h2>
      <div className="flex items-center gap-3">
        <FolderBadge color={color} icon={icon} image={iconImage?.base64 ?? null} />
        <div className="flex flex-1 flex-col gap-2">
          <Label htmlFor="folder-name">Folder name</Label>
          <Input
            id="folder-name"
            autoComplete="off"
            maxLength={64}
            value={name}
            onChange={(event) => setName(event.target.value)}
          />
        </div>
      </div>
      <fieldset className="flex flex-col gap-2">
        <legend className="mb-1 text-sm font-medium">Colour</legend>
        <div className="flex flex-wrap gap-2">
          {FOLDER_COLORS.map((candidate) => (
            <button
              key={candidate}
              type="button"
              role="radio"
              aria-checked={candidate === color}
              aria-label={`Colour ${candidate}`}
              onClick={() => setColor(candidate)}
              className={`size-8 rounded-full ${SWATCH[candidate]} outline-none focus-visible:ring-3 focus-visible:ring-ring/50 ${
                candidate === color ? "ring-2 ring-foreground ring-offset-2 ring-offset-background" : ""
              }`}
            />
          ))}
        </div>
      </fieldset>
      <fieldset className="flex flex-col gap-2">
        <legend className="mb-1 text-sm font-medium">Icon</legend>
        <div className="flex flex-wrap gap-2">
          {Object.entries(FOLDER_ICONS).map(([candidate, Icon]) => (
            <button
              key={candidate}
              type="button"
              role="radio"
              aria-checked={candidate === icon}
              aria-label={`Icon ${candidate}`}
              onClick={() => setIcon(candidate)}
              className={`flex size-10 items-center justify-center rounded-lg border outline-none focus-visible:ring-3 focus-visible:ring-ring/50 ${
                candidate === icon ? "border-foreground bg-muted" : ""
              }`}
            >
              <Icon className="size-5" aria-hidden />
            </button>
          ))}
        </div>
      </fieldset>
      <IconUpload
        image={iconImage}
        disabled={busy}
        onPick={(picked) => {
          setIconImage(picked);
          setClearIconImage(false);
        }}
        onClear={() => {
          setIconImage(null);
          setClearIconImage(true);
        }}
      />
      {targets.length > 0 && (
        <div className="flex flex-col gap-2">
          <Label htmlFor="folder-keep-in">Keep in</Label>
          <select
            id="folder-keep-in"
            className="h-9 rounded-md border bg-background px-2 text-sm"
            value={place}
            onChange={(event) => setChosenPlace(event.target.value)}
          >
            {targets.map((target) => (
              <option key={target.id} value={target.id}>
                {target.is_default ? `${target.name} (default)` : target.name}
              </option>
            ))}
            <option value={THIS_DEVICE_ONLY}>This device only</option>
          </select>
        </div>
      )}
      {problem && (
        <Notice tone="error">
          {problem}
        </Notice>
      )}
      <div className="flex gap-2">
        <Button type="submit" disabled={busy}>
          {folder ? "Save" : "Make folder"}
        </Button>
        <Button type="button" variant="outline" disabled={busy} onClick={onCancel}>
          Cancel
        </Button>
        {folder && (
          <Button
            type="button"
            variant="ghost"
            className="ml-auto"
            disabled={busy}
            onClick={() => setMerging(true)}
          >
            Merge into…
          </Button>
        )}
        {folder && (
          <Button
            type="button"
            variant="ghost"
            className="text-destructive"
            disabled={busy}
            onClick={() => setConfirmingDelete(true)}
          >
            Delete…
          </Button>
        )}
      </div>
    </form>
  );
}
