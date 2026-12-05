import { Link, useNavigate } from "@tanstack/react-router";
import { useMemo, useState } from "react";
import {
  ArrowLeft,
  Check,
  Copy,
  History,
  KeyRound,
  LoaderCircle,
  Pause,
  Pencil,
  Play,
  RotateCw,
  Search,
  Trash2,
  TriangleAlert,
} from "lucide-react";

import { useApp, useDeploymentAction, useRestoreApp, useRetry, useSession } from "../api/hooks";
import { DeleteAppDialog } from "./env";
import { ApiError } from "../api/client";
import type { AppDetail } from "../api/client";
import { Notice } from "@/components/notice";
import { StatusDot } from "@/components/status-dot";
import { EmptyState, PageActions, PageHead, PageSub } from "@/components/page";
import { AppDetailSkeleton } from "@/components/skeletons";
import { Button } from "@/components/ui/button";
import { Card, CardHeader, CardTitle } from "@/components/ui/card";

const BANNER_TONE: Record<string, string> = {
  running: "border-green/35 bg-green-soft",
  failed: "border-red/35 bg-red-soft",
  unconfigured: "border-amber/35 bg-amber-soft",
  waking: "border-amber/35 bg-amber-soft",
  stopped: "border-border bg-surface-2/40",
  asleep: "border-border bg-surface-2/40",
};

function Facts({ app }: { app: AppDetail }) {
  return (
    <dl className="m-0 grid grid-cols-[max-content_minmax(0,1fr)] gap-x-5 gap-y-[0.45rem] px-4 pb-4 pt-3 [@media(max-width:720px)]:grid-cols-1 [@media(max-width:720px)]:gap-y-[0.15rem]">
      <dt className="self-center text-[11.5px] uppercase tracking-[0.06em] text-muted [@media(max-width:720px)]:pt-[0.4rem]">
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
      <dt className="self-center text-[11.5px] uppercase tracking-[0.06em] text-muted [@media(max-width:720px)]:pt-[0.4rem]">
        Route
      </dt>
      <dd className="m-0 min-w-0 overflow-[anywhere]">
        {app.url ? (
          <a
            className="inline-block max-w-[24rem] overflow-hidden text-ellipsis whitespace-nowrap align-bottom font-mono text-[12px] [@media(max-width:820px)]:max-w-full [@media(max-width:820px)]:overflow-visible [@media(max-width:820px)]:whitespace-normal"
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
      <dt className="self-center text-[11.5px] uppercase tracking-[0.06em] text-muted [@media(max-width:720px)]:pt-[0.4rem]">
        Image
      </dt>
      <dd className="m-0 min-w-0 overflow-[anywhere]">
        <code title={app.image} className="rounded-code border border-border bg-surface-2 px-1.5 py-px font-mono text-[12px] text-fg-2">
          {app.image.replace(/@sha256:[0-9a-f]+$/i, "")}
        </code>
      </dd>
      <dt className="self-center text-[11.5px] uppercase tracking-[0.06em] text-muted [@media(max-width:720px)]:pt-[0.4rem]">
        Backup
      </dt>
      <dd className="m-0 min-w-0 overflow-[anywhere]">
        {app.has_backup ? (
          app.backup_label
        ) : (
          <Link to="/apps/$name/edit" hash="backups" params={{ name: app.name }} className="text-muted hover:text-fg">
            Not configured (set schedule)
          </Link>
        )}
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
  const [filter, setFilter] = useState("");
  const [copied, setCopied] = useState(false);

  const visibleLogs = useMemo(() => {
    const q = filter.trim().toLowerCase();
    if (!q) return app.logs;
    return app.logs.filter(
      (line) => line.message.toLowerCase().includes(q) || line.timestamp.toLowerCase().includes(q),
    );
  }, [app.logs, filter]);

  if (!app.logs_visible) {
    return <p className="m-0 px-4 pb-4 pt-3 text-[12px] text-muted">Sign in as an operator to read logs.</p>;
  }
  if (app.logs.length === 0) {
    return (
      <p className="m-0 px-4 pb-4 pt-3 text-[12px] text-muted">
        {app.lifecycle === "failed"
          ? "No container output recorded yet — check the image digest, registry credentials, or Secrets, then Retry."
          : "No log lines yet. Asleep and unconfigured apps stay quiet."}
      </p>
    );
  }

  const copyLogs = () => {
    if (typeof navigator === "undefined" || !navigator.clipboard) return;
    const text = visibleLogs.map((l) => `[${l.timestamp}] ${l.message}`).join("\n");
    void navigator.clipboard.writeText(text).then(() => {
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1600);
    });
  };

  return (
    <>
      <div className="flex flex-wrap items-center justify-between gap-3 px-4 pb-2 pt-3">
        <div className="relative min-w-44 flex-1 max-w-xs">
          <Search className="pointer-events-none absolute left-2.5 top-1/2 size-3.5 -translate-y-1/2 text-faint" aria-hidden="true" />
          <input
            type="search"
            value={filter}
            onChange={(e) => setFilter(e.target.value)}
            placeholder="Filter logs…"
            aria-label="Filter log lines"
            className="h-7 w-full rounded-control border border-border bg-bg pl-8 pr-2.5 text-[12px] text-fg placeholder:text-faint focus:border-fg-2/40 focus:outline-none"
          />
        </div>
        <div className="flex items-center gap-3">
          <span className="m-0 text-[12px] text-muted">
            {paused ? "Paused" : "Refreshing every 2s"}
          </span>
          <Button type="button" variant="ghost" size="sm" onClick={copyLogs}>
            {copied ? <Check aria-hidden="true" className="text-green" /> : <Copy aria-hidden="true" />}
            {copied ? "Copied" : "Copy"}
          </Button>
          <Button type="button" variant="link" size="link" aria-pressed={paused} onClick={onToggle}>
            {paused ? <Play aria-hidden="true" /> : <Pause aria-hidden="true" />}
            {paused ? "Resume" : "Pause"}
          </Button>
        </div>
      </div>
      <pre
        className="m-0 max-h-[28rem] overflow-auto px-4 pb-4 font-mono text-[12px] leading-[1.55] text-fg-2 whitespace-pre-wrap overflow-[anywhere] [@media(max-width:720px)]:max-h-[60vh]"
        aria-live="polite"
      >
        {visibleLogs.length === 0
          ? "No lines match your filter."
          : visibleLogs.map((line, index) => (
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
  const [notice, setNotice] = useState<string | null>(null);
  const app = useApp(name, !paused);
  const retry = useRetry();
  const restore = useRestoreApp();
  const deployAction = useDeploymentAction();
  const navigate = useNavigate();
  const canOperate = session.data?.can_operate ?? false;

  const failure =
    (retry.error instanceof ApiError && retry.error.message) ||
    (restore.error instanceof ApiError && restore.error.message) ||
    (deployAction.error instanceof ApiError && deployAction.error.message) ||
    null;

  if (app.isPending) return <AppDetailSkeleton name={name} />;

  if (app.isError) {
    const message =
      app.error instanceof ApiError ? (app.error.status === 404 ? "App not found." : app.error.message) : `Could not load ${name}.`;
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
  const bannerTone = BANNER_TONE[data.lifecycle] ?? "border-border bg-surface-2/40";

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
          <div className="mb-1 flex items-center gap-1.5 text-[12px] text-muted">
            <Link to="/apps" className="text-muted hover:text-fg">
              Apps
            </Link>
            {data.deployment ? (
              <>
                <span>/</span>
                <Link to="/apps" hash={`deploy-${data.deployment}`} className="font-mono text-muted hover:text-fg">
                  {data.deployment}
                </Link>
              </>
            ) : null}
            <span>/</span>
            <span className="font-mono text-fg-2">{data.name}</span>
          </div>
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
            <Button type="button" size="sm" variant="dangerQuiet" onClick={() => setDeleting(true)}>
              <Trash2 aria-hidden="true" />
              Delete
            </Button>
          </PageActions>
        ) : null}
      </PageHead>

      {notice ? (
        <Notice tone="notice" onDismiss={() => setNotice(null)} className="mb-4">
          {notice}
        </Notice>
      ) : null}
      {failure ? (
        <Notice
          tone="error"
          onDismiss={() => {
            retry.reset();
            restore.reset();
            deployAction.reset();
          }}
          className="mb-4"
        >
          {failure}
        </Notice>
      ) : null}

      <Card>
        <div className={`m-3 flex flex-wrap items-center justify-between gap-3 rounded-control border px-3.5 py-2.5 ${bannerTone}`}>
          <div className="min-w-0">
            <div className="flex flex-wrap items-center gap-2.5">
              <StatusDot lifecycle={data.lifecycle} />
              {data.detail ? <span className="text-[12.5px] text-fg-2">{data.detail}</span> : null}
            </div>
            {data.remedy ? <p className="m-0 mt-1 text-[12px] text-muted">{data.remedy}</p> : null}
          </div>

          {canOperate ? (
            <div className="flex flex-wrap items-center gap-2">
              {data.lifecycle === "stopped" && data.deployment ? (
                <Button
                  type="button"
                  size="sm"
                  disabled={deployAction.isPending}
                  onClick={() => deployAction.mutate({ name: data.deployment!, action: "start" })}
                >
                  {deployAction.isPending ? (
                    <LoaderCircle aria-hidden="true" className="motion-safe:animate-spin" />
                  ) : (
                    <Play aria-hidden="true" />
                  )}
                  Start {data.deployment}
                </Button>
              ) : null}
              {data.has_lastgood && data.lifecycle === "failed" ? (
                <Button
                  type="button"
                  size="sm"
                  disabled={restore.isPending}
                  onClick={() =>
                    restore.mutate(data.name, {
                      onSuccess: (res) => setNotice(res.notice),
                    })
                  }
                >
                  {restore.isPending ? (
                    <LoaderCircle aria-hidden="true" className="motion-safe:animate-spin" />
                  ) : (
                    <History aria-hidden="true" />
                  )}
                  Restore last good
                </Button>
              ) : null}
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
