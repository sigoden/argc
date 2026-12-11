use crate::fixtures::{argc_bin, tmpdir, tmpdir_path};

use assert_fs::prelude::*;

use predicates::prelude::*;

fn script_path() -> String {
    crate::fixtures::locate_script("examples/external")
}

#[test]
fn help_shows_external_commands() {
    argc_bin()
        .arg("--argc-eval")
        .arg(script_path())
        .arg("--help")
        .assert()
        .stdout(predicate::str::contains("External Commands:"))
        .stdout(predicate::str::contains("bar"))
        .stdout(predicate::str::contains("foo"))
        .stdout(predicate::str::contains(
            r#"An external subcommand "bar" with a verbose flag"#,
        ))
        .stdout(predicate::str::contains(
            r#"An external subcommand "foo" that echoes a message"#,
        ))
        .success();
}

#[test]
fn internal_subcommand_still_works() {
    argc_bin()
        .arg("--argc-eval")
        .arg(script_path())
        .arg("builtin")
        .arg("hello")
        .assert()
        .stdout(predicate::str::contains("argc__fn=builtin"))
        .success();
}

#[test]
fn external_external_subcommand_generates_bash_call() {
    argc_bin()
        .arg("--argc-eval")
        .arg(script_path())
        .arg("foo")
        .arg("hello")
        .assert()
        .stdout(predicate::str::contains("export ARGC_PARENT_ARGS=external"))
        .stdout(predicate::str::contains("bash"))
        .stdout(predicate::str::contains("external-foo"))
        .stdout(predicate::str::contains("hello"))
        .success();
}

#[test]
fn external_subcommand_follows_argc_shell_path() {
    let shell = std::env::current_exe()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    argc_bin()
        .arg("--argc-eval")
        .arg(script_path())
        .arg("foo")
        .arg("hello")
        .env("ARGC_SHELL_PATH", &shell)
        .assert()
        .stdout(predicate::str::contains(shell))
        .stdout(predicate::str::contains("external-foo"))
        .success();
}

#[test]
fn external_external_subcommand_with_flags_generates_bash_call() {
    argc_bin()
        .arg("--argc-eval")
        .arg(script_path())
        .arg("bar")
        .arg("-v")
        .arg("hey")
        .assert()
        .stdout(predicate::str::contains("bash"))
        .stdout(predicate::str::contains("external-bar"))
        .stdout(predicate::str::contains("-v"))
        .stdout(predicate::str::contains("hey"))
        .success();
}

#[test]
fn compgen_include_external_subcommands() {
    argc_bin()
        .arg("--argc-compgen")
        .arg("generic")
        .arg(script_path())
        .arg("external")
        .arg("")
        .assert()
        .stdout(predicate::str::contains("builtin"))
        .stdout(predicate::str::contains("foo"))
        .stdout(predicate::str::contains("bar"))
        .stdout(predicate::str::contains("help"))
        .success();
}

#[test]
fn compgen_show_external_subcommands_after_partial() {
    argc_bin()
        .arg("--argc-compgen")
        .arg("generic")
        .arg(script_path())
        .arg("external")
        .arg("f")
        .assert()
        .stdout(predicate::str::contains("foo"))
        .success();
}

#[test]
fn compgen_show_external_subcommand_flags() {
    argc_bin()
        .arg("--argc-compgen")
        .arg("generic")
        .arg(script_path())
        .arg("external")
        .arg("bar")
        .arg("--")
        .assert()
        .stdout(predicate::str::contains("verbose"))
        .success();
}

#[test]
fn invalid_subcommand_error_includes_external() {
    argc_bin()
        .arg("--argc-eval")
        .arg(script_path())
        .arg("abc")
        .assert()
        .stdout(predicate::str::contains(
            "subcommands: builtin, b, bar, foo",
        ))
        .success();
}

#[test]
fn help_subcommand_shows_external_help() {
    argc_bin()
        .arg("--argc-eval")
        .arg(script_path())
        .arg("help")
        .arg("foo")
        .assert()
        .stdout(predicate::str::contains("external-foo"))
        .stdout(predicate::str::contains("--help"))
        .success();
}

/// A main script whose built-in command `logs` has a flag and takes a name,
/// next to an external subcommand `foo`.
fn script_with_logs_command() -> assert_fs::TempDir {
    let tmpdir = tmpdir();
    tmpdir_path(&tmpdir, "prog")
        .write_str(
            r#"# @meta external-subcommands

# @cmd Show logs
# @flag -f --follow
# @arg name
logs() { :; }
"#,
        )
        .unwrap();
    tmpdir_path(&tmpdir, "prog-foo")
        .write_str("# @describe An external subcommand\n")
        .unwrap();
    tmpdir
}

#[test]
fn external_subcommand_name_is_a_plain_argument_after_builtin() {
    let tmpdir = script_with_logs_command();
    argc_bin()
        .arg("--argc-eval")
        .arg(tmpdir.path().join("prog"))
        .arg("logs")
        .arg("foo")
        .assert()
        .stdout(predicate::str::contains("argc__fn=logs"))
        .stdout(predicate::str::contains("argc_name=foo"))
        .stdout(predicate::str::contains("ARGC_PARENT_ARGS").not())
        .success();
}

#[test]
fn compgen_no_external_subcommands_after_builtin() {
    let tmpdir = script_with_logs_command();
    argc_bin()
        .arg("--argc-compgen")
        .arg("generic")
        .arg(tmpdir.path().join("prog"))
        .arg("prog")
        .arg("logs")
        .arg("")
        .assert()
        .stdout(predicate::str::contains("foo").not())
        .success();
}
