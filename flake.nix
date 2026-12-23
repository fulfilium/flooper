{
  description = "flooper: an audio looper";

  inputs = {
    # One revision of Prosopon: the one that Cargo.toml names.
    prosopon.url = "github:fulfilium/prosopon/5df9d05666bdc2c3dbd5f689227b5533a2e2fbcc";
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

        # The Linux program. The sound card's library is linked when it is built; the window's libraries are opened when it
        # starts, so the wrapper puts them on its library path.
        windowLibs = with pkgs; [ wayland libxkbcommon libx11 libxcursor libxi libxrandr libxcb ];
        common = {
          pname = "flooper";
          version = "0";
          cargoExtraArgs = "-p flooper-linux";
          src = lib.fileset.toSource { root = ./.; fileset = lib.fileset.unions [ ./Cargo.toml ./Cargo.lock ./crates ]; };
          strictDeps = true;
          # CI's part "rust" runs the tests.
          doCheck = false;
          nativeBuildInputs = [ pkgs.pkg-config pkgs.makeWrapper ];
          buildInputs = [ pkgs.alsa-lib ];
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
        packages = { inherit linux; };

        devShells.default = pkgs.mkShell {
          packages = with pkgs; [ cargo rustc rustfmt clippy pkg-config ];
          buildInputs = [ pkgs.alsa-lib ];
        };
      });
}
