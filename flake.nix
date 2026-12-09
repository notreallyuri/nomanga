{
  description = "A desktop manga reader with sandboxed WebAssembly sources";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      rust-overlay,
      ...
    }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      forAllSystems = nixpkgs.lib.genAttrs systems;

      mkPackages =
        pkgs:
        let
          lib = pkgs.lib;
          rustToolchain = pkgs.rust-bin.stable.latest.default.override {
            extensions = [
              "rust-src"
              "rust-analyzer"
              "clippy"
              "rustfmt"
            ];
            targets = [ "wasm32-unknown-unknown" ];
          };
          rustPlatform = pkgs.makeRustPlatform {
            cargo = rustToolchain;
            rustc = rustToolchain;
          };
          wasmBindgenCli =
            pkgs.wasm-bindgen-cli_0_2_126
              or (pkgs.buildWasmBindgenCli rec {
                src = pkgs.fetchCrate {
                  pname = "wasm-bindgen-cli";
                  version = "0.2.126";
                  hash = "sha256-H6Is3fiZVxZCfOMWK5dWMSrtn50VGv0sfdnsT+cTtyk=";
                };
                cargoDeps = pkgs.rustPlatform.fetchCargoVendor {
                  inherit src;
                  inherit (src) pname version;
                  hash = "sha256-VucqkXbCi4qtQzY/HrXiDnbSURsagPsdNVMn1Tw3UiY=";
                };
              });
          tauriHook = pkgs.cargo-tauri.hook.override {
            cargo = rustToolchain;
          };
          src = lib.cleanSource ./.;
          cargoDeps = rustPlatform.importCargoLock {
            lockFile = ./Cargo.lock;
          };
          version = (builtins.fromTOML (builtins.readFile ./Cargo.toml)).workspace.package.version;

          nomanga = pkgs.stdenv.mkDerivation {
            pname = "nomanga";
            inherit version src cargoDeps;

            postPatch = ''
              substituteInPlace client-leptos/Trunk.toml \
                --replace-fail 'tailwindcss = "4.3.0"' 'tailwindcss = "${pkgs.tailwindcss_4.version}"'
            '';

            nativeBuildInputs = [
              rustToolchain
              rustPlatform.cargoSetupHook
              tauriHook
              pkgs.trunk
              pkgs.tailwindcss_4
              pkgs.binaryen
              wasmBindgenCli
              pkgs.pkg-config
              pkgs.wrapGAppsHook3
            ];

            buildInputs = with pkgs; [
              at-spi2-atk
              atkmm
              cairo
              dbus
              gdk-pixbuf
              glib
              glib-networking
              gsettings-desktop-schemas
              gtk3
              harfbuzz
              librsvg
              libsoup_3
              openssl
              pango
              webkitgtk_4_1
              sqlite
              zstd
            ];

            buildAndTestSubdir = "client-leptos/src-tauri";

            tauriBuildFlags = [
              "--config"
              "{\"build\":{\"beforeBuildCommand\":\"\"}}"
            ];

            preBuild = ''
              (
                cd client-leptos
                trunk build --offline --frozen --release
              )
            '';

            postInstall = ''
              if [ -e "$out/bin/nomanga-client-leptos" ] && [ ! -e "$out/bin/nomanga" ]; then
                ln -s nomanga-client-leptos "$out/bin/nomanga"
              fi
            '';

            env = {
              SQLX_OFFLINE = "true";
              CARGO_NET_OFFLINE = "true";
              TRUNK_OFFLINE = "true";
              TRUNK_BUILD_FROZEN = "true";
              TRUNK_SKIP_VERSION_CHECK = "true";
              TRUNK_TOOLS_TAILWINDCSS = pkgs.tailwindcss_4.version;
              TRUNK_TOOLS_WASM_BINDGEN = wasmBindgenCli.version;
              TRUNK_TOOLS_WASM_OPT = "version_${pkgs.binaryen.version}";
            };

            doCheck = false;

            meta = {
              description = "A desktop manga reader with sandboxed WebAssembly sources";
              homepage = "https://github.com/notreallyuri/nomanga";
              license = lib.licenses.asl20;
              mainProgram = "nomanga";
              platforms = systems;
            };
          };

          nomanga-cli = rustPlatform.buildRustPackage {
            pname = "nomanga-cli";
            inherit version src;

            cargoLock.lockFile = ./Cargo.lock;
            cargoBuildFlags = [
              "-p"
              "nomanga-cli"
            ];

            nativeBuildInputs = [
              pkgs.pkg-config
            ];

            buildInputs = [
              pkgs.zstd
            ];

            env = {
              SQLX_OFFLINE = "true";
            };

            doCheck = false;

            meta = {
              description = "Run and package nomanga source extensions without the app";
              homepage = "https://github.com/notreallyuri/nomanga";
              license = lib.licenses.asl20;
              mainProgram = "nomanga-cli";
              platforms = systems;
            };
          };
        in
        {
          inherit
            rustToolchain
            nomanga
            nomanga-cli
            ;
          default = nomanga;
        };
    in
    {
      overlays.default =
        _final: prev:
        {
          inherit (self.packages.${prev.stdenv.hostPlatform.system})
            nomanga
            nomanga-cli
            ;
        };

      packages = forAllSystems (
        system:
        let
          pkgs = import nixpkgs {
            inherit system;
            overlays = [ (import rust-overlay) ];
          };
          built = mkPackages pkgs;
        in
        {
          inherit (built)
            default
            nomanga
            nomanga-cli
            ;
        }
      );

      devShells = forAllSystems (
        system:
        let
          pkgs = import nixpkgs {
            inherit system;
            overlays = [ (import rust-overlay) ];
          };
          built = mkPackages pkgs;
        in
        {
          default = pkgs.mkShell {
            nativeBuildInputs = with pkgs; [
              built.rustToolchain
              trunk
              cargo-tauri
              pkg-config
              gobject-introspection
              nodejs
              pnpm
              python3
            ];

            buildInputs = with pkgs; [
              at-spi2-atk
              atkmm
              cairo
              dbus
              gdk-pixbuf
              glib
              glib-networking
              gsettings-desktop-schemas
              gtk3
              harfbuzz
              librsvg
              libsoup_3
              openssl
              pango
              webkitgtk_4_1
              sqlite
              zstd
            ];

            GIO_MODULE_DIR = "${pkgs.glib-networking}/lib/gio/modules";

            shellHook = ''
              export XDG_DATA_DIRS="${pkgs.gsettings-desktop-schemas}/share/gsettings-schemas/${pkgs.gsettings-desktop-schemas.name}:${pkgs.gtk3}/share/gsettings-schemas/${pkgs.gtk3.name}''${XDG_DATA_DIRS:+:$XDG_DATA_DIRS}"
            '';
          };
        }
      );
    };
}
