{
  description = "platformd — portable Nix flake helper, packages, and NixOS module for single-host PaaS deployments";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  };

  outputs = { self, nixpkgs }:
    let
      supportedSystems = [ "x86_64-linux" "aarch64-linux" ];
      forAllSystems = nixpkgs.lib.genAttrs supportedSystems;
      consoleFor = pkgs: pkgs.callPackage ./nix/console.nix { };
      packageFor = pkgs: pkgs.callPackage ./nix/package.nix {
        src = self;
        consoleDist = consoleFor pkgs;
      };
    in
    {
      lib = {
        mkProject = (import ./nix/mk-project.nix).mkProject;
      };

      templates = {
        default = {
          path = ./nix/templates/basic;
          description = "Minimal portable app using platformd.lib.mkProject";
        };
      };

      overlays.default = final: _prev: {
        platformd = packageFor final;
      };

      packages = forAllSystems (system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          consoleDist = consoleFor pkgs;
          pkg = packageFor pkgs;
        in
        {
          console = consoleDist;
          platformd = pkg;
          default = pkg;
        });

      nixosModules = {
        default = import ./nix/nixos-module.nix { inherit self; };
        platformd = import ./nix/nixos-module.nix { inherit self; };
      };
    };
}
