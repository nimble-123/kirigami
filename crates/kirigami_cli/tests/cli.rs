use assert_cmd::Command;

fn kirigami() -> Command {
    Command::cargo_bin("kirigami").expect("binary is built")
}

#[test]
fn version_names_the_binary_and_version() {
    let out = kirigami().arg("--version").assert().success();
    let stdout = String::from_utf8(out.get_output().stdout.clone()).expect("UTF-8");
    assert_eq!(
        stdout.trim(),
        format!("kirigami {}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn help_succeeds() {
    kirigami().arg("--help").assert().success();
}

#[test]
fn without_a_command_it_is_a_usage_error() {
    kirigami().assert().code(2);
}
