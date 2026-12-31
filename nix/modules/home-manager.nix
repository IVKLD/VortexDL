{ self }:
{ config, lib, pkgs, ... }:

let
  common = import ./common.nix { inherit lib pkgs self; };
  cfg = config.services.vortexdl;
  outputDir = if cfg.downloadDir != null then cfg.downloadDir else cfg.dataDir;
in
{
  options.services.vortexdl =
    common.mkCommonOptions {
      hostDefault = "127.0.0.1";
      hostDescription = "Host IP to bind to.";
      dataDirDefault = "${config.home.homeDirectory}/Music";
      dataDirDescription = "Directory where VortexDL runs and saves downloaded music.";
    } // {
      enable = lib.mkEnableOption "VortexDL Home Manager user service";
    };

  config = lib.mkIf cfg.enable {
    home.packages = [ cfg.package ];

    home.activation.createVortexdlDirs = lib.hm.dag.entryAfter [ "writeBoundary" ] ''
      run mkdir -p ${lib.escapeShellArg cfg.dataDir} ${lib.escapeShellArg outputDir} ${lib.escapeShellArg "${config.home.homeDirectory}/.android"}
    '';

    systemd.user.services.vortexdl = {
      Unit = {
        Description = "VortexDL Web Service";
        After = [ "network.target" ];
      };

      Install = {
        WantedBy = [ "default.target" ];
      };

      Service = common.mkServiceConfig {
        inherit cfg;
        environment = [
          "ANDROID_USER_HOME=${config.home.homeDirectory}/.android"
        ];
      } // {
        ExecStart = common.mkExecStart { inherit cfg outputDir; };
      };
    };
  };
}
