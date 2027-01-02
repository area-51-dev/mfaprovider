import { useState, type ChangeEvent } from "react";

import { Notice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import { buttonVariants } from "@/components/ui/button-variants";
import { iconDataUri, MAX_ICON_INPUT_BYTES, type IconImage } from "@/lib/icon";
import { fileToBase64 } from "@/lib/file-to-base64";

/** Upload, replace or remove an item's icon image. The core prepares the file when it saves. */
export function IconUpload({
  image,
  disabled = false,
  onPick,
  onClear,
}: {
  image: IconImage | null;
  disabled?: boolean;
  onPick: (image: IconImage) => void;
  onClear: () => void;
}) {
  const [problem, setProblem] = useState<string | null>(null);

  async function picked(event: ChangeEvent<HTMLInputElement>) {
    const file = event.target.files?.[0];
    event.target.value = "";
    if (!file) {
      return;
    }
    try {
      const base64 = await fileToBase64(file, MAX_ICON_INPUT_BYTES);
      onPick({ base64, mime: file.type === "image/jpeg" ? "image/jpeg" : "image/png" });
      setProblem(null);
    } catch (error) {
      setProblem(error instanceof Error ? error.message : "The file could not be read.");
    }
  }

  return (
    <div className="flex flex-col gap-2">
      <span className="text-sm font-medium">Icon image</span>
      <div className="flex items-center gap-3">
        {image !== null && (
          <span
            aria-hidden
            className="flex size-10 shrink-0 items-center justify-center overflow-hidden rounded-lg border bg-muted"
          >
            <img src={iconDataUri(image)} alt="" className="size-full object-contain" />
          </span>
        )}
        <label
          className={buttonVariants({
            variant: "outline",
            className: disabled ? "pointer-events-none opacity-50" : undefined,
          })}
        >
          {image === null ? "Upload…" : "Replace…"}
          <input
            type="file"
            accept="image/png,image/jpeg"
            className="sr-only"
            disabled={disabled}
            onChange={(event) => void picked(event)}
          />
        </label>
        {image !== null && (
          <Button type="button" variant="ghost" disabled={disabled} onClick={onClear}>
            Remove
          </Button>
        )}
      </div>
      <p className="text-xs text-muted-foreground">
        PNG or JPEG, at most 8 MiB. It is stored at most 64×64 pixels.
      </p>
      {problem !== null && (
        <Notice tone="error">
          {problem}
        </Notice>
      )}
    </div>
  );
}
