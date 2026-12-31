{ lib, pkgs, self }:

let
  mkCommonOptions = { hostDefault, hostDescription, dataDirDefault, dataDirDescription }: {
    package = lib.mkOption {
      type = lib.types.package;
      default = self.packages.${pkgs.stdenv.hostPlatform.system}.default;
      description = "VortexDL package to use.";
    };

    port = lib.mkOption {
      type = lib.types.port;
      default = 3000;
      description = "Port to listen on.";
    };

    host = lib.mkOption {
      type = lib.types.str;
      default = hostDefault;
      description = hostDescription;
    };

    dataDir = lib.mkOption {
      type = lib.types.str;
      default = dataDirDefault;
      description = dataDirDescription;
    };

    downloadDir = lib.mkOption {
      type = lib.types.nullOr lib.types.str;
      default = null;
      description = "Directory where downloaded music will be saved. Defaults to dataDir if null.";
    };

    extraArgs = lib.mkOption {
      type = lib.types.listOf lib.types.str;
      default = [];
      description = "Extra command line arguments for vortexdl.";
    };
  };

  mkExecStart = { cfg, outputDir ? null }:
    "${cfg.package}/bin/vortex-dl --serve --port ${toString cfg.port}"
    + " --host ${lib.escapeShellArg cfg.host}"
    + (lib.optionalString (outputDir != null) " --output ${lib.escapeShellArg outputDir}")
    + (lib.optionalString (cfg.extraArgs != []) " ${lib.escapeShellArgs cfg.extraArgs}");

  mkServiceConfig = { cfg, environment }: {
    Restart = "always";
    RestartSec = "5s";
    WorkingDirectory = cfg.dataDir;
    Environment = environment;
  };
in
{
  inherit mkCommonOptions mkExecStart mkServiceConfig;
}
