import { Link } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import { ArrowLeft, Check, LoaderCircle } from "lucide-react";

import { ApiError } from "../api/client";
import type { AppForm } from "../api/client";
import { useAppForm, useDeployForm, useSaveAppForm, useSession } from "../api/hooks";
import { Field, FieldError, Hint } from "@/components/field";
import { Notice } from "@/components/notice";
import { FormCardSkeleton } from "@/components/skeletons";
import { PageActions, PageHead, PageSub } from "@/components/page";
import { Button } from "@/components/ui/button";
import { Card, CardFooter } from "@/components/ui/card";
import { Input } from "@/components/ui/input";

export function EditAppPage({ name }: { name: string }) {
  const session = useSession();
  const form = useAppForm(name);
  const presets = useDeployForm();
  const save = useSaveAppForm(name);
  const [draft, setDraft] = useState<AppForm | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  useEffect(() => {
    if (form.data && draft === null) setDraft(form.data.form);
  }, [form.data, draft]);

  const error = save.error instanceof ApiError ? save.error : null;
  const canOperate = session.data?.can_operate ?? false;
  const current = draft ?? form.data?.form ?? null;

  const patch = (change: Partial<AppForm>) => setDraft((old) => (old ? { ...old, ...change } : old));

  const profiles = presets.data?.profiles ?? [];
  const floor = profiles.find((profile) => profile.name === current?.profile)?.floor_mib;

  const onSubmit = (event: React.FormEvent) => {
    event.preventDefault();
    if (!current) return;
    setNotice(null);
    save.mutate(current, {
      onSuccess: () => setNotice(`Saved ${name}.`),
    });
  };

  return (
    <>
      <PageHead>
        <div>
          <h1>Configure {name}</h1>
          <PageSub>The committed declaration. Saving writes a commit and reconciles.</PageSub>
        </div>
        <PageActions>
          <Button asChild>
            <Link to="/apps/$name" params={{ name }}>
              <ArrowLeft aria-hidden="true" />
              Back
            </Link>
          </Button>
        </PageActions>
      </PageHead>

      <div id="toasts" aria-live="polite">
        {notice ? (
          <Notice tone="notice" onDismiss={() => setNotice(null)} className="mb-4">
            {notice}
          </Notice>
        ) : null}
        {error ? (
          <Notice tone="error" onDismiss={() => save.reset()} className="mb-4">
            {error.message}
          </Notice>
        ) : null}
      </div>

      {form.isPending || !current ? (
        <FormCardSkeleton fields={9} />
      ) : form.isError ? (
        <FieldError>{(form.error as ApiError).message}</FieldError>
      ) : (
        <Card asChild>
          <form onSubmit={onSubmit}>
            <div className="grid grid-cols-[repeat(auto-fit,minmax(11rem,1fr))] gap-x-4 gap-y-3 px-4 pt-[0.9rem]">
              <TextField
                label="Image"
                value={current.image}
                onChange={(image) => patch({ image })}
                error={error?.fields["image"]}
                wide
              />
              <TextField
                label="Deployment"
                value={current.deployment}
                onChange={(deployment) => patch({ deployment })}
                error={error?.fields["deployment"]}
              />
              <TextField
                label="Port"
                value={current.port}
                onChange={(port) => patch({ port })}
                error={error?.fields["port"]}
                hint="A port change needs a redeploy"
              />
              <TextField
                label="Memory"
                value={current.mem}
                onChange={(mem) => patch({ mem })}
                error={error?.fields["mem"]}
                hint={floor ? `Floor for this profile: ${floor}MiB` : undefined}
              />
              <TextField
                label="CPU"
                value={current.cpu}
                onChange={(cpu) => patch({ cpu })}
                error={error?.fields["cpu"]}
              />
              <TextField
                label="Idle timeout"
                value={current.idle_timeout}
                onChange={(idle_timeout) => patch({ idle_timeout })}
                error={error?.fields["idle_timeout"]}
              />
              <TextField
                label="Cold start budget"
                value={current.cold_start_budget}
                onChange={(cold_start_budget) => patch({ cold_start_budget })}
                error={error?.fields["cold_start_budget"]}
              />
              <TextField
                label="Health path"
                value={current.health_path}
                onChange={(health_path) => patch({ health_path })}
                error={error?.fields["health_path"]}
                hint={current.health === "http" ? undefined : "Only used when health is http"}
              />
              <TextField
                label="Links"
                value={current.links}
                onChange={(links) => patch({ links })}
                error={error?.fields["links"]}
                hint="Comma-separated app names this one depends on"
                wide
              />
            </div>
            <CardFooter>
              {canOperate ? (
                <Button type="submit" variant="primary" disabled={save.isPending}>
                  {save.isPending ? (
                    <LoaderCircle aria-hidden="true" className="motion-safe:animate-spin" />
                  ) : (
                    <Check aria-hidden="true" />
                  )}
                  {save.isPending ? "Saving…" : "Save changes"}
                </Button>
              ) : (
                <Hint>Saving needs the operator role.</Hint>
              )}
            </CardFooter>
          </form>
        </Card>
      )}
    </>
  );
}

function TextField({
  label,
  value,
  onChange,
  error,
  hint,
  wide,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  error?: string;
  hint?: string;
  wide?: boolean;
}) {
  return (
    <Field wide={wide}>
      <span>{label}</span>
      <Input
        type="text"
        value={value}
        spellCheck={false}
        autoComplete="off"
        aria-invalid={error ? true : undefined}
        onChange={(event) => onChange(event.target.value)}
      />
      {error ? (
        <span className="m-0 text-[11.5px] text-red">{error}</span>
      ) : hint ? (
        <span className="mt-px block text-[11.5px] text-muted">{hint}</span>
      ) : null}
    </Field>
  );
}
