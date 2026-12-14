use crate::fixtures::{
    argc_bin, get_path_env_var, locate_script, run_script, tmpdir, tmpdir_argcfiles, tmpdir_path,
    SCRIPT_PATHS,
};

use assert_fs::fixture::PathChild;
use std::time::Instant;

#[test]
fn version() {
    argc_bin()
        .arg("--argc-version")
        .assert()
        .stdout(predicates::str::contains(format!(
            "argc {}",
            env!("CARGO_PKG_VERSION")
        )))
        .success();
}

#[test]
fn help() {
    let output = argc_bin().arg("--argc-help").output().unwrap();
    let stdout = std::str::from_utf8(&output.stdout).unwrap();
    insta::assert_snapshot!(stdout);
}

#[test]
fn create() {
    let tmpdir = tmpdir();
    let path_env_var = get_path_env_var();
    argc_bin()
        .current_dir(tmpdir.path())
        .env("PATH", path_env_var.clone())
        .arg("--argc-create")
        .assert()
        .success();
    assert!(tmpdir.path().join("Argcfile.sh").exists());
    argc_bin()
        .current_dir(tmpdir.path())
        .env("PATH", path_env_var)
        .assert()
        .success();
}

#[test]
fn create_argcfile_with_tasks() {
    let tmpdir = tmpdir();
    let path_env_var = get_path_env_var();
    argc_bin()
        .current_dir(tmpdir.path())
        .env("PATH", path_env_var.clone())
        .arg("--argc-create")
        .arg("-")
        .args(["foo", "bar"])
        .assert()
        .success();
    argc_bin()
        .current_dir(tmpdir.path())
        .env("PATH", path_env_var)
        .arg("bar")
        .assert()
        .stdout(predicates::str::contains("TODO bar"))
        .success();
}

#[test]
fn create_cli_with_tasks() {
    let tmpdir = tmpdir();
    let path_env_var = get_path_env_var();
    argc_bin()
        .current_dir(tmpdir.path())
        .env("PATH", path_env_var.clone())
        .arg("--argc-create")
        .arg("mycli")
        .args(["foo", "bar"])
        .assert()
        .success();
    let contents = std::fs::read_to_string(tmpdir.join("mycli")).unwrap();
    insta::assert_snapshot!(contents);
}

#[cfg(windows)]
#[test]
fn create_cli_with_shim() {
    use argc::Runtime;
    let tmpdir = tmpdir();
    argc_bin()
        .current_dir(tmpdir.path())
        .arg("--argc-create")
        .arg("mycli")
        .args(["foo", "bar"])
        .assert()
        .success();
    assert!(tmpdir.path().join("mycli").exists());
    match argc::NativeRuntime.bash_path() {
        Some(bash_path) => {
            let shim = std::fs::read_to_string(tmpdir.path().join("mycli.cmd")).unwrap();
            assert_eq!(
                shim,
                format!(
                    "@setlocal DisableDelayedExpansion\r\n@if not defined ARGC_MSYS_NO_PATHCONV_RESTORE set \"ARGC_MSYS_NO_PATHCONV=%MSYS_NO_PATHCONV%\"\r\n@if not defined ARGC_MSYS_NO_PATHCONV_RESTORE set \"ARGC_MSYS_NO_PATHCONV_RESTORE=1\"\r\n@set \"MSYS_NO_PATHCONV=1\"\r\n@\"{bash_path}\" \"%~dp0mycli\" %*\r\n@exit /b %ERRORLEVEL%\r\n"
                )
            );
        }
        None => {
            assert!(!tmpdir.path().join("mycli.cmd").exists());
        }
    }
}

#[cfg(windows)]
#[test]
fn create_sh_skips_shim() {
    let tmpdir = tmpdir();
    argc_bin()
        .current_dir(tmpdir.path())
        .arg("--argc-create")
        .arg("mycli.sh")
        .args(["foo"])
        .assert()
        .success();
    assert!(tmpdir.path().join("mycli.sh").exists());
    assert!(!tmpdir.path().join("mycli.sh.cmd").exists());
}

#[cfg(windows)]
#[test]
fn create_skips_existing_shim() {
    let tmpdir = tmpdir();
    let shim = tmpdir.path().join("mycli.cmd");
    std::fs::write(&shim, "existing shim").unwrap();
    argc_bin()
        .current_dir(tmpdir.path())
        .arg("--argc-create")
        .arg("mycli")
        .args(["foo"])
        .assert()
        .success();
    assert_eq!(std::fs::read_to_string(&shim).unwrap(), "existing shim");
}

#[test]
fn build_stdout() {
    let path = locate_script("examples/demo");
    argc_bin()
        .arg("--argc-build")
        .arg(path)
        .assert()
        .stdout(predicates::str::contains("# ARGC-BUILD"))
        .success();
}

#[test]
fn run_build() {
    let tmpdir = tmpdir();
    let path = tmpdir.path().join("strict.sh");
    std::fs::write(
        &path,
        r#"#!/usr/bin/env bash
set -eu

# @flag --fa
# @option --oa

main() {
    ( set -o posix ; set ) | grep ^argc_
}

eval "$(argc --argc-eval "$0" "$@")"
"#,
    )
    .unwrap();

    let outpath = tmpdir.join("strict-built.sh");
    argc_bin()
        .arg("--argc-build")
        .arg(&path)
        .arg(&outpath)
        .assert()
        .success();

    let args = ["--fa", "--oa", "oa1"].map(String::from);
    let output = run_script(&outpath, &args, &[]);
    assert!(output.contains("argc__fn=main"));
}

#[test]
fn build_preserves_empty_cli_values_before_fallbacks() {
    let script = r#"#!/usr/bin/env bash
set -eu

# @option --label=fallback
# @option --computed=`_default_label`
# @option --bound $ARGC_TEST_LABEL
# @option --many* $ARGC_TEST_LABEL
main() {
    printf '<%s>|<%s>|<%s>|<%s>\n' "$argc_label" "$argc_computed" "$argc_bound" "${argc_many[*]}"
}

_default_label() { printf dynamic; }

eval "$(argc --argc-eval "$0" "$@")"
"#;
    let (path, _, script_file) = crate::fixtures::create_argc_script(script, "empty-cli-values.sh");
    let tmpdir = tmpdir();
    let outpath = tmpdir.join("built.sh");
    argc_bin()
        .arg("--argc-build")
        .arg(&path)
        .arg(&outpath)
        .assert()
        .success();

    for (args, expected) in [
        (vec![], "<fallback>|<dynamic>|<from-env>|<from-env>\n"),
        (
            vec!["--label", "", "--computed", "", "--bound", "", "--many", ""],
            "<>|<>|<>|<>\n",
        ),
        (
            vec![
                "--label=",
                "--computed=",
                "--bound=",
                "--many=",
                "--many=keep",
            ],
            "<>|<>|<>|< keep>\n",
        ),
    ] {
        let args: Vec<String> = args.into_iter().map(String::from).collect();
        for script_path in [std::path::Path::new(&path), outpath.as_path()] {
            let output = run_script(script_path, &args, &[("ARGC_TEST_LABEL", "from-env")]);
            assert_eq!(output, expected);
        }
    }

    // An explicit empty value must count as provided for duplicate detection too.
    let args = ["--label", "", "--label", "keep"].map(String::from);
    for script_path in [std::path::Path::new(&path), outpath.as_path()] {
        let output = run_script(script_path, &args, &[("ARGC_TEST_LABEL", "from-env")]);
        assert!(
            output.contains("cannot be used multiple times"),
            "output: {output}"
        );
    }

    script_file.close().unwrap();
}

#[test]
fn build_preserves_empty_env_and_required_values() {
    let script = r#"#!/usr/bin/env bash
set -eu

# @option --req!
# @option --bound $ARGC_TEST_BOUND
# @option --fallback=dflt $ARGC_TEST_FALLBACK
# @env ARGC_TEST_TOKEN!
# @env ARGC_TEST_LEVEL=info
# @arg name! $ARGC_TEST_NAME
main() {
    printf 'req=<%s>|bound=<%s>|fallback=<%s>|token=<%s>|level=<%s>|name=<%s>\n' \
        "${argc_req:-}" "${argc_bound:-}" "${argc_fallback:-}" "$ARGC_TEST_TOKEN" "$ARGC_TEST_LEVEL" "${argc_name:-}"
}

eval "$(argc --argc-eval "$0" "$@")"
"#;
    let (path, _, script_file) = crate::fixtures::create_argc_script(script, "empty-env-values.sh");
    let tmpdir = tmpdir();
    let outpath = tmpdir.join("built.sh");
    argc_bin()
        .arg("--argc-build")
        .arg(&path)
        .arg(&outpath)
        .assert()
        .success();

    // Present but empty env vars must not trigger defaults or required errors.
    let envs = [
        ("ARGC_TEST_BOUND", ""),
        ("ARGC_TEST_FALLBACK", ""),
        ("ARGC_TEST_TOKEN", ""),
        ("ARGC_TEST_NAME", ""),
    ];
    let args = ["--req", ""].map(String::from);
    for script_path in [std::path::Path::new(&path), outpath.as_path()] {
        let output = run_script(script_path, &args, &envs);
        assert_eq!(
            output,
            "req=<>|bound=<>|fallback=<>|token=<>|level=<info>|name=<>\n"
        );
    }

    // Unset env vars still fall back to defaults.
    let args = ["--req", "value"].map(String::from);
    let envs = [("ARGC_TEST_TOKEN", "token"), ("ARGC_TEST_NAME", "env-name")];
    for script_path in [std::path::Path::new(&path), outpath.as_path()] {
        let output = run_script(script_path, &args, &envs);
        assert_eq!(
            output,
            "req=<value>|bound=<>|fallback=<dflt>|token=<token>|level=<info>|name=<env-name>\n"
        );
    }

    // Missing required params are still reported.
    for script_path in [std::path::Path::new(&path), outpath.as_path()] {
        let output = run_script(script_path, &[], &[]);
        assert!(output.contains("required"), "output: {output}");
    }

    script_file.close().unwrap();
}

#[test]
fn build_rejects_empty_bound_flag_env() {
    let script = r#"#!/usr/bin/env bash
set -eu

# @flag --fa $ARGC_TEST_FA
main() {
    printf 'fa=<%s>\n' "${argc_fa:-unset}"
}

eval "$(argc --argc-eval "$0" "$@")"
"#;
    let (path, _, script_file) = crate::fixtures::create_argc_script(script, "empty-bound-flag.sh");
    let tmpdir = tmpdir();
    let outpath = tmpdir.join("built.sh");
    argc_bin()
        .arg("--argc-build")
        .arg(&path)
        .arg(&outpath)
        .assert()
        .success();

    for script_path in [std::path::Path::new(&path), outpath.as_path()] {
        let output = run_script(script_path, &[], &[("ARGC_TEST_FA", "")]);
        assert!(output.contains("invalid value"), "output: {output}");
        assert!(output.contains("--fa"), "output: {output}");
    }

    script_file.close().unwrap();
}

#[test]
fn mangen() {
    let path = locate_script("examples/demo");
    let tmpdir = tmpdir();
    let outdir = tmpdir.to_path_buf();
    argc_bin()
        .arg("--argc-mangen")
        .arg(&path)
        .arg(&outdir)
        .assert()
        .success();
    let manpath = outdir.join("demo.1");
    let script = std::fs::read_to_string(manpath).unwrap();
    assert!(script.contains(".TH DEMO 1"));
}

#[test]
fn completions() {
    argc_bin()
        .args(["--argc-completions", "bash", "mycmd1", "mycmd2"])
        .assert()
        .stdout(predicates::str::contains(r#"argc mycmd1 mycmd2"#))
        .success();
}

#[test]
fn compgen_args() {
    let path = locate_script("examples/args");
    let path_env_var = get_path_env_var();
    argc_bin()
        .arg("--argc-compgen")
        .arg("fish")
        .arg(path)
        .args(["args", "cmd_arg_with_choice_fn", ""])
        .env("PATH", path_env_var)
        .assert()
        .stdout(predicates::str::contains("abc\ndef\nghi"))
        .success();
}

#[test]
fn compgen_options() {
    let path = locate_script("examples/options");
    let path_env_var = get_path_env_var();
    argc_bin()
        .arg("--argc-compgen")
        .arg("fish")
        .arg(path)
        .args(["args", "test1", "--cc", ""])
        .env("PATH", path_env_var)
        .assert()
        .stdout(predicates::str::contains("abc\ndef\nghi"))
        .success();
}

#[test]
fn compgen_argc() {
    let path_env_var = get_path_env_var();
    let output = argc_bin()
        .args(["--argc-compgen", "fish", "-", "argc", "--argc-"])
        .env("PATH", path_env_var)
        .output()
        .unwrap();
    let stdout = std::str::from_utf8(&output.stdout).unwrap();
    insta::assert_snapshot!(stdout);
}

#[test]
fn compgen_path_fallback() {
    let tmpdir = tmpdir();
    std::fs::write(tmpdir.path().join("alpha.txt"), "").unwrap();
    std::fs::write(tmpdir.path().join("beta.txt"), "").unwrap();
    argc_bin()
        .current_dir(tmpdir.path())
        .env("PATH", get_path_env_var())
        .args(["--argc-compgen", "bash", "-", "nonexistent-cmd-xyz", ""])
        .assert()
        .stdout(predicates::str::contains("alpha.txt"))
        .stdout(predicates::str::contains("beta.txt"))
        .success();
}

#[cfg(unix)]
#[test]
fn compgen_path_fallback_broken_symlink() {
    let tmpdir = tmpdir();
    std::fs::write(tmpdir.path().join("alpha.txt"), "").unwrap();
    std::os::unix::fs::symlink("missing.txt", tmpdir.path().join("broken.txt")).unwrap();
    argc_bin()
        .current_dir(tmpdir.path())
        .env("PATH", get_path_env_var())
        .args([
            "--argc-compgen",
            "bash",
            "-",
            "nonexistent-cmd-xyz",
            "broken",
        ])
        .assert()
        .stdout(predicates::str::contains("broken.txt"))
        .success();
}

#[test]
fn compgen_kind() {
    argc_bin()
        .args([
            "--argc-compgen",
            "fish",
            argc::COMPGEN_KIND_SYMBOL,
            "shell",
            "",
        ])
        .assert()
        .stdout(predicates::str::contains("zsh"))
        .success();
}

#[test]
fn export() {
    let path = locate_script("examples/options");
    let output = argc_bin().arg("--argc-export").arg(path).output().unwrap();
    let stdout = std::str::from_utf8(&output.stdout).unwrap();
    insta::assert_snapshot!(stdout);
}

#[test]
fn export_default_subcommand() {
    let path = locate_script("examples/default-subcommand");
    let output = argc_bin().arg("--argc-export").arg(path).output().unwrap();
    assert!(output.status.success());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["default_subcommand"], 0);
}

#[test]
fn export_to_file() {
    let path = locate_script("examples/options");
    let tmpdir = tmpdir();
    let outpath = tmpdir.join("options.json");
    argc_bin()
        .arg("--argc-export")
        .arg(&path)
        .arg(&outpath)
        .assert()
        .success();
    let content = std::fs::read_to_string(&outpath).unwrap();
    assert!(content.contains(r#""name": "options""#));
}

#[test]
fn export_to_dir() {
    let path = locate_script("examples/options");
    let tmpdir = tmpdir();
    argc_bin()
        .arg("--argc-export")
        .arg(&path)
        .arg(tmpdir.path())
        .assert()
        .success();
    let outpath = tmpdir.join("options.json");
    let content = std::fs::read_to_string(&outpath).unwrap();
    assert!(content.contains(r#""name": "options""#));
}

#[test]
fn export_to_new_dir() {
    let path = locate_script("examples/options");
    let tmpdir = tmpdir();
    let outdir = format!("{}/", tmpdir.join("output").display());
    argc_bin()
        .arg("--argc-export")
        .arg(&path)
        .arg(&outdir)
        .assert()
        .success();
    let outpath = tmpdir.join("output").join("options.json");
    let content = std::fs::read_to_string(&outpath).unwrap();
    assert!(content.contains(r#""name": "options""#));
}

#[test]
fn parallel() {
    let tmpdir = tmpdir_argcfiles();
    let path_env_var = get_path_env_var();
    let args = ["task2", "--oa", "3"];
    let start_time = Instant::now();
    let output = argc_bin()
        .current_dir(tmpdir_path(&tmpdir, "dir1"))
        .env("PATH", path_env_var)
        .args(args)
        .output()
        .unwrap();

    let end_time = Instant::now();
    let elapsed_time = end_time.duration_since(start_time);

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let text = format!(
        r###"ARGS: {args:?}

STDOUT:
{stdout}

STDERR:
{stderr}

"###
    );
    assert!(elapsed_time.as_millis() < 3999);
    insta::assert_snapshot!(text);
}

#[test]
fn script_path() {
    let tmpdir = tmpdir_argcfiles();
    argc_bin()
        .arg("--argc-script-path")
        .current_dir(tmpdir.child("dir1").path())
        .assert()
        .stdout(predicates::str::contains(
            tmpdir_path(&tmpdir, "dir1/Argcfile.sh")
                .display()
                .to_string(),
        ))
        .success();
}

#[test]
fn shell_path() {
    argc_bin()
        .arg("--argc-shell-path")
        .assert()
        .stdout(predicates::str::contains("bash"))
        .success();
}

#[test]
fn run_argcfile() {
    let tmpdir = tmpdir_argcfiles();
    let path_env_var = get_path_env_var();
    for path in SCRIPT_PATHS {
        if path.ends_with("EMPTY") {
            continue;
        }
        argc_bin()
            .current_dir(tmpdir_path(&tmpdir, path).path().parent().unwrap())
            .env("PATH", path_env_var.clone())
            .assert()
            .stdout(predicates::str::contains(path))
            .success();
    }

    argc_bin()
        .current_dir(tmpdir_path(&tmpdir, "dir1/subdir1/subdirdir1"))
        .env("PATH", path_env_var)
        .assert()
        .stdout(predicates::str::contains("dir1/subdir1/Argcfile.sh"))
        .success();
}
