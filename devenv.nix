{
  pkgs,
  lib,
  config,
  ...
}: let
  runtimeLibPath = lib.makeLibraryPath (with pkgs; [
    vulkan-loader
    wayland
    libxkbcommon
    xorg.libX11
    xorg.libXcursor
    xorg.libXi
    xorg.libXrandr
    alsa-lib
    udev
  ]);
in {
  options.devTools.enable = lib.mkOption {
    type = lib.types.bool;
    default = true;
    description = "Editor and debugging tools that builds and tests never need.";
  };

  config = {
    languages.rust = {
      enable = true;
      channel = "stable";
      components =
        ["rustc" "cargo" "clippy" "rustfmt"]
        ++ lib.optionals config.devTools.enable ["rust-analyzer" "rust-src"];
    };

    packages = with pkgs;
      [
        pkg-config
        alsa-lib
        udev
        vulkan-loader
        wayland
        libxkbcommon
        xorg.libX11
        xorg.libXcursor
        xorg.libXi
        xorg.libXrandr
      ]
      ++ lib.optionals config.devTools.enable [
        cargo-watch
        cargo-expand
        vulkan-tools
        blender
      ]
      ++ lib.optionals pkgs.stdenv.isLinux [
        llvmPackages.lld
        mold
      ];

    profiles.ci.module.devTools.enable = false;

    env.LD_LIBRARY_PATH = runtimeLibPath;

    pre-commit.hooks = {
      clippy.enable = true;
      rustfmt.enable = true;
    };

    tasks."devenv:git-hooks:run".before = lib.mkForce [];

    enterShell = ''
      export RUSTFLAGS="''${RUSTFLAGS:-} -C link-arg=-fuse-ld=mold -C link-arg=-Wl,--disable-new-dtags,-rpath,${runtimeLibPath}"
      export VK_DRIVER_FILES="$(ls ${pkgs.mesa}/share/vulkan/icd.d/*.json | paste -sd:)"
      echo ""
      echo "    Tower of Water dev environment ready"
      echo "    Rust:     $(rustc --version)"
      echo "    Cargo:    $(cargo --version)"
      echo ""
      echo "  cargo run                  – play"
      echo "  cargo clippy --workspace   – lint the game and its crates"
      echo "  cargo build --release      – optimized local build (Nix-linked, not portable)"
      echo ""
    '';
  };
}
