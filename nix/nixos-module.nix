{ self }:
{ config, lib, pkgs, ... }:

let
  cfg = config.services.platformd;
  tomlFormat = pkgs.formats.toml { };

  baseSettings = lib.recursiveUpdate {
    manage_systemd = true;
    dns.suffix = cfg.domain;
    api = {
      secure_cookies = cfg.ingress.mode == "public";
      public_url =
        if cfg.publicUrl != null then cfg.publicUrl
        else if cfg.consoleHost != null then "https://${cfg.consoleHost}"
        else null;
    };
    ingress = {
      mode = cfg.ingress.mode;
      tls_mode =
        if cfg.ingress.wildcardCert != null then "wildcard"
        else if cfg.ingress.enableACME then "external"
        else "certbot";
      console_host = cfg.consoleHost;
      acme_email = cfg.ingress.acmeEmail;
      tls_cert = if cfg.ingress.wildcardCert != null then toString cfg.ingress.wildcardCert.cert else null;
      tls_key = if cfg.ingress.wildcardCert != null then cfg.ingress.wildcardCert.key else null;
    };
    branding = {
      name = cfg.branding.name;
      root_mode = cfg.branding.rootMode;
      show_powered_by = cfg.branding.showPoweredBy;
      custom_landing_path = cfg.branding.customLandingPath;
      custom_landing_url = cfg.branding.customLandingUrl;
      logo_path = cfg.branding.logoPath;
      favicon_path = cfg.branding.faviconPath;
      accent_color = cfg.branding.accentColor;
      custom_css_path = cfg.branding.customCssPath;
      support_url = cfg.branding.supportUrl;
      footer_text = cfg.branding.footerText;
      error_pages_dir = cfg.branding.errorPagesDir;
    };
    policy = {
      fleet.enforce_limits = cfg.enforceLimits;
      sleep.enabled = cfg.scaleToZero;
    };
  } cfg.settings;

  cleanSettings = lib.filterAttrsRecursive (_: v: v != null) baseSettings;
  configFile = tomlFormat.generate "platformd-config.toml" cleanSettings;

  ingressSettings = cleanSettings.ingress;
  dnsSuffix = cleanSettings.dns.suffix or "";
  consoleHost = ingressSettings.console_host or null;
  acmeEmail = ingressSettings.acme_email or null;
  tlsMode = ingressSettings.tls_mode or "certbot";
  tlsCert = ingressSettings.tls_cert or null;
  tlsKey = ingressSettings.tls_key or null;

  nginxArgList =
    [
      "--ingress-mode" (ingressSettings.mode or cfg.ingress.mode)
      "--tls-mode" tlsMode
      "--branding-file" "${cfg.dataDir}/.local/state/platformd/branding/pages.json"
      "--status-bind" "127.0.0.1:8080"
    ]
    ++ lib.optionals (dnsSuffix != "") [ "--dns-suffix" dnsSuffix ]
    ++ lib.optionals (consoleHost != null) [ "--console-host" consoleHost ]
    ++ lib.optionals (acmeEmail != null) [ "--acme-email" acmeEmail ]
    ++ lib.optionals (tlsCert != null) [ "--tls-cert" (toString tlsCert) ]
    ++ lib.optionals (tlsKey != null) [ "--tls-key" (toString tlsKey) ]
    ++ lib.optionals (tlsMode == "external") [ "--acme-dir" "/var/lib/acme" ]
    ++ lib.optionals (tlsMode == "certbot") [ "--certbot-config-dir" "/etc/letsencrypt" ];
in
{
  options.services.platformd = {
    enable = lib.mkEnableOption "platformd single-server application platform";

    package = lib.mkOption {
      type = lib.types.package;
      default = self.packages.${pkgs.system}.default;
      description = "Package providing platformd and platform-nginx binaries.";
    };

    user = lib.mkOption {
      type = lib.types.str;
      default = "platformd";
      description = "Dedicated unprivileged user running rootless Podman and platformd.";
    };

    dataDir = lib.mkOption {
      type = lib.types.path;
      default = "/var/lib/platformd";
      description = "Home/state directory for platformd.";
    };

    domain = lib.mkOption {
      type = lib.types.str;
      default = "";
      example = "apps.example.com";
      description = "Wildcard DNS suffix for routed web workloads.";
    };

    consoleHost = lib.mkOption {
      type = lib.types.nullOr lib.types.str;
      default = null;
      example = "console.example.com";
      description = "Hostname serving the platformd web console.";
    };

    publicUrl = lib.mkOption {
      type = lib.types.nullOr lib.types.str;
      default = null;
      example = "https://console.example.com";
      description = "External base URL used for webhooks and error page links.";
    };

    mutableSettings = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = ''
        When true, seed config.toml on first boot if absent so /admin/settings can
        edit settings live. When false, link the immutable Nix-generated config.
      '';
    };

    nixBuilds.enable = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = "Expose nix with flakes enabled to platformd for Git-driven Nix builds.";
    };

    scaleToZero = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = "Freeze and stop idle web workloads automatically. Set false to keep all web apps always running.";
    };

    enforceLimits = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = "Enforce fleet memory/app caps, project quotas, and per-container MemoryMax/CPUQuota.";
    };

    ingress = {
      mode = lib.mkOption {
        type = lib.types.enum [ "public" "tunnel" ];
        default = "public";
        description = "public listens on :80/:443; tunnel listens on 127.0.0.1:80 for Cloudflare Tunnel.";
      };

      enableACME = lib.mkOption {
        type = lib.types.bool;
        default = false;
        description = "Use externally managed ACME certificates under /var/lib/acme/<host> (tls_mode external); requires acmeEmail. Leave false to use certbot.";
      };

      acmeEmail = lib.mkOption {
        type = lib.types.nullOr lib.types.str;
        default = null;
        description = "Email address for ACME/certbot registration notices; required when enableACME is true.";
      };

      wildcardCert = lib.mkOption {
        type = lib.types.nullOr (lib.types.submodule {
          options = {
            cert = lib.mkOption {
              type = lib.types.path;
              description = "Wildcard certificate chain.";
            };
            key = lib.mkOption {
              type = lib.types.str;
              description = "Runtime path to the wildcard private key (for example /etc/ssl/private/wildcard.key); not copied into the Nix store.";
            };
          };
        });
        default = null;
        description = "Optional wildcard TLS certificate/key pair covering *.<domain>.";
      };

      openFirewall = lib.mkOption {
        type = lib.types.bool;
        default = true;
        description = "Open TCP ports 80 and 443 when ingress.mode is public.";
      };
    };

    branding = {
      name = lib.mkOption { type = lib.types.str; default = "platformd"; };
      rootMode = lib.mkOption { type = lib.types.enum [ "landing" "login" "custom" ]; default = "landing"; };
      customLandingPath = lib.mkOption { type = lib.types.nullOr lib.types.str; default = null; };
      customLandingUrl = lib.mkOption { type = lib.types.nullOr lib.types.str; default = null; };
      logoPath = lib.mkOption { type = lib.types.nullOr lib.types.str; default = null; };
      faviconPath = lib.mkOption { type = lib.types.nullOr lib.types.str; default = null; };
      accentColor = lib.mkOption { type = lib.types.nullOr lib.types.str; default = null; };
      customCssPath = lib.mkOption { type = lib.types.nullOr lib.types.str; default = null; };
      supportUrl = lib.mkOption { type = lib.types.nullOr lib.types.str; default = null; };
      footerText = lib.mkOption { type = lib.types.nullOr lib.types.str; default = null; };
      showPoweredBy = lib.mkOption { type = lib.types.bool; default = true; };
      errorPagesDir = lib.mkOption { type = lib.types.nullOr lib.types.str; default = null; };
    };

    settings = lib.mkOption {
      type = tomlFormat.type;
      default = { };
      description = "Additional freeform TOML settings merged into config.toml.";
    };
  };

  config = lib.mkIf cfg.enable {
    assertions = [
      {
        assertion = !cfg.ingress.enableACME || cfg.ingress.acmeEmail != null;
        message = "services.platformd.ingress.enableACME requires services.platformd.ingress.acmeEmail";
      }
    ];

    users.groups.${cfg.user} = { };
    users.users.${cfg.user} = {
      isNormalUser = true;
      group = cfg.user;
      home = cfg.dataDir;
      createHome = true;
      linger = true;
      subUidRanges = [{ startUid = 100000; count = 65536; }];
      subGidRanges = [{ startGid = 100000; count = 65536; }];
    };

    virtualisation.podman.enable = true;

    nix.settings.experimental-features = lib.mkIf cfg.nixBuilds.enable [ "nix-command" "flakes" ];

    services.nginx = {
      enable = true;
      appendHttpConfig = ''
        include /etc/nginx/platform/active/*.conf;
      '';
    };

    security.acme = lib.mkIf (cfg.ingress.mode == "public" && cfg.ingress.enableACME && cfg.ingress.acmeEmail != null) {
      acceptTerms = true;
      defaults.email = cfg.ingress.acmeEmail;
    };

    networking.firewall.allowedTCPPorts = lib.mkIf (cfg.ingress.mode == "public" && cfg.ingress.openFirewall) [
      80
      443
    ];

    systemd.tmpfiles.rules = [
      "d /etc/nginx/platform/active 0755 root root -"
      "d /var/www/waking 0755 root root -"
      "d /var/www/acme 0755 root root -"
      "d /var/www/snapshot 0755 ${cfg.user} ${cfg.user} -"
      "d /etc/letsencrypt 0755 root root -"
      "d /var/lib/letsencrypt 0755 root root -"
      "d /var/log/letsencrypt 0755 root root -"
      "d ${cfg.dataDir}/.config/platformd 0700 ${cfg.user} ${cfg.user} -"
    ];

    systemd.services.platformd-seed-config = {
      description = "Seed platformd config.toml";
      wantedBy = [ "multi-user.target" ];
      before = [ "platform-nginx.service" ];
      serviceConfig = {
        Type = "oneshot";
        User = cfg.user;
        Group = cfg.user;
      };
      script =
        if cfg.mutableSettings then ''
          if [ ! -e "${cfg.dataDir}/.config/platformd/config.toml" ]; then
            install -m 0600 ${configFile} "${cfg.dataDir}/.config/platformd/config.toml"
          fi
        '' else ''
          ln -sfn ${configFile} "${cfg.dataDir}/.config/platformd/config.toml"
        '';
    };

    systemd.services.platform-nginx = {
      description = "platformd privileged nginx route writer";
      after = [ "network-online.target" "nginx.service" ];
      wants = [ "network-online.target" "nginx.service" ];
      wantedBy = [ "multi-user.target" ];
      path = [
        pkgs.coreutils
        pkgs.systemd
        pkgs.nginx
        pkgs.certbot
        pkgs.openssl
      ];
      serviceConfig = {
        Type = "simple";
        RuntimeDirectory = "platform";
        RuntimeDirectoryMode = "0755";
        Restart = "on-failure";
        RestartSec = 3;
        NoNewPrivileges = true;
        PrivateTmp = true;
        ProtectHome = "read-only";
        ProtectSystem = "strict";
        ReadWritePaths = [
          "/etc/nginx"
          "/var/www/waking"
          "/var/www/acme"
          "/run/platform"
          "-/etc/letsencrypt"
          "-/var/lib/letsencrypt"
          "-/var/log/letsencrypt"
          "-/var/lib/acme"
        ];
      };
      script = ''
        export PLATFORM_APPS_UID="$(id -u ${lib.escapeShellArg cfg.user})"
        export PLATFORM_APPS_GID="$(id -g ${lib.escapeShellArg cfg.user})"
        exec ${cfg.package}/bin/platform-nginx ${lib.escapeShellArgs nginxArgList}
      '';
    };

    systemd.user.services.platformd = {
      description = "platformd single-server application platform";
      after = [ "network-online.target" ];
      wants = [ "network-online.target" ];
      wantedBy = [ "default.target" ];
      path = [
        pkgs.podman
        pkgs.coreutils
        pkgs.gzip
        pkgs.systemd
        pkgs.nginx
      ] ++ lib.optional cfg.nixBuilds.enable pkgs.nix
        ++ lib.optional cfg.nixBuilds.enable "/nix/var/nix/profiles/per-user/${cfg.user}/profile";
      serviceConfig = {
        Type = "simple";
        ExecStart = "${cfg.package}/bin/platformd --daemon --config %h/.config/platformd/config.toml";
        Restart = "on-failure";
        RestartSec = 5;
      };
    };
  };
}
