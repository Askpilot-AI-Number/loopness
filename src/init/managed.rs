//! The files, blocks and links that loopness manages in a project. `init` and `update` install them
//! with the lock rules.
//!
//! Each agent folder (the Architect, codereview and each service) gets:
//!
//! - the block of its role in `AGENTS.md`, with the CLI table and the writing rule;
//! - the instruction file of each CLI that does not read `AGENTS.md` (`CLAUDE.md`), with the 1 line
//!   that loads `AGENTS.md`;
//! - the skills of its role in the skills home (`.claude/skills`);
//! - a link from each other skills folder of a CLI (`.agents/skills`) to the skills home. Git does
//!   not see the link: it is in `.git/info/exclude`.
//!
//! A CLAUDE.md with text and no AGENTS.md becomes AGENTS.md (a rename), so each CLI reads the same
//! text. loopness changes no other file of the person: a note tells the person what to do.
//!
//! The package uses only the CLI catalog of loopness, not the local catalog of the person: git keeps
//! the managed files, so each person of a team must get the same files.

use crate::assets;
use crate::assets::render::render;
use crate::assets::sync::{Action, Kind, Managed, Step};
use crate::catalog::Clis;
use crate::config::Config;
use crate::config::lock::Lock;
use crate::init::AGENT_FOLDERS;
use anyhow::{Context, Result};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// The instruction file that each CLI reads, unless the catalog gives a different file.
pub const INSTRUCTIONS: &str = "AGENTS.md";
/// The comment before the skills links in `.git/info/exclude`.
#[cfg(unix)]
const EXCLUDE_COMMENT: &str = "# loopness: the links of the skills folders";

/// What `init` and `update` install.
#[derive(Debug, Default)]
pub struct Package {
    /// The managed files and blocks.
    pub managed: Vec<Managed>,
    /// The instruction files with text that become `AGENTS.md`: the path now and the new path,
    /// relative to the project root.
    pub renames: Vec<(String, String)>,
    /// The skills links that are missing.
    pub links: Vec<Link>,
    /// What loopness does not change, for the person to read.
    pub notes: Vec<String>,
    /// The folder of each service that gets files, relative to the project root ("" for `.`).
    pub services: Vec<(String, String)>,
    /// The folder of each service that is missing now. Its lock entries stay.
    pub missing: Vec<String>,
    /// The name of each instruction file of a CLI, for example `CLAUDE.md`.
    pub instruction_files: Vec<String>,
}

/// A link from a skills folder of a CLI to the skills home.
#[derive(Debug, Clone)]
pub struct Link {
    /// The agent folder, relative to the project root ("" for the root).
    pub folder: String,
    /// The path of the link in the agent folder, for example `.agents/skills`.
    pub path: String,
    /// The text of the link, for example `../.claude/skills`.
    pub target: String,
}

/// The role of an agent folder: its block and its skills.
#[derive(Debug, Clone, Copy)]
enum Role {
    Architect,
    Codereview,
    Service,
}

impl Role {
    fn name(self) -> &'static str {
        match self {
            Role::Architect => "architect",
            Role::Codereview => "codereview",
            Role::Service => "service",
        }
    }
}

/// The package of this version for the project at `root`.
pub fn package(root: &Path, config: &Config, clis: &Clis, lock: &Lock) -> Result<Package> {
    let mut package = Package::default();
    package.managed.push(Managed {
        kind: Kind::File,
        path: ".loopness/.gitignore".to_string(),
        content: asset("templates/gitignore")?.to_vec(),
    });
    let values = BTreeMap::from([
        ("cli_table".to_string(), cli_table(clis)),
        (
            "writing_rule".to_string(),
            if config.agents.ste {
                text("templates/agents/writing-rule.md")?
                    .trim_end()
                    .to_string()
            } else {
                String::new()
            },
        ),
    ]);
    let mut folders = vec![
        (Role::Architect, AGENT_FOLDERS[0].to_string()),
        (Role::Codereview, AGENT_FOLDERS[1].to_string()),
    ];
    let languages = crate::catalog::languages()?;
    for service in &config.services {
        let folder = match service.path_text().as_str() {
            "." => String::new(),
            path => path.to_string(),
        };
        // A service whose folder is missing gets nothing: loopness makes no folder of a service.
        if root.join(&folder).is_dir() {
            package
                .services
                .push((service.name.clone(), folder.clone()));
            // The language pack of the service: the skill `language-pack` (decision D10).
            let pack = service
                .language
                .as_deref()
                .and_then(|key| languages.get(key))
                .and_then(|language| language.pack.as_deref());
            if let Some(pack) = pack {
                let asset = format!("packs/{pack}/SKILL.md");
                package.managed.push(Managed {
                    kind: Kind::File,
                    path: join(&folder, &join(&clis.skills_home, "language-pack/SKILL.md")),
                    content: self::asset(&asset)?.to_vec(),
                });
            }
            folders.push((Role::Service, folder));
        } else {
            package.missing.push(folder);
        }
    }
    add_pack_skills(config, clis, &mut package)?;
    package.instruction_files = clis
        .clis
        .iter()
        .filter_map(|cli| cli.instructions.as_ref())
        .map(|file| file.file.clone())
        .collect();
    for (role, folder) in folders {
        add_folder(root, clis, lock, &values, role, &folder, &mut package)?;
    }
    Ok(package)
}

/// The skills of each pack that is on (decision D22). Its Architect skills go into the folder of
/// the Architect. Its service skills go into the folder of each of its services in `package`.
fn add_pack_skills(config: &Config, clis: &Clis, package: &mut Package) -> Result<()> {
    for pack in crate::catalog::packs()?.packs {
        if !crate::packs::is_on(config, &pack.key) {
            continue;
        }
        let services = crate::packs::services_of(config, &pack);
        let service_folders: Vec<String> = package
            .services
            .iter()
            .filter(|(name, _)| services.contains(name))
            .map(|(_, folder)| folder.clone())
            .collect();
        let roles = [
            (
                "architect",
                &pack.architect,
                vec![AGENT_FOLDERS[0].to_string()],
            ),
            ("service", &pack.service, service_folders),
        ];
        for (role, skills, folders) in roles {
            for skill in skills {
                let prefix = format!("skills/packs/{}/{role}/{skill}/", pack.key);
                for (name, bytes) in assets::files() {
                    let Some(rest) = name.strip_prefix(&prefix) else {
                        continue;
                    };
                    for folder in &folders {
                        package.managed.push(Managed {
                            kind: Kind::File,
                            path: join(
                                folder,
                                &join(&clis.skills_home, &format!("{skill}/{rest}")),
                            ),
                            content: bytes.to_vec(),
                        });
                    }
                }
            }
        }
    }
    Ok(())
}

/// The files, the rename, the link and the notes of 1 agent folder.
fn add_folder(
    root: &Path,
    clis: &Clis,
    lock: &Lock,
    values: &BTreeMap<String, String>,
    role: Role,
    folder: &str,
    package: &mut Package,
) -> Result<()> {
    let at = |name: &str| join(folder, name);
    let template = format!("templates/agents/{}.md", role.name());
    let block = render(text(&template)?, values, &template)?;
    package.managed.push(Managed {
        kind: Kind::Block,
        path: at(INSTRUCTIONS),
        content: block.into_bytes(),
    });
    add_instruction_files(root, clis, lock, folder, package);
    // The skills of the role, and the shared skills of the Architect and the services.
    let mut prefixes = vec![format!("skills/{}/", role.name())];
    if !matches!(role, Role::Codereview) {
        prefixes.push("skills/shared/".to_string());
    }
    // Each role has skills in the assets (`skills/<role>/`), so each agent folder gets the folder
    // of the skills, and the links to it.
    for (name, bytes) in assets::files() {
        if let Some(rest) = prefixes
            .iter()
            .find_map(|prefix| name.strip_prefix(prefix.as_str()))
        {
            package.managed.push(Managed {
                kind: Kind::File,
                path: at(&join(&clis.skills_home, rest)),
                content: bytes.to_vec(),
            });
        }
    }
    let mut dirs: Vec<&str> = clis
        .clis
        .iter()
        .map(|cli| cli.skills_dir.as_str())
        .filter(|dir| *dir != clis.skills_home)
        .collect();
    dirs.sort_unstable();
    dirs.dedup();
    for dir in dirs {
        let target = link_target(dir, &clis.skills_home);
        match fs::read_link(root.join(at(dir))) {
            Ok(now) if now == Path::new(&target) => {}
            Err(_) if fs::symlink_metadata(root.join(at(dir))).is_err() => {
                package.links.push(Link {
                    folder: folder.to_string(),
                    path: dir.to_string(),
                    target,
                });
            }
            _ => package.notes.push(format!(
                "{} is not a link to {target}, so loopness does not change it. The CLIs that read {dir} do not get the skills of {}.",
                at(dir),
                at(&clis.skills_home)
            )),
        }
    }
    Ok(())
}

/// The instruction files of the CLIs in 1 agent folder, next to its `AGENTS.md`. Each file is a
/// managed file, a rename to `AGENTS.md`, or a note. A file of the person that loads `AGENTS.md`
/// stays as it is.
fn add_instruction_files(
    root: &Path,
    clis: &Clis,
    lock: &Lock,
    folder: &str,
    package: &mut Package,
) {
    let at = |name: &str| join(folder, name);
    let agents_md = root.join(at(INSTRUCTIONS)).exists();
    let mut instruction_files: Vec<(&str, &str)> = clis
        .clis
        .iter()
        .filter_map(|cli| cli.instructions.as_ref())
        .map(|file| (file.file.as_str(), file.text.as_str()))
        .collect();
    instruction_files.sort_unstable();
    instruction_files.dedup_by_key(|(file, _)| *file);
    for (file, line) in instruction_files {
        let path = at(file);
        let content = format!("{line}\n");
        match fs::read_to_string(root.join(&path)) {
            // The file loads AGENTS.md already: a text of the person with the import, or a link to
            // AGENTS.md. It is the file of the person.
            Ok(own)
                if own != content
                    && (own.contains(line) || links_to(root, &path, &at(INSTRUCTIONS))) =>
            {
                continue;
            }
            // The person's own text: it becomes AGENTS.md, or it stays with a note.
            Ok(own) if own != content && !lock.files.contains_key(&path) => {
                if agents_md {
                    package.notes.push(format!(
                        "{path} has text, so its CLI does not read {} here. Move its text into {}, then run `loopness update`.",
                        at(INSTRUCTIONS),
                        at(INSTRUCTIONS)
                    ));
                } else {
                    package.renames.push((path, at(INSTRUCTIONS)));
                }
            }
            _ => package.managed.push(Managed {
                kind: Kind::File,
                path,
                content: content.into_bytes(),
            }),
        }
    }
}

/// True when `path` is a link to the file `target` (both relative to `root`).
fn links_to(root: &Path, path: &str, target: &str) -> bool {
    let link = root.join(path);
    fs::symlink_metadata(&link).is_ok_and(|meta| meta.file_type().is_symlink())
        && fs::canonicalize(&link).ok() == fs::canonicalize(root.join(target)).ok()
}

/// Change the sync steps for 2 cases that the lock rules do not know:
///
/// - a service whose folder is missing now keeps its lock entries: no step of its folder;
/// - an instruction file that the package removed stays (`forget`, not `delete`). Its 1 line makes
///   a CLI read `AGENTS.md`, and that file can have the text of the person.
pub fn keep(steps: &mut Vec<Step>, package: &Package) {
    steps.retain(|step| {
        !matches!(step.action, Action::Delete | Action::Forget)
            || !package
                .missing
                .iter()
                .any(|folder| step.path.starts_with(&format!("{folder}/")))
    });
    for step in steps.iter_mut() {
        let name = step.path.rsplit('/').next().unwrap_or_default();
        if step.action == Action::Delete
            && package.instruction_files.iter().any(|file| file == name)
        {
            step.action = Action::Forget;
        }
    }
}

/// Make each link, and add it to `.git/info/exclude` of its repository. The result is a note for
/// each link that this system cannot make.
pub fn make_links(root: &Path, links: &[Link]) -> Result<Vec<String>> {
    let mut notes = Vec::new();
    for link in links {
        notes.extend(make_link(&root.join(&link.folder), link)?);
    }
    Ok(notes)
}

#[cfg(unix)]
fn make_link(folder: &Path, link: &Link) -> Result<Option<String>> {
    let path = folder.join(&link.path);
    // The link is in the folder: it has a parent folder.
    let parent = path.parent().expect("a link is in a folder");
    fs::create_dir_all(parent)
        .with_context(|| format!("cannot make the folder {}", parent.display()))?;
    std::os::unix::fs::symlink(&link.target, &path)
        .with_context(|| format!("cannot make the link {}", path.display()))?;
    crate::agentcli::files::exclude(folder, &link.path, EXCLUDE_COMMENT)?;
    Ok(None)
}

/// Windows runs loopness through WSL (decision D3).
#[cfg(not(unix))]
fn make_link(folder: &Path, link: &Link) -> Result<Option<String>> {
    Ok(Some(format!(
        "{}: this system makes no link. Run loopness in WSL.",
        folder.join(&link.path).display()
    )))
}

/// The CLI table of the AGENTS.md blocks: 1 column for each CLI, and 1 row for each feature.
pub fn cli_table(clis: &Clis) -> String {
    let mut lines = Vec::new();
    let names: Vec<String> = clis
        .clis
        .iter()
        .map(|cli| format!("{} (`{}`)", cli.label, cli.key))
        .collect();
    lines.push(format!("| Feature | {} |", names.join(" | ")));
    lines.push(format!("|---|{}", "---|".repeat(clis.clis.len())));
    let calls: Vec<String> = clis
        .clis
        .iter()
        .map(|cli| format!("`{}`", cli.skill_call))
        .collect();
    lines.push(format!("| Start a skill | {} |", calls.join(" | ")));
    for feature in &clis.features {
        let cells: Vec<&str> = clis
            .clis
            .iter()
            .map(|cli| {
                cli.capabilities
                    .get(&feature.key)
                    .map_or("not available", String::as_str)
            })
            .collect();
        lines.push(format!("| {} | {} |", feature.title, cells.join(" | ")));
    }
    lines.join("\n")
}

/// The text of a link at `dir` (relative to an agent folder) to `home`: `../` for each folder
/// above `dir`, then `home`. `.agents/skills` → `../.claude/skills`.
fn link_target(dir: &str, home: &str) -> String {
    let depth = dir.split('/').count() - 1;
    format!("{}{home}", "../".repeat(depth))
}

/// `name` in the agent folder `folder` ("" for the project root), with `/`.
fn join(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        name.to_string()
    } else {
        format!("{folder}/{name}")
    }
}

fn asset(path: &str) -> Result<&'static [u8]> {
    assets::get(path).with_context(|| format!("the binary has no asset {path}"))
}

fn text(path: &str) -> Result<&'static str> {
    std::str::from_utf8(asset(path)?).with_context(|| format!("the asset {path} is not UTF-8"))
}
