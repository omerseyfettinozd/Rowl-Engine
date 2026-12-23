use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

const USAGE: &str = "usage: xtask check-layers [--root <dir>]";

pub enum Outcome {
    Ok(usize),
    Violations(Vec<String>),
}

struct Config {
    exempt: BTreeSet<String>,
    owned: BTreeMap<String, String>,
    network_allowed: BTreeSet<String>,
    network_crates: Vec<String>,
    crates: BTreeMap<String, CrateRule>,
}

struct CrateRule {
    layer: u8,
    internal: Option<BTreeSet<String>>,
    same_layer: BTreeSet<String>,
    unsafe_modules: BTreeSet<String>,
    /// Files that may name engine components; `None` for crates that may do so anywhere.
    engine_names: Option<BTreeSet<String>>,
}

struct Member {
    name: String,
    dir: PathBuf,
    manifest_path: PathBuf,
    targets: Vec<Target>,
    dependencies: Vec<Dependency>,
}

struct Target {
    src_path: PathBuf,
    kind: Vec<String>,
}

// Every metadata dependency entry counts, whatever its kind or rename.
struct Dependency {
    name: String,
    /// Only tests and benches see it, so it cannot show in the public API.
    dev: bool,
}

struct Violation {
    rule: u8,
    crate_name: String,
    message: String,
}

impl fmt::Display for Violation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "rule {}: {}: {}",
            self.rule, self.crate_name, self.message
        )
    }
}

struct AttributeScan {
    has_deny: bool,
    allow_lines: Vec<usize>,
}

pub fn run(args: &[OsString]) -> Result<Outcome, String> {
    let root = parse_args(args)?;
    check(&root)
}

fn parse_args(args: &[OsString]) -> Result<PathBuf, String> {
    let Some((command, rest)) = args.split_first() else {
        return Err(USAGE.to_owned());
    };
    if command.to_str() != Some("check-layers") {
        return Err(USAGE.to_owned());
    }

    let mut rest = rest.iter();
    let mut root = None;
    while let Some(arg) = rest.next() {
        let Some(arg) = arg.to_str() else {
            return Err(USAGE.to_owned());
        };
        if arg == "--root" {
            if root.is_some() {
                return Err(USAGE.to_owned());
            }
            let Some(value) = rest.next() else {
                return Err("--root requires a directory".to_owned());
            };
            root = Some(PathBuf::from(value));
        } else if let Some(value) = arg.strip_prefix("--root=") {
            if root.is_some() || value.is_empty() {
                return Err(USAGE.to_owned());
            }
            root = Some(PathBuf::from(value));
        } else {
            return Err(USAGE.to_owned());
        }
    }

    match root {
        Some(root) => Ok(root),
        None => default_root(),
    }
}

pub fn default_root() -> Result<PathBuf, String> {
    // The run-time value wins: with a shared target directory the compiled-in path
    // can belong to another checkout.
    let manifest_dir =
        env::var_os("CARGO_MANIFEST_DIR").unwrap_or_else(|| env!("CARGO_MANIFEST_DIR").into());
    Path::new(&manifest_dir)
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| "cannot determine workspace root".to_owned())
}

fn check(root: &Path) -> Result<Outcome, String> {
    let config = load_config(root)?;
    let members = load_members(root)?;

    let mut violations = Vec::new();
    check_table_consistency(&config, &members, &mut violations);
    check_dependencies(&config, &members, &mut violations);
    check_transitive_network(&config, &members, &mut violations);
    check_unsafe_rules(&config, &members, &mut violations)?;
    check_engine_names(&config, &members, &mut violations)?;
    check_workspace_inheritance(&members, &mut violations)?;

    let mut lines: Vec<String> = violations.iter().map(ToString::to_string).collect();
    let editor = root.join("editor/src");
    if editor.is_dir() {
        lines.extend(crate::editor::check(&editor)?);
    }
    lines.sort();
    lines.dedup();
    if lines.is_empty() {
        let count = members
            .iter()
            .filter(|member| !config.exempt.contains(&member.name))
            .count();
        Ok(Outcome::Ok(count))
    } else {
        Ok(Outcome::Violations(lines))
    }
}

/// The crates that own a library, each with that library. Those that do not use theirs yet,
/// or only in tests, are left out.
pub fn owners(root: &Path) -> Result<Vec<(String, String)>, String> {
    let config = load_config(root)?;
    let members = load_members(root)?;
    let uses = |(library, owner): &(String, String)| {
        let owner = members.iter().find(|member| member.name == *owner);
        owner.is_some_and(|owner| {
            owner
                .dependencies
                .iter()
                .any(|used| used.name == *library && !used.dev)
        })
    };
    Ok(config.owned.into_iter().filter(uses).collect())
}

fn load_config(root: &Path) -> Result<Config, String> {
    let path = root.join("layers.toml");
    let text = fs::read_to_string(&path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let table = text
        .parse::<toml::Table>()
        .map_err(|error| format!("cannot parse {}: {error}", path.display()))?;
    ensure_only_keys(
        &table,
        &["exempt", "owned", "network", "crates"],
        "layers.toml",
    )?;

    let exempt = string_set(required(&table, "exempt", "layers.toml")?, "exempt")?;

    let owned_table = table_value(required(&table, "owned", "layers.toml")?, "owned")?;
    let mut owned = BTreeMap::new();
    for (external, owner) in owned_table {
        let owner = string_value(owner, &format!("owned.{external}"))?;
        owned.insert(external.clone(), owner);
    }

    let network = table_value(required(&table, "network", "layers.toml")?, "network")?;
    ensure_only_keys(network, &["allowed", "crates"], "network")?;
    let network_allowed = string_set(required(network, "allowed", "network")?, "network.allowed")?;
    let network_crates = string_vec(required(network, "crates", "network")?, "network.crates")?;

    let crates_table = table_value(required(&table, "crates", "layers.toml")?, "crates")?;
    let mut crates = BTreeMap::new();
    for (name, value) in crates_table {
        let rule_table = table_value(value, &format!("crates.{name}"))?;
        ensure_only_keys(
            rule_table,
            &[
                "layer",
                "internal",
                "same_layer",
                "unsafe_modules",
                "engine_names",
            ],
            &format!("crates.{name}"),
        )?;
        let layer_value = required(rule_table, "layer", &format!("crates.{name}"))?;
        let layer = match layer_value {
            toml::Value::Integer(layer) if (0..=5).contains(layer) => u8::try_from(*layer)
                .map_err(|_| format!("crates.{name}.layer: expected integer 0..=5"))?,
            _ => return Err(format!("crates.{name}.layer: expected integer 0..=5")),
        };
        // Presence matters: an empty list permits no internal crates.
        let internal = match rule_table.get("internal") {
            Some(value) => Some(string_set(value, &format!("crates.{name}.internal"))?),
            None => None,
        };
        let same_layer = optional_string_set(
            rule_table,
            "same_layer",
            &format!("crates.{name}.same_layer"),
        )?;
        let unsafe_modules = optional_string_set(
            rule_table,
            "unsafe_modules",
            &format!("crates.{name}.unsafe_modules"),
        )?;
        let engine_names = match rule_table.get("engine_names") {
            Some(value) => Some(string_set(value, &format!("crates.{name}.engine_names"))?),
            None => None,
        };
        crates.insert(
            name.clone(),
            CrateRule {
                layer,
                internal,
                same_layer,
                unsafe_modules,
                engine_names,
            },
        );
    }

    Ok(Config {
        exempt,
        owned,
        network_allowed,
        network_crates,
        crates,
    })
}

fn required<'a>(
    table: &'a toml::Table,
    key: &str,
    context: &str,
) -> Result<&'a toml::Value, String> {
    table
        .get(key)
        .ok_or_else(|| format!("{context}: missing key '{key}'"))
}

fn table_value<'a>(value: &'a toml::Value, context: &str) -> Result<&'a toml::Table, String> {
    value
        .as_table()
        .ok_or_else(|| format!("{context}: expected a table"))
}

fn string_value(value: &toml::Value, context: &str) -> Result<String, String> {
    value
        .as_str()
        .map(ToOwned::to_owned)
        .ok_or_else(|| format!("{context}: expected a string"))
}

fn string_set(value: &toml::Value, context: &str) -> Result<BTreeSet<String>, String> {
    Ok(string_vec(value, context)?.into_iter().collect())
}

fn optional_string_set(
    table: &toml::Table,
    key: &str,
    context: &str,
) -> Result<BTreeSet<String>, String> {
    match table.get(key) {
        Some(value) => string_set(value, context),
        None => Ok(BTreeSet::new()),
    }
}

fn string_vec(value: &toml::Value, context: &str) -> Result<Vec<String>, String> {
    let values = value
        .as_array()
        .ok_or_else(|| format!("{context}: expected an array"))?;
    let mut result = Vec::with_capacity(values.len());
    for (index, item) in values.iter().enumerate() {
        let item = item
            .as_str()
            .ok_or_else(|| format!("{context}[{index}]: expected a string"))?;
        result.push(item.to_owned());
    }
    Ok(result)
}

fn ensure_only_keys(table: &toml::Table, allowed: &[&str], context: &str) -> Result<(), String> {
    for key in table.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(format!("{context}: unknown key '{key}'"));
        }
    }
    Ok(())
}

fn load_members(root: &Path) -> Result<Vec<Member>, String> {
    let program = env::var_os("CARGO")
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| OsString::from("cargo"));
    let manifest_path = root.join("Cargo.toml");
    let output = Command::new(&program)
        .args([
            "metadata",
            "--no-deps",
            "--offline",
            "--format-version",
            "1",
            "--manifest-path",
        ])
        .arg(&manifest_path)
        .output()
        .map_err(|error| format!("cannot run {}: {error}", program.to_string_lossy()))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let message = stderr.trim();
        if message.is_empty() {
            return Err("cargo metadata failed".to_owned());
        }
        return Err(format!("cargo metadata failed: {message}"));
    }

    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("cannot parse cargo metadata output: {error}"))?;
    let packages = json_array(&metadata, "packages", "cargo metadata")?;

    let mut members = Vec::with_capacity(packages.len());
    for (package_index, package) in packages.iter().enumerate() {
        let context = format!("cargo metadata package {package_index}");
        let name = json_string(package, "name", &context)?;
        let manifest_path = PathBuf::from(json_string(package, "manifest_path", &context)?);
        let dir = manifest_path
            .parent()
            .map(|parent| {
                if parent.as_os_str().is_empty() {
                    PathBuf::from(".")
                } else {
                    parent.to_path_buf()
                }
            })
            .ok_or_else(|| format!("{context}: manifest_path has no parent directory"))?;

        let target_values = json_array(package, "targets", &context)?;
        let mut targets = Vec::with_capacity(target_values.len());
        for (target_index, target) in target_values.iter().enumerate() {
            let target_context = format!("{context} target {target_index}");
            let src_path = PathBuf::from(json_string(target, "src_path", &target_context)?);
            let kind_values = json_array(target, "kind", &target_context)?;
            let mut kind = Vec::with_capacity(kind_values.len());
            for (kind_index, kind_value) in kind_values.iter().enumerate() {
                let Some(kind_name) = kind_value.as_str() else {
                    return Err(format!(
                        "{target_context} kind[{kind_index}]: expected a string"
                    ));
                };
                kind.push(kind_name.to_owned());
            }
            targets.push(Target { src_path, kind });
        }

        let dependency_values = json_array(package, "dependencies", &context)?;
        let mut dependencies = Vec::with_capacity(dependency_values.len());
        for (dependency_index, dependency) in dependency_values.iter().enumerate() {
            let dependency_context = format!("{context} dependency {dependency_index}");
            let name = json_string(dependency, "name", &dependency_context)?;
            let dev = dependency["kind"] == "dev";
            dependencies.push(Dependency { name, dev });
        }

        members.push(Member {
            name,
            dir,
            manifest_path,
            targets,
            dependencies,
        });
    }
    Ok(members)
}

fn json_string(value: &serde_json::Value, key: &str, context: &str) -> Result<String, String> {
    value
        .get(key)
        .and_then(serde_json::Value::as_str)
        .map(ToOwned::to_owned)
        .ok_or_else(|| format!("{context}: missing or non-string '{key}'"))
}

fn json_array<'a>(
    value: &'a serde_json::Value,
    key: &str,
    context: &str,
) -> Result<&'a Vec<serde_json::Value>, String> {
    value
        .get(key)
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| format!("{context}: missing or non-array '{key}'"))
}

fn member_name_set(members: &[Member]) -> BTreeSet<String> {
    members.iter().map(|member| member.name.clone()).collect()
}

fn push_violation(violations: &mut Vec<Violation>, rule: u8, crate_name: &str, message: String) {
    violations.push(Violation {
        rule,
        crate_name: crate_name.to_owned(),
        message,
    });
}

fn check_table_consistency(config: &Config, members: &[Member], violations: &mut Vec<Violation>) {
    let member_names = member_name_set(members);

    for member in members {
        let in_crates = config.crates.contains_key(&member.name);
        let in_exempt = config.exempt.contains(&member.name);
        if !in_crates && !in_exempt {
            push_violation(
                violations,
                0,
                &member.name,
                "member is neither in [crates] nor in exempt".to_owned(),
            );
        }
        if in_crates && in_exempt {
            push_violation(
                violations,
                0,
                &member.name,
                "member is in both [crates] and exempt".to_owned(),
            );
        }
    }

    for name in config.crates.keys() {
        if !member_names.contains(name) {
            push_violation(
                violations,
                0,
                name,
                "[crates] entry is not a workspace member".to_owned(),
            );
        }
    }

    for name in &config.exempt {
        if !member_names.contains(name) {
            push_violation(
                violations,
                0,
                name,
                "exempt entry is not a workspace member".to_owned(),
            );
        }
    }

    for (crate_name, rule) in &config.crates {
        if let Some(internal) = &rule.internal {
            for dependency in internal {
                match config.crates.get(dependency) {
                    Some(target) if target.layer > rule.layer => push_violation(
                        violations,
                        0,
                        crate_name,
                        format!(
                            "internal entry '{dependency}' has layer {} above layer {}",
                            target.layer, rule.layer
                        ),
                    ),
                    None => push_violation(
                        violations,
                        0,
                        crate_name,
                        format!("internal entry '{dependency}' is not in [crates]"),
                    ),
                    Some(_) => {}
                }
            }
        }

        for dependency in &rule.same_layer {
            match config.crates.get(dependency) {
                Some(target) if target.layer != rule.layer => push_violation(
                    violations,
                    0,
                    crate_name,
                    format!(
                        "same_layer entry '{dependency}' has layer {} instead of layer {}",
                        target.layer, rule.layer
                    ),
                ),
                None => push_violation(
                    violations,
                    0,
                    crate_name,
                    format!("same_layer entry '{dependency}' is not in [crates]"),
                ),
                Some(_) => {}
            }
        }

        for file in &rule.unsafe_modules {
            if file.contains("..") || Path::new(file).is_absolute() {
                push_violation(
                    violations,
                    0,
                    crate_name,
                    format!("unsafe_modules entry '{file}' must be relative and contain no '..'"),
                );
            }
        }
    }

    for (external, owner) in &config.owned {
        if !config.crates.contains_key(owner) {
            push_violation(
                violations,
                0,
                owner,
                format!("owned entry '{external}' owner '{owner}' is not in [crates]"),
            );
        }
    }

    for name in &config.network_allowed {
        match config.crates.get(name) {
            Some(rule) if rule.layer < 4 => push_violation(
                violations,
                0,
                name,
                format!(
                    "network.allowed entry '{name}' has layer {} below 4",
                    rule.layer
                ),
            ),
            None => push_violation(
                violations,
                0,
                name,
                format!("network.allowed entry '{name}' is not in [crates]"),
            ),
            Some(_) => {}
        }
    }
}

fn check_dependencies(config: &Config, members: &[Member], violations: &mut Vec<Violation>) {
    let member_names = member_name_set(members);
    let network_allowed: BTreeSet<String> = config
        .network_allowed
        .iter()
        .map(|name| canonical(name))
        .collect();

    for member in members {
        for dependency in &member.dependencies {
            check_owned_dependency(config, member, &dependency.name, violations);
            check_network_dependency(
                config,
                member,
                &dependency.name,
                &network_allowed,
                violations,
            );
            check_layer_dependency(config, member, &dependency.name, &member_names, violations);
        }
    }
}

fn canonical(name: &str) -> String {
    name.replace('_', "-")
}

fn named_dependency(dependency: &str, displayed: &str, suffix: &str) -> String {
    if dependency == displayed {
        format!("depends on {dependency} ({suffix})")
    } else {
        format!("depends on {dependency} ({displayed}, {suffix})")
    }
}

fn check_owned_dependency(
    config: &Config,
    member: &Member,
    dependency: &str,
    violations: &mut Vec<Violation>,
) {
    for (external, owner) in &config.owned {
        if canonical(dependency) == canonical(external)
            && canonical(&member.name) != canonical(owner)
        {
            let message = named_dependency(dependency, external, &format!("owned by {owner}"));
            push_violation(violations, 5, &member.name, message);
        }
    }
}

fn check_network_dependency(
    config: &Config,
    member: &Member,
    dependency: &str,
    network_allowed: &BTreeSet<String>,
    violations: &mut Vec<Violation>,
) {
    if network_allowed.contains(&canonical(&member.name)) {
        return;
    }
    for network_crate in &config.network_crates {
        if canonical(dependency) == canonical(network_crate) {
            let message = named_dependency(
                dependency,
                network_crate,
                "network crate; not in network.allowed",
            );
            push_violation(violations, 18, &member.name, message);
        }
    }
}

fn check_layer_dependency(
    config: &Config,
    member: &Member,
    dependency: &str,
    member_names: &BTreeSet<String>,
    violations: &mut Vec<Violation>,
) {
    // A crate is not its own internal dependency.
    if dependency == member.name || !member_names.contains(dependency) {
        return;
    }

    let source_exempt = config.exempt.contains(&member.name);
    let target_exempt = config.exempt.contains(dependency);
    let source_rule = config.crates.get(&member.name);
    let target_rule = config.crates.get(dependency);

    if source_exempt && target_exempt {
        return;
    }
    if source_exempt {
        if target_rule.is_some() {
            push_violation(
                violations,
                1,
                &member.name,
                format!(
                    "depends on {dependency} (exempt crates must not depend on non-exempt crates)"
                ),
            );
        }
        return;
    }
    if target_exempt {
        if source_rule.is_some() {
            push_violation(
                violations,
                1,
                &member.name,
                format!(
                    "depends on {dependency} (non-exempt crates must not depend on exempt crates)"
                ),
            );
        }
        return;
    }

    let (Some(source_rule), Some(target_rule)) = (source_rule, target_rule) else {
        return;
    };

    if target_rule.layer > source_rule.layer {
        push_violation(
            violations,
            1,
            &member.name,
            format!(
                "depends on {dependency} (layer {} crate must not depend on layer {} crate)",
                source_rule.layer, target_rule.layer
            ),
        );
    } else if target_rule.layer == source_rule.layer {
        let permitted = source_rule.same_layer.contains(dependency)
            || source_rule
                .internal
                .as_ref()
                .is_some_and(|internal| internal.contains(dependency));
        if !permitted {
            let rule = match source_rule.layer {
                2 => 3,
                4 => 4,
                _ => 2,
            };
            push_violation(
                violations,
                rule,
                &member.name,
                format!(
                    "depends on {dependency} (layer {} crates must not use each other)",
                    source_rule.layer
                ),
            );
        }
    } else if let Some(internal) = &source_rule.internal
        && !internal.contains(dependency)
    {
        push_violation(
            violations,
            2,
            &member.name,
            format!(
                "depends on {dependency} (layer {} dependency is missing from internal)",
                target_rule.layer
            ),
        );
    }
}

fn check_transitive_network(config: &Config, members: &[Member], violations: &mut Vec<Violation>) {
    let member_names = member_name_set(members);
    let network_allowed: BTreeSet<String> = config
        .network_allowed
        .iter()
        .map(|name| canonical(name))
        .collect();

    let mut graph: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for member in members {
        graph.insert(member.name.clone(), BTreeSet::new());
    }
    for member in members {
        for dependency in &member.dependencies {
            if dependency.name != member.name
                && member_names.contains(&dependency.name)
                && let Some(neighbours) = graph.get_mut(&member.name)
            {
                neighbours.insert(dependency.name.clone());
            }
        }
    }

    for member in members {
        let Some(rule) = config.crates.get(&member.name) else {
            continue;
        };
        if rule.layer > 3 {
            continue;
        }

        let mut stack: Vec<String> = graph
            .get(&member.name)
            .cloned()
            .unwrap_or_default()
            .iter()
            .cloned()
            .collect();
        let mut visited = BTreeSet::new();
        while let Some(current) = stack.pop() {
            if !visited.insert(current.clone()) {
                continue;
            }
            if current != member.name && network_allowed.contains(&canonical(&current)) {
                push_violation(
                    violations,
                    18,
                    &member.name,
                    format!(
                        "depends (directly or transitively) through members on {current} (network-allowed crate)"
                    ),
                );
            }
            if let Some(neighbours) = graph.get(&current) {
                for neighbour in neighbours {
                    if !visited.contains(neighbour) {
                        stack.push(neighbour.clone());
                    }
                }
            }
        }
    }
}

fn check_unsafe_rules(
    config: &Config,
    members: &[Member],
    violations: &mut Vec<Violation>,
) -> Result<(), String> {
    for member in members {
        check_deny_attributes(member, violations);
        check_allow_attributes(config, member, violations)?;
    }
    Ok(())
}

/// The core must not treat the engine's own components in a special way, so it must not know
/// their names.
fn check_engine_names(
    config: &Config,
    members: &[Member],
    violations: &mut Vec<Violation>,
) -> Result<(), String> {
    for member in members {
        let rule = config.crates.get(&member.name);
        let Some(allowed) = rule.and_then(|rule| rule.engine_names.as_ref()) else {
            continue;
        };
        let source = member.dir.join("src");
        let mut files = Vec::new();
        collect_rs_files(&source, &member.dir, &mut files)
            .map_err(|error| format!("cannot list {}: {error}", source.display()))?;
        for path in files {
            let relative = relative_path(&member.dir, &path);
            if allowed.contains(&relative) {
                continue;
            }
            let bytes = fs::read(&path)
                .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
            let names = bytes
                .windows(6)
                .enumerate()
                .filter(|(_, text)| *text == b"\"rowl.");
            for (position, _) in names {
                let line = line_of(&bytes, position);
                let message = format!("{relative}:{line}: names a component of the engine");
                push_violation(violations, 8, &member.name, message);
            }
        }
    }
    Ok(())
}

fn target_is_checked(target: &Target) -> bool {
    target.kind.iter().any(|kind| {
        matches!(
            kind.as_str(),
            "lib" | "rlib" | "dylib" | "cdylib" | "staticlib" | "proc-macro" | "bin"
        )
    })
}

fn read_source_file(crate_dir: &Path, path: &Path) -> Option<Vec<u8>> {
    if path.is_relative()
        && let Ok(bytes) = fs::read(crate_dir.join(path))
    {
        return Some(bytes);
    }
    fs::read(path).ok()
}

fn check_deny_attributes(member: &Member, violations: &mut Vec<Violation>) {
    for target in &member.targets {
        if !target_is_checked(target) {
            continue;
        }
        let relative = relative_path(&member.dir, &target.src_path);
        let has_deny = read_source_file(&member.dir, &target.src_path).is_some_and(|bytes| {
            let stripped = strip_comments_and_literals(&bytes);
            scan_attributes(&stripped).has_deny
        });
        if !has_deny {
            push_violation(
                violations,
                7,
                &member.name,
                format!("{relative}: missing #![deny(unsafe_code)]"),
            );
        }
    }
}

fn check_allow_attributes(
    config: &Config,
    member: &Member,
    violations: &mut Vec<Violation>,
) -> Result<(), String> {
    let unsafe_modules: BTreeSet<String> = config
        .crates
        .get(&member.name)
        .map(|rule| {
            rule.unsafe_modules
                .iter()
                .map(|path| normalize_relative_path(path))
                .collect()
        })
        .unwrap_or_default();

    let mut files = Vec::new();
    collect_rs_files(&member.dir, &member.dir, &mut files)
        .map_err(|error| format!("cannot list {}: {error}", member.dir.display()))?;
    for path in files {
        let relative = relative_path(&member.dir, &path);
        if unsafe_modules.contains(&relative) {
            continue;
        }
        let Some(bytes) = read_source_file(&member.dir, &path) else {
            push_violation(
                violations,
                7,
                &member.name,
                format!("{relative}: cannot be read"),
            );
            continue;
        };
        let stripped = strip_comments_and_literals(&bytes);
        let scan = scan_attributes(&stripped);
        for line in scan.allow_lines {
            push_violation(
                violations,
                7,
                &member.name,
                format!("{relative}:{line}: allows unsafe_code"),
            );
        }
    }
    Ok(())
}

/// Fails on anything unreadable: a skipped file could hide a violation.
fn collect_rs_files(dir: &Path, crate_dir: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    let mut paths = fs::read_dir(dir)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<io::Result<Vec<_>>>()?;
    paths.sort();

    for path in paths {
        let file_type = fs::symlink_metadata(&path)?.file_type();

        if file_type.is_symlink() {
            if !path.is_dir() && has_rs_extension(&path) {
                files.push(path);
            }
            continue;
        }

        if file_type.is_dir() {
            let direct_target = dir == crate_dir
                && path
                    .file_name()
                    .is_some_and(|name| name.to_str() == Some("target"));
            if direct_target || path.join("Cargo.toml").is_file() {
                continue;
            }
            collect_rs_files(&path, crate_dir, files)?;
        } else if file_type.is_file() && has_rs_extension(&path) {
            files.push(path);
        }
    }
    Ok(())
}

fn has_rs_extension(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.to_str() == Some("rs"))
}

fn relative_path(base: &Path, path: &Path) -> String {
    let relative = path.strip_prefix(base).unwrap_or(path);
    relative
        .components()
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

fn normalize_relative_path(path: &str) -> String {
    Path::new(path)
        .components()
        .filter(|component| !matches!(component, Component::CurDir))
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

fn scan_attributes(bytes: &[u8]) -> AttributeScan {
    let mut scan = AttributeScan {
        has_deny: false,
        allow_lines: Vec::new(),
    };
    // Only inner attributes before the first item cover the whole crate.
    let mut in_header = true;
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index].is_ascii_whitespace() {
            index += 1;
            continue;
        }
        let Some((content_start, content_end, inner)) = attribute_span(bytes, index) else {
            in_header = false;
            index += 1;
            continue;
        };
        in_header &= inner;
        if in_header && inner_attribute_is_deny(bytes, content_start, content_end) {
            scan.has_deny = true;
        }
        collect_allow_lines(
            bytes,
            index,
            content_start,
            content_end,
            &mut scan.allow_lines,
        );
        index = content_end + 1;
    }
    scan
}

fn attribute_span(bytes: &[u8], start: usize) -> Option<(usize, usize, bool)> {
    if bytes.get(start) != Some(&b'#') {
        return None;
    }
    let mut bracket = skip_whitespace(bytes, start + 1);
    let inner = bytes.get(bracket) == Some(&b'!');
    if inner {
        bracket = skip_whitespace(bytes, bracket + 1);
    }
    if bytes.get(bracket) != Some(&b'[') {
        return None;
    }
    let content_end = find_matching(bytes, bracket, b'[', b']')?;
    Some((bracket + 1, content_end, inner))
}

fn inner_attribute_is_deny(bytes: &[u8], start: usize, end: usize) -> bool {
    let cursor = skip_whitespace(bytes, start);
    let Some((name_start, name_end)) = identifier(bytes, cursor) else {
        return false;
    };
    let name = &bytes[name_start..name_end];
    if name != b"deny".as_slice() && name != b"forbid".as_slice() {
        return false;
    }
    let open = skip_whitespace(bytes, name_end);
    if open >= end || bytes.get(open) != Some(&b'(') {
        return false;
    }
    let Some(close) = find_matching(bytes, open, b'(', b')') else {
        return false;
    };
    arguments_contain_unsafe_code(bytes, open + 1, close.min(end))
}

fn collect_allow_lines(
    bytes: &[u8],
    attribute_start: usize,
    start: usize,
    end: usize,
    lines: &mut Vec<usize>,
) {
    let mut cursor = start;
    while cursor < end {
        let Some((word_start, word_end)) = identifier(bytes, cursor) else {
            cursor += 1;
            continue;
        };
        let word = &bytes[word_start..word_end];
        if word == b"allow".as_slice() || word == b"warn".as_slice() || word == b"expect".as_slice()
        {
            let open = skip_whitespace(bytes, word_end);
            if open < end
                && bytes[open] == b'('
                && let Some(close) = find_matching(bytes, open, b'(', b')')
            {
                if arguments_contain_unsafe_code(bytes, open + 1, close.min(end)) {
                    lines.push(line_of(bytes, attribute_start));
                }
                cursor = close + 1;
                continue;
            }
        }
        cursor = word_end;
    }
}

fn arguments_contain_unsafe_code(bytes: &[u8], start: usize, end: usize) -> bool {
    let mut cursor = start;
    while cursor < end {
        let Some((word_start, word_end)) = identifier(bytes, cursor) else {
            cursor += 1;
            continue;
        };
        if &bytes[word_start..word_end] == b"unsafe_code".as_slice() {
            return true;
        }
        cursor = word_end;
    }
    false
}

fn find_matching(bytes: &[u8], open_index: usize, open: u8, close: u8) -> Option<usize> {
    let mut depth = 0usize;
    for (index, &byte) in bytes.iter().enumerate().skip(open_index) {
        match byte {
            _ if byte == open => depth += 1,
            _ if byte == close => {
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}

fn identifier(bytes: &[u8], start: usize) -> Option<(usize, usize)> {
    let first = *bytes.get(start)?;
    if !is_identifier_start(first) {
        return None;
    }
    let mut end = start + 1;
    while end < bytes.len() && is_identifier_continue(bytes[end]) {
        end += 1;
    }
    Some((start, end))
}

fn is_identifier_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_'
}

fn is_identifier_continue(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn skip_whitespace(bytes: &[u8], mut index: usize) -> usize {
    while index < bytes.len() && bytes[index].is_ascii_whitespace() {
        index += 1;
    }
    index
}

fn line_of(bytes: &[u8], position: usize) -> usize {
    1 + bytes
        .iter()
        .take(position.min(bytes.len()))
        .filter(|byte| **byte == b'\n')
        .count()
}

fn strip_comments_and_literals(input: &[u8]) -> Vec<u8> {
    let mut stripped = input.to_vec();
    let mut index = 0;
    while index < input.len() {
        if starts_with(input, index, b"//") {
            let end = line_comment_end(input, index);
            blank(&mut stripped[index..end]);
            index = end;
            continue;
        }
        if starts_with(input, index, b"/*") {
            let end = block_comment_end(input, index);
            blank(&mut stripped[index..end]);
            index = end;
            continue;
        }
        if let Some(end) = literal_end(input, index) {
            blank(&mut stripped[index..end]);
            index = end;
            continue;
        }
        index += 1;
    }
    stripped
}

fn blank(bytes: &mut [u8]) {
    for byte in bytes.iter_mut() {
        if *byte != b'\n' {
            *byte = b' ';
        }
    }
}

fn starts_with(bytes: &[u8], start: usize, prefix: &[u8]) -> bool {
    bytes
        .get(start..start + prefix.len())
        .is_some_and(|slice| slice == prefix)
}

fn line_comment_end(input: &[u8], start: usize) -> usize {
    let mut end = start + 2;
    while end < input.len() && input[end] != b'\n' {
        end += 1;
    }
    end
}

fn block_comment_end(input: &[u8], start: usize) -> usize {
    let mut depth = 1usize;
    let mut index = start + 2;
    while index < input.len() && depth > 0 {
        if starts_with(input, index, b"/*") {
            depth += 1;
            index += 2;
        } else if starts_with(input, index, b"*/") {
            depth -= 1;
            index += 2;
        } else {
            index += 1;
        }
    }
    index
}

fn literal_end(input: &[u8], start: usize) -> Option<usize> {
    let first = *input.get(start)?;
    if first == b'"' {
        return normal_string_end(input, start);
    }
    if let Some(end) = raw_string_end(input, start) {
        return Some(end);
    }
    if first == b'b' && input.get(start + 1) == Some(&b'"') {
        return normal_string_end(input, start + 1);
    }
    if first == b'c' && input.get(start + 1) == Some(&b'"') {
        return normal_string_end(input, start + 1);
    }
    if first == b'b' && input.get(start + 1) == Some(&b'\'') {
        return char_literal_end(input, start + 1);
    }
    if first == b'\'' {
        return char_literal_end(input, start);
    }
    None
}

fn normal_string_end(input: &[u8], quote_index: usize) -> Option<usize> {
    let mut index = quote_index + 1;
    while index < input.len() {
        match input[index] {
            b'\\' => index += 2,
            b'"' => return Some(index + 1),
            _ => index += 1,
        }
    }
    Some(index.min(input.len()))
}

fn raw_string_end(input: &[u8], start: usize) -> Option<usize> {
    let first = *input.get(start)?;
    let mut cursor = start;
    if first == b'r' {
        cursor += 1;
    } else if (first == b'b' || first == b'c') && input.get(start + 1) == Some(&b'r') {
        cursor += 2;
    } else {
        return None;
    }

    let mut hashes = 0usize;
    while input.get(cursor) == Some(&b'#') {
        hashes += 1;
        cursor += 1;
    }
    if input.get(cursor) != Some(&b'"') {
        return None;
    }
    cursor += 1;

    while cursor < input.len() {
        if input[cursor] == b'"'
            && (0..hashes).all(|offset| input.get(cursor + 1 + offset) == Some(&b'#'))
        {
            return Some(cursor + 1 + hashes);
        }
        cursor += 1;
    }
    Some(input.len())
}

fn char_literal_end(input: &[u8], quote_index: usize) -> Option<usize> {
    let mut index = quote_index + 1;
    let first = *input.get(index)?;
    if first == b'\'' || first == b'\n' || first == b'\r' {
        return None;
    }

    if first == b'\\' {
        index += 1;
        let escape = *input.get(index)?;
        if escape == b'u' {
            index += 1;
            if input.get(index) != Some(&b'{') {
                return None;
            }
            index += 1;
            let digits_start = index;
            while matches!(input.get(index), Some(byte) if byte.is_ascii_hexdigit()) {
                index += 1;
            }
            if index == digits_start || input.get(index) != Some(&b'}') {
                return None;
            }
            index += 1;
        } else if escape == b'x' {
            index += 1;
            for _ in 0..2 {
                if !matches!(input.get(index), Some(byte) if byte.is_ascii_hexdigit()) {
                    return None;
                }
                index += 1;
            }
        } else {
            index += 1;
        }
    } else {
        index += utf8_sequence_len(first)?;
    }

    if input.get(index) == Some(&b'\'') {
        Some(index + 1)
    } else {
        None
    }
}

fn utf8_sequence_len(first: u8) -> Option<usize> {
    if first < 0x80 {
        Some(1)
    } else if first >= 0xF0 {
        Some(4)
    } else if first >= 0xE0 {
        Some(3)
    } else if first >= 0xC0 {
        Some(2)
    } else {
        None
    }
}

fn check_workspace_inheritance(
    members: &[Member],
    violations: &mut Vec<Violation>,
) -> Result<(), String> {
    for member in members {
        let text = fs::read_to_string(&member.manifest_path)
            .map_err(|error| format!("cannot read {}: {error}", member.manifest_path.display()))?;
        let manifest = text
            .parse::<toml::Table>()
            .map_err(|error| format!("cannot parse {}: {error}", member.manifest_path.display()))?;

        let mut tables = Vec::new();
        collect_dependency_tables(&manifest, &mut tables)
            .map_err(|message| format!("{}: {message}", member.manifest_path.display()))?;

        for table in tables {
            for (name, value) in table {
                if !inherits_workspace(value) {
                    push_violation(
                        violations,
                        9,
                        &member.name,
                        format!("dependency '{name}' must inherit with workspace = true"),
                    );
                }
            }
        }
    }
    Ok(())
}

fn collect_dependency_tables<'a>(
    manifest: &'a toml::Table,
    tables: &mut Vec<&'a toml::Table>,
) -> Result<(), String> {
    for key in [
        "dependencies",
        "dev-dependencies",
        "build-dependencies",
        "dev_dependencies",
        "build_dependencies",
    ] {
        if let Some(value) = manifest.get(key) {
            let table = value
                .as_table()
                .ok_or_else(|| format!("{key}: expected a table"))?;
            tables.push(table);
        }
    }

    if let Some(target_value) = manifest.get("target") {
        let target_table = target_value
            .as_table()
            .ok_or_else(|| "target: expected a table".to_owned())?;
        for (target_name, target_value) in target_table {
            let target_table = target_value
                .as_table()
                .ok_or_else(|| format!("target.{target_name}: expected a table"))?;
            for key in [
                "dependencies",
                "dev-dependencies",
                "build-dependencies",
                "dev_dependencies",
                "build_dependencies",
            ] {
                if let Some(value) = target_table.get(key) {
                    let table = value
                        .as_table()
                        .ok_or_else(|| format!("target.{target_name}.{key}: expected a table"))?;
                    tables.push(table);
                }
            }
        }
    }
    Ok(())
}

fn inherits_workspace(value: &toml::Value) -> bool {
    let Some(table) = value.as_table() else {
        return false;
    };
    table.get("workspace") == Some(&toml::Value::Boolean(true))
        && !table.contains_key("version")
        && !table.contains_key("path")
        && !table.contains_key("git")
}
