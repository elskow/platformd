{
  description = "Example app deployed with platformd";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    platformd.url = "github:elskow/platformd";
  };

  outputs =
    {
      self,
      nixpkgs,
      platformd,
    }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" ];
      forAllSystems = nixpkgs.lib.genAttrs systems;

      # Replace with your real package derivation.
      projectFor =
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          web = pkgs.writeShellApplication {
            name = "hello-web";
            runtimeInputs = [ pkgs.python3 ];
            text = ''
              port="''${PORT:-8080}"
              echo "Listening on :$port (DB=''${DB_HOST:-unset}:''${DB_PORT:-unset})"
              exec python3 -m http.server "$port"
            '';
          };
        in
        platformd.lib.mkProject {
          inherit pkgs;
          apps = {
            web = {
              package = web;
              links = [ "db" ];
              env = [ "SESSION_SECRET" ];
            };
            db = {
              kind = "service";
              image = "docker.io/library/postgres:16@sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";
              port = 5432;
            };
          };
        };
    in
    {
      # Expose `nix eval .#platformd --json` directly at flake root.
      platformd = (projectFor (builtins.head systems)).platformd;
      packages = forAllSystems (system: (projectFor system).packages.${system});
      apps = forAllSystems (system: (projectFor system).apps.${system});
      checks = forAllSystems (system: (projectFor system).checks.${system});
    };
}
