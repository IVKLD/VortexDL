{ pkgs }:

pkgs.mkShell {
  buildInputs = with pkgs; [
    rustup
    pkg-config
    openssl
    udev
    systemd
    just
    nodejs
    yarn
    ffmpeg
    yt-dlp
    clang
    mold
    cargo-watch
    android-tools
  ];
}
