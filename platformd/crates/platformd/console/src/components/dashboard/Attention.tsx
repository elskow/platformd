import { Link } from "@tanstack/react-router";
import { ArrowRight, Boxes, GitBranch, KeyRound, LoaderCircle, Play, Plus, RefreshCw, RotateCw } from "lucide-react";

import type { ProjectIssue, WorkloadRow } from "@/api/client";
import { useDeploymentAction, useRetry } from "@/api/hooks";
import { useSyncProject } from "@/api/project-hooks";
import { SectionHeader } from "@/components/apps/section-header";
import { EmptyState } from "@/components/page";
import { StatusDot } from "@/components/status-dot";
import { Button } from "@/components/ui/button";
import { useToast } from "@/components/ui/toast";
import { errorMessage } from "@/lib/errors";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow, tableWrapClass } from "@/components/ui/table";

export function Attention({
  rows,
  projectIssues = [],
  total,
  canOperate,
}: {
  rows: WorkloadRow[];
  projectIssues?: ProjectIssue[];
  total: number;
  canOperate: boolean;
}) {
  const retry = useRetry();
  const syncProject = useSyncProject();
  const deployAction = useDeploymentAction();
  const toast = useToast();
  const retryingName = retry.isPending ? retry.variables : null;
  const syncingProj = syncProject.isPending ? syncProject.variables : null;
  const startingDep = deployAction.isPending ? deployAction.variables?.name : null;

  if (total === 0 && projectIssues.length === 0) {
    return (
      <EmptyState
        title="No apps yet"
        icon={<Boxes aria-hidden="true" className="size-6" />}
        hint="Deploy containers or connect a Nix repository to get started."
        action={
          canOperate ? (
            <div className="flex flex-wrap items-center justify-center gap-2">
              <Button variant="primary" asChild>
                <Link to="/deployments/new">
                  <Plus aria-hidden="true" />
                  New deployment
                </Link>
              </Button>
              <Button variant="default" asChild>
                <Link to="/projects/new">
                  <GitBranch aria-hidden="true" />
                  Connect repo
                </Link>
              </Button>
            </div>
          ) : undefined
        }
      />
    );
  }

  if (rows.length === 0 && projectIssues.length === 0) {
    return (
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-border bg-bg px-4 py-3">
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
          <StatusDot lifecycle="running">
            <span className="text-[13px] font-medium text-fg">
              {total === 1 ? "App is healthy" : `All ${total} apps healthy`}
            </span>
          </StatusDot>
          <span className="text-[12px] text-muted">No incidents or pending actions.</span>
        </div>
        <Button variant="ghost" size="sm" className="h-7 gap-1 px-2 text-[12px] text-muted hover:text-fg" asChild>
          <Link to="/apps">
            View apps
            <ArrowRight className="size-3.5" aria-hidden="true" />
          </Link>
        </Button>
      </div>
    );
  }

  return (
    <section>
      <SectionHeader title="Needs attention" count={rows.length + projectIssues.length} />
      <div className={`overflow-hidden rounded-lg border border-border bg-bg ${tableWrapClass}`}>
        <Table>
          <TableHeader>
            <TableRow>
              <TableHead>App</TableHead>
              <TableHead>State</TableHead>
              <TableHead>Next step</TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {projectIssues.map((issue) => (
              <TableRow key={`proj-${issue.name}`}>
                <TableCell data-label="App">
                  <Link
                    to="/apps"
                    hash={`deploy-${issue.name}`}
                    className="inline-flex items-center gap-1.5 font-mono text-[12.5px] font-medium text-fg hover:underline"
                  >
                    <GitBranch aria-hidden="true" className="size-3.5 text-faint" />
                    {issue.name}
                  </Link>
                </TableCell>
                <TableCell data-label="State">
                  <StatusDot lifecycle={issue.state === "error" ? "failed" : "partial"}>
                    {issue.state}
                  </StatusDot>
                  <span className="mt-0.5 block font-mono text-[11.5px] text-muted">
                    {issue.repo}@{issue.branch}
                  </span>
                </TableCell>
                <TableCell data-label="Next step" className="text-muted">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <span className="text-[12.5px]">{issue.last_error || "Project sync failed."}</span>
                    {canOperate ? (
                      <div className="flex flex-wrap items-center gap-1.5">
                        <Button variant="ghost" size="sm" className="border border-border" asChild>
                          <Link to="/apps" hash={`deploy-${issue.name}`}>
                            Open
                          </Link>
                        </Button>
                        <Button
                          type="button"
                          size="sm"
                          disabled={syncProject.isPending}
                          onClick={() =>
                            syncProject.mutate(issue.name, {
                              onSuccess: () => toast.success(`Sync queued for ${issue.name}.`),
                              onError: (error) =>
                                toast.error(errorMessage(error, `Could not sync ${issue.name}.`)),
                            })
                          }
                        >
                          {syncingProj === issue.name ? (
                            <LoaderCircle aria-hidden="true" className="size-3.5 motion-safe:animate-spin" />
                          ) : (
                            <RefreshCw aria-hidden="true" className="size-3.5" />
                          )}
                          Sync now
                        </Button>
                      </div>
                    ) : null}
                  </div>
                </TableCell>
              </TableRow>
            ))}
            {rows.map((row) => {
              const isRowRetrying = retryingName === row.name;
              const isStarting = Boolean(row.deployment && startingDep === row.deployment);
              return (
                <TableRow key={row.name}>
                  <TableCell data-label="App">
                    <Link
                      to="/apps/$name"
                      params={{ name: row.name }}
                      className="font-mono text-[12.5px] font-medium text-fg hover:underline"
                    >
                      {row.name}
                    </Link>
                  </TableCell>
                  <TableCell data-label="State">
                    <StatusDot lifecycle={row.lifecycle} />
                    {row.detail ? <span className="mt-0.5 block text-[12px] text-muted">{row.detail}</span> : null}
                  </TableCell>
                  <TableCell data-label="Next step" className="text-muted">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <span className="text-[12.5px]">{row.remedy}</span>
                      {canOperate ? (
                        <div className="flex flex-wrap items-center gap-1.5">
                          {row.lifecycle === "stopped" && row.deployment ? (
                            <Button
                              type="button"
                              size="sm"
                              disabled={deployAction.isPending}
                              onClick={() =>
                                deployAction.mutate(
                                  { name: row.deployment!, action: "start" },
                                  {
                                    onSuccess: () => toast.success(`Started ${row.deployment}.`),
                                    onError: (error) =>
                                      toast.error(errorMessage(error, `Could not start ${row.deployment}.`)),
                                  },
                                )
                              }
                            >
                              {isStarting ? (
                                <LoaderCircle aria-hidden="true" className="size-3.5 motion-safe:animate-spin" />
                              ) : (
                                <Play aria-hidden="true" className="size-3.5" />
                              )}
                              Start {row.deployment}
                            </Button>
                          ) : row.lifecycle === "unconfigured" ? (
                            <Button size="sm" asChild>
                              <Link to="/apps/$name/env" params={{ name: row.name }}>
                                <KeyRound aria-hidden="true" className="size-3.5" />
                                Add secrets
                              </Link>
                            </Button>
                          ) : (
                            <>
                              <Button variant="ghost" size="sm" className="border border-border" asChild>
                                <Link to="/apps/$name" hash="logs" params={{ name: row.name }}>
                                  Logs
                                </Link>
                              </Button>
                              <Button
                                type="button"
                                size="sm"
                                disabled={retry.isPending}
                                onClick={() =>
                                  retry.mutate(row.name, {
                                    onSuccess: () => toast.success(`Retried ${row.name}.`),
                                    onError: (error) =>
                                      toast.error(errorMessage(error, `Could not retry ${row.name}.`)),
                                  })
                                }
                              >
                                {isRowRetrying ? (
                                  <LoaderCircle aria-hidden="true" className="size-3.5 motion-safe:animate-spin" />
                                ) : (
                                  <RotateCw aria-hidden="true" className="size-3.5" />
                                )}
                                Retry
                              </Button>
                            </>
                          )}
                        </div>
                      ) : null}
                    </div>
                  </TableCell>
                </TableRow>
              );
            })}
          </TableBody>
        </Table>
      </div>
    </section>
  );
}
