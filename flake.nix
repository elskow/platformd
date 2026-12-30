{
  description = "platformd — portable Nix flake helper for single-host PaaS deployments";

  outputs = { self }: {
    lib = {
      mkProject = (import ./nix/mk-project.nix).mkProject;
    };

    templates = {
      default = {
        path = ./nix/templates/basic;
        description = "Minimal portable app using platformd.lib.mkProject";
      };
    };
  };
}
