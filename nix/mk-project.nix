# platformd zero-install Nix flake helper.
#
# Consumed directly from a project's flake.nix:
#   platformd.lib.mkProject {
#     inherit pkgs;
#     apps = {
#       web = {
#         package = myPkg;
#         links = [ "db" ];
#         env = [ "SESSION_SECRET" ];
#       };
#       db = {
#         image = "docker.io/library/postgres:16@sha256:...";
#         kind = "service";
#         port = 5432;
#       };
#     };
#   }
#
# Outputs:
#   - platformd                    (JSON contract v1 read by platformd via `nix eval --json`)
#   - packages.${system}.platformd-<name>-image
#   - apps.${system}.dev           (launches the primary web/first component with local env parity)
#   - apps.${system}.dev-<name>    (launches one specific component with PORT + <LINK>_HOST/<LINK>_PORT)
#   - checks.${system}.platformd-contract
{
  mkProject =
    {
      pkgs,
      apps,
      version ? 1,
    }:
    let
      inherit (pkgs) lib;
      system = pkgs.stdenv.hostPlatform.system;

      validName = name: builtins.match "^[a-z][a-z0-9-]{0,30}[a-z0-9]?$" name != null;
      validKind = kind: builtins.elem kind [ "web" "service" "job" ];
      allowedEnvKey = key: builtins.match "^[A-Z_][A-Z0-9_]*$" key != null;
      toEnvPrefix = name: lib.toUpper (builtins.replaceStrings [ "-" ] [ "_" ] name);

      appNames = builtins.attrNames apps;

      normalizeApp =
        name: spec:
        let
          kind = spec.kind or "web";
          hasPackage = spec ? package && spec.package != null;
          hasImage = spec ? image && spec.image != null;
          hasPort = spec ? port && spec.port != null;
          links = spec.links or [ ];
          env = spec.env or [ ];
          volumes = spec.volumes or [ ];
          defaultPort = if kind == "web" then 8080 else null;
          effectivePort = if hasPort then spec.port else defaultPort;
          healthPath = spec.health_path or null;
          alwaysOn = spec.always_on or false;
          secrets = spec.secrets or (env != [ ]);
        in
        assert lib.assertMsg (validName name) "platformd: invalid component name '${name}'";
        assert lib.assertMsg (validKind kind) "platformd: '${name}' has invalid kind '${kind}' (expected web, service, or job)";
        assert lib.assertMsg (hasPackage != hasImage) "platformd: '${name}' must declare exactly one of 'package' or 'image'";
        assert lib.assertMsg (!(kind == "job" && hasPort)) "platformd: job '${name}' must not declare a port";
        assert lib.assertMsg (!hasPort || (spec.port >= 1 && spec.port <= 65535)) "platformd: '${name}' port must be in 1..65535";
        assert lib.assertMsg (builtins.all (l: l != name && builtins.hasAttr l apps) links)
          "platformd: '${name}' links must reference other declared components";
        assert lib.assertMsg (builtins.all allowedEnvKey env)
          "platformd: '${name}' env entries must match ^[A-Z_][A-Z0-9_]*$";
        {
          inherit
            name
            kind
            hasPackage
            hasImage
            links
            env
            volumes
            effectivePort
            healthPath
            alwaysOn
            secrets
            ;
          package = spec.package or null;
          image = spec.image or null;
          port = if hasPort then spec.port else null;
          command = spec.command or null;
          extraConfig = spec.extraConfig or { };
        };

      normalized = lib.mapAttrs normalizeApp apps;

      contractApp =
        name: app:
        (
          if app.hasPackage then
            {
              build = {
                output = "packages.{system}.platformd-${name}-image";
              };
            }
          else
            {
              image = app.image;
            }
        )
        // lib.optionalAttrs (app.kind != "web") { kind = app.kind; }
        // lib.optionalAttrs (app.port != null) { port = app.port; }
        // lib.optionalAttrs (app.healthPath != null) { health_path = app.healthPath; }
        // lib.optionalAttrs app.alwaysOn { always_on = true; }
        // lib.optionalAttrs (app.links != [ ]) { links = app.links; }
        // lib.optionalAttrs app.secrets { secrets = true; }
        // lib.optionalAttrs (app.env != [ ]) { env = app.env; }
        // lib.optionalAttrs (app.volumes != [ ]) { volumes = app.volumes; };

      contract = {
        inherit version;
        apps = lib.mapAttrs contractApp normalized;
      };

      mkImage =
        name: app:
        let
          entryCmd =
            if app.command != null then
              app.command
            else
              [ "${lib.getExe app.package}" ];
          envList =
            lib.optional (app.effectivePort != null) "PORT=${toString app.effectivePort}"
            ++ [
              "SSL_CERT_FILE=${pkgs.cacert}/etc/ssl/certs/ca-bundle.crt"
              "TZDIR=${pkgs.tzdata}/share/zoneinfo"
            ];
        in
        pkgs.dockerTools.buildLayeredImage {
          name = "localhost/platformd-${name}";
          tag = "latest";
          contents = [
            app.package
            pkgs.cacert
            pkgs.tzdata
            pkgs.coreutils
          ];
          extraCommands = ''
            mkdir -p tmp
            chmod 1777 tmp
          '';
          config = {
            Cmd = entryCmd;
            Env = envList;
            WorkingDir = "/";
          }
          // lib.optionalAttrs (app.effectivePort != null) {
            ExposedPorts = {
              "${toString app.effectivePort}/tcp" = { };
            };
          }
          // app.extraConfig;
        };

      imagePackages = lib.mapAttrs' (
        name: app: lib.nameValuePair "platformd-${name}-image" (mkImage name app)
      ) (lib.filterAttrs (_: app: app.hasPackage) normalized);

      mkDevApp =
        name: app:
        let
          linkExports = lib.concatMapStringsSep "\n" (
            targetName:
            let
              target = normalized.${targetName};
              prefix = toEnvPrefix targetName;
            in
            ''
              export ${prefix}_HOST="127.0.0.1"
              ${lib.optionalString (target.effectivePort != null) ''export ${prefix}_PORT="${toString target.effectivePort}"''}
            ''
          ) app.links;

          requiredChecks = lib.concatMapStringsSep "\n" (var: ''
            if [ -z "''${${var}:-}" ]; then
              echo "platformd dev (${name}): missing required env var '${var}' (set it in .env or shell)" >&2
              exit 1
            fi
          '') app.env;

          portExport = lib.optionalString (app.effectivePort != null) ''
            export PORT="''${PORT:-${toString app.effectivePort}}"
          '';

          script = pkgs.writeShellApplication {
            name = "platformd-dev-${name}";
            text = ''
              set -euo pipefail
              if [ -f .env ]; then
                set -a
                # shellcheck disable=SC1091
                source .env
                set +a
              fi
              ${portExport}
              ${linkExports}
              ${requiredChecks}
              exec ${lib.getExe app.package} "$@"
            '';
          };
        in
        {
          type = "app";
          program = lib.getExe script;
        };

      devApps = lib.mapAttrs' (
        name: app: lib.nameValuePair "dev-${name}" (mkDevApp name app)
      ) (lib.filterAttrs (_: app: app.hasPackage) normalized);

      primaryName =
        let
          webs = builtins.filter (n: normalized.${n}.kind == "web" && normalized.${n}.hasPackage) appNames;
          buildables = builtins.filter (n: normalized.${n}.hasPackage) appNames;
        in
        if webs != [ ] then
          builtins.head webs
        else if buildables != [ ] then
          builtins.head buildables
        else
          null;

      contractCheck =
        pkgs.runCommand "platformd-contract" { } ''
          cat <<'JSON' > "$out"
          ${builtins.toJSON contract}
          JSON
        '';
    in
    assert lib.assertMsg (version == 1) "platformd: only contract version 1 is supported";
    assert lib.assertMsg (appNames != [ ]) "platformd: apps must declare at least one component";
    {
      platformd = contract;
      packages = {
        ${system} = imagePackages;
      };
      apps = {
        ${system} =
          devApps
          // lib.optionalAttrs (primaryName != null) {
            dev = devApps."dev-${primaryName}";
          };
      };
      checks = {
        ${system} = {
          platformd-contract = contractCheck;
        };
      };
    };
}
