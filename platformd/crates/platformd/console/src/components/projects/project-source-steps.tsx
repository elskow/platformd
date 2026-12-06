import type { ReactNode } from "react";
import { Link } from "@tanstack/react-router";
import { Check, Search } from "lucide-react";

import type { GithubInstallation, GithubRepo } from "@/api/github";
import { FieldError } from "@/components/field";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";

export function Step({
  index,
  title,
  description,
  disabled,
  children,
}: {
  index: number;
  title: string;
  description: string;
  disabled?: boolean;
  children: ReactNode;
}) {
  return (
    <Card className={disabled ? "opacity-60" : undefined}>
      <CardHeader>
        <div className="flex min-w-0 items-center gap-2">
          <span className="grid size-5 shrink-0 place-items-center rounded-full border border-border bg-bg font-mono text-[10.5px] text-muted">
            {index}
          </span>
          <CardTitle>{title}</CardTitle>
        </div>
        {disabled ? <span className="text-[11px] text-muted">Complete the previous step</span> : null}
      </CardHeader>
      <CardContent className="pt-3">
        <p className="m-0 mb-3 text-[12px] leading-relaxed text-muted">{description}</p>
        <fieldset disabled={disabled} className="contents">
          {children}
        </fieldset>
      </CardContent>
    </Card>
  );
}

export function InstallationPicker({
  configured,
  installUrl,
  installations,
  active,
  onChoose,
  loading,
  error,
}: {
  configured: boolean;
  installUrl: string | null;
  installations: GithubInstallation[];
  active: number | null;
  onChoose: (id: number) => void;
  loading: boolean;
  error: string | null;
}) {
  if (!configured) {
    return (
      <div className="flex flex-wrap items-center gap-2 text-[12.5px] text-muted">
        <span>The GitHub App is not configured yet.</span>
        <Button size="sm" variant="primary" asChild>
          <Link to="/admin/github">Configure GitHub App</Link>
        </Button>
      </div>
    );
  }

  if (loading) {
    return <p className="m-0 text-[12px] text-muted">Loading installations…</p>;
  }

  if (error) {
    return (
      <p role="alert" className="m-0 text-[12px] text-red">
        {error}
      </p>
    );
  }

  if (installations.length === 0) {
    return (
      <div className="flex flex-wrap items-center gap-2 text-[12.5px] text-muted">
        <span>The app is configured but not installed on an account.</span>
        {installUrl ? (
          <Button size="sm" asChild>
            <a href={installUrl} target="_blank" rel="noreferrer">
              Install GitHub App
            </a>
          </Button>
        ) : null}
      </div>
    );
  }

  return (
    <div className="flex flex-wrap gap-2">
      {installations.map((installation) => {
        const selected = active === installation.id;
        return (
          <Button
            key={installation.id}
            type="button"
            size="sm"
            variant={selected ? "primary" : "default"}
            aria-pressed={selected}
            onClick={() => onChoose(installation.id)}
          >
            {selected ? <Check aria-hidden="true" /> : null}
            {installation.account}
            <span className="font-mono text-[11px] opacity-70">#{installation.id}</span>
          </Button>
        );
      })}
    </div>
  );
}

export function RepoPicker({
  repos,
  filtered,
  filter,
  onFilterChange,
  value,
  onChange,
  loading,
  error,
  loaded,
  fieldError,
}: {
  repos: GithubRepo[];
  filtered: GithubRepo[];
  filter: string;
  onFilterChange: (value: string) => void;
  value: string;
  onChange: (fullName: string) => void;
  loading: boolean;
  error: string | null;
  loaded: boolean;
  fieldError?: string;
}) {
  return (
    <div className="flex flex-col gap-2">
      <div className="relative">
        <Search
          className="pointer-events-none absolute left-2.5 top-1/2 size-3.5 -translate-y-1/2 text-faint"
          aria-hidden="true"
        />
        <Input
          type="search"
          value={filter}
          onChange={(event) => onFilterChange(event.target.value)}
          placeholder="Filter repositories…"
          aria-label="Filter repositories"
          className="h-8 bg-bg pl-8"
        />
      </div>
      <Select value={value} onValueChange={onChange}>
        <SelectTrigger aria-label="Repository" aria-invalid={Boolean(fieldError)}>
          <SelectValue placeholder="Choose a repository" />
        </SelectTrigger>
        <SelectContent>
          {filtered.map((row) => (
            <SelectItem key={row.full_name} value={row.full_name}>
              {row.full_name}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
      {loading ? <p className="m-0 text-[12px] text-muted">Loading repositories…</p> : null}
      {error ? (
        <p role="alert" className="m-0 text-[12px] text-red">
          {error}
        </p>
      ) : null}
      {loaded && repos.length === 0 ? (
        <p className="m-0 text-[12px] text-muted">This installation exposes no repositories.</p>
      ) : null}
      {fieldError ? <FieldError>{fieldError}</FieldError> : null}
    </div>
  );
}

export function BranchPathFields({
  branches,
  branch,
  onBranchChange,
  loading,
  error,
  path,
  onPathChange,
  fieldErrors,
}: {
  branches: string[];
  branch: string;
  onBranchChange: (value: string) => void;
  loading: boolean;
  error: string | null;
  path: string;
  onPathChange: (value: string) => void;
  fieldErrors: Record<string, string>;
}) {
  return (
    <div className="grid gap-3 sm:grid-cols-2">
      <div className="flex min-w-0 flex-col gap-1">
        <Label htmlFor="project-branch">Branch</Label>
        <Select value={branch} onValueChange={onBranchChange}>
          <SelectTrigger
            id="project-branch"
            aria-label="Branch"
            aria-invalid={Boolean(fieldErrors.branch)}
            disabled={loading}
          >
            <SelectValue placeholder={loading ? "Loading branches…" : "Choose a branch"} />
          </SelectTrigger>
          <SelectContent>
            {branches.map((item) => (
              <SelectItem key={item} value={item}>
                {item}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        {error ? (
          <p role="alert" className="m-0 text-[12px] text-red">
            {error}
          </p>
        ) : null}
        {fieldErrors.branch ? <FieldError>{fieldErrors.branch}</FieldError> : null}
      </div>

      <div className="flex min-w-0 flex-col gap-1">
        <Label htmlFor="project-path">Path</Label>
        <Input
          id="project-path"
          value={path}
          onChange={(event) => onPathChange(event.target.value)}
          placeholder="deploy"
          autoComplete="off"
          spellCheck={false}
          aria-invalid={Boolean(fieldErrors.path)}
          className="h-8 bg-bg font-mono"
        />
        <p className="m-0 text-[11.5px] text-muted">Relative to the repository root. Leave empty for root.</p>
        {fieldErrors.path ? <FieldError>{fieldErrors.path}</FieldError> : null}
      </div>
    </div>
  );
}
