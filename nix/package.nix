{ pkgs }:

pkgs.stdenv.mkDerivation rec {
  pname = "vortex-dl";
  version = "0.5.1";

  src = pkgs.fetchurl {
    url = "https://github.com/IVKLD/VortexDL/releases/download/v${version}/vortex-dl";
    hash = "sha256-ziFabzuzY+4Q51/qtdPqAER83OiboVqJpChaSxDTw/s=";
  };

  dontUnpack = true;

  nativeBuildInputs = [
    pkgs.autoPatchelfHook
    pkgs.makeWrapper
  ];

  buildInputs = [
    pkgs.openssl
    pkgs.zlib
    pkgs.xz
    pkgs.stdenv.cc.cc.lib
  ];

  installPhase = ''
    install -m755 -D $src $out/bin/vortex-dl
    wrapProgram $out/bin/vortex-dl \
      --prefix PATH : ${pkgs.lib.makeBinPath [
        pkgs.git
        pkgs.git-lfs
        pkgs.openssh
        pkgs.yt-dlp
        pkgs.ffmpeg
        pkgs.android-tools
        pkgs.deno
        pkgs.python3
      ]}
  '';
}
