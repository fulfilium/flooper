{
  description = "flooper: an audio looper";

  # The builds of the default branch, which `.github/workflows/cache.yml` publishes. Nix asks before it uses them.
  nixConfig = {
    extra-substituters = [ "https://bmabsout.cachix.org" ];
    extra-trusted-public-keys = [ "bmabsout.cachix.org-1:/GhCEayGQ3NHMIlJiUelQrLtHHXVdGjHtyDz32xNAo4=" ];
  };

  inputs = {
    # One revision of Prosopon: the one that Cargo.toml names.
    prosopon.url = "github:fulfilium/prosopon/f7368d6ed1dddf04376d26cc01d40a168802c998";
    nixpkgs.follows = "prosopon/nixpkgs";
    flake-utils.follows = "prosopon/flake-utils";
  };

  outputs = { self, prosopon, nixpkgs, flake-utils }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        pkgs = import nixpkgs { inherit system; };
        inherit (nixpkgs) lib;
        framework = prosopon.lib.${system};
        rust = lib.fileset.toSource { root = ./.; fileset = lib.fileset.unions [ ./Cargo.toml ./Cargo.lock ./crates ]; };

        # A page's own scripts, and beside them those of the hands, which two pages have.
        handed = own: pkgs.runCommand "page-src" { } "mkdir $out && cp -r ${own}/. ${./web/hands}/. $out/";

        # The page: the program's module, the audio thread's, and the script and the styles that are beside them.
        wasm = framework.wasmOf { crate = "flooper-page"; module = "flooper"; src = rust; };
        worklet = framework.bareWasmOf { crate = "flooper-worklet"; module = "worklet"; src = rust; };
        page = framework.pageOf {
          name = "flooper";
          src = handed ./web/page;
          inherit wasm;
          assets = pkgs.linkFarm "flooper-assets" {
            "worklet.wasm" = "${worklet}/web/worklet.wasm";
            string = string;
            circles = circles;
          };
        };

        # The page of one key, which stands at `/string/` beside the looper.
        string-wasm = framework.wasmOf { crate = "string-page"; module = "string"; src = rust; };
        string = framework.pageOf { name = "string"; src = ./web/string; wasm = string-wasm; };

        # The page to try many circles, at `/circles/`.
        circles-wasm = framework.wasmOf { crate = "circles-page"; module = "circles"; src = rust; };
        circles-worklet = framework.bareWasmOf { crate = "circles-worklet"; module = "worklet"; src = rust; };
        circles = framework.pageOf {
          name = "circles";
          src = handed ./web/circles;
          wasm = circles-wasm;
          assets = pkgs.linkFarm "circles-assets" { "worklet.wasm" = "${circles-worklet}/web/worklet.wasm"; };
        };

        # The Linux program. The libraries of the sound card and of the desktop's fonts are linked when it is built; the window's libraries and the one that
        # talks to a JACK server are opened when it starts, so the wrapper puts them on its library path. That one is PipeWire's, which most desktops run: it
        # speaks to PipeWire alone, and the program goes through ALSA beside a jackd. `libjack2` only names the functions when it is built.
        linux = framework.programOf {
          crate = "flooper-linux";
          name = "flooper";
          src = rust;
          buildInputs = [ pkgs.alsa-lib pkgs.fontconfig pkgs.libjack2 ];
          libraries = with pkgs; [ wayland libxkbcommon libx11 libxcursor libxi libxrandr libxcb pipewire.jack ];
        };
      in
      {
        packages = { default = page; inherit linux wasm worklet string-wasm circles-wasm circles-worklet; };

        # Serves the page on this machine alone: 127.0.0.1:8788, or the port that an argument names.
        apps.default = framework.appOf page;
        apps.check = framework.check;

        devShells.default = pkgs.mkShell {
          packages = with pkgs; [ cargo rustc rustfmt clippy lld pkg-config esbuild typescript nodejs_24 chromium ];
          buildInputs = [ pkgs.alsa-lib pkgs.fontconfig pkgs.libjack2 ];
          # The browser scene's harness, of the same revision as the page.
          PROSOPON = prosopon;
          # A runner has no fonts, and the browser needs one.
          FONTCONFIG_FILE = pkgs.makeFontsConf { fontDirectories = [ pkgs.dejavu_fonts.minimal ]; };
        };
      });
}
