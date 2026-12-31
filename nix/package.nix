{ pkgs }:

pkgs.stdenv.mkDerivation rec {
  pname = "vortex-dl";
  version = "0.5.3";

  src = pkgs.fetchurl {
    url = "https://github.com/IVKLD/VortexDL/releases/download/v${version}/vortex-dl";
    hash = "sha256-Q5CR7wAs8NyqDQjh4t4Vc2RzzfKABgl5Iumi8AxqdWM=";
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
