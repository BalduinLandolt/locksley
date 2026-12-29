{
  description = "Locksley: HTML templates for Rust with compile-time checks";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.11";
    # The Rust toolchain of rust-toolchain.toml (the same one CI installs with rustup).
    fenix = {
      url = "github:nix-community/fenix";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    { nixpkgs, fenix, ... }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "x86_64-darwin"
        "aarch64-darwin"
      ];
      forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f system nixpkgs.legacyPackages.${system});
    in
    {
      devShells = forAllSystems (
        system: pkgs:
        let
          toolchain = fenix.packages.${system}.fromToolchainFile {
            file = ./rust-toolchain.toml;
            # Changes with the channel in rust-toolchain.toml: set it to
            # pkgs.lib.fakeHash, run `nix develop` and copy the hash from the error.
            sha256 = "sha256-+xUr6Al1wZSqX8aEsq7DpuFOK4Ve/i+qTl+K5uWQ9GM=";
          };
          # Not in nixpkgs. The version is also in .github/workflows/ci.yml and
          # pages.yml, CONTRIBUTING.md and the message of `just book`: keep them in sync.
          mdbook-llms = pkgs.rustPlatform.buildRustPackage (finalAttrs: {
            pname = "mdbook-llms";
            version = "0.4.1";
            src = pkgs.fetchCrate {
              inherit (finalAttrs) pname version;
              hash = "sha256-H5ZIAbBWhSCj/rEC5iZUVi+KevfDUBvRKlWeqPHuJZY=";
            };
            cargoHash = "sha256-pWL7mAc3BtHbB9Ff4XFVoB2q5jDQC2WG2RwWXLvY8H8=";
          });
        in
        {
          default = pkgs.mkShell {
            packages = [
              toolchain
              pkgs.just
              pkgs.cargo-nextest
              pkgs.cargo-deny
              # CI pins mdbook in .github/workflows/ci.yml and pages.yml; after a
              # nixpkgs update, keep the versions in sync.
              pkgs.mdbook
              mdbook-llms
              pkgs.firefox
            ]
            # nixpkgs has no Chromium for darwin.
            ++ pkgs.lib.optional pkgs.stdenv.hostPlatform.isLinux pkgs.chromium;
          };
        }
      );

      formatter = forAllSystems (_: pkgs: pkgs.nixfmt-rfc-style);
    };
}
