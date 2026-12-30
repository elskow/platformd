{
  description = "Example app deployed with platformd";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    platformd.url = "github:your-org/platformd";
  };

  outputs =
    {
      self,
      nixpkgs,
      platformd,
    }:
    let
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};

      # Replace with your real package derivation.
      web = pkgs.writeShellApplication {
        name = "hello-web";
        runtimeInputs = [ pkgs.python3 ];
        text = ''
          port="''${PORT:-8080}"
          echo "Listening on :$port (DB=''${DB_HOST:-unset}:''${DB_PORT:-unset})"
          exec python3 -m http.server "$port"
        '';
      };

      project = platformd.lib.mkProject {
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
    project
    // {
      # Expose `nix eval .#platformd --json` directly at flake root.
      inherit (project) platformd packages apps checks;
    };
}
