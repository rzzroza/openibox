use std::process::Command;

#[test]
fn version_flag_prints_version_and_exits_zero() {
    let out = Command::new(env!("CARGO_BIN_EXE_openibox"))
        .arg("--version")
        .output()
        .expect("run openibox");
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        format!("openibox v{}", env!("CARGO_PKG_VERSION"))
    );
}
