{
  description = "Snippets LSP server, written in Rattle (Rust dialect)";

  inputs = {
    nixpkgs.url = "flake:nixpkgs";
  };

  outputs =
    { self, nixpkgs }:
    let
      system = "x86_64-linux";
      pkgs = import nixpkgs { inherit system; };
      version = "0.2.0";

      # Rattle upstream (anthropics/rattle) ships source only: producing the
      # compiler requires a 4-6 hour, 32 GiB bootstrap on x86-64 Linux. The
      # flake instead pins an unofficial prebuilt archive built from
      # anthropics/rattle@3237c1496bb7566637d2bacf51c67d8c984d4e56:
      #
      #   https://github.com/oh-meh/rattle-unofficial-build/releases/tag/3237c14-1
      #
      # The archive contains bin/rattle plus the compiled standard-library
      # interface files (.rti). Its compiler hashes to
      # f33002fbf311d44a0c1d4df229dbcbed5bdb06e401a992fb12f615fdc35747e0,
      # the same SHA-256 reported by two other independent prebuilt places
      # (Decryptu/rattle-prebuilt and suryarajendhran/rattle-builds) and by
      # an independent from-source bootstrap — upstream's bootstrap ends
      # with two byte-identical O3 stages, so equal hashes across builders
      # are the expected cross-check. The hash below pins the archive
      # itself; Nix verifies it on every fetch.
      rattleArchive = pkgs.fetchurl {
        url = "https://github.com/oh-meh/rattle-unofficial-build/releases/download/3237c14-1/rattle-3237c14-x86_64-linux.tar.gz";
        hash = "sha256-TRwq97ntsUtw7VotuNtuK3W4yXI0JeBoYgGwsUJ3960=";
      };

      rattleCompiler = pkgs.stdenv.mkDerivation {
        pname = "rattle";
        version = "3237c1496";
        src = rattleArchive;
        sourceRoot = "rattle";
        dontBuild = true;
        # The compiler reads data embedded in its own binary; stripping it
        # makes later compiler runs segfault.
        dontStrip = true;
        installPhase = ''
          runHook preInstall
          mkdir -p $out/bin $out/lib
          install -Dm755 bin/rattle $out/bin/rattle
          cp -r lib/. $out/lib/
          cp LICENSE $out/LICENSE.rattle
          runHook postInstall
        '';
        meta = {
          description = "Rattle compiler (unofficial prebuilt from anthropics/rattle@3237c1496)";
          platforms = [ "x86_64-linux" ];
        };
      };

      # Build both crates with scripts/build.sh; optionally run the tests,
      # or build optimized (-O3) for production.
      mkSnippets =
        {
          binName,
          runTests ? false,
          optimized ? false,
        }:
        pkgs.stdenv.mkDerivation {
          pname = binName;
          inherit version;
          src = self;
          buildPhase = ''
            runHook preBuild
            export HOME=$TMPDIR
            RATTLE_BIN=${rattleCompiler}/bin/rattle \
            RATTLE_LIB=${rattleCompiler}/lib \
            OUT_DIR=$TMPDIR/out \
            ${pkgs.lib.optionalString optimized "RELEASE=1 \\\n            "}./scripts/build.sh
            ${pkgs.lib.optionalString runTests "$TMPDIR/out/snippets-tests"}
            runHook postBuild
          '';
          installPhase = ''
            runHook preInstall
            install -Dm755 $TMPDIR/out/${binName} $out/bin/${binName}
            runHook postInstall
          '';
          meta = {
            description = "LSP server for code snippet completion";
            mainProgram = binName;
            platforms = [ "x86_64-linux" ];
          };
        };
    in
    {
      packages.${system} = {
        default = mkSnippets { binName = "snippets"; };
        snippets = mkSnippets { binName = "snippets"; };
        snippets-prod = mkSnippets {
          binName = "snippets";
          optimized = true;
        };
        snippets-tests = mkSnippets {
          binName = "snippets-tests";
          runTests = true;
        };
        rattle = rattleCompiler;
      };

      checks.${system} = {
        snippets-tests = mkSnippets {
          binName = "snippets-tests";
          runTests = true;
        };
      };

      apps.${system}.default = {
        type = "app";
        program = "${self.packages.${system}.snippets}/bin/snippets";
        meta.description = "Snippets LSP server";
      };

      devShells.${system}.default = pkgs.mkShell {
        packages = [ rattleCompiler ];
        shellHook = ''
          export RATTLE_BIN=${rattleCompiler}/bin/rattle
          export RATTLE_LIB=${rattleCompiler}/lib
          echo "Rattle compiler: ${rattleCompiler}/bin/rattle"
          echo "Build with ./scripts/build.sh, then run build/snippets-tests"
        '';
      };
    };
}
