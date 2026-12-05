import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";

export function LinkPicker({
  id,
  value,
  candidates,
  error,
  onChange,
}: {
  id: string;
  value: string;
  candidates: string[];
  error?: string;
  onChange: (value: string) => void;
}) {
  const active = new Set(
    value
      .split(",")
      .map((part) => part.trim())
      .filter(Boolean),
  );

  const toggle = (name: string) => {
    const next = new Set(active);
    if (next.has(name)) next.delete(name);
    else next.add(name);
    onChange([...next].join(", "));
  };

  return (
    <div className="col-span-full flex flex-col gap-2">
      <Label htmlFor={id} className="text-[12px] font-medium text-fg-2">
        Dependencies (links)
      </Label>
      <Input
        id={id}
        value={value}
        spellCheck={false}
        autoComplete="off"
        placeholder="shop-db, cache"
        aria-invalid={error ? true : undefined}
        onChange={(event) => onChange(event.target.value)}
        className="h-8 bg-bg font-mono text-[12.5px] aria-[invalid=true]:border-red"
      />
      {candidates.length > 0 ? (
        <div className="flex flex-wrap items-center gap-1.5">
          <span className="text-[12px] text-muted">Available in scope:</span>
          {candidates.map((name) => {
            const selected = active.has(name);
            return (
              <button
                key={name}
                type="button"
                aria-pressed={selected}
                onClick={() => toggle(name)}
                className={`cursor-pointer rounded-control border px-2 py-0.5 font-mono text-[11.5px] transition-colors duration-120 ease-quiet ${
                  selected
                    ? "border-accent bg-accent text-accent-fg"
                    : "border-border bg-bg text-muted hover:border-border-strong hover:text-fg"
                }`}
              >
                {name}
              </button>
            );
          })}
        </div>
      ) : null}
      {error ? (
        <p className="m-0 text-[12px] text-red" role="alert">
          {error}
        </p>
      ) : (
        <p className="m-0 text-[12px] text-muted">
          Linked apps start first and wake automatically when this app wakes.
        </p>
      )}
    </div>
  );
}
