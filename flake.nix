# SPDX-License-Identifier: MIT OR Apache-2.0
{
  description = "bot_killer: terminal browser for local LLM models";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { self, nixpkgs }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "x86_64-darwin"
        "aarch64-darwin"
      ];
      forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
      cargo = builtins.fromTOML (builtins.readFile ./Cargo.toml);
    in
    {
      packages = forAllSystems (pkgs: {
        bot_killer = pkgs.rustPlatform.buildRustPackage {
          pname = "bot_killer";
          inherit (cargo.package) version;
          src = pkgs.lib.fileset.toSource {
            root = ./.;
            fileset = pkgs.lib.fileset.unions [
              ./Cargo.toml
              ./Cargo.lock
              ./src
              ./packaging/bot_killer.desktop
              ./packaging/icons
              ./LICENSE-MIT
              ./LICENSE-APACHE
              ./THIRD-PARTY-NOTICES.txt
            ];
          };
          cargoLock.lockFile = ./Cargo.lock;

          postInstall = ''
            install -Dm644 packaging/bot_killer.desktop -t $out/share/applications
            install -Dm644 packaging/icons/bot_killer.svg -t $out/share/icons/hicolor/scalable/apps
            install -Dm644 LICENSE-MIT LICENSE-APACHE THIRD-PARTY-NOTICES.txt -t $out/share/licenses/bot_killer
          '';

          meta = {
            description = cargo.package.description;
            homepage = cargo.package.repository;
            license = with pkgs.lib.licenses; [
              mit
              asl20
            ];
            mainProgram = "bot_killer";
            platforms = systems;
          };
        };
        default = self.packages.${pkgs.stdenv.hostPlatform.system}.bot_killer;
      });

      overlays.default = final: _prev: {
        bot_killer = self.packages.${final.stdenv.hostPlatform.system}.bot_killer;
      };

      apps = forAllSystems (pkgs: {
        default = {
          type = "app";
          program = pkgs.lib.getExe self.packages.${pkgs.stdenv.hostPlatform.system}.bot_killer;
        };
      });

      devShells = forAllSystems (pkgs: {
        default = pkgs.mkShell {
          inputsFrom = [ self.packages.${pkgs.stdenv.hostPlatform.system}.bot_killer ];
          packages = with pkgs; [
            clippy
            rustfmt
            rust-analyzer
          ];
        };
      });

      formatter = forAllSystems (pkgs: pkgs.nixfmt-rfc-style);
    };
}
