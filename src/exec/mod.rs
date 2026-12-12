//! `loopness exec`: run a command for a service, in the place of its exec mode (decision D12,
//! `docs/scenarios/exec.md`).
//!
//! - `host`: the command runs in the service folder.
//! - `docker-exec`: `docker exec <container> COMMAND…`, in the container that runs already.
//! - `compose-run`: `docker compose run --rm --no-deps -T --entrypoint "" <service> COMMAND…` in
//!   the service folder, which has the compose file. Each run is a new container that docker
//!   removes after the command. With no entrypoint, the start steps of the image (for example a
//!   migration) do not run, as with `docker exec`, and parallel runs do not repeat them.

use crate::agentcli::ENV_AGENT;
use crate::config::{Exec, Service};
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
    let mut command = self::command(&project.root, service, command)?;
    let program = command.get_program().to_string_lossy().into_owned();
    let folder = project.root.join(&service.path);
    if print {
        let words: Vec<String> = std::iter::once(program.clone())
            .chain(
                command
                    .get_args()
                    .map(|arg| arg.to_string_lossy().into_owned()),
            )
            .map(|word| quote(&word))
            .collect();
        println!(
            "cd {} && {}",
            quote(&folder.to_string_lossy()),
            words.join(" ")
        );
        return Ok(0);
    }
    let status = command
        .status()
        .with_context(|| format!("cannot start `{program}` in {}", folder.display()))?;
    // A command that a signal stopped has no exit code.
    Ok(status
        .code()
        .map_or(1, |code| u8::try_from(code).unwrap_or(1)))
}

/// The command `command` of `service`, in the place of its exec mode, with the service folder as
/// its folder. `loopness exec` and `loopness gate` use it.
pub fn command(root: &Path, service: &Service, command: &[String]) -> Result<Command> {
    let folder = root.join(&service.path);
    let mut args: Vec<String> = match (service.exec, service.container.as_deref()) {
        (Exec::Host, _) => Vec::new(),
        (Exec::DockerExec, Some(container)) => {
            vec!["docker".into(), "exec".into(), container.into()]
        }
        (Exec::ComposeRun, Some(container)) => [
            "docker",
            "compose",
            "run",
            "--rm",
            "--no-deps",
            "-T",
            "--entrypoint",
            "",
            container,
        ]
        .map(String::from)
        .to_vec(),
        // The config check refuses a Docker mode with no container (`docs/scenarios/config.md`).
        (_, None) => bail!("the service `{}` has no container", service.name),
    };
    args.extend(command.iter().cloned());
    let mut built = Command::new(&args[0]);
    built.args(&args[1..]).current_dir(&folder);
    Ok(built)
}

/// `text` for a shell: as it is when it has only safe characters, else in single quotes.
fn quote(text: &str) -> String {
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
