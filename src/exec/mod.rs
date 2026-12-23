//! `loopness exec`: run a command for a service, in the place of its exec mode (decision D12,
//! `docs/scenarios/exec.md`).
//!
//! - `host`: the command runs in the service folder.
//! - `docker-exec`: `docker exec <container> COMMAND…`, in the container that runs already.
//! - `compose-run`: `docker compose run --rm --no-deps -T --entrypoint "" <service> COMMAND…` in
//!   the service folder, which has the compose file. Each run is a new container that docker
//!   removes after the command. With no entrypoint, the start steps of the image (for example a
//!   migration) do not run, as with `docker exec`, and parallel runs do not repeat them.
//!
//! In a work (`docs/scenarios/works.md`), the service folder is its worktree. The container of
//! `docker-exec` has the code of the main folder, so a work runs `docker compose run` on the
//! worktree, with the compose project, the service and the files of the labels of the container.

use crate::agentcli::ENV_AGENT;
use crate::config::{Exec, Service};
use crate::output;
use crate::process;
use crate::project::service_folder;
use crate::session;
use anyhow::{Context, Result, bail};
use std::path::Path;
use std::process::Command;

/// `loopness exec [--agent SERVICE] [--print] COMMAND…`. The result is the exit code of the
/// command.
pub fn run(cwd: &Path, agent: Option<&str>, print: bool, command: &[String]) -> Result<u8> {
    let project = session::project(cwd, None)?;
    let names: Vec<&str> = project
        .config
        .services
        .iter()
        .map(|service| service.name.as_str())
        .collect();
    let from_pane = std::env::var(ENV_AGENT)
        .ok()
        .filter(|name| !name.is_empty());
    let Some(name) = agent.map(str::to_string).or(from_pane) else {
        bail!(
            "no service: this is not the pane of a service. Give the service with --agent SERVICE."
        );
    };
    let Some(service) = project
        .config
        .services
        .iter()
        .find(|service| service.name == name)
    else {
        bail!(
            "`{name}` is not a service, so it has no place to run a command. Give a service with --agent: {}",
            names.join(", ")
        );
    };
    let code = project.code_root();
    let mut command = self::command(&project.root, &code, service, command)?;
    let program = command.get_program().to_string_lossy().into_owned();
    let folder = project.service_folder(service)?;
    if print {
        let words: Vec<String> = std::iter::once(program.clone())
            .chain(
                command
                    .get_args()
                    .map(|arg| arg.to_string_lossy().into_owned()),
            )
            .map(|word| quote(&word))
            .collect();
        let folder = quote(&folder.to_string_lossy());
        output::put(&format!("cd {folder} && {}", words.join(" ")));
        return Ok(0);
    }
    let status = process::status(&mut command)
        .with_context(|| format!("cannot start `{program}` in {}", folder.display()))?;
    // A command that a signal stopped has no exit code.
    Ok(status
        .code()
        .map_or(1, |code| u8::try_from(code).unwrap_or(1)))
}

/// The command `command` of `service`, in the place of its exec mode, with the service folder in
/// the code root `code` as its folder. `code` is `root`, or the code root of a work. `loopness
/// exec` and `loopness gate` use it.
pub fn command(root: &Path, code: &Path, service: &Service, command: &[String]) -> Result<Command> {
    let folder = service_folder(code, service);
    // The config check refuses a Docker mode with no container (`docs/scenarios/config.md`).
    let container = || {
        service
            .container
            .as_deref()
            .expect("a Docker mode has a container")
    };
    let mut args: Vec<String> = match service.exec {
        Exec::Host => Vec::new(),
        Exec::DockerExec if code != root => {
            compose_on_worktree(&service_folder(root, service), &folder, container())?
        }
        Exec::DockerExec => vec!["docker".into(), "exec".into(), container().into()],
        Exec::ComposeRun => [
            "docker",
            "compose",
            "run",
            "--rm",
            "--no-deps",
            "-T",
            "--entrypoint",
            "",
            container(),
        ]
        .map(String::from)
        .to_vec(),
    };
    args.extend(command.iter().cloned());
    let mut built = Command::new(&args[0]);
    built.args(&args[1..]).current_dir(&folder);
    Ok(built)
}

/// The labels of a container of docker compose: the project, the service, the working folder and
/// the compose files (verified with Docker 29.8.0 and Compose v5.5.1).
const LABELS: [&str; 4] = [
    "com.docker.compose.project",
    "com.docker.compose.service",
    "com.docker.compose.project.working_dir",
    "com.docker.compose.project.config_files",
];

/// `docker compose run` of the service of `container`, on the worktree folder `work` of the main
/// folder `main`: the compose folder and the compose files of the labels, moved from the main
/// repository into the worktree.
fn compose_on_worktree(main: &Path, work: &Path, container: &str) -> Result<Vec<String>> {
    let format: Vec<String> = LABELS
        .iter()
        .map(|label| format!("{{{{index .Config.Labels \"{label}\"}}}}"))
        .collect();
    let mut inspect = Command::new("docker");
    inspect.args(["inspect", "--format", &format.join("\t"), container]);
    let output = process::output(&mut inspect).context("cannot run docker")?;
    if !output.status.success() {
        bail!(
            "cannot read the container `{container}`: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let values: Vec<&str> = text.trim_end_matches(['\r', '\n']).split('\t').collect();
    let [project, compose_service, folder, files] = values[..] else {
        bail!("docker inspect gave no labels for the container `{container}`: {text}");
    };
    if project.is_empty() || compose_service.is_empty() || folder.is_empty() {
        bail!(
            "the container `{container}` is not from docker compose, so a work cannot run a command on its worktree. Give the service the exec mode compose-run."
        );
    }
    let top = |folder: &Path| {
        crate::vcs::git::output(folder, &["rev-parse", "--show-toplevel"])
            .map(|text| std::path::PathBuf::from(text.trim()))
            .with_context(|| format!("{} is not in a git repository", folder.display()))
    };
    let (main_top, work_top) = (top(main)?, top(work)?);
    let moved = |path: &str| -> Result<String> {
        // compose writes the folder of the person, which can have a link in it; git gives the
        // folder with no link.
        let real = std::fs::canonicalize(path).unwrap_or_else(|_| Path::new(path).to_path_buf());
        let inside = real.strip_prefix(&main_top).with_context(|| {
            format!(
                "the compose path {path} of the container `{container}` is not in the repository {}",
                main_top.display()
            )
        })?;
        let path = if inside.as_os_str().is_empty() {
            work_top.clone()
        } else {
            work_top.join(inside)
        };
        Ok(path.to_string_lossy().into_owned())
    };
    let mut args: Vec<String> = ["docker", "compose", "-p", project, "--project-directory"]
        .map(String::from)
        .to_vec();
    args.push(moved(folder)?);
    for file in files.split(',').filter(|file| !file.is_empty()) {
        args.push("-f".to_string());
        args.push(moved(file)?);
    }
    args.extend(
        [
            "run",
            "--rm",
            "--no-deps",
            "-T",
            "--entrypoint",
            "",
            compose_service,
        ]
        .map(String::from),
    );
    Ok(args)
}

/// `text` for a shell: as it is when it has only safe characters, else in single quotes.
pub(crate) fn quote(text: &str) -> String {
    let safe = !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./=:@%+,".contains(c));
    if safe {
        text.to_string()
    } else {
        format!("'{}'", text.replace('\'', "'\\''"))
    }
}
