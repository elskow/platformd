import { lazy, Suspense, type ReactNode } from "react";
import { Navigate, Outlet, RouterProvider, createRootRoute, createRoute, createRouter } from "@tanstack/react-router";

import { AppDetailPage } from "@/routes/app-detail";
import { AppsPage } from "@/routes/apps";
import { DashboardPage } from "@/routes/dashboard";
import { Shell } from "@/shell";
import { NotFound } from "./routes/not-found";

const AuditPage = lazy(() => import("@/routes/audit").then((m) => ({ default: m.AuditPage })));
const BackupsPage = lazy(() => import("@/routes/backups").then((m) => ({ default: m.BackupsPage })));
const DeployWizardPage = lazy(() =>
  import("@/routes/deploy-wizard").then((m) => ({ default: m.DeployWizardPage })),
);
const EditAppPage = lazy(() => import("@/routes/edit-app").then((m) => ({ default: m.EditAppPage })));
const EnvPage = lazy(() => import("@/routes/env").then((m) => ({ default: m.EnvPage })));
const GithubSettingsPage = lazy(() =>
  import("@/routes/github-settings").then((m) => ({ default: m.GithubSettingsPage })),
);
const ProjectNewPage = lazy(() =>
  import("@/routes/project-new").then((m) => ({ default: m.ProjectNewPage })),
);
const RegistriesPage = lazy(() =>
  import("@/routes/registries").then((m) => ({ default: m.RegistriesPage })),
);
const SettingsPage = lazy(() =>
  import("@/routes/settings").then((m) => ({ default: m.SettingsPage })),
);
const UsersPage = lazy(() => import("@/routes/users").then((m) => ({ default: m.UsersPage })));
const SpecPage = lazy(() => import("@/routes/spec").then((m) => ({ default: m.SpecPage })));

function Lazy({ children }: { children: ReactNode }) {
  return <Suspense fallback={<div className="min-h-[16rem]" />}>{children}</Suspense>;
}

const rootRoute = createRootRoute({
  component: () => (
    <Shell>
      <Outlet />
    </Shell>
  ),
  notFoundComponent: () => <NotFound />,
});

const dashboardRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/",
  component: DashboardPage,
});

const dashboardAliasRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/dashboard",
  component: DashboardPage,
});

const appsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/apps",
  component: AppsPage,
});

const appDetailRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/apps/$name",
  component: function AppDetailRouteComponent() {
    const { name } = appDetailRoute.useParams();
    return <AppDetailPage key={name} name={name} />;
  },
});

const appEditRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/apps/$name/edit",
  component: function AppEditRouteComponent() {
    const { name } = appEditRoute.useParams();
    return (
      <Lazy>
        <EditAppPage key={name} name={name} />
      </Lazy>
    );
  },
});

const appEnvRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/apps/$name/env",
  component: function AppEnvRouteComponent() {
    const { name } = appEnvRoute.useParams();
    return (
      <Lazy>
        <EnvPage key={name} name={name} />
      </Lazy>
    );
  },
});

const specRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/spec",
  component: () => (
    <Lazy>
      <SpecPage />
    </Lazy>
  ),
});

const backupsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/backups",
  component: () => (
    <Lazy>
      <BackupsPage />
    </Lazy>
  ),
});

const deployWizardRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/deployments/new",
  component: () => (
    <Lazy>
      <DeployWizardPage />
    </Lazy>
  ),
});

const usersRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/admin/users",
  component: () => (
    <Lazy>
      <UsersPage />
    </Lazy>
  ),
});

const registriesRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/admin/registries",
  component: () => (
    <Lazy>
      <RegistriesPage />
    </Lazy>
  ),
});

const settingsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/admin/settings",
  component: () => (
    <Lazy>
      <SettingsPage />
    </Lazy>
  ),
});

const projectsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/projects",
  component: () => <Navigate to="/apps" replace />,
});

const projectNewRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/projects/new",
  component: () => (
    <Lazy>
      <ProjectNewPage />
    </Lazy>
  ),
});

const projectDetailRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/projects/$name",
  component: function ProjectDetailRouteComponent() {
    const { name } = projectDetailRoute.useParams();
    return <Navigate to="/apps" hash={`deploy-${name}`} replace />;
  },
});

const githubSettingsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/admin/github",
  validateSearch: (search: Record<string, unknown>): { installation_id?: string } => ({
    installation_id:
      typeof search.installation_id === "string"
        ? search.installation_id
        : typeof search.installation_id === "number"
          ? String(search.installation_id)
          : undefined,
  }),
  component: function GithubSettingsRouteComponent() {
    const { installation_id } = githubSettingsRoute.useSearch();
    return (
      <Lazy>
        <GithubSettingsPage installationId={installation_id} />
      </Lazy>
    );
  },
});

const auditRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/admin/audit",
  component: () => (
    <Lazy>
      <AuditPage />
    </Lazy>
  ),
});

const routeTree = rootRoute.addChildren([
  dashboardRoute,
  dashboardAliasRoute,
  appsRoute,
  appDetailRoute,
  appEditRoute,
  appEnvRoute,
  backupsRoute,
  specRoute,
  deployWizardRoute,
  projectsRoute,
  projectNewRoute,
  projectDetailRoute,
  githubSettingsRoute,
  usersRoute,
  registriesRoute,
  settingsRoute,
  auditRoute,
]);

const router = createRouter({ routeTree });

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}

export function ConsoleRouter() {
  return <RouterProvider router={router} />;
}
