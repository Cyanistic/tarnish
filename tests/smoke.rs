// Named test: CI is the only place Linux runs, and this is the only check there that
// drives the real binary (U-7). Its blind spot: anything that needs a terminal.

use std::io::Write;
use std::process::{self, Command, Stdio};

/// One piped script, and what tarnish must print and exit with.
struct Case {
    /// The lines piped into tarnish.
    script: &'static str,
    /// Built at run time where it depends on the OS: `cd /tmp; pwd` prints
    /// `/private/tmp` on macOS.
    stdout: String,
    stderr: &'static str,
    status: i32,
}

/// Pipes `script` into `CARGO_BIN_EXE_tarnish`, run in a fresh `tempfile` folder
/// with `HOME` set to it and `PATH=/usr/bin:/bin`.
fn run(script: &str) -> process::Output {
    let dir = tempfile::tempdir().expect("a temporary folder can be created");
    let mut child = Command::new(env!("CARGO_BIN_EXE_tarnish"))
        .current_dir(dir.path())
        .env("HOME", dir.path())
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
fn piped_p1_scenarios_match_bash() {
    let cases = [
        // Running a program: arguments split on blanks.
        Case {
            script: "printf [%s] a  b\n",
            stdout: "[a][b]".into(),
            stderr: "",
            status: 0,
        },
        Case {
            script: "nosuchcmd\n",
            stdout: String::new(),
            stderr: "tarnish: nosuchcmd: command not found\n",
            status: 127,
        },
        // A file without execute permission.
        Case {
            script: "touch notes.txt\n./notes.txt\n",
            stdout: String::new(),
            stderr: "tarnish: ./notes.txt: Permission denied\n",
            status: 126,
        },
        Case {
            script: "/tmp\n",
            stdout: String::new(),
            stderr: "tarnish: /tmp: is a directory\n",
            status: 126,
        },
        // tarnish reads no further than its own line, so `head` gets `payload`
        // and tarnish never runs it (FR-002).
        Case {
            script: "head -n 1\npayload\n",
            stdout: "payload\n".into(),
            stderr: "",
            status: 0,
        },
        // Quotes and backslashes (FR-005 to FR-008).
        Case {
            script: "printf '[%s]' \"two  spaces\" 'single quoted' a\"b c\"d ''\n",
            stdout: "[two  spaces][single quoted][ab cd][]".into(),
            stderr: "",
            status: 0,
        },
        // An unclosed quote runs nothing and sets 2 (FR-010).
        Case {
            script: "echo 'abc\n",
            stdout: String::new(),
            stderr: "tarnish: unclosed single quote\n",
            status: 2,
        },
        // The next line still runs.
        Case {
            script: "echo \"abc\necho next\n",
            stdout: "next\n".into(),
            stderr: "tarnish: unclosed double quote\n",
            status: 0,
        },
        Case {
            script: "echo $HOME\n",
            stdout: "$HOME\n".into(),
            stderr: "",
            status: 0,
        },
    ];
    for case in cases {
        let output = run(case.script);
        let got = (
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
            output.status.code(),
        );
        let want = (
            case.stdout.as_str().into(),
            case.stderr.into(),
            Some(case.status),
        );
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
}
