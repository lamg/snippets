{
  description = "Snippets LSP server, written in Blood (Blood v0.0.19 on NixOS)";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  };

  outputs =
    { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" ];
      forAllSystems = nixpkgs.lib.genAttrs systems;

      bloodVersion = "0.0.19";

      # Blood's prebuilt std-store is cryptographically paired with the exact
      # bytes of the `blood` executable (the compiler hashes /proc/self/exe
      # and compares it against the K2 sysroot manifest). On NixOS the stock
      # binary cannot run (generic glibc loader), and any patchelf-style
      # rewrite changes its bytes — so the prebuilt std-store is refused
      # ("sysroot manifest does not match this compiler at byte 0").
      #
      # Fix, as Blood's own refusal message prescribes: patch the binaries for
      # the Nix glibc, then rebuild the std-store *with the patched compiler*
      # from the pinned upstream sources (`blood build --std-store DIR`).
      # The rebuilt store pairs with the patched compiler by construction.
      mkBlood =
        pkgs:
        let
          # Clang for Blood's native links. GNU ld (bfd) rejects Blood test
          # binaries (TLS alloc-counter definition vs std-archive references);
          # lld links them cleanly, so always link with -fuse-ld=lld.
          # The compiler must be the clang *wrapper* (clangStdenv.cc), which
          # knows the Nix sysroot; unwrapped clang cannot find Scrt1.o/libc.
          clangLld = pkgs.writeShellScriptBin "blood-clang" ''
            exec ${pkgs.lib.getExe pkgs.clangStdenv.cc} -fuse-ld=lld "$@"
          '';
        in
        pkgs.stdenvNoCC.mkDerivation {
          pname = "blood";
          version = bloodVersion;

          src = pkgs.fetchurl {
            url = "https://github.com/anomalyco/blood/releases/download/v${bloodVersion}/blood-${bloodVersion}-linux-x86_64.tar.gz";
            # SHA-256 from the release's SHA256SUMS.txt (verified 2026-12-22).
            hash = "sha256-HtnBoi8mpd4EkBoM0qxOXchvx03BFRIx0wzAH4ihucg=";
          };

          # Pinned upstream sources, used only to rebuild the std-store.
          bloodSrc = pkgs.fetchurl {
            url = "https://github.com/anomalyco/blood/archive/refs/tags/v${bloodVersion}.tar.gz";
            hash = "sha256-PmPqE/XnLfEyY+czl1pydqqWhbd0oIBtpB1N91jMeFk=";
          };

          # The clang wrapper is also there for `ar`/`ranlib`, which Blood's
          # std-archive step starts by name from PATH.
          nativeBuildInputs = [
            pkgs.patchelf
            pkgs.clangStdenv.cc
            pkgs.lld
          ];

          dontUnpack = true;
          dontStrip = true;

          installPhase = ''
            runHook preInstall
            mkdir -p $out
            tar -xf $src -C $out
            chmod -R u+w $out

            # Point the compilers at the Nix glibc loader + library path.
            # (Only libc/libm/libpthread/libdl are needed.)
            for bin in blood blood-dev; do
              patchelf \
                --set-interpreter ${pkgs.glibc}/lib/ld-linux-x86-64.so.2 \
                --set-rpath ${pkgs.glibc}/lib \
                $out/$bin
            done

            # Rebuild the std-store with the patched compiler from source.
            export BLOOD_CC=${clangLld}/bin/blood-clang
            export HOME=$TMPDIR
            mkdir -p $TMPDIR/blood-src
            tar -xf $bloodSrc -C $TMPDIR/blood-src --strip-components=1
            (cd $TMPDIR/blood-src && $out/blood build --std-store $TMPDIR/rebuilt-std-store)
            rm -rf $out/std-store
            cp -r $TMPDIR/rebuilt-std-store $out/std-store
            chmod -R u+w $out/std-store

            mkdir -p $out/bin
            ln -s ../blood $out/bin/blood
            ln -s ../blood-dev $out/bin/blood-dev
            runHook postInstall
          '';

          passthru.clangLld = clangLld;

          meta = {
            description = "Blood compiler toolchain for NixOS (upstream release binaries, std-store rebuilt from source)";
            homepage = "https://github.com/anomalyco/blood";
            license = pkgs.lib.licenses.mit;
            platforms = [ "x86_64-linux" ];
            mainProgram = "blood";
          };
        };

    in
    {
      packages = forAllSystems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          blood = mkBlood pkgs;
        in
        {
          inherit blood;

          # The snippets server, built with Blood itself.
          # Blood needs a C compiler (Clang 16+) to link native code: $BLOOD_CC.
          snippets = pkgs.stdenvNoCC.mkDerivation {
            pname = "snippets";
            version = "0.2.0";

            src = pkgs.lib.cleanSourceWith {
              src = ./.;
              filter =
                path: _type:
                !(builtins.elem (builtins.baseNameOf path) [
                  ".blood"
                  ".git"
                  "build"
                  "result"
                ]);
            };

            nativeBuildInputs = [
              blood
              pkgs.clangStdenv.cc
              pkgs.lld
            ];

            dontFixup = true;

            buildPhase = ''
              runHook preBuild
              export BLOOD_CC=${blood.clangLld}/bin/blood-clang
              export HOME=$TMPDIR
              blood build -o snippets snippets.main
              runHook postBuild
            '';

            checkPhase = ''
              runHook preCheck
              export BLOOD_CC=${blood.clangLld}/bin/blood-clang
              export HOME=$TMPDIR
              blood test
              runHook postCheck
            '';
            doCheck = true;

            installPhase = ''
              runHook preInstall
              mkdir -p $out/bin
              cp snippets $out/bin/snippets
              runHook postInstall
            '';

            meta = {
              description = "LSP server for code snippet completion";
              license = pkgs.lib.licenses.mit;
              platforms = [ "x86_64-linux" ];
              mainProgram = "snippets";
            };
          };

          default = self.packages.${system}.snippets;
        }
      );

      apps = forAllSystems (
        system:
        {
          default = {
            type = "app";
            program = "${self.packages.${system}.snippets}/bin/snippets";
            meta.description = "Snippets LSP server";
          };
        }
      );

      devShells = forAllSystems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          blood = mkBlood pkgs;
        in
        {
          default = pkgs.mkShell {
          packages = [
            blood
            # Clang 16+ required by Blood ($BLOOD_CC); clangStdenv.cc is the
            # wrapper that knows the Nix sysroot. lld is required for
            # Blood's native test links (see mkBlood above). wasm-ld
            # (also from lld) serves WebAssembly builds.
            pkgs.clangStdenv.cc
            pkgs.lld
          ];

          # Set as a mkShell env attribute (not shellHook) so it is also
          # present under `nix develop --command ...`, where shellHook
          # does not run.
          BLOOD_CC = "${blood.clangLld}/bin/blood-clang";

            shellHook = ''
              echo "Blood $(blood --version) — run: blood test / blood run / blood check + blood lint"
            '';
          };
        }
      );
    };
}
