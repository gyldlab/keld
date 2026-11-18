//! Shallow-clone / update competitor trees from `competitors.lock.toml`.
//!
//! Not a Cargo member. Compile with:
//! `rustc --edition=2024 -D warnings tools/competitors_sync.rs`
//!
//! Usage:
//!   competitors-sync [--dry-run] [--force] [`REPO_ROOT`]
//!
//! Paths are gitignored; this tool never stages into the Keld repo.
//! Error text states the fix. Codes are not `KELD-*` (same as `ci_hygiene.rs`)
//! so this standalone tool does not collide with the product error registry.

use std::env;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, ExitCode};

#[derive(Clone, Debug, PartialEq, Eq)]
enum Kind {
    Competitor,
    MigrationOracle,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Repo {
    name: String,
    kind: Kind,
    url: String,
    branch: String,
    sha: Option<String>,
    path_override: Option<String>,
}

fn main() -> ExitCode {
    let mut args: Vec<String> = env::args().skip(1).collect();
    let dry_run = args.iter().any(|a| a == "--dry-run");
    let force = args.iter().any(|a| a == "--force");
    args.retain(|a| a != "--dry-run" && a != "--force");
    let root = args
        .first()
        .map_or_else(|| PathBuf::from("."), PathBuf::from);

    match run(&root, dry_run, force) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("competitors-sync: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(root: &Path, dry_run: bool, force: bool) -> Result<(), String> {
    let lock_path = root.join("competitors.lock.toml");
    let text = fs::read_to_string(&lock_path).map_err(|error| {
        format!(
            "missing `{}`: {error}. Restore competitors.lock.toml from git.",
            lock_path.display()
        )
    })?;
    let repos = parse_lockfile(&text)?;
    if repos.is_empty() {
        return Err(
            "competitors.lock.toml has no [[repo]] entries. Add at least one [[repo]] table."
                .into(),
        );
    }

    for repo in &repos {
        let dest = resolve_path(root, repo)?;
        if dry_run {
            println!(
                "would sync {} ({:?}) → {} [branch={}{}]",
                repo.name,
                repo.kind,
                dest.display(),
                repo.branch,
                repo.sha
                    .as_ref()
                    .map(|s| format!(" sha={s}"))
                    .unwrap_or_default()
            );
            continue;
        }
        sync_one(root, repo, &dest, force)?;
    }
    if dry_run {
        println!("competitors-sync: dry-run ok ({} repos)", repos.len());
    } else {
        println!("competitors-sync: ok ({} repos)", repos.len());
    }
    Ok(())
}

/// Resolve clone destination and refuse anything outside `competitors/`.
fn resolve_path(root: &Path, repo: &Repo) -> Result<PathBuf, String> {
    validate_repo_name(&repo.name)?;
    let competitors = root.join("competitors");
    let dest = if let Some(rel) = &repo.path_override {
        validate_path_override(rel)?;
        root.join(rel)
    } else {
        match repo.kind {
            Kind::Competitor => competitors.join(&repo.name),
            Kind::MigrationOracle => competitors.join("migration").join(&repo.name),
        }
    };
    ensure_under_competitors(root, &dest)?;
    Ok(dest)
}

fn validate_repo_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err(
            "repo `name` is empty. Set name to a single path segment (no `/`, `\\`, `.`, or `..`)."
                .into(),
        );
    }
    if name == "." || name == ".." {
        return Err(format!(
            "repo `name` `{name}` is not allowed. Use a single path segment under competitors/."
        ));
    }
    if name.contains('/') || name.contains('\\') {
        return Err(format!(
            "repo `name` `{name}` must be a single path segment (no separators). Put nested paths in `path` only if they stay under competitors/."
        ));
    }
    Ok(())
}

fn validate_path_override(rel: &str) -> Result<(), String> {
    let path = Path::new(rel);
    if path.is_absolute() {
        return Err(format!(
            "path `{rel}` is absolute. Use a repo-relative path under competitors/."
        ));
    }
    for component in path.components() {
        match component {
            Component::Normal(_) => {}
            Component::CurDir | Component::ParentDir => {
                return Err(format!(
                    "path `{rel}` contains `.` or `..`. Use a normalized relative path under competitors/."
                ));
            }
            Component::RootDir | Component::Prefix(_) => {
                return Err(format!(
                    "path `{rel}` is not a relative path under competitors/."
                ));
            }
        }
    }
    Ok(())
}

fn ensure_under_competitors(root: &Path, dest: &Path) -> Result<(), String> {
    let competitors = normalize_lexically(&root.join("competitors"));
    let dest_norm = normalize_lexically(dest);
    if !dest_norm.starts_with(&competitors) {
        return Err(format!(
            "destination `{}` escapes competitors/. Keep `name` / `path` under competitors/.",
            dest.display()
        ));
    }
    if dest_norm == competitors {
        return Err(format!(
            "destination `{}` is the competitors/ root, not a repo checkout. Set `name` or a nested `path`.",
            dest.display()
        ));
    }
    // Lexical containment alone does not constrain an existing symlink or
    // Windows junction. Git reset --hard must never target a different tree.
    refuse_link_or_reparse(&competitors)?;
    let relative = dest_norm.strip_prefix(&competitors).map_err(|_| {
        format!(
            "destination `{}` escapes competitors/. Keep the checkout under competitors/.",
            dest.display()
        )
    })?;
    let mut current = competitors;
    for component in relative.components() {
        current.push(component.as_os_str());
        refuse_link_or_reparse(&current)?;
    }
    // A .git symlink can redirect Git even when the checkout directory is real.
    refuse_link_or_reparse(&dest_norm.join(".git"))?;
    Ok(())
}

fn refuse_link_or_reparse(path: &Path) -> Result<(), String> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            return Err(format!(
                "cannot inspect `{}`: {error}. Fix the checkout path before syncing.",
                path.display()
            ));
        }
    };
    let is_link = metadata.file_type().is_symlink();
    #[cfg(windows)]
    let is_link = {
        use std::os::windows::fs::MetadataExt;
        // Junctions and other reparse points are not all Rust symlinks.
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        is_link || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    };
    if is_link {
        return Err(format!(
            "checkout path `{}` contains a symlink or reparse point. Use a real directory under competitors/.",
            path.display()
        ));
    }
    Ok(())
}

fn normalize_lexically(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn sync_one(root: &Path, repo: &Repo, dest: &Path, force: bool) -> Result<(), String> {
    ensure_under_competitors(root, dest)?;
    if dest.join(".git").is_dir() {
        update_existing(repo, dest, force)
    } else if dest.exists() {
        Err(format!(
            "`{}` exists but is not a git checkout; remove or convert it, then re-run.",
            dest.display()
        ))
    } else {
        clone_new(root, repo, dest)
    }
}

fn clone_new(root: &Path, repo: &Repo, dest: &Path) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            format!(
                "cannot create `{}`: {error}. Fix permissions or free disk space, then re-run.",
                parent.display()
            )
        })?;
    }
    // The missing parent has now been created. Check it again before Git runs.
    ensure_under_competitors(root, dest)?;
    let mut cmd = Command::new("git");
    cmd.args(["clone", "--depth", "1", "--branch", &repo.branch, &repo.url]);
    cmd.arg(dest);
    run_git(&mut cmd, &format!("clone {}", repo.name))?;
    if let Some(sha) = &repo.sha {
        // Fresh clone is clean; force is irrelevant.
        fetch_reset_sha(dest, sha, true)?;
    }
    println!(
        "competitors-sync: cloned {} → {}",
        repo.name,
        dest.display()
    );
    Ok(())
}

fn update_existing(repo: &Repo, dest: &Path, force: bool) -> Result<(), String> {
    refuse_dirty_unless_force(dest, force)?;
    if let Some(sha) = &repo.sha {
        fetch_reset_sha(dest, sha, force)?;
    } else {
        let mut fetch = Command::new("git");
        fetch.current_dir(dest);
        fetch.args(["fetch", "--depth", "1", "--", "origin", &repo.branch]);
        run_git(&mut fetch, &format!("fetch {}", repo.name))?;

        let mut reset = Command::new("git");
        reset.current_dir(dest);
        reset.args(["reset", "--hard", &format!("origin/{}", repo.branch)]);
        // After shallow fetch of a branch, FETCH_HEAD / origin/<branch> may need
        // the remote-tracking ref; fall back to FETCH_HEAD.
        if run_git(&mut reset, &format!("reset {}", repo.name)).is_err() {
            let mut reset_fh = Command::new("git");
            reset_fh.current_dir(dest);
            reset_fh.args(["reset", "--hard", "FETCH_HEAD"]);
            run_git(&mut reset_fh, &format!("reset FETCH_HEAD {}", repo.name))?;
        }
    }
    println!(
        "competitors-sync: updated {} @ {}",
        repo.name,
        dest.display()
    );
    Ok(())
}

fn refuse_dirty_unless_force(dest: &Path, force: bool) -> Result<(), String> {
    if force || !is_dirty(dest)? {
        return Ok(());
    }
    Err(format!(
        "`{}` has local modifications; re-run with --force to discard them, or commit/stash inside that checkout first.",
        dest.display()
    ))
}

fn is_dirty(dest: &Path) -> Result<bool, String> {
    let mut status = Command::new("git");
    status.current_dir(dest);
    status.args(["status", "--porcelain"]);
    let output = status.output().map_err(|error| {
        format!(
            "status {}: failed to spawn git: {error}. Install git and retry.",
            dest.display()
        )
    })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "status {}: git failed ({}). {stderr}",
            dest.display(),
            output.status
        ));
    }
    Ok(!output.stdout.is_empty())
}

fn fetch_reset_sha(dest: &Path, sha: &str, force: bool) -> Result<(), String> {
    refuse_dirty_unless_force(dest, force)?;
    let mut fetch = Command::new("git");
    fetch.current_dir(dest);
    fetch.args(["fetch", "--depth", "1", "--", "origin", sha]);
    run_git(&mut fetch, &format!("fetch sha {sha}"))?;
    let mut reset = Command::new("git");
    reset.current_dir(dest);
    reset.args(["reset", "--hard", "FETCH_HEAD"]);
    run_git(&mut reset, &format!("reset sha {sha}"))
}

fn run_git(cmd: &mut Command, label: &str) -> Result<(), String> {
    let output = cmd.output().map_err(|error| {
        format!("{label}: failed to spawn git: {error}. Install git and retry.")
    })?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    Err(format!(
        "{label}: git failed ({}).\n{stderr}{stdout}",
        output.status
    ))
}

/// Minimal TOML subset parser for `[[repo]]` tables with string keys we care about.
fn parse_lockfile(text: &str) -> Result<Vec<Repo>, String> {
    let mut repos = Vec::new();
    let mut current: Option<PartialRepo> = None;

    for (line_no, raw) in text.lines().enumerate() {
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if line == "[[repo]]" {
            if let Some(partial) = current.take() {
                repos.push(partial.finish(line_no)?);
            }
            current = Some(PartialRepo::default());
            continue;
        }
        let Some(partial) = current.as_mut() else {
            return Err(format!(
                "line {}: unexpected content outside [[repo]] — only [[repo]] tables are supported.",
                line_no + 1
            ));
        };
        let (key, value) = split_kv(line, line_no + 1)?;
        match key {
            "name" => partial.name = Some(unquote(value, line_no + 1)?),
            "kind" => {
                partial.kind = Some(match unquote(value, line_no + 1)?.as_str() {
                    "competitor" => Kind::Competitor,
                    "migration-oracle" => Kind::MigrationOracle,
                    other => {
                        return Err(format!(
                            "line {}: unknown kind `{other}` (use competitor or migration-oracle).",
                            line_no + 1
                        ));
                    }
                });
            }
            "url" => partial.url = Some(unquote(value, line_no + 1)?),
            "branch" => partial.branch = Some(unquote(value, line_no + 1)?),
            "sha" => partial.sha = Some(unquote(value, line_no + 1)?),
            "path" => partial.path_override = Some(unquote(value, line_no + 1)?),
            other => {
                return Err(format!(
                    "line {}: unknown key `{other}` in [[repo]].",
                    line_no + 1
                ));
            }
        }
    }
    if let Some(partial) = current.take() {
        repos.push(partial.finish(text.lines().count())?);
    }
    Ok(repos)
}

#[derive(Default)]
struct PartialRepo {
    name: Option<String>,
    kind: Option<Kind>,
    url: Option<String>,
    branch: Option<String>,
    sha: Option<String>,
    path_override: Option<String>,
}

impl PartialRepo {
    fn finish(self, context_line: usize) -> Result<Repo, String> {
        Ok(Repo {
            name: self.name.ok_or_else(|| {
                format!("[[repo]] near line {context_line}: missing required `name`.")
            })?,
            kind: self.kind.ok_or_else(|| {
                format!("[[repo]] near line {context_line}: missing required `kind`.")
            })?,
            url: self.url.ok_or_else(|| {
                format!("[[repo]] near line {context_line}: missing required `url`.")
            })?,
            branch: self.branch.ok_or_else(|| {
                format!("[[repo]] near line {context_line}: missing required `branch`.")
            })?,
            sha: self.sha,
            path_override: self.path_override,
        })
    }
}

fn strip_comment(line: &str) -> &str {
    let mut in_string = false;
    for (idx, ch) in line.char_indices() {
        match ch {
            '"' => in_string = !in_string,
            '#' if !in_string => return &line[..idx],
            _ => {}
        }
    }
    line
}

fn split_kv(line: &str, line_no: usize) -> Result<(&str, &str), String> {
    let Some((key, value)) = line.split_once('=') else {
        return Err(format!("line {line_no}: expected `key = \"value\"`."));
    };
    Ok((key.trim(), value.trim()))
}

fn unquote(value: &str, line_no: usize) -> Result<String, String> {
    let value = value.trim();
    if value.len() >= 2 && value.starts_with('"') && value.ends_with('"') {
        return Ok(value[1..value.len() - 1].to_string());
    }
    Err(format!(
        "line {line_no}: expected a double-quoted string, got `{value}`."
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Quote a path for the shell Git uses to launch its upload-pack command.
    // Git for Windows uses forward-slash paths with the same POSIX quoting.
    fn shell_quote_path(path: &Path) -> String {
        let path = path.to_str().expect("test marker path must be UTF-8");
        #[cfg(windows)]
        let path = path.replace('\\', "/");
        #[cfg(not(windows))]
        let path = path.to_owned();
        format!("'{}'", path.replace('\'', "'\\''"))
    }

    // Exercise real Git's option parser and local transport, not a command mock.
    fn check_fetch_reference_is_data(pinned: bool) {
        struct TempDir(PathBuf);
        impl Drop for TempDir {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let temp = TempDir(env::temp_dir().join(format!(
            "keld-fetch-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        )));
        fs::create_dir_all(&temp.0).expect("temp directory");
        let git = |dir: &Path, args: &[&str]| {
            let output = Command::new("git")
                .current_dir(dir)
                .args(args)
                .output()
                .expect("git installed");
            assert!(output.status.success(), "{args:?}: {output:?}");
            String::from_utf8(output.stdout).expect("git output")
        };
        let origin = temp.0.join("origin");
        let dest = temp.0.join("checkout");
        fs::create_dir(&origin).expect("origin directory");
        fs::create_dir(&dest).expect("checkout directory");
        git(&origin, &["init", "--initial-branch=main"]);
        git(&origin, &["config", "maintenance.auto", "false"]);
        git(
            &origin,
            &[
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.invalid",
                "commit",
                "--allow-empty",
                "-m",
                "fixture",
            ],
        );
        let sha = git(&origin, &["rev-parse", "HEAD"]).trim().to_string();
        git(&dest, &["init"]);
        git(&dest, &["config", "maintenance.auto", "false"]);
        git(
            &dest,
            &["remote", "add", "origin", origin.to_str().expect("path")],
        );
        let mut repo = sample_repos().remove(0);
        let marker = temp.0.join("upload-pack-executed");
        let malicious = format!(
            "--upload-pack=git --version > {}",
            shell_quote_path(&marker)
        );
        // Prove this exact Git transport and shell quoting can execute the
        // harmless marker command. Otherwise the rejection test could pass
        // because its negative oracle is incapable of seeing execution.
        let positive = Command::new("git")
            .current_dir(&dest)
            .args(["fetch", "--depth", "1", &malicious, "origin", "main"])
            .output()
            .expect("Git must run the positive-control probe");
        assert!(
            marker.is_file(),
            "positive upload-pack probe did not create marker: {positive:?}"
        );
        fs::remove_file(&marker).expect("clear positive-control marker");

        let result = if pinned {
            fetch_reset_sha(&dest, &malicious, true)
        } else {
            repo.branch = malicious;
            update_existing(&repo, &dest, true)
        };
        assert!(result.is_err(), "invalid reference must fail");
        assert!(
            !marker.exists(),
            "reference executed the upload-pack command"
        );

        // Both legitimate paths must still fetch and reset to the upstream commit.
        if pinned {
            fetch_reset_sha(&dest, &sha, true).expect("pinned fetch");
        } else {
            repo.branch = "main".into();
            update_existing(&repo, &dest, true).expect("branch fetch");
        }
        assert_eq!(git(&dest, &["rev-parse", "HEAD"]).trim(), sha);
    }

    #[test]
    fn pinned_fetch_does_not_execute_reference() {
        check_fetch_reference_is_data(true);
    }

    #[test]
    fn branch_fetch_does_not_execute_reference() {
        check_fetch_reference_is_data(false);
    }

    #[cfg(any(unix, windows))]
    #[test]
    fn linked_checkout_cannot_reset_an_unrelated_clean_repository() {
        struct TempDir(PathBuf);
        impl Drop for TempDir {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let temp = TempDir(env::temp_dir().join(format!(
            "keld-competitors-link-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        )));
        let origin = temp.0.join("origin");
        let victim = temp.0.join("unrelated-clean-checkout");
        let root = temp.0.join("keld");
        let competitors = root.join("competitors");
        fs::create_dir_all(&origin).expect("origin");
        fs::create_dir_all(&victim).expect("victim");
        fs::create_dir_all(&competitors).expect("competitors");
        let git = |dir: &Path, args: &[&str]| -> String {
            let output = Command::new("git")
                .current_dir(dir)
                .args(args)
                .output()
                .expect("git installed");
            assert!(output.status.success(), "{args:?}: {output:?}");
            String::from_utf8(output.stdout).expect("git output")
        };
        git(&origin, &["init", "--initial-branch=main"]);
        git(&origin, &["config", "maintenance.auto", "false"]);
        git(
            &origin,
            &[
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.invalid",
                "commit",
                "--allow-empty",
                "-m",
                "origin",
            ],
        );
        let origin_sha = git(&origin, &["rev-parse", "HEAD"]);
        git(&victim, &["init", "--initial-branch=main"]);
        git(&victim, &["config", "maintenance.auto", "false"]);
        fs::write(victim.join("keep-me"), b"original clean repository").expect("victim marker");
        git(&victim, &["add", "keep-me"]);
        git(
            &victim,
            &[
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.invalid",
                "commit",
                "-m",
                "unrelated",
            ],
        );
        let victim_sha = git(&victim, &["rev-parse", "HEAD"]);
        assert_ne!(origin_sha, victim_sha);
        git(
            &victim,
            &[
                "remote",
                "add",
                "origin",
                origin.to_str().expect("origin UTF-8"),
            ],
        );
        let link = competitors.join("target");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&victim, &link).expect("checkout symlink");
        #[cfg(windows)]
        {
            let cmd = format!("mklink /J \"{}\" \"{}\"", link.display(), victim.display());
            let output = Command::new("cmd")
                .args(["/C", &cmd])
                .output()
                .expect("mklink");
            assert!(output.status.success(), "mklink: {output:?}");
        }
        let lockfile = format!(
            "[[repo]]\nname = \"target\"\nkind = \"competitor\"\nurl = \"{}\"\nbranch = \"main\"\n",
            origin.display()
        );
        fs::write(root.join("competitors.lock.toml"), lockfile).expect("lockfile");

        let error = run(&root, false, false).expect_err("must not follow the checkout link");
        assert!(
            error.contains("symlink") || error.contains("reparse"),
            "expected link-specific refusal: {error}"
        );
        assert_eq!(git(&victim, &["rev-parse", "HEAD"]), victim_sha);
        assert!(victim.join("keep-me").is_file());
    }

    #[cfg(any(unix, windows))]
    #[test]
    fn linked_git_metadata_directory_is_refused() {
        struct TempDir(PathBuf);
        impl Drop for TempDir {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let temp = TempDir(env::temp_dir().join(format!(
            "keld-git-dir-link-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        )));
        let root = temp.0.join("keld");
        let dest = root.join("competitors/target");
        let unrelated_git = temp.0.join("unrelated-git");
        fs::create_dir_all(&dest).expect("checkout directory");
        fs::create_dir_all(&unrelated_git).expect("unrelated metadata directory");
        let link = dest.join(".git");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&unrelated_git, &link).expect("git symlink");
        #[cfg(windows)]
        {
            let cmd = format!(
                "mklink /J \"{}\" \"{}\"",
                link.display(),
                unrelated_git.display()
            );
            let output = Command::new("cmd")
                .args(["/C", &cmd])
                .output()
                .expect("mklink");
            assert!(output.status.success(), "mklink: {output:?}");
        }
        let mut repo = sample_repos().remove(0);
        repo.name = "target".into();
        let error = resolve_path(&root, &repo).expect_err("linked git directory must be denied");
        assert!(
            error.contains("symlink") || error.contains("reparse"),
            "expected link-specific refusal: {error}"
        );
    }

    fn sample_repos() -> Vec<Repo> {
        let text = r#"
[[repo]]
name = "electron"
kind = "competitor"
url = "https://github.com/electron/electron.git"
branch = "main"

[[repo]]
name = "vscode"
kind = "migration-oracle"
url = "https://github.com/microsoft/vscode.git"
branch = "main"
sha = "deadbeef"
"#;
        parse_lockfile(text).expect("parse")
    }

    #[test]
    fn parses_competitor_and_migration_oracle() {
        let repos = sample_repos();
        assert_eq!(repos.len(), 2);
        assert_eq!(repos[0].name, "electron");
        assert_eq!(repos[0].kind, Kind::Competitor);
        assert_eq!(repos[1].kind, Kind::MigrationOracle);
        assert_eq!(repos[1].sha.as_deref(), Some("deadbeef"));

        let root = Path::new("/tmp/keld");
        assert_eq!(
            resolve_path(root, &repos[0]).expect("electron path"),
            PathBuf::from("/tmp/keld/competitors/electron")
        );
        assert_eq!(
            resolve_path(root, &repos[1]).expect("vscode path"),
            PathBuf::from("/tmp/keld/competitors/migration/vscode")
        );
    }

    #[test]
    fn rejects_unknown_kind() {
        let text = r#"
[[repo]]
name = "x"
kind = "other"
url = "https://example.com/x.git"
branch = "main"
"#;
        let err = parse_lockfile(text).expect_err("kind");
        assert!(err.contains("unknown kind"), "{err}");
    }

    #[test]
    fn rejects_upstream_reference_kind() {
        let text = r#"
[[repo]]
name = "bun"
kind = "upstream-reference"
url = "https://github.com/oven-sh/bun.git"
branch = "main"
"#;
        let err = parse_lockfile(text).expect_err("kind");
        assert!(err.contains("unknown kind"), "{err}");
        assert!(err.contains("upstream-reference"), "{err}");
    }

    #[test]
    fn bun_wry_tao_use_competitor_kind_under_competitors() {
        let text = r#"
[[repo]]
name = "bun"
kind = "competitor"
url = "https://github.com/oven-sh/bun.git"
branch = "main"

[[repo]]
name = "wry"
kind = "competitor"
url = "https://github.com/tauri-apps/wry.git"
branch = "dev"

[[repo]]
name = "tao"
kind = "competitor"
url = "https://github.com/tauri-apps/tao.git"
branch = "dev"
"#;
        let repos = parse_lockfile(text).expect("parse upstream checkouts");
        assert_eq!(repos.len(), 3);
        let root = Path::new("/tmp/keld");
        for repo in &repos {
            assert_eq!(repo.kind, Kind::Competitor);
            let dest = resolve_path(root, repo).expect("path");
            assert_eq!(
                dest,
                PathBuf::from(format!("/tmp/keld/competitors/{}", repo.name))
            );
        }
        assert_eq!(repos[0].name, "bun");
        assert_eq!(repos[0].branch, "main");
        assert_eq!(repos[1].name, "wry");
        assert_eq!(repos[1].branch, "dev");
        assert_eq!(repos[2].name, "tao");
        assert_eq!(repos[2].branch, "dev");
    }

    #[test]
    fn committed_lockfile_lists_bun_wry_tao() {
        let current = env::current_dir().expect("current directory");
        let root = current
            .ancestors()
            .find(|candidate| candidate.join("competitors.lock.toml").is_file())
            .map(Path::to_path_buf)
            .expect("run parser tests from within a Keld checkout");
        let text = fs::read_to_string(root.join("competitors.lock.toml"))
            .expect("read the checkout's competitors.lock.toml");
        let repos = parse_lockfile(&text).expect("committed lock parses");
        let names: Vec<&str> = repos.iter().map(|repo| repo.name.as_str()).collect();
        for required in ["bun", "wry", "tao"] {
            assert!(
                names.contains(&required),
                "competitors.lock.toml must list `{required}` so just competitors-sync fetches it"
            );
        }
        for repo in &repos {
            if matches!(repo.name.as_str(), "bun" | "wry" | "tao") {
                assert_eq!(repo.kind, Kind::Competitor);
                let dest = resolve_path(Path::new("/tmp/keld"), repo).expect("path");
                assert_eq!(
                    dest,
                    PathBuf::from(format!("/tmp/keld/competitors/{}", repo.name))
                );
            }
        }
        let vscode: Vec<&Repo> = repos.iter().filter(|repo| repo.name == "vscode").collect();
        assert_eq!(vscode.len(), 1);
        assert_eq!(vscode[0].kind, Kind::MigrationOracle);
    }

    #[test]
    fn rejects_parent_dir_name() {
        let mut repo = sample_repos().remove(0);
        repo.name = "..".into();
        let err = resolve_path(Path::new("/tmp/keld"), &repo).expect_err("name");
        assert!(
            err.contains("not allowed") || err.contains("escapes"),
            "{err}"
        );
    }

    #[test]
    fn rejects_path_override_traversal() {
        let mut repo = sample_repos().remove(0);
        repo.path_override = Some("competitors/../.git".into());
        let err = resolve_path(Path::new("/tmp/keld"), &repo).expect_err("path");
        assert!(
            err.contains('.') || err.contains("escapes") || err.contains("normalized"),
            "{err}"
        );
    }

    #[test]
    fn rejects_absolute_path_override() {
        let mut repo = sample_repos().remove(0);
        repo.path_override = Some(env::temp_dir().join("evil").to_string_lossy().into_owned());
        let err = resolve_path(Path::new("/tmp/keld"), &repo).expect_err("abs");
        assert!(err.contains("absolute"), "{err}");
    }

    #[test]
    fn accepts_nested_path_under_competitors() {
        let mut repo = sample_repos().remove(0);
        repo.path_override = Some("competitors/custom/electron".into());
        let dest = resolve_path(Path::new("/tmp/keld"), &repo).expect("nested");
        assert_eq!(dest, PathBuf::from("/tmp/keld/competitors/custom/electron"));
    }
}
