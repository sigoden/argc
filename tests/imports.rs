//! `@meta import <dir>`: the commands of another project's Argcfile.sh.
//! argc prints help to stderr.

use crate::fixtures::{argc_bin, get_path_env_var, tmpdir, tmpdir_path};

use assert_fs::{prelude::*, TempDir};
use predicates::prelude::*;
use std::path::{Path, PathBuf};

const ROOT: &str = r#"# @describe The main project
# @meta import mobile
# @meta import services/web

# @cmd Show logs
# @flag -f --follow
# @arg name
logs() {
    echo "logs: $argc_name"
}

eval "$(argc --argc-eval "$0" "$@")"
"#;

const MOBILE: &str = r#"# @describe The mobile app

# @cmd Run the app
# @option -d --device![`_choice_device`]  Device to run on
run() {
    echo "run on $argc_device in $PWD, typed in $ARGC_PWD"
}

_choice_device() {
    ls *.device
}

eval "$(argc --argc-eval "$0" "$@")"
"#;

const WEB: &str = r#"# @cmd Build the site
build() {
    echo "build in $PWD"
}

eval "$(argc --argc-eval "$0" "$@")"
"#;

/// A project importing mobile/ and services/web/, and its real path.
fn project() -> (TempDir, PathBuf) {
    let tmpdir = tmpdir();
    tmpdir_path(&tmpdir, "Argcfile.sh").write_str(ROOT).unwrap();
    tmpdir_path(&tmpdir, "mobile/Argcfile.sh")
        .write_str(MOBILE)
        .unwrap();
    tmpdir_path(&tmpdir, "mobile/phone.device").touch().unwrap();
    tmpdir_path(&tmpdir, "services/web/Argcfile.sh")
        .write_str(WEB)
        .unwrap();
    let root = tmpdir.path().canonicalize().unwrap();
    (tmpdir, root)
}

/// `argc`, typed in `dir`.
fn argc(dir: &Path) -> assert_cmd::Command {
    let mut cmd = argc_bin();
    cmd.current_dir(dir)
        .env("PATH", get_path_env_var())
        .env_remove("ARGC_PWD");
    cmd
}

#[test]
fn help_lists_imported_projects() {
    let (_tmpdir, root) = project();
    argc(&root)
        .arg("--help")
        .assert()
        .stderr(predicate::str::contains("mobile  The mobile app"))
        .stderr(predicate::str::contains("web"))
        .success();
}

#[test]
fn imported_command_runs_in_its_directory() {
    let (_tmpdir, root) = project();
    argc(&root.join("services"))
        .args(["mobile", "run", "-d", "phone.device"])
        .assert()
        .stdout(format!(
            "run on phone.device in {}, typed in {}\n",
            root.join("mobile").display(),
            root.join("services").display()
        ))
        .success();
}

#[test]
fn import_path_can_have_several_parts() {
    let (_tmpdir, root) = project();
    argc(&root)
        .args(["web", "build"])
        .assert()
        .stdout(format!(
            "build in {}\n",
            root.join("services/web").display()
        ))
        .success();
}

#[test]
fn imported_project_gives_its_own_help() {
    let (_tmpdir, root) = project();
    for args in [["mobile", "--help"], ["help", "mobile"]] {
        argc(&root)
            .args(args)
            .assert()
            .stderr(predicate::str::contains("The mobile app"))
            .stderr(predicate::str::contains("Run the app"))
            .success();
    }
}

#[test]
fn imported_project_completes_like_its_own() {
    let (_tmpdir, root) = project();
    argc(&root)
        .args(["--argc-compgen", "generic", "", "argc", "mobile", ""])
        .assert()
        .stdout(predicate::str::contains("run"))
        .success();
    argc(&root)
        .args([
            "--argc-compgen",
            "generic",
            "",
            "argc",
            "mobile",
            "run",
            "-d",
            "",
        ])
        .assert()
        .stdout(predicate::str::contains("phone.device"))
        .success();
}

#[test]
fn imported_name_is_a_plain_argument_after_builtin() {
    let (_tmpdir, root) = project();
    argc(&root)
        .args(["logs", "mobile"])
        .assert()
        .stdout("logs: mobile\n")
        .success();
}

#[test]
fn missing_import_breaks_only_itself() {
    let (tmpdir, root) = project();
    tmpdir_path(&tmpdir, "Argcfile.sh")
        .write_str(&ROOT.replace("services/web", "gone"))
        .unwrap();
    argc(&root)
        .args(["logs", "x"])
        .assert()
        .stdout("logs: x\n")
        .success();
    argc(&root).args(["gone", "build"]).assert().failure();
}

#[test]
fn main_dotenv_stays_out_of_imported_project() {
    let (tmpdir, root) = project();
    tmpdir_path(&tmpdir, "Argcfile.sh")
        .write_str(&format!("# @meta dotenv\n{ROOT}"))
        .unwrap();
    tmpdir_path(&tmpdir, ".env")
        .write_str("ROOT_SECRET=1\n")
        .unwrap();
    tmpdir_path(&tmpdir, "services/web/Argcfile.sh")
        .write_str(&WEB.replace("$PWD", "${ROOT_SECRET-unset}"))
        .unwrap();
    argc(&root)
        .args(["web", "build"])
        .assert()
        .stdout("build in unset\n")
        .success();
}

#[test]
fn project_with_imports_only() {
    let (tmpdir, root) = project();
    tmpdir_path(&tmpdir, "Argcfile.sh")
        .write_str("# @meta import mobile\neval \"$(argc --argc-eval \"$0\" \"$@\")\"\n")
        .unwrap();
    argc(&root)
        .assert()
        .stderr(predicate::str::contains("<COMMAND>"))
        .stderr(predicate::str::contains("mobile"))
        .success();
    argc(&root)
        .args(["mobile", "run", "-d", "phone.device"])
        .assert()
        .stdout(predicate::str::contains("run on phone.device"))
        .success();
}
