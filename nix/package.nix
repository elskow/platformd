{ lib
, rustPlatform
, pkg-config
, cmake
, perl
, openssl
, aws-lc
, src
, consoleDist
}:

rustPlatform.buildRustPackage rec {
  pname = "platformd";
  version = (builtins.fromTOML (builtins.readFile "${src}/platformd/crates/platformd/Cargo.toml")).package.version;

  inherit src;
  sourceRoot = "source/platformd";

  cargoLock = {
    lockFile = "${src}/platformd/Cargo.lock";
  };

  nativeBuildInputs = [
    pkg-config
    cmake
    perl
  ];

  buildInputs = [
    aws-lc
    openssl
  ];

  cargoBuildFlags = [ "--workspace" ];

  preBuild = ''
    rm -rf crates/platformd/console/dist
    cp -r ${consoleDist} crates/platformd/console/dist
    chmod -R u+w crates/platformd/console/dist
  '';

  env = {
    CONSOLE_SKIP = "1";
  };

  installPhase = ''
    runHook preInstall
    mkdir -p "$out/bin"
    release_dir="$(dirname target/*/release/platformd)"
    install -m 0755 "$release_dir/platformd" "$out/bin/platformd"
    install -m 0755 "$release_dir/platform-nginx" "$out/bin/platform-nginx"
    runHook postInstall
  '';

  # The workspace tests exercise systemd/Podman integration and require host
  # services unavailable inside the Nix build sandbox. Container-free unit
  # tests run in CI instead.
  doCheck = false;

  meta = with lib; {
    description = "Single-server application platform powered by rootless Podman, systemd, and nginx";
    homepage = "https://github.com/elskow/platformd";
    license = licenses.mit;
    platforms = [ "x86_64-linux" "aarch64-linux" ];
    mainProgram = "platformd";
  };
}
