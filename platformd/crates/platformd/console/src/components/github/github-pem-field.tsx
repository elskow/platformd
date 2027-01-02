import { useEffect, useRef, useState } from "react";
import { FileText, LockSimple, UploadSimple } from "@phosphor-icons/react";

import { FieldError, Hint } from "@/components/field";
import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";

export function GithubPemField({
  configured,
  privateKey,
  showError,
  hasPemWarning,
  missingKeyError,
  textareaRef,
  onKey,
  onBlur,
}: {
  configured: boolean;
  privateKey: string;
  showError: boolean;
  hasPemWarning: boolean;
  missingKeyError: boolean;
  textareaRef: React.RefObject<HTMLTextAreaElement | null>;
  onKey: (value: string) => void;
  onBlur: () => void;
}) {
  const pemInputRef = useRef<HTMLInputElement | null>(null);
  const [editingKey, setEditingKey] = useState(false);
  const [uploadedName, setUploadedName] = useState<string | null>(null);
  const [dragging, setDragging] = useState(false);

  useEffect(() => {
    if (privateKey === "") {
      setUploadedName(null);
      setEditingKey(false);
    }
  }, [privateKey]);

  const loadPemFile = async (file: File) => {
    const text = await file.text();
    const trimmed = text.trim();
    setUploadedName(file.name);
    setEditingKey(false);
    onKey(trimmed);
  };

  const handlePemFile = async (event: React.ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    event.target.value = "";
    if (!file) return;
    await loadPemFile(file);
  };

  const handleDrop = (event: React.DragEvent) => {
    event.preventDefault();
    setDragging(false);
    const file = event.dataTransfer.files?.[0];
    if (file) void loadPemFile(file);
  };

  const showStoredStrip = configured && !editingKey && privateKey === "";
  const showStagedStrip = privateKey !== "" && uploadedName !== null && !editingKey && !hasPemWarning;
  const invalid = showError && (hasPemWarning || missingKeyError);

  return (
    <div
      className="flex flex-col gap-2.5 p-4"
      onDragOver={(event) => {
        event.preventDefault();
        if (!dragging) setDragging(true);
      }}
      onDragLeave={() => setDragging(false)}
      onDrop={handleDrop}
    >
      <input
        ref={pemInputRef}
        type="file"
        accept=".pem,.key,application/x-pem-file,text/plain"
        className="sr-only"
        onChange={(event) => void handlePemFile(event)}
      />

      {showStoredStrip ? (
        <div
          className={`flex flex-wrap items-center justify-between gap-2 rounded-control border px-3 py-2.5 transition-colors ${
            dragging ? "border-fg-2 bg-surface-2/60" : "border-border bg-surface-2/30"
          }`}
        >
          <div className="flex min-w-0 items-center gap-2.5">
            <LockSimple aria-hidden="true" className="size-4 shrink-0 text-green" />
            <div className="flex min-w-0 flex-wrap items-baseline gap-x-2">
              <span className="text-[13px] font-medium text-fg">Private key on disk</span>
              <span className="font-mono text-[11px] text-faint">mode 0600 · never returned by API</span>
            </div>
          </div>

          <div className="flex shrink-0 items-center gap-1.5">
            <Button type="button" variant="default" size="xs" onClick={() => pemInputRef.current?.click()}>
              <UploadSimple aria-hidden="true" />
              Upload .pem
            </Button>
            <Button type="button" variant="ghost" size="xs" onClick={() => setEditingKey(true)}>
              Paste key
            </Button>
          </div>
        </div>
      ) : showStagedStrip ? (
        <div className="flex flex-wrap items-center justify-between gap-2 rounded-control border border-green/35 bg-green/5 px-3 py-2.5">
          <div className="flex min-w-0 items-center gap-2.5">
            <FileText aria-hidden="true" className="size-4 shrink-0 text-green" />
            <div className="flex min-w-0 flex-wrap items-baseline gap-x-2">
              <span className="truncate font-mono text-[12px] font-medium text-fg">{uploadedName}</span>
              <span className="text-[12px] text-green">ready to save</span>
            </div>
          </div>

          <div className="flex shrink-0 items-center gap-1">
            <Button type="button" variant="ghost" size="xs" onClick={() => setEditingKey(true)}>
              Edit
            </Button>
            <Button
              type="button"
              variant="ghost"
              size="xs"
              onClick={() => {
                onKey("");
                setUploadedName(null);
              }}
            >
              Clear
            </Button>
          </div>
        </div>
      ) : (
        <>
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <Label htmlFor="github-private-key">Private key (.pem)</Label>
              <span className="font-mono text-[11px] text-faint">
                {configured ? "Optional" : "Required"}
              </span>
            </div>
            <div className="flex items-center gap-1">
              <Button type="button" variant="ghost" size="xs" onClick={() => pemInputRef.current?.click()}>
                <UploadSimple aria-hidden="true" />
                <span>Upload .pem</span>
              </Button>
              {configured ? (
                <Button
                  type="button"
                  variant="ghost"
                  size="xs"
                  onClick={() => {
                    onKey("");
                    setUploadedName(null);
                    setEditingKey(false);
                  }}
                >
                  Cancel
                </Button>
              ) : null}
            </div>
          </div>

          <Textarea
            ref={textareaRef}
            id="github-private-key"
            value={privateKey}
            autoComplete="off"
            spellCheck={false}
            rows={4}
            required={!configured}
            aria-invalid={invalid ? true : undefined}
            aria-describedby="github-private-key-desc"
            placeholder="-----BEGIN RSA PRIVATE KEY-----&#10;..."
            onBlur={onBlur}
            onChange={(event) => {
              setUploadedName(null);
              onKey(event.target.value);
            }}
            className={`min-h-[6rem] resize-y font-mono text-[12px] leading-[1.55] aria-[invalid=true]:border-red ${
              dragging ? "border-fg-2 bg-surface-2/40" : ""
            }`}
          />
          {invalid && hasPemWarning ? (
            <FieldError id="github-private-key-desc">
              Expected a PEM-encoded key starting with <code className="font-mono">-----BEGIN</code>. Upload or paste the full key file.
            </FieldError>
          ) : invalid && missingKeyError ? (
            <FieldError id="github-private-key-desc">
              Private key is required. Upload the .pem file downloaded from GitHub or paste its contents.
            </FieldError>
          ) : (
            <Hint id="github-private-key-desc">
              Drop a .pem file here or paste its contents. Stored with mode 0600.
            </Hint>
          )}
        </>
      )}
    </div>
  );
}
