{
  description = "flooper: an audio looper";

  inputs = {
    # One revision of Prosopon: the one that Cargo.toml names.
    prosopon.url = "github:fulfilium/prosopon/3b10df2958d5fd7955c1296b99eb81955d64af9d";
    nixpkgs.follows = "prosopon/nixpkgs";
    flake-utils.follows = "prosopon/flake-utils";
    crane.follows = "prosopon/crane";
  };

  outputs = { self, prosopon, nixpkgs, flake-utils, crane }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        pkgs = import nixpkgs { inherit system; };
        inherit (nixpkgs) lib;
        craneLib = crane.mkLib pkgs;
        framework = prosopon.lib.${system};
        rust = lib.fileset.toSource { root = ./.; fileset = lib.fileset.unions [ ./Cargo.toml ./Cargo.lock ./crates ]; };

        # The page: the program's module, the audio thread's, and the script and the styles that are beside them.
        wasm = framework.wasmOf { crate = "flooper-page"; module = "flooper"; src = rust; };
        # `wasmOf` runs wasm-bindgen, which refuses a module that has none of it.
        workletBuild = {
          pname = "flooper-worklet";
          version = "0";
          src = rust;
          strictDeps = true;
          doCheck = false;
          nativeBuildInputs = [ pkgs.lld ];
          buildPhaseCargoCommand = "cargo build --offline --frozen --profile wasm-release --target wasm32-unknown-unknown -p flooper-worklet";
        };
        worklet = craneLib.mkCargoDerivation (workletBuild // {
          cargoArtifacts = craneLib.buildDepsOnly workletBuild;
          nativeBuildInputs = [ pkgs.lld pkgs.binaryen ];
          doInstallCargoArtifacts = false;
          installPhaseCommand = ''
            mkdir "$out"
            wasm-opt -Oz --enable-bulk-memory --enable-bulk-memory-opt --enable-sign-ext --enable-nontrapping-float-to-int \
              --enable-mutable-globals --enable-multivalue --enable-reference-types \
              -o "$out/worklet.wasm" target/wasm32-unknown-unknown/wasm-release/flooper_worklet.wasm
          '';
        });
        page = framework.pageOf {
          name = "flooper";
          src = ./web/page;
          inherit wasm;
          assets = worklet;
        };

        # The Linux program. The libraries of the sound card and of the desktop's fonts are linked when it is built; the window's libraries are opened when it
        # starts, so the wrapper puts them on its library path.
        windowLibs = with pkgs; [ wayland libxkbcommon libx11 libxcursor libxi libxrandr libxcb ];
        common = {
          pname = "flooper";
          version = "0";
          cargoExtraArgs = "-p flooper-linux";
          src = rust;
          strictDeps = true;
          # CI's part "rust" runs the tests.
          doCheck = false;
          nativeBuildInputs = [ pkgs.pkg-config pkgs.makeWrapper ];
          buildInputs = [ pkgs.alsa-lib pkgs.fontconfig ];
        };
        linux = craneLib.buildPackage (common // {
          cargoArtifacts = craneLib.buildDepsOnly common;
          postInstall = ''
            wrapProgram $out/bin/flooper --prefix LD_LIBRARY_PATH : ${lib.makeLibraryPath windowLibs}
          '';
          meta.mainProgram = "flooper";
        });
      in
      {
        packages = { default = page; inherit linux wasm worklet; };

        # Serves the page on this machine alone: 127.0.0.1:8788, or the port that an argument names.
        apps.default = {
          type = "app";
          program = toString (pkgs.writeShellScript "flooper" ''
            exec ${pkgs.nodejs_24}/bin/node ${page}/serve.mjs ${page} "''${1:-8788}"
          '');
          meta.description = "Serve the looper on this machine";
        };

        devShells.default = pkgs.mkShell {
          packages = with pkgs; [ cargo rustc rustfmt clippy lld pkg-config esbuild typescript nodejs_24 chromium ];
          buildInputs = [ pkgs.alsa-lib pkgs.fontconfig ];
          # The browser scene's harness, of the same revision as the page.
          PROSOPON = prosopon;
          # A runner has no fonts, and the browser needs one.
          FONTCONFIG_FILE = pkgs.makeFontsConf { fontDirectories = [ pkgs.dejavu_fonts.minimal ]; };
        };
      });
}
