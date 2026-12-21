use super::{process, source};
use crate::backend::quiet_command;
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

pub(super) struct Repository {
    pub name: String,
    pub branch: String,
    pub github: bool,
}

impl Repository {
    pub(super) fn read(folder: &Path) -> Option<Self> {
        source::directory(folder).ok()?;
        let git = process::program("git")?;
        let root = invoke(&git, folder, &["rev-parse", "--show-toplevel"])?;
        let branch = invoke(
            &git,
            folder,
            &["symbolic-ref", "--quiet", "--short", "HEAD"],
        )
        .or_else(|| invoke(&git, folder, &["rev-parse", "--short", "HEAD"]))?;
        let branch: String = branch
            .chars()
            .filter(|c| !c.is_control())
            .take(96)
            .collect();
        let origin = invoke(
            &git,
            folder,
            &[
                "config",
                "--local",
                "--no-includes",
                "--get",
                "remote.origin.url",
            ],
        );
        let github = origin.as_deref().and_then(github_name);
        let name = github.map(str::to_owned).or_else(|| {
            PathBuf::from(root)
                .file_name()?
                .to_str()
                .map(|name| name.chars().filter(|c| !c.is_control()).take(96).collect())
        })?;
        Some(Self {
            name,
            branch,
            github: github.is_some(),
        })
    }

    pub(in crate::studio) fn caption(&self) -> String {
        let kind = if self.github { "GitHub" } else { "Git" };
        format!("{kind} · {}  /  {}", self.name, self.branch)
    }
}

fn invoke(git: &Path, root: &Path, args: &[&str]) -> Option<String> {
    let mut command = quiet_command(git);
    command
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_CONFIG")
        .env("GIT_TERMINAL_PROMPT", "0")
        .arg("-C")
        .arg(root)
        .args(args);
    let bytes = process::capture(command, 8192, Duration::from_secs(2)).ok()?;
    let text = String::from_utf8(bytes).ok()?;
    Some(text.trim().to_owned())
}

fn github_name(url: &str) -> Option<&str> {
    let name = url
        .strip_prefix("https://github.com/")
        .or_else(|| url.strip_prefix("git@github.com:"))
        .or_else(|| url.strip_prefix("ssh://git@github.com/"))?;
    let name = name.strip_suffix(".git").unwrap_or(name);
    let (owner, repo) = name.split_once('/')?;
    (name.len() <= 160
        && [owner, repo].into_iter().all(|part| {
            !part.is_empty()
                && !matches!(part, "." | "..")
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        }))
    .then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shows_only_normal_github_origin_names() {
        assert_eq!(
            github_name("git@github.com:team/studio.git"),
            Some("team/studio")
        );
        assert_eq!(github_name("https://github.com/@token/project.git"), None);
        assert_eq!(
            github_name("https://secret@github.com/team/project.git"),
            None
        );
        assert_eq!(
            github_name("https://github.com/team/project?credential=redacted"),
            None
        );
    }
}
