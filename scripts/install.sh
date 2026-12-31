#!/usr/bin/env bash
set -euo pipefail

# platformd interactive Linux VPS installer.
# Supports Ubuntu 22.04/24.04, Debian 12+, and Fedora 39+ (x86_64 & aarch64).

REPO="elskow/platformd"
VERSION=""
MODE="install"           # install | upgrade | uninstall
INSTALL_STYLE=""         # auto | review
ASSUME_YES=0
DRY_RUN=0
INGRESS_MODE=""          # public | tunnel
TLS_MODE="certbot"       # certbot | wildcard
DOMAIN=""
CONSOLE_HOST=""
ACME_EMAIL=""
TLS_CERT=""
TLS_KEY=""
WITH_NIX=""              # yes | no | ""
PLATFORM_USER="platformd"
PLATFORM_HOME="/var/lib/platformd"
BIN_DIR="/usr/local/bin"

usage() {
  cat <<'EOF'
platformd installer

Usage:
  install.sh [OPTIONS]

Modes:
  --upgrade                Download & replace binaries without touching config/data
  --uninstall              Stop services and remove platformd binaries/units

Options:
  --yes                    Non-interactive auto-install using defaults/flags
  --review                 Review and approve every dependency/step one by one
  --mode <public|tunnel>   Ingress mode (default: public on fresh installs)
  --tls <certbot|wildcard> TLS mode for public ingress (default: certbot)
  --domain <suffix>        Wildcard DNS suffix (e.g. apps.example.com)
  --console-host <host>    Hostname for the console UI (e.g. console.example.com)
  --email <email>          Email for Let's Encrypt / certbot
  --tls-cert <path>        Wildcard TLS certificate path (for --tls wildcard)
  --tls-key <path>         Wildcard TLS private key path (for --tls wildcard)
  --with-nix               Install Nix with flakes enabled
  --no-nix                 Skip Nix installation
  --version <tag>          Install a specific release tag (e.g. v0.1.0)
  --repo <owner/repo>      GitHub repository for releases (default: elskow/platformd)
  --dry-run                Print actions without modifying the machine
  -h, --help               Show this help message
EOF
}

log()  { printf '\033[1;34m==>\033[0m %s\n' "$*"; }
ok()   { printf '\033[1;32m[ok]\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33m[warn]\033[0m %s\n' "$*" >&2; }
die()  { printf '\033[1;31m[error]\033[0m %s\n' "$*" >&2; exit 1; }

while [[ $# -gt 0 ]]; do
  case "$1" in
    --upgrade)      MODE="upgrade" ;;
    --uninstall)    MODE="uninstall" ;;
    --yes|-y)       ASSUME_YES=1; INSTALL_STYLE="auto" ;;
    --review)       INSTALL_STYLE="review" ;;
    --dry-run)      DRY_RUN=1 ;;
    --mode)         INGRESS_MODE="${2:-}"; shift ;;
    --mode=*)       INGRESS_MODE="${1#*=}" ;;
    --tls)          TLS_MODE="${2:-}"; shift ;;
    --tls=*)        TLS_MODE="${1#*=}" ;;
    --domain)       DOMAIN="${2:-}"; shift ;;
    --domain=*)     DOMAIN="${1#*=}" ;;
    --console-host) CONSOLE_HOST="${2:-}"; shift ;;
    --console-host=*) CONSOLE_HOST="${1#*=}" ;;
    --email)        ACME_EMAIL="${2:-}"; shift ;;
    --email=*)      ACME_EMAIL="${1#*=}" ;;
    --tls-cert)     TLS_CERT="${2:-}"; shift ;;
    --tls-cert=*)   TLS_CERT="${1#*=}" ;;
    --tls-key)      TLS_KEY="${2:-}"; shift ;;
    --tls-key=*)    TLS_KEY="${1#*=}" ;;
    --with-nix)     WITH_NIX="yes" ;;
    --no-nix)       WITH_NIX="no" ;;
    --version)      VERSION="${2:-}"; shift ;;
    --version=*)    VERSION="${1#*=}" ;;
    --repo)         REPO="${2:-}"; shift ;;
    --repo=*)       REPO="${1#*=}" ;;
    -h|--help)      usage; exit 0 ;;
    *)              die "Unknown option: $1 (try --help)" ;;
  esac
  shift
done

prompt_tty() {
  local prompt="$1" default="${2:-}" reply=""
  if [[ "$ASSUME_YES" -eq 1 ]]; then
    printf '%s' "$default"
    return
  fi
  if [[ -r /dev/tty ]]; then
    read -r -p "$prompt" reply </dev/tty || reply=""
  fi
  if [[ -z "$reply" ]]; then
    printf '%s' "$default"
  else
    printf '%s' "$reply"
  fi
}

confirm_step() {
  local desc="$1"
  if [[ "$DRY_RUN" -eq 1 ]]; then
    printf '  [dry-run] %s\n' "$desc"
    return 1
  fi
  if [[ "$INSTALL_STYLE" == "auto" || "$ASSUME_YES" -eq 1 ]]; then
    log "$desc"
    return 0
  fi
  local answer
  answer="$(prompt_tty "Run step: ${desc}? [y/N/s(kip)] " "n")"
  case "${answer,,}" in
    y|yes) return 0 ;;
    *) warn "Skipped: $desc"; return 1 ;;
  esac
}

confirm_required_step() {
  local desc="$1"
  if confirm_step "$desc"; then
    return 0
  fi
  if [[ "$DRY_RUN" -eq 1 ]]; then
    return 1
  fi
  die "Required step declined: ${desc}"
}

run_cmd() {
  if [[ "$DRY_RUN" -eq 1 ]]; then
    printf '  [dry-run] %s\n' "$*"
    return 0
  fi
  "$@"
}

toml_escape() {
  local value="$1"
  value="${value//\\/\\\\}"
  value="${value//\"/\\\"}"
  printf '%s' "$value"
}

validate_host() {
  local label="$1" value="$2"
  if [[ -z "$value" ]]; then return 0; fi
  if [[ ${#value} -gt 253 || ! "$value" =~ ^[A-Za-z0-9]([A-Za-z0-9-]{0,61}[A-Za-z0-9])?(\.[A-Za-z0-9]([A-Za-z0-9-]{0,61}[A-Za-z0-9])?)*$ ]]; then
    die "Invalid ${label}: '${value}'"
  fi
}

validate_email() {
  local value="$1"
  if [[ -z "$value" ]]; then return 0; fi
  if [[ ! "$value" =~ ^[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(\.[A-Za-z0-9-]+)+$ ]]; then
    die "Invalid email address: '${value}'"
  fi
}

validate_path() {
  local label="$1" value="$2"
  if [[ -z "$value" ]]; then return 0; fi
  if [[ ! "$value" =~ ^/[A-Za-z0-9._+@:/-]+$ || "$value" == *".."* || "$value" == *"//"* ]]; then
    die "Invalid ${label}: '${value}'"
  fi
}

validate_release_refs() {
  if [[ -n "$VERSION" && ! "$VERSION" =~ ^[A-Za-z0-9._-]+$ ]]; then
    die "Invalid release tag: '${VERSION}'"
  fi
  if [[ ! "$REPO" =~ ^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$ ]]; then
    die "Invalid repository: '${REPO}'"
  fi
}

validate_inputs() {
  case "$INGRESS_MODE" in
    public|tunnel) ;;
    *) die "Invalid --mode '${INGRESS_MODE}' (expected public or tunnel)" ;;
  esac
  case "$TLS_MODE" in
    certbot|wildcard) ;;
    *) die "Invalid --tls '${TLS_MODE}' (expected certbot or wildcard)" ;;
  esac
  validate_host "domain" "$DOMAIN"
  validate_host "console host" "$CONSOLE_HOST"
  validate_email "$ACME_EMAIL"
  validate_path "TLS certificate path" "$TLS_CERT"
  validate_path "TLS key path" "$TLS_KEY"
  if [[ "$TLS_MODE" == "wildcard" ]]; then
    [[ -n "$TLS_CERT" && -n "$TLS_KEY" ]] || die "--tls wildcard requires both --tls-cert and --tls-key"
  fi
  if [[ -n "$TLS_CERT" || -n "$TLS_KEY" ]]; then
    [[ -n "$TLS_CERT" && -n "$TLS_KEY" ]] || die "--tls-cert and --tls-key must be provided together"
  fi
  if [[ "$DRY_RUN" -eq 0 && -n "$TLS_CERT" ]]; then
    [[ -r "$TLS_CERT" ]] || die "TLS certificate is not readable: ${TLS_CERT}"
    [[ -r "$TLS_KEY" ]] || die "TLS key is not readable: ${TLS_KEY}"
  fi
  validate_release_refs
}

validate_nginx_args() {
  local raw="$1"
  [[ -n "$raw" ]] || die "Refusing to write empty PLATFORM_NGINX_ARGS"
  local -a tokens
  read -r -a tokens <<<"$raw"
  local token
  for token in "${tokens[@]}"; do
    if [[ ! "$token" =~ ^[A-Za-z0-9._+@:/-]+$ ]]; then
      die "Invalid nginx argument token: '${token}'"
    fi
  done
}

platform_user_run() {
  local puid="$1"
  shift
  if command -v sudo >/dev/null 2>&1; then
    run_cmd sudo -u "$PLATFORM_USER" env XDG_RUNTIME_DIR="/run/user/${puid}" "$@"
  elif command -v runuser >/dev/null 2>&1; then
    run_cmd runuser -u "$PLATFORM_USER" -- env XDG_RUNTIME_DIR="/run/user/${puid}" "$@"
  else
    die "Neither sudo nor runuser is available to run commands as ${PLATFORM_USER}"
  fi
}

require_root() {
  if [[ "$DRY_RUN" -eq 1 ]]; then return 0; fi
  if [[ "$(id -u)" -ne 0 ]]; then
    die "Please run as root (e.g. sudo bash install.sh)."
  fi
}

detect_platform() {
  local uname_s uname_m
  uname_s="$(uname -s)"
  uname_m="$(uname -m)"
  [[ "$uname_s" == "Linux" ]] || die "platformd only supports Linux hosts (detected: $uname_s)."
  case "$uname_m" in
    x86_64|amd64) ARCH="x86_64" ;;
    aarch64|arm64) ARCH="aarch64" ;;
    *) die "Unsupported CPU architecture: $uname_m (expected x86_64 or aarch64)." ;;
  esac

  if command -v apt-get >/dev/null 2>&1; then
    PKG_MGR="apt"
  elif command -v dnf >/dev/null 2>&1; then
    PKG_MGR="dnf"
  else
    PKG_MGR="unknown"
  fi
  ok "Detected Linux/${ARCH} (package manager: ${PKG_MGR})"
}

choose_install_style() {
  if [[ -n "$INSTALL_STYLE" ]]; then return; fi
  if [[ ! -r /dev/tty ]]; then
    INSTALL_STYLE="auto"
    return
  fi
  printf '\nHow would you like to install dependencies and configure this host?\n'
  printf '  [1] Auto-install (Recommended — installs everything automatically)\n'
  printf '  [2] Review step-by-step (Inspect and approve each step individually)\n'
  local choice
  choice="$(prompt_tty "Select [1/2] (default 1): " "1")"
  case "$choice" in
    2) INSTALL_STYLE="review" ;;
    *) INSTALL_STYLE="auto" ;;
  esac
}

install_packages() {
  local pkgs=()
  case "$PKG_MGR" in
    apt)
      pkgs=(podman nginx uidmap dbus-user-session gzip curl ca-certificates openssl sudo)
      if [[ "$INGRESS_MODE" == "public" && "$TLS_MODE" == "certbot" ]]; then
        pkgs+=(certbot)
      fi
      ;;
    dnf)
      pkgs=(podman nginx shadow-utils gzip curl ca-certificates openssl sudo)
      if [[ "$INGRESS_MODE" == "public" && "$TLS_MODE" == "certbot" ]]; then
        pkgs+=(certbot)
      fi
      ;;
    *)
      warn "Unknown package manager. Please ensure these are installed: podman nginx gzip curl openssl (and sudo or runuser, plus certbot for public certbot mode)."
      return 0
      ;;
  esac

  if [[ "$INSTALL_STYLE" == "review" ]]; then
    local pkg
    for pkg in "${pkgs[@]}"; do
      if confirm_required_step "Install package '${pkg}' via ${PKG_MGR}"; then
        if [[ "$PKG_MGR" == "apt" ]]; then
          DEBIAN_FRONTEND=noninteractive run_cmd apt-get install -y "$pkg"
        else
          run_cmd dnf install -y "$pkg"
        fi
      fi
    done
  else
    if confirm_required_step "Install OS dependencies (${pkgs[*]})"; then
      if [[ "$PKG_MGR" == "apt" ]]; then
        run_cmd apt-get update
        DEBIAN_FRONTEND=noninteractive run_cmd apt-get install -y "${pkgs[@]}"
      else
        run_cmd dnf install -y "${pkgs[@]}"
      fi
    fi
  fi
}

configure_nix_profile() {
  if [[ "$WITH_NIX" != "yes" ]]; then return 0; fi
  run_cmd mkdir -p /etc/profile.d
  run_cmd bash -c 'cat > /etc/profile.d/platformd-nix.sh <<"EOF"
export PATH="/nix/var/nix/profiles/default/bin:$HOME/.nix-profile/bin:$PATH"
EOF'
}

install_nix_optional() {
  if command -v nix >/dev/null 2>&1; then
    ok "Nix already installed: $(nix --version 2>/dev/null || echo present)"
    configure_nix_profile
    return 0
  fi
  if [[ -z "$WITH_NIX" ]]; then
    local ans
    ans="$(prompt_tty "Install Nix with flakes enabled for Nix builds? [Y/n] " "y")"
    case "${ans,,}" in
      n|no) WITH_NIX="no" ;;
      *) WITH_NIX="yes" ;;
    esac
  fi
  if [[ "$WITH_NIX" != "yes" ]]; then
    ok "Skipping Nix installation (container/Compose deploys still work)"
    return 0
  fi
  if confirm_step "Install Nix daemon and enable flakes in /etc/nix/nix.conf"; then
    run_cmd bash -c 'set -euo pipefail; curl --proto "=https" --tlsv1.2 -fsSL https://nixos.org/nix/install | sh -s -- --daemon --yes'
    run_cmd mkdir -p /etc/nix
    if ! grep -q "experimental-features" /etc/nix/nix.conf 2>/dev/null; then
      run_cmd bash -c 'printf "\nexperimental-features = nix-command flakes\n" >> /etc/nix/nix.conf'
    fi
    configure_nix_profile
    ok "Nix installed with flakes enabled"
  fi
}

setup_user() {
  if id "$PLATFORM_USER" >/dev/null 2>&1; then
    ok "User '${PLATFORM_USER}' already exists"
  elif confirm_required_step "Create dedicated user '${PLATFORM_USER}' with home ${PLATFORM_HOME}"; then
    run_cmd useradd --create-home --home-dir "$PLATFORM_HOME" --shell /bin/bash "$PLATFORM_USER"
  fi

  if confirm_required_step "Enable rootless Podman subuid/subgid and systemd linger for '${PLATFORM_USER}'"; then
    if ! grep -q "^${PLATFORM_USER}:" /etc/subuid 2>/dev/null; then
      run_cmd usermod --add-subuids 100000-165535 --add-subgids 100000-165535 "$PLATFORM_USER"
    fi
    run_cmd loginctl enable-linger "$PLATFORM_USER"
    local puid
    puid="$(id -u "$PLATFORM_USER")"
    run_cmd systemctl start "user@${puid}.service" || true
  fi
}

resolve_version() {
  if [[ -n "$VERSION" ]]; then return; fi
  if [[ "$DRY_RUN" -eq 1 ]]; then VERSION="v0.1.0"; return; fi
  VERSION="$(curl -fsSL "https://api.github.com/repos/${REPO}/releases/latest" \
    | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n1)"
  [[ -n "$VERSION" ]] || die "Could not resolve latest release from https://github.com/${REPO}/releases"
}

download_and_install_release() {
  resolve_version
  local tarball="platformd-${VERSION}-linux-${ARCH}.tar.gz"
  local base_url="https://github.com/${REPO}/releases/download/${VERSION}"
  validate_release_refs
  if ! confirm_required_step "Download and verify ${tarball} from GitHub Releases"; then
    return 0
  fi

  local tmp
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' RETURN

  curl -fsSL "${base_url}/${tarball}" -o "${tmp}/${tarball}"
  curl -fsSL "${base_url}/SHA256SUMS" -o "${tmp}/SHA256SUMS"
  (cd "$tmp" && grep " ${tarball}$" SHA256SUMS | sha256sum -c -)
  tar -C "$tmp" -xzf "${tmp}/${tarball}"

  local pkg_dir="${tmp}/platformd-${VERSION}-linux-${ARCH}"
  install -m 0755 "${pkg_dir}/bin/platformd" "${BIN_DIR}/platformd.new"
  install -m 0755 "${pkg_dir}/bin/platform-nginx" "${BIN_DIR}/platform-nginx.new"
  mv -f "${BIN_DIR}/platformd.new" "${BIN_DIR}/platformd"
  mv -f "${BIN_DIR}/platform-nginx.new" "${BIN_DIR}/platform-nginx"

  install -d -m 0755 /etc/systemd/system
  install -m 0644 "${pkg_dir}/share/systemd/platform-nginx.service" /etc/systemd/system/platform-nginx.service

  install -d -m 0755 -o "$PLATFORM_USER" -g "$PLATFORM_USER" "${PLATFORM_HOME}/.config/systemd/user"
  install -m 0644 -o "$PLATFORM_USER" -g "$PLATFORM_USER" \
    "${pkg_dir}/share/systemd/platformd.service" "${PLATFORM_HOME}/.config/systemd/user/platformd.service"
  ok "Installed platformd and platform-nginx (${VERSION})"
}

collect_ingress_config() {
  if [[ -z "$INGRESS_MODE" ]]; then
    local ans
    ans="$(prompt_tty "Ingress mode: [1] public (ports 80/443 + TLS) or [2] tunnel (Cloudflare Tunnel on 127.0.0.1:80)? [1/2] (default 1): " "1")"
    case "$ans" in
      2) INGRESS_MODE="tunnel" ;;
      *) INGRESS_MODE="public" ;;
    esac
  fi
  if [[ -z "$DOMAIN" ]]; then
    DOMAIN="$(prompt_tty "App DNS suffix (e.g. apps.example.com, blank to set later): " "")"
  fi
  if [[ -z "$CONSOLE_HOST" && -n "$DOMAIN" ]]; then
    CONSOLE_HOST="$(prompt_tty "Console hostname (e.g. console.${DOMAIN}): " "console.${DOMAIN}")"
  fi
  if [[ "$INGRESS_MODE" == "public" && "$TLS_MODE" == "certbot" && -z "$ACME_EMAIL" ]]; then
    ACME_EMAIL="$(prompt_tty "Email for Let's Encrypt TLS notices (optional): " "")"
  fi
}

write_configs() {
  local cfg_dir="${PLATFORM_HOME}/.config/platformd"
  local cfg_file="${cfg_dir}/config.toml"
  local puid pgid
  puid="$(id -u "$PLATFORM_USER" 2>/dev/null || echo 1000)"
  pgid="$(id -g "$PLATFORM_USER" 2>/dev/null || echo 1000)"

  if confirm_required_step "Write ${cfg_file} (if absent) and /etc/platformd/nginx.env"; then
    install -d -m 0700 -o "$PLATFORM_USER" -g "$PLATFORM_USER" "$cfg_dir"
    install -d -m 0755 /etc/platformd /var/www/waking /var/www/acme /etc/nginx/platform/active
    install -d -m 0755 /etc/letsencrypt /var/lib/letsencrypt /var/log/letsencrypt /run/platform
    install -d -m 0755 -o "$PLATFORM_USER" -g "$PLATFORM_USER" /var/www/snapshot

    if [[ ! -f "$cfg_file" ]]; then
      local pub_url=""
      if [[ -n "$CONSOLE_HOST" ]]; then
        pub_url="https://${CONSOLE_HOST}"
      fi
      local secure_cookies="false" pub_line="# public_url = \"https://console.example.com\""
      if [[ "$INGRESS_MODE" == "public" ]]; then secure_cookies="true"; fi
      if [[ -n "$pub_url" ]]; then pub_line="public_url = \"$(toml_escape "$pub_url")\""; fi
      local domain_toml console_line="" email_line="" cert_line="" key_line=""
      domain_toml="$(toml_escape "$DOMAIN")"
      if [[ -n "$CONSOLE_HOST" ]]; then console_line="console_host = \"$(toml_escape "$CONSOLE_HOST")\""; fi
      if [[ -n "$ACME_EMAIL" ]]; then email_line="acme_email = \"$(toml_escape "$ACME_EMAIL")\""; fi
      if [[ -n "$TLS_CERT" ]]; then cert_line="tls_cert = \"$(toml_escape "$TLS_CERT")\""; fi
      if [[ -n "$TLS_KEY" ]]; then key_line="tls_key = \"$(toml_escape "$TLS_KEY")\""; fi
      cat >"$cfg_file" <<EOF
manage_systemd = true

[dns]
suffix = "${domain_toml}"

[api]
secure_cookies = ${secure_cookies}
${pub_line}

[ingress]
mode = "${INGRESS_MODE}"
tls_mode = "${TLS_MODE}"
${console_line}
${email_line}
${cert_line}
${key_line}
EOF
      chown "${PLATFORM_USER}:${PLATFORM_USER}" "$cfg_file"
      chmod 0600 "$cfg_file"
      ok "Created ${cfg_file}"
    else
      ok "Preserved existing ${cfg_file}"
    fi

    local args="--ingress-mode ${INGRESS_MODE} --tls-mode ${TLS_MODE} --branding-file ${PLATFORM_HOME}/.local/state/platformd/branding/pages.json --status-bind 127.0.0.1:8080"
    if [[ "$TLS_MODE" == "certbot" ]]; then args+=" --certbot-config-dir /etc/letsencrypt"; fi
    [[ -n "$DOMAIN" ]] && args+=" --dns-suffix ${DOMAIN}"
    [[ -n "$CONSOLE_HOST" ]] && args+=" --console-host ${CONSOLE_HOST}"
    [[ -n "$ACME_EMAIL" ]] && args+=" --acme-email ${ACME_EMAIL}"
    [[ -n "$TLS_CERT" ]] && args+=" --tls-cert ${TLS_CERT}"
    [[ -n "$TLS_KEY" ]] && args+=" --tls-key ${TLS_KEY}"
    validate_nginx_args "$args"

    cat >/etc/platformd/nginx.env <<EOF
PLATFORM_APPS_UID=${puid}
PLATFORM_APPS_GID=${pgid}
PLATFORM_NGINX_ARGS="${args}"
EOF
    chmod 0644 /etc/platformd/nginx.env
    ok "Wrote /etc/platformd/nginx.env"
  fi
}

wire_nginx() {
  local conf="/etc/nginx/nginx.conf"
  local include_line="    include /etc/nginx/platform/active/*.conf;"
  if [[ ! -f "$conf" ]]; then
    if [[ "$DRY_RUN" -eq 1 ]]; then
      warn "${conf} not found; would add '${include_line}' inside http {} once nginx is installed."
      return 0
    fi
    die "${conf} not found; install nginx before wiring the platformd include"
  fi
  local changed=0
  if grep -q "/etc/nginx/platform/active/" "$conf"; then
    ok "Nginx already includes platformd active routes"
  elif confirm_required_step "Add platformd include line to ${conf} (backup saved alongside)"; then
    if [[ "$DRY_RUN" -eq 0 ]]; then
      cp -p "$conf" "${conf}.platformd.bak"
      awk -v inc="$include_line" '
        /http[[:space:]]*\{/ && !done { print; print inc; done=1; next }
        { print }
      ' "${conf}.platformd.bak" >"$conf"
      changed=1
    fi
    ok "Updated ${conf} (backup: ${conf}.platformd.bak)"
  fi

  local default_site="/etc/nginx/sites-enabled/default"
  local default_backup="${default_site}.platformd.bak"
  local disabled=0
  if [[ -e "$default_site" || -L "$default_site" ]]; then
    if confirm_required_step "Disable stock nginx default site ${default_site}"; then
      if [[ "$DRY_RUN" -eq 0 ]]; then
        mv "$default_site" "$default_backup"
        disabled=1
      fi
      ok "Disabled stock nginx default site (backup: ${default_backup})"
    fi
  fi
  if [[ "$DRY_RUN" -eq 1 ]]; then return 0; fi
  if ! command -v nginx >/dev/null 2>&1; then
    if [[ "$changed" -eq 1 ]]; then cp -p "${conf}.platformd.bak" "$conf"; fi
    die "nginx command not found; cannot validate configuration"
  fi
  if ! nginx -t; then
    if [[ "$changed" -eq 1 ]]; then cp -p "${conf}.platformd.bak" "$conf"; fi
    if [[ "$disabled" -eq 1 ]]; then
      if [[ -e "$default_backup" || -L "$default_backup" ]]; then
        mv "$default_backup" "$default_site"
      fi
    fi
    die "nginx -t failed; restored previous nginx configuration"
  fi
  if confirm_required_step "Enable and start nginx.service"; then
    run_cmd systemctl enable --now nginx.service
    run_cmd systemctl reload nginx.service || run_cmd systemctl restart nginx.service
    ok "Nginx enabled and running"
  fi
}

start_services() {
  if ! confirm_required_step "Enable and start platform-nginx.service and user platformd.service"; then
    return 0
  fi
  run_cmd systemctl daemon-reload
  run_cmd systemctl enable --now nginx.service
  run_cmd systemctl enable --now platform-nginx.service
  local puid
  puid="$(id -u "$PLATFORM_USER")"
  platform_user_run "$puid" systemctl --user daemon-reload
  platform_user_run "$puid" systemctl --user enable --now platformd.service
  ok "Services started"
}

do_upgrade() {
  require_root
  detect_platform
  validate_release_refs
  INSTALL_STYLE="auto"
  download_and_install_release
  if confirm_required_step "Restart platform-nginx.service and user platformd.service"; then
    run_cmd systemctl daemon-reload
    run_cmd systemctl restart platform-nginx.service
    local puid
    puid="$(id -u "$PLATFORM_USER")"
    platform_user_run "$puid" systemctl --user daemon-reload
    platform_user_run "$puid" systemctl --user restart platformd.service
    if [[ "$DRY_RUN" -eq 0 ]]; then ok "Upgrade complete (${VERSION})"; fi
  fi
}

do_uninstall() {
  require_root
  local puid
  puid="$(id -u "$PLATFORM_USER" 2>/dev/null || true)"
  if confirm_required_step "Stop and disable platformd and platform-nginx services"; then
    run_cmd systemctl disable --now platform-nginx.service 2>/dev/null || true
    if [[ -n "$puid" ]]; then
      platform_user_run "$puid" systemctl --user disable --now platformd.service 2>/dev/null || true
    fi
    run_cmd rm -f /etc/systemd/system/platform-nginx.service "${PLATFORM_HOME}/.config/systemd/user/platformd.service"
    run_cmd systemctl daemon-reload || true
  fi
  if confirm_step "Remove ${BIN_DIR}/platformd and ${BIN_DIR}/platform-nginx"; then
    rm -f "${BIN_DIR}/platformd" "${BIN_DIR}/platform-nginx"
  fi
  local wipe
  wipe="$(prompt_tty "Delete all data in ${PLATFORM_HOME}? [y/N] " "n")"
  if [[ "${wipe,,}" == "y" || "${wipe,,}" == "yes" ]]; then
    run_cmd rm -rf "$PLATFORM_HOME"
    ok "Removed ${PLATFORM_HOME}"
  else
    ok "Preserved ${PLATFORM_HOME}"
  fi
}

main() {
  case "$MODE" in
    upgrade)   do_upgrade; return ;;
    uninstall) do_uninstall; return ;;
  esac

  require_root
  detect_platform
  choose_install_style
  collect_ingress_config
  validate_inputs
  install_packages
  install_nix_optional
  setup_user
  download_and_install_release
  write_configs
  wire_nginx
  start_services

  printf '\n'
  if [[ "$DRY_RUN" -eq 1 ]]; then
    ok "Dry-run complete; no changes were made."
    return 0
  fi
  ok "platformd installation complete!"
  if [[ "$DRY_RUN" -eq 0 && -x "${BIN_DIR}/platformd" ]]; then
    local puid
    puid="$(id -u "$PLATFORM_USER" 2>/dev/null || echo "")"
    if [[ -n "$puid" ]]; then
      platform_user_run "$puid" "${BIN_DIR}/platformd" --check || true
    fi
  fi
  printf '\nNext step:\n'
  if [[ -n "$CONSOLE_HOST" ]]; then
    printf '  Open https://%s/auth/setup to create your owner account.\n' "$CONSOLE_HOST"
  else
    printf '  Open http://127.0.0.1:8200/auth/setup (or your configured reverse proxy URL) to create your owner account.\n'
  fi
  if [[ "$INGRESS_MODE" == "public" ]]; then
    warn "First-run /auth/setup is open until an owner account is created — complete setup right away."
  fi
}

main "$@"
