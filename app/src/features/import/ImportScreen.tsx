import { useEffect, useRef, useState, type ChangeEvent, type FormEvent } from "react";

import { PasswordInput } from "@/components/PasswordInput";
import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import { Notice } from "@/components/notice";
import { fileToBase64 } from "@/features/entries/file-to-base64";
import { CredentialName } from "@/features/credentials/CredentialName";
import { EXPORT_PASSWORD_NAME, ZIP_PASSWORD_NAME } from "@/features/credentials/credential-names";
import { useApi } from "@/ipc/api-context";
import type { ImportFormatView, ImportPreview, ImportResult } from "@/ipc/client";
import { describeError, isPasswordRequired } from "@/ipc/error-message";
import { useBack } from "@/lib/use-back";

import { ImportPreviewStep } from "./ImportPreviewStep";

const MAX_IMPORT_FILE_BYTES = 5 * 1024 * 1024;
/** The app's own export file (ADR-0052); not an importer format, so it is offered beside them. */
const EXPORT_FORMAT = "mfa-export";
const EXPORT_FILE_SUFFIX = ".mfaexport";

type Step =
  | { kind: "pick" }
  | { kind: "preview"; preview: ImportPreview }
  | { kind: "done"; result: ImportResult };

/** Import accounts from a file: choose it, review what would happen, then apply. */
export function ImportScreen({ onClose }: { onClose: () => void }) {
  const api = useApi();
  const [step, setStep] = useState<Step>({ kind: "pick" });
  const [formats, setFormats] = useState<ImportFormatView[]>([]);
  const [format, setFormat] = useState("");
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [locked, setLocked] = useState<File | null>(null);
  const [password, setPassword] = useState("");
  const fileInput = useRef<HTMLInputElement>(null);

  useEffect(() => {
    let cancelled = false;
    api
      .listImportFormats()
      .then((list) => {
        if (!cancelled) {
          setFormats(list);
          setFormat(list[0]?.id ?? "");
        }
      })
      .catch((error: unknown) => !cancelled && setProblem(describeError(error)));
    return () => {
      cancelled = true;
    };
  }, [api]);

  async function choose(event: ChangeEvent<HTMLInputElement>) {
    const file = event.target.files?.[0];
    event.target.value = "";
    if (!file) {
      return;
    }
    setLocked(null);
    setPassword("");
    const exportFile = file.name.toLowerCase().endsWith(EXPORT_FILE_SUFFIX);
    if (exportFile) {
      setFormat(EXPORT_FORMAT);
    }
    if (exportFile || format === EXPORT_FORMAT) {
      // An export file is always sealed with the password chosen at export; ask for it first.
      setLocked(file);
      return;
    }
    await open(file, null);
  }

  async function open(file: File, archivePassword: string | null) {
    setBusy(true);
    setProblem(null);
    try {
      const content = await fileToBase64(file, MAX_IMPORT_FILE_BYTES);
      const preview =
        format === EXPORT_FORMAT
          ? await api.importExportPreview(content, archivePassword ?? "")
          : await api.importPreview(format, content, archivePassword);
      setStep({ kind: "preview", preview });
      setLocked(null);
      setPassword("");
    } catch (error) {
      if (isPasswordRequired(error)) {
        setLocked(file);
      }
      setProblem(error instanceof RangeError ? error.message : describeError(error));
    } finally {
      setBusy(false);
    }
  }

  function submitPassword(event: FormEvent) {
    event.preventDefault();
    if (locked !== null) {
      void open(locked, password);
    }
  }

  function cancel() {
    void api.importDiscard().catch(() => undefined);
    onClose();
  }

  function backToPick() {
    void api.importDiscard().catch(() => undefined);
    setStep({ kind: "pick" });
  }

  useBack(step.kind === "preview" ? backToPick : null);

  if (step.kind === "preview") {
    return (
      <ImportPreviewStep
        preview={step.preview}
        onApplied={(result) => setStep({ kind: "done", result })}
        onCancel={cancel}
      />
    );
  }
  if (step.kind === "done") {
    const { added, replaced, skipped } = step.result;
    return (
      <section aria-label="Import finished" className="flex flex-col gap-4">
        <h2 className="text-lg font-semibold">Import finished</h2>
        <Notice tone="success">
          Added {added}, replaced {replaced}, skipped {skipped}.
        </Notice>
        <Button className="self-start" onClick={onClose}>
          Done
        </Button>
      </section>
    );
  }
  return (
    <section aria-label="Import" className="flex flex-col gap-4">
      <h2 className="text-lg font-semibold">Import accounts</h2>
      <div className="flex flex-col gap-2">
        <Label htmlFor="import-format">File format</Label>
        <select
          id="import-format"
          className="rounded-md border bg-background px-2 py-2"
          value={format}
          onChange={(event) => setFormat(event.target.value)}
        >
          {formats.map((candidate) => (
            <option key={candidate.id} value={candidate.id}>
              {candidate.label}
            </option>
          ))}
          <option value={EXPORT_FORMAT}>This app's export file (.mfaexport)</option>
        </select>
      </div>
      <div className="flex flex-col gap-2">
        <input
          id="import-file"
          ref={fileInput}
          type="file"
          className="sr-only"
          aria-label="Choose file"
          accept=".txt,.json,.zip,.mfaexport,text/plain,application/json,application/zip,application/octet-stream"
          disabled={busy || format === ""}
          onChange={(event) => void choose(event)}
        />
        <Button
          className="self-start"
          disabled={busy || format === ""}
          onClick={() => {
            void api.expectSystemScreen();
            fileInput.current?.click();
          }}
        >
          Choose file
        </Button>
        <p className="text-sm text-muted-foreground">
          Nothing is changed until you have reviewed the list. The file contains secret keys: delete
          it once you are done.
        </p>
      </div>
      {locked !== null && (
        <form className="flex flex-col gap-2" onSubmit={submitPassword}>
          <CredentialName
            name={format === EXPORT_FORMAT ? EXPORT_PASSWORD_NAME : ZIP_PASSWORD_NAME}
          />
          <Label htmlFor="archive-password">
            {format === EXPORT_FORMAT ? "Password of the export file" : "Password of the ZIP file"}
          </Label>
          <PasswordInput
            id="archive-password"
            name="zip-file-password"
            autoComplete="off"
            value={password}
            onChange={(event) => setPassword(event.target.value)}
          />
          <Button type="submit" className="self-start" disabled={busy || password === ""}>
            Open file
          </Button>
        </form>
      )}
      {busy && <Notice tone="info">Reading the file…</Notice>}
      {problem && (
        <Notice tone="error">
          {problem}
        </Notice>
      )}
    </section>
  );
}
