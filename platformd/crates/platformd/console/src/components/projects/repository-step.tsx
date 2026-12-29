import { Link } from "@tanstack/react-router";
import { ArrowSquareOut, Check } from "@phosphor-icons/react";

import { ApiError } from "@/api/client";
import type { GithubInstallation } from "@/api/github";
import { InstallationPicker } from "@/components/projects/installation-picker";
import type { RepoOption } from "@/components/projects/source-options";
import { RepoPicker } from "@/components/projects/repo-picker";
import { Step } from "@/components/projects/source-step";

export function RepositoryStep({
  completed,
  settingsConfigured,
  installUrl,
  installations,
  installList,
  activeInstallation,
  chooseInstallation,
  repos,
  repoList,
  filteredRepos,
  repoFilter,
  setRepoFilter,
  repo,
  chooseRepo,
  hasInstallation,
  hasRepo,
  fieldErrors,
}: {
  completed: boolean;
  settingsConfigured: boolean;
  installUrl: string | null;
  installations: { isPending: boolean; isError: boolean; error: unknown };
  installList: readonly GithubInstallation[];
  activeInstallation: number | null;
  chooseInstallation: (id: number) => void;
  repos: { isFetching: boolean; isError: boolean; isSuccess: boolean; error: unknown; data?: { repos: RepoOption[] } };
  repoList: readonly RepoOption[];
  filteredRepos: readonly RepoOption[];
  repoFilter: string;
  setRepoFilter: (value: string) => void;
  repo: string;
  chooseRepo: (fullName: string) => void;
  hasInstallation: boolean;
  hasRepo: boolean;
  fieldErrors: Record<string, string>;
}) {
  return (
    <Step
              index={1}
              title="Repository"
              description="Choose a GitHub account and repository."
              completed={completed}
              headerAction={
                settingsConfigured ? (
                  <Link
                    to="/admin/github"
                    className="inline-flex items-center gap-1 text-[11.5px] text-muted transition-colors hover:text-fg"
                  >
                    Manage
                    <ArrowSquareOut aria-hidden="true" className="size-3" />
                  </Link>
                ) : null
              }
            >
              <div className="flex flex-col gap-5">
                <div className="flex flex-col gap-2">
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[12px] font-medium text-fg">GitHub account</span>

                    {installations.isPending && settingsConfigured ? (
                      <span className="text-[11px] text-muted">Loading…</span>
                    ) : null}
                  </div>

                  <InstallationPicker
                    configured={settingsConfigured}
                    installUrl={installUrl}
                    installations={installList}
                    active={activeInstallation}
                    onChoose={chooseInstallation}
                    loading={installations.isPending && settingsConfigured}
                    error={
                      installations.isError
                        ? installations.error instanceof ApiError
                          ? installations.error.message
                          : "Could not load installations."
                        : null
                    }
                  />
                </div>

                <div className="border-t border-border" />

                <div className="flex flex-col gap-2">
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[12px] font-medium text-fg">Repository</span>

                    {hasRepo ? (
                      <span className="inline-flex items-center gap-1 text-[11px] font-medium text-green">
                        <Check aria-hidden="true" className="size-3" />
                        Selected
                      </span>
                    ) : null}
                  </div>

                  {hasInstallation ? (
                    <RepoPicker
                      repos={repoList}
                      filtered={filteredRepos}
                      filter={repoFilter}
                      onFilterChange={setRepoFilter}
                      value={repo}
                      onChange={chooseRepo}
                      loading={repos.isFetching && !repos.data}
                      error={
                        repos.isError
                          ? repos.error instanceof ApiError
                            ? repos.error.message
                            : "Could not load repositories."
                          : null
                      }
                      loaded={repos.isSuccess}
                      fieldError={fieldErrors.repo}
                    />
                  ) : (
                    <div className="rounded-control border border-dashed border-border bg-surface-2/25 px-3.5 py-4 text-[12px] text-muted">
                      Select a GitHub account to view its repositories.
                    </div>
                  )}
                </div>
              </div>
            </Step>
  );
}
