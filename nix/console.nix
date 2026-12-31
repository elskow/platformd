{
  lib,
  stdenvNoCC,
  fetchPnpmDeps,
  nodejs_22,
  pnpm_10,
  pnpmConfigHook,
  pnpmBuildHook,
  version ? (builtins.fromTOML (builtins.readFile ../platformd/crates/platformd/Cargo.toml)).package.version,
}:

let
  nodejs = nodejs_22;
  pnpm = pnpm_10;
in
stdenvNoCC.mkDerivation (finalAttrs: {
  pname = "platformd-console";
  inherit version;
  src = ../platformd/crates/platformd/console;

  nativeBuildInputs = [
    nodejs
    pnpmConfigHook
    pnpmBuildHook
    pnpm
  ];

  pnpmDeps = fetchPnpmDeps {
    inherit (finalAttrs) pname version src;
    inherit pnpm;
    # pnpm 10 store prepared by Nixpkgs' reproducible fetcher.
    fetcherVersion = 5;
    hash = "sha256-yVU+T44HitbvcQd7iuQKcNwuGciN0hRVrLk2hujOG8c=";
  };

  installPhase = ''
    runHook preInstall
    mkdir -p "$out"
    cp -r dist/. "$out/"
    runHook postInstall
  '';

  meta = with lib; {
    description = "Built web console assets for platformd";
    homepage = "https://github.com/elskow/platformd";
    license = licenses.mit;
    platforms = platforms.linux;
  };
})
