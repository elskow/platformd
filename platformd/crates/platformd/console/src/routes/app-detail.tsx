import { Link, useNavigate } from "@tanstack/react-router";
import { useState } from "react";
import { ArrowLeft, KeyRound, LoaderCircle, Pause, Pencil, Play, RotateCw, Trash2, TriangleAlert } from "lucide-react";

import { useApp, useRetry, useSession } from "../api/hooks";
import { DeleteAppDialog } from "./env";
import { ApiError } from "../api/client";
import type { AppDetail } from "../api/client";
import { StatusDot } from "@/components/status-dot";
import { EmptyState, PageActions, PageHead, PageSub } from "@/components/page";
import { AppDetailSkeleton } from "@/components/skeletons";
import { Button } from "@/components/ui/button";
import { Card, CardHeader, CardTitle } from "@/components/ui/card";

function Facts({ app }: { app: AppDetail }) {
  return (
    <dl className="m-0 grid grid-cols-[max-content_minmax(0,1fr)] gap-x-5 gap-y-[0.4rem] px-4 pb-4 pt-1 [@media(max-width:720px)]:grid-cols-1 [@media(max-width:720px)]:gap-y-[0.15rem]">
      <dt className="self-center text-[11px] uppercase tracking-[0.06em] text-muted [@media(max-width:720px)]:pt-[0.4rem]">
        Deployment
      </dt>
      <dd className="m-0 min-w-0 overflow-[anywhere]">
        {app.deployment ? (
          <Button variant="link" size="link" asChild>
            <Link to="/apps" hash={`deploy-${app.deployment}`}>
              {app.deployment}
            </Link>
          </Button>
        ) : (
          <span className="text-muted">Ungrouped</span>
        )}
      </dd>
      <dt className="self-center text-[11px] uppercase tracking-[0.06em] text-muted [@media(max-width:720px)]:pt-[0.4rem]">
        Route
      </dt>
      <dd className="m-0 min-w-0 overflow-[anywhere]">
        {app.url ? (
          <a
            className="inline-block max-w-[20rem] overflow-hidden text-ellipsis whitespace-nowrap align-bottom font-mono text-[11.5px] [@media(max-width:820px)]:max-w-full [@media(max-width:820px)]:overflow-visible [@media(max-width:820px)]:whitespace-normal"
            href={app.url}
            target="_blank"
            rel="noreferrer"
          >
            {app.url.replace(/^https:\/\//, "")}
          </a>
        ) : (
          <span className="text-muted">No route for {app.kind} apps</span>
        )}
      </dd>
      <dt className="self-center text-[11px] uppercase tracking-[0.06em] text-muted [@media(max-width:720px)]:pt-[0.4rem]">
        Image
      </dt>
      <dd className="m-0 min-w-0 overflow-[anywhere]">
        <code title={app.image} className="rounded-code border border-border bg-surface-2 px-1 py-px font-mono text-[11.5px] text-fg-2">
          {app.image.replace(/@sha256:[0-9a-f]+$/i, "")}
        </code>
      </dd>
      <dt className="self-center text-[11px] uppercase tracking-[0.06em] text-muted [@media(max-width:720px)]:pt-[0.4rem]">
        Backup
      </dt>
      <dd className="m-0 min-w-0 overflow-[anywhere]">
        {app.has_backup ? app.backup_label : <span className="text-muted">Not set</span>}
      </dd>
    </dl>
  );
}

function Logs({
  app,
  paused,
  onToggle,
}: {
  app: AppDetail;
  paused: boolean;
  onToggle: () => void;
}) {
  if (!app.logs_visible) {
    return <p className="m-0 px-4 pb-4 text-[11.5px] text-muted">Sign in as an operator to read logs.</p>;
  }
  if (app.logs.length === 0) {
    return (
      <p className="m-0 px-4 pb-4 text-[11.5px] text-muted">
        No log lines yet. Asleep and unconfigured apps stay quiet.
      </p>
    );
  }
  return (
    <>
      <div className="flex items-baseline justify-between gap-4 px-4 pb-2">
        <span className="m-0 text-[11.5px] text-muted">
          {paused ? "Paused." : "Newest last, refreshing every 2s."}
        </span>
        <Button
          type="button"
          variant="link"
          size="link"
          aria-pressed={paused}
          onClick={onToggle}
        >
          {paused ? <Play aria-hidden="true" /> : <Pause aria-hidden="true" />}
          {paused ? "Resume" : "Pause"}
        </Button>
      </div>
      <pre
        className="m-0 max-h-[28rem] overflow-auto px-4 pb-4 font-mono text-[11.5px] leading-[1.55] text-fg-2 whitespace-pre-wrap overflow-[anywhere] [@media(max-width:720px)]:max-h-[60vh]"
        aria-live="polite"
      >
        {app.logs.map((line, index) => (
          <span key={`${line.timestamp}-${index}`} className="block">
            [{line.timestamp}] {line.message}
            {"\n"}
          </span>
        ))}
      </pre>
    </>
  );
}

export function AppDetailPage({ name }: { name: string }) {
  const session = useSession();
  const [paused, setPaused] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const app = useApp(name, !paused);
  const retry = useRetry();
  const navigate = useNavigate();
  const canOperate = session.data?.can_operate ?? false;
  const failure = retry.error instanceof ApiError ? retry.error.message : null;

  if (app.isPending) {
    return <AppDetailSkeleton name={name} />;
  }

  if (app.isError) {
    const message =
      app.error instanceof ApiError
        ? app.error.status === 404
          ? "App not found."
          : app.error.message
        : `Could not load ${name}.`;
    return (
      <EmptyState
        title={message}
        icon={<TriangleAlert aria-hidden="true" className="size-6" />}
        action={
          <Button asChild>
            <Link to="/apps">
              <ArrowLeft aria-hidden="true" />
              Back to apps
            </Link>
          </Button>
        }
      />
    );
  }

  const data = app.data;

  return (
    <>
      {deleting ? (
        <DeleteAppDialog
          name={data.name}
          onClose={() => setDeleting(false)}
          onDeleted={() => void navigate({ to: "/apps" })}
        />
      ) : null}
      <PageHead>
        <div>
          <h1>{data.name}</h1>
          <PageSub>
            {data.kind} app · port {data.port}
          </PageSub>
        </div>
        {canOperate ? (
          <PageActions>
            <Button size="sm" asChild>
              <Link to="/apps/$name/edit" params={{ name: data.name }}>
                <Pencil aria-hidden="true" />
                Edit
              </Link>
            </Button>
            <Button size="sm" asChild>
              <Link to="/apps/$name/env" params={{ name: data.name }}>
                <KeyRound aria-hidden="true" />
                Secrets
              </Link>
            </Button>
            <Button
              type="button"
              size="sm"
              variant="dangerQuiet"
              onClick={() => setDeleting(true)}
            >
              <Trash2 aria-hidden="true" />
              Delete
            </Button>
          </PageActions>
        ) : null}
      </PageHead>

      <Card>
        <div className="flex flex-wrap items-center gap-x-3 gap-y-2 border-l-2 border-border-strong px-4 py-[0.9rem] data-[lifecycle=running]:border-l-green data-[lifecycle=failed]:border-l-red data-[lifecycle=unconfigured]:border-l-amber data-[lifecycle=waking]:border-l-amber">
          <StatusDot lifecycle={data.lifecycle} />
          {data.detail ? <span className="text-muted">{data.detail}</span> : null}
          {data.remedy ? (
            <span className="mt-px block basis-full pl-4 text-[11.5px] text-muted">
              {data.remedy}
            </span>
          ) : null}
          {canOperate ? (
            <div className="flex items-center justify-end gap-1.5">
              <Button
                type="button"
                size="sm"
                disabled={retry.isPending}
                onClick={() => retry.mutate(data.name)}
              >
                {retry.isPending ? (
                  <LoaderCircle aria-hidden="true" className="motion-safe:animate-spin" />
                ) : (
                  <RotateCw aria-hidden="true" />
                )}
                Retry
              </Button>
            </div>
          ) : null}
        </div>
        {failure ? (
          <p className="m-0 border-b border-border px-[0.9rem] py-2 text-[12px] text-red" role="alert">
            {failure}
          </p>
        ) : null}
        <Facts app={data} />
      </Card>

      <Card className="mt-4" id="logs">
        <CardHeader>
          <CardTitle>Recent logs</CardTitle>
        </CardHeader>
        <Logs app={data} paused={paused} onToggle={() => setPaused((on) => !on)} />
      </Card>
    </>
  );
}
