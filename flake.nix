{
  description = "ls(1) but with io_uring";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { self, nixpkgs }:
    let
      lib = nixpkgs.lib;
      manifest = (lib.importTOML ./Cargo.toml).package;
      forSystems =
        make:
        lib.genAttrs [ "x86_64-linux" "aarch64-linux" ] (system: make nixpkgs.legacyPackages.${system});
      staticGlibc = pkgs: {
        "CARGO_TARGET_${pkgs.stdenv.hostPlatform.rust.cargoEnvVarTarget}_RUSTFLAGS" =
          "-L native=${pkgs.glibc.static}/lib";
      };
    in
    {
      packages = forSystems (pkgs: {
        default = pkgs.rustPlatform.buildRustPackage {
          pname = manifest.name;
          version = manifest.version;
          src = self;
          cargoLock.lockFile = ./Cargo.lock;
          nativeBuildInputs = [
            pkgs.installShellFiles
            pkgs.scdoc
          ];
          env = staticGlibc pkgs;
          postInstall = ''
            scdoc < docs/lsr.1.scd > lsr.1
            installManPage lsr.1
          '';
          meta = {
            description = manifest.description;
            homepage = manifest.repository;
            license = lib.licenses.asl20;
            mainProgram = "lsr";
            platforms = lib.platforms.linux;
          };
        };
      });

      devShells = forSystems (pkgs: {
        default = pkgs.mkShell {
          inputsFrom = [ self.packages.${pkgs.stdenv.hostPlatform.system}.default ];
          packages = [
            pkgs.clippy
            pkgs.rustfmt
          ];
          env = staticGlibc pkgs;
        };
      });
    };
}
