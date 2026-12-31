use std::{env, path::Path, process::Command};

fn main() {
    let profile = env::var("PROFILE").unwrap_or_else(|_| "debug".to_string());
    let dist_exists = Path::new("frontend/dist").exists();

    println!("cargo:rerun-if-changed=frontend/src");
    println!("cargo:rerun-if-changed=frontend/public");
    println!("cargo:rerun-if-changed=frontend/package.json");
    println!("cargo:rerun-if-changed=frontend/yarn.lock");

    if profile == "release" || !dist_exists {
        println!("cargo:warning=Building frontend (profile: {})...", profile);
        run_yarn(&["install"]);
        run_yarn(&["build"]);
    } else {
        println!("cargo:warning=Skipping frontend build in debug profile (dist folder exists).");
    }
}

fn run_yarn(args: &[&str]) {
    let status = Command::new("yarn")
        .args(args)
        .current_dir("frontend")
        .status()
        .unwrap_or_else(|e| panic!("Failed to run yarn {}: {e}", args.join(" ")));

    if !status.success() {
        panic!("yarn {} failed", args.join(" "));
    }
}
