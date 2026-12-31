{ self }:
{ config, lib, pkgs, ... }:

let
  common = import ./common.nix { inherit lib pkgs self; };
  cfg = config.services.vortexdl;
in
{
  options.services.vortexdl =
    common.mkCommonOptions {
      hostDefault = "0.0.0.0";
      hostDescription = "Host IP to bind to. Use 0.0.0.0 to make it accessible outside localhost.";
      dataDirDefault = "/var/lib/vortexdl";
      dataDirDescription = "Directory to store VortexDL state and data.";
    } // {
      enable = lib.mkEnableOption "VortexDL service";

      openFirewall = lib.mkOption {
        type = lib.types.bool;
        default = false;
        description = "Whether to open the firewall for the specified port.";
      };

      user = lib.mkOption {
        type = lib.types.str;
        default = "vortexdl";
        description = "User account under which VortexDL runs.";
      };

      group = lib.mkOption {
        type = lib.types.str;
        default = "vortexdl";
        description = "Group under which VortexDL runs.";
      };
    };

  config = lib.mkIf cfg.enable {
    networking.firewall.allowedTCPPorts = lib.mkIf cfg.openFirewall [ cfg.port ];

    environment.systemPackages = [ cfg.package ];

    services.udev.packages = [ pkgs.android-tools ];

    users.users = lib.optionalAttrs (cfg.user == "vortexdl") {
      vortexdl = {
        isSystemUser = true;
        group = cfg.group;
        extraGroups = [ "adbusers" ];
        home = cfg.dataDir;
        createHome = false;
      };
    };

    users.groups = lib.optionalAttrs (cfg.group == "vortexdl") {
      vortexdl = {};
    };

    systemd.tmpfiles.rules = [
      "d '${cfg.dataDir}' 0750 ${cfg.user} ${cfg.group} - -"
      "d '${cfg.dataDir}/.android' 0700 ${cfg.user} ${cfg.group} - -"
    ] ++ (lib.optional (cfg.downloadDir != null) "d '${cfg.downloadDir}' 0755 ${cfg.user} ${cfg.group} - -");

    systemd.services.vortexdl = {
      description = "VortexDL Web Service";
      after = [ "network.target" ];
      wantedBy = [ "multi-user.target" ];

      serviceConfig = common.mkServiceConfig {
        inherit cfg;
        environment = [
          "HOME=${cfg.dataDir}"
          "ANDROID_USER_HOME=${cfg.dataDir}/.android"
        ];
      } // {
        Type = "simple";
        User = cfg.user;
        Group = cfg.group;
        ExecStart = common.mkExecStart { inherit cfg; outputDir = cfg.downloadDir; };
      };
    };
  };
}
