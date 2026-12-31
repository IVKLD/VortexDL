use super::{
    fingerprint_public_line,
    remote::{RemoteTarget, parse_remote_location},
};

fn assert_ssh(location: &str, expected_host: &str, expected_port: u16) {
    match parse_remote_location(location) {
        Some(RemoteTarget::Ssh { host, port }) => {
            assert_eq!(host, expected_host, "{location}");
            assert_eq!(port, expected_port, "{location}");
        }
        _ => panic!("expected ssh url for {location}"),
    }
}

#[test]
fn parses_ssh_urls_and_scp_style() {
    assert_ssh(
        "ssh://forgejo@192.168.1.140:2222/IgnI/vortexdl-library.git",
        "192.168.1.140",
        2222,
    );
    assert_ssh("git@github.com:IVKLD/VortexDL.git", "github.com", 22);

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
