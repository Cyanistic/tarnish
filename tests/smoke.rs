// Named test: CI is the only place Linux runs, and this is the only check there that
// drives the real binary (U-7). Its blind spot: anything that needs a terminal.

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{self, Command, Stdio};

/// One piped script, and what tarnish must print and exit with.
struct Case {
    /// The lines piped into tarnish.
    script: &'static str,
    stdout: &'static str,
    stderr: &'static str,
    status: i32,
}

/// Pipes `script` into `CARGO_BIN_EXE_tarnish`, run in a fresh `tempfile` folder
/// with `HOME` set to it and `PATH=/usr/bin:/bin`.
fn run(script: &str) -> process::Output {
    let dir = tempfile::tempdir().expect("a temporary folder can be created");
    run_in(dir.path(), script)
}

/// `run` in a folder the caller made, for a check that needs to know its path.
fn run_in(dir: &Path, script: &str) -> process::Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_tarnish"))
        .current_dir(dir)
        .env("HOME", dir)
        .env("PATH", "/usr/bin:/bin")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("tarnish starts");
    child
        .stdin
        .take()
        .expect("stdin is piped")
        .write_all(script.as_bytes())
        .expect("the script fits in the pipe");
    child.wait_with_output().expect("tarnish ends")
}

#[test]
fn piped_p1_scenarios() {
    let cases = [
        // Running a program: arguments split on blanks.
        Case {
            script: "printf [%s] a  b\n",
            stdout: "[a][b]",
            stderr: "",
            status: 0,
        },
        Case {
            script: "nosuchcmd\n",
            stdout: "",
            stderr: "tarnish: nosuchcmd: command not found\n",
            status: 127,
        },
        // A file without execute permission.
        Case {
            script: "touch notes.txt\n./notes.txt\n",
            stdout: "",
            stderr: "tarnish: ./notes.txt: Permission denied\n",
            status: 126,
        },
        Case {
            script: "/tmp\n",
            stdout: "",
            stderr: "tarnish: /tmp: is a directory\n",
            status: 126,
        },
        // A script without `#!` runs with `sh`, as POSIX requires (FR-032). macOS's C
        // library falls back to `sh` on its own, so only Linux shows tarnish doing it.
        Case {
            script: "sh -c \"echo echo hi > hello && chmod +x hello\"\n./hello\n",
            stdout: "hi\n",
            stderr: "",
            status: 0,
        },
        // tarnish reads no further than its own line, so `head` gets `payload`
        // and tarnish never runs it (FR-002).
        Case {
            script: "head -n 1\npayload\n",
            stdout: "payload\n",
            stderr: "",
            status: 0,
        },
        // Quotes and backslashes (FR-005 to FR-008).
        Case {
            script: "printf '[%s]' \"two  spaces\" 'single quoted' a\"b c\"d ''\n",
            stdout: "[two  spaces][single quoted][ab cd][]",
            stderr: "",
            status: 0,
        },
        // An unclosed quote runs nothing and sets 2 (FR-010).
        Case {
            script: "echo 'abc\n",
            stdout: "",
            stderr: "tarnish: unclosed single quote\n",
            status: 2,
        },
        // From a pipe, tarnish stops there, as POSIX requires of a script (FR-002).
        Case {
            script: "echo \"abc\necho next\n",
            stdout: "",
            stderr: "tarnish: unclosed double quote\n",
            status: 2,
        },
        Case {
            script: "echo $HOME\n",
            stdout: "$HOME\n",
            stderr: "",
            status: 0,
        },
        // A bare `exit` ends with the last status, and nothing after it runs (FR-021).
        Case {
            script: "false\nexit\necho after\n",
            stdout: "",
            stderr: "",
            status: 1,
        },
        // A bad `exit` argument sets 2, and piped input ends there (FR-022)...
        Case {
            script: "exit abc\necho next\n",
            stdout: "",
            stderr: "tarnish: exit: abc: numeric argument required\n",
            status: 2,
        },
        // ...and so do more arguments than one, with 1.
        Case {
            script: "exit 1 2\necho next\n",
            stdout: "",
            stderr: "tarnish: exit: too many arguments\n",
            status: 1,
        },
        // A failed `cd` leaves the folder where it was (FR-019).
        Case {
            script: "cd /usr\ncd /nope\npwd\nfalse\n",
            stdout: "/usr\n",
            stderr: "tarnish: cd: /nope: No such file or directory\n",
            status: 1,
        },
        // `~` is plain text, so `cd` looks for a folder named `~` (P2).
        Case {
            script: "cd ~\n",
            stdout: "",
            stderr: "tarnish: cd: ~: No such file or directory\n",
            status: 1,
        },
    ];
    for case in cases {
        let output = run(case.script);
        let got = (
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
            output.status.code(),
        );
        let want = (case.stdout.into(), case.stderr.into(), Some(case.status));
        assert_eq!(got, want, "script: {:?}", case.script);
    }

    // `|` is plain text, so `ls` gets `|` and `wc` as arguments and reports both
    // missing (FR-009, P2). GNU and macOS `ls` word that differently, so what
    // tarnish must print is whatever `ls` prints when run with them directly.
    let dir = tempfile::tempdir().expect("a temporary folder can be created");
    let direct = Command::new("ls")
        .args(["|", "wc"])
        .current_dir(dir.path())
        .env("PATH", "/usr/bin:/bin")
        .output()
        .expect("ls starts");
    let piped = run("ls | wc\n");
    let text = |output: &process::Output| {
        (
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
            output.status.code(),
        )
    };
    assert_eq!(text(&piped), text(&direct), "script: \"ls | wc\"");

    // `pwd` prints the path as the OS reports it, so `/tmp` is `/private/tmp` on
    // macOS, and a bare `cd` goes to `HOME`, which is a fresh folder whose path is
    // only known once it exists (FR-018, FR-020, FR-021).
    let home = tempfile::tempdir().expect("a temporary folder can be created");
    let script = "cd /tmp\npwd\ncd\npwd\nexit 3\necho after\n";
    let canonical = |path: &Path| {
        fs::canonicalize(path)
            .expect("the folder exists")
            .display()
            .to_string()
    };
    let want = (
        format!(
            "{}\n{}\n",
            canonical(Path::new("/tmp")),
            canonical(home.path())
        ),
        String::new(),
        Some(3),
    );
    assert_eq!(
        text(&run_in(home.path(), script)),
        want,
        "script: {script:?}"
    );
}
