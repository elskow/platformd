import { ApiError } from "@/api/client";
import { BranchPathFields } from "@/components/projects/branch-path-fields";
import { Step } from "@/components/projects/source-step";

export function SourceStep({
  completed,
  repo,
  branches,
  branch,
  onBranchChange,
  hasRepo,
  branchesLoading,
  path,
  onPathChange,
  fieldErrors,
}: {
  completed: boolean;
  repo: string;
  branches: { isError: boolean; error: unknown; data?: { branches: string[] } };
  branch: string;
  onBranchChange: (value: string) => void;
  hasRepo: boolean;
  branchesLoading: boolean;
  path: string;
  onPathChange: (value: string) => void;
  fieldErrors: Record<string, string>;
}) {
  return (
    <Step index={2} title="Source" description="Choose the branch and directory to deploy." completed={completed}>
              <div className="flex flex-col gap-4">
                <div className="flex flex-wrap items-center gap-2 rounded-control border border-border bg-surface-2/30 px-3 py-2">
                  <span className="font-mono text-[12px] font-medium text-fg">{repo}</span>
                </div>

                <BranchPathFields
                  branches={branches.data?.branches ?? []}
                  branch={branch}
                  onBranchChange={onBranchChange}
                  disabled={!hasRepo}
                  loading={branchesLoading}
                  error={
                    branches.isError
                      ? branches.error instanceof ApiError
                        ? branches.error.message
                        : "Could not load branches."
                      : null
                  }
                  path={path}
                  onPathChange={onPathChange}
                  fieldErrors={fieldErrors}
                />
              </div>
            </Step>
  );
}
