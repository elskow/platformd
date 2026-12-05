import { Outlet, RouterProvider, createRootRoute, createRoute, createRouter } from "@tanstack/react-router";

import { AppDetailPage } from "@/routes/app-detail";
import { AppsPage } from "@/routes/apps";
import { AuditPage } from "@/routes/audit";
import { BackupsPage } from "@/routes/backups";
import { DashboardPage } from "@/routes/dashboard";
import { DeployWizardPage } from "@/routes/deploy-wizard";
import { EditAppPage } from "@/routes/edit-app";
import { EnvPage } from "@/routes/env";
import { RegistriesPage } from "@/routes/registries";
import { UsersPage } from "@/routes/users";
import { SpecPage } from "@/routes/spec";
import { Shell } from "@/shell";
import { NotFound } from "./routes/not-found";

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
    return <AppDetailPage name={name} />;
  },
});

const appEditRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/apps/$name/edit",
  component: function AppEditRouteComponent() {
    const { name } = appEditRoute.useParams();
    return <EditAppPage name={name} />;
  },
});

const appEnvRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/apps/$name/env",
  component: function AppEnvRouteComponent() {
    const { name } = appEnvRoute.useParams();
    return <EnvPage name={name} />;
  },
});

const specRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/spec",
  component: SpecPage,
});

const backupsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/backups",
  component: BackupsPage,
});

const deployWizardRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/deployments/new",
  component: DeployWizardPage,
});

const usersRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/admin/users",
  component: UsersPage,
});

const registriesRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/admin/registries",
  component: RegistriesPage,
});

const auditRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/admin/audit",
  component: AuditPage,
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
  usersRoute,
  registriesRoute,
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
