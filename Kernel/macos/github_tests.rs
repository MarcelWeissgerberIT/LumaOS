//! No GitHub connections. All repositories are private, local and disposable.
//! Run the Git subprocess suite separately from the launcher's crash tests.
//! In parallel, a child can briefly inherit a flock across fork/exec while
//! those tests close and immediately reacquire a simulated crashed session.
//!   launcher-tests --include-ignored github::tests --skip local_transfer
use super::*;

fn write_git(repo: &Repo, args: &[&str], bytes: &[u8]) -> String {
    let mut child = repo
        .command(None)
        .env("GIT_AUTHOR_NAME", "Luma Test")
        .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
        .env("GIT_COMMITTER_NAME", "Luma Test")
        .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
        .args(args)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(bytes).unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(result.status.success(), "{}", args[0]);
    String::from_utf8(result.stdout).unwrap().trim_end().into()
}

fn commit(repo: &Repo, parent: Option<&str>, files: &[(&str, &str, &[u8])]) -> String {
    let mut tree = Vec::new();
    for (mode, name, data) in files {
        let id = write_git(repo, &["hash-object", "-w", "--stdin"], data);
        write!(tree, "{mode} blob {id}\t{name}\0").unwrap();
    }
    let tree = write_git(repo, &["mktree", "-z"], &tree);
    let mut cmd = vec!["commit-tree", &tree];
    if let Some(base) = parent {
        cmd.extend(["-p", base]);
    }
    let head = write_git(repo, &cmd, b"Local change\n");
    repo.git(&["update-ref", MAIN, &head], 0).unwrap();
    head
}

fn bundle(repo: &Repo, base: Option<&str>) -> PathBuf {
    let path = repo.tmp.0.join("Repo1.bundle");
    let mut args = vec!["bundle", "create", path.to_str().unwrap(), MAIN, "HEAD"];
    let exclude;
    if let Some(hash) = base {
        exclude = format!("^{hash}");
        args.push(&exclude);
    }
    repo.git(&args, 0).unwrap();
    path
}

#[test]
fn github_uses_only_https_and_keychain() {
    let repo = Repo {
        tmp: Temp::create().unwrap(),
    };
    let remote = Remote::github("Example/project").unwrap();
    // Inspect the child specification without launching any network helper.
    let cmd = repo.command(Some(&remote));
    let vars: std::collections::BTreeMap<_, _> = cmd
        .get_envs()
        .map(|(k, v)| (k.to_str().unwrap(), v.unwrap().to_str().unwrap()))
        .collect();
    assert_eq!(vars["GIT_ALLOW_PROTOCOL"], "https");
    assert_eq!(vars["GIT_TERMINAL_PROMPT"], "0");
    assert_eq!(vars["GIT_CONFIG_GLOBAL"], "/dev/null");
    assert_eq!(vars["GIT_CONFIG_NOSYSTEM"], "1");
    let args: Vec<_> = cmd.get_args().map(|v| v.to_str().unwrap()).collect();
    assert!(args.contains(&"http.followRedirects=false"));
    assert!(args.contains(&"http.sslVerify=true"));
    assert!(args.contains(&"credential.helper=osxkeychain"));
    assert!(!repo
        .command(None)
        .get_args()
        .any(|arg| arg == "credential.helper=osxkeychain"));
}

#[test]
fn repository_and_filename_rules() {
    assert_eq!(
        Remote::github("My-Team/hello.rs").unwrap().url().unwrap(),
        "https://github.com/My-Team/hello.rs.git"
    );
    for invalid in [
        "./test",
        "../x",
        "a/..",
        "/a",
        "--local/x",
        "a/repo.git",
        "user@git/a",
        "https://example.net/repo",
        "a/b/c",
        "a/b\n",
        "a/filename#ref",
        "a:b/x",
    ] {
        assert!(Remote::github(invalid).is_err(), "{invalid}");
    }
    for ok in [
        "Repo1.bundle",
        "Repo32.bundle",
        "R1-2.bundle",
        "R41-32.bundle",
    ] {
        assert!(bundle_name(ok));
    }
    for bad in [
        "Repo0.bundle",
        "Repo33.bundle",
        "R42-1.bundle",
        "Repo01.bundle",
        "repo1.bundle",
        "R+1-1.bundle",
        "Repo1.bundle/x",
        "other.md",
        "--network",
    ] {
        assert!(!bundle_name(bad));
    }
}

#[test]
#[ignore = "run Git subprocess suite separately from update crash tests"]
fn local_empty_remote_then_incremental_and_stale_push() {
    let server = Repo::new().unwrap();
    server
        .git(&["config", "uploadpack.allowFilter", "true"], 0)
        .unwrap();
    let remote = Remote::Local(server.tmp.0.clone());
    let work = Repo::new().unwrap();
    let text = "Café\r\n\t你好\n".as_bytes();
    let base = commit(
        &work,
        None,
        &[
            ("100644", "Luma.md", text),
            ("100644", "app.rs", b"fn main(){}\n"),
        ],
    );
    let first = bundle(&work, None);
    Repo::new().unwrap().push(&remote, &first).unwrap();
    let image = Repo::new().unwrap().pull(&remote).unwrap();
    let mut expected = vec![0u8; 64 + 2 * STRIDE];
    expected[..8].copy_from_slice(b"LUMAPJ01");
    expected[8] = 2;
    expected[16..36].copy_from_slice(&oid(&base).unwrap());
    for (offset, name, content) in [
        (64usize, "Luma.md", text),
        (64 + STRIDE, "app.rs", b"fn main(){}\n"),
    ] {
        expected[offset + 16] = content.len() as u8;
        expected[offset + 32..offset + 32 + name.len()].copy_from_slice(name.as_bytes());
        expected[offset + 128..offset + 128 + content.len()].copy_from_slice(content);
    }
    assert_eq!(image, expected);
    let latest = commit(&work, Some(&base), &[("100644", "new.md", b"Next version")]);
    let next = bundle(&work, Some(&base));
    Repo::new().unwrap().push(&remote, &next).unwrap();
    let latest = commit(
        &work,
        Some(&latest),
        &[("100644", "new.md", b"Final version")],
    );
    let next = bundle(&work, Some(&base));
    Repo::new().unwrap().push(&remote, &next).unwrap();
    let latest_dir = Repo::new().unwrap().pull(&remote).unwrap();
    assert_eq!(latest_dir[16..36], oid(&latest).unwrap());
    assert_eq!(&latest_dir[192..205], b"Final version");
    commit(&work, Some(&base), &[("100644", "side.md", b"Side branch")]);
    let fork = bundle(&work, Some(&base));
    let err = Repo::new().unwrap().push(&remote, &fork).unwrap_err();
    assert!(err.to_string().contains("Divergent"), "{err}");
    assert_eq!(Repo::new().unwrap().pull(&remote).unwrap(), latest_dir);
}

#[test]
#[ignore = "run Git subprocess suite separately from update crash tests"]
fn malformed_or_unrelated_bundle_fails() {
    let server = Repo::new().unwrap();
    server
        .git(&["config", "uploadpack.allowFilter", "true"], 0)
        .unwrap();
    let remote = Remote::Local(server.tmp.0.clone());
    let work = Repo::new().unwrap();
    let base = commit(&work, None, &[("100644", "test.md", b"one")]);
    commit(&work, Some(&base), &[("100644", "test.md", b"two")]);
    let path = bundle(&work, Some(&base));
    assert!(Repo::new().unwrap().push(&remote, &path).is_err());
    let path = bundle(&work, None);
    let mut data = fs::read(&path).unwrap();
    data.pop();
    fs::write(&path, data).unwrap();
    assert!(Repo::new().unwrap().push(&remote, &path).is_err());
    assert!(server.git(&["show-ref", "--verify", MAIN], 100).is_err());
}

#[test]
#[ignore = "run Git subprocess suite separately from update crash tests"]
fn unsupported_trees_are_rejected_in_both_directions() {
    let server = Repo::new().unwrap();
    server
        .git(&["config", "uploadpack.allowFilter", "true"], 0)
        .unwrap();
    let remote = Remote::Local(server.tmp.0.clone());
    let no_files: &[(&str, &str, &[u8])] = &[];
    let long = [b'a'; 4097];
    let many: Vec<_> = ["a", "b", "c", "d", "e", "f", "g", "h", "i"]
        .iter()
        .map(|&name| ("100644", name, &b""[..]))
        .collect();
    for files in [
        no_files,
        &[("120000", "link", b"target")],
        &[("100755", "exec", b"contents")],
        &[("100644", "script.md", b"bad\0text")],
        &[("100644", "invalid.md", b"\xff")],
        &[
            ("100644", "Luma.md", b"ok"),
            ("100644", "luma.md", b"case collision"),
        ],
        &[("100644", ".hidden", b"text")],
        &[("100644", "trailing.", b"text")],
        &[("100644", "del", b"a\x7fb")],
        &[("100644", "ctrl", "\u{80}\u{9f}".as_bytes())],
        &[("100644", "1234567890123456", b"text")],
        &[("100644", "large.md", &long)],
        &many,
    ] {
        let work = Repo::new().unwrap();
        work.git(&["config", "uploadpack.allowFilter", "true"], 0)
            .unwrap();
        commit(&work, None, files);
        assert!(Repo::new()
            .unwrap()
            .pull(&Remote::Local(work.tmp.0.clone()))
            .is_err());
        let file = bundle(&work, None);
        assert!(Repo::new().unwrap().push(&remote, &file).is_err());
        assert!(server.git(&["show-ref", "--verify", MAIN], 100).is_err());
    }
    let max = commit(
        &server,
        None,
        &[("100644", "123456789012345", &long[..4096])],
    );
    assert_eq!(server.snapshot(&max).unwrap().len(), 64 + STRIDE);
}

// Explicit local integration harness for a disposable copy of LumaOS.app.
// The production launcher cannot accept a path or a custom Git endpoint.
#[test]
#[ignore = "requires a private guest disk and an interactive terminal"]
fn local_transfer() {
    let get = |key| env::var(key).expect(key);
    let path = PathBuf::from(get("LUMA_TEST_GIT_DIR"))
        .canonicalize()
        .unwrap();
    assert!(path.join("HEAD").is_file() && path.join("objects").is_dir());
    let kernel = PathBuf::from(get("LUMA_TEST_KERNEL"))
        .canonicalize()
        .unwrap();
    transfer(
        &kernel,
        &Remote::Local(path),
        &get("LUMA_TEST_GIT_OP"),
        &get("LUMA_TEST_GIT_NAME"),
    )
    .unwrap();
}
