use super::{
    fingerprint_public_line,
    remote::{RemoteTarget, parse_remote_location},
};

#[test]
fn parses_ssh_urls_and_scp_style() {
    match parse_remote_location("ssh://forgejo@192.168.1.140:2222/IgnI/vortexdl-library.git") {
        Some(RemoteTarget::Ssh { host, port }) => {
            assert_eq!(host, "192.168.1.140");
            assert_eq!(port, 2222);
        }
        _ => panic!("expected ssh url"),
    }

    match parse_remote_location("git@github.com:IVKLD/VortexDL.git") {
        Some(RemoteTarget::Ssh { host, port }) => {
            assert_eq!(host, "github.com");
            assert_eq!(port, 22);
        }
        _ => panic!("expected scp-like url"),
    }

    assert!(matches!(
        parse_remote_location("http://192.168.1.140/IgnI/vortexdl-library.git"),
        Some(RemoteTarget::Http)
    ));
    assert!(parse_remote_location("/tmp/repo.git").is_none());
}

#[test]
fn fingerprints_openssh_public_key() {
    let line = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIOMqqnkVzrm0SdG6UOoqKLsabgH5C9okWi0dh2l9GKJl user@host";
    assert!(
        fingerprint_public_line(line)
            .expect("fingerprint")
            .starts_with("SHA256:")
    );
}
