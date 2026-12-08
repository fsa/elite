use std::process::Command;

fn git(args: &[&str], manifest_dir: &str) -> Option<String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(manifest_dir)
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn watch_git(manifest_dir: &str) {
    // Cargo должен учитывать изменения Git.
    for path in &["HEAD", "index", "packed-refs"] {
        if let Some(path) = git(
            &["rev-parse", "--git-path", path],
            manifest_dir,
        ) {
            println!("cargo:rerun-if-changed={path}");
        }
    }

    // Отслеживаем текущую ветку или detached HEAD.
    if let Some(reference) = git(
        &["symbolic-ref", "-q", "HEAD"],
        manifest_dir,
    ) {
        if let Some(path) = git(
            &["rev-parse", "--git-path", &reference],
            manifest_dir,
        ) {
            println!("cargo:rerun-if-changed={path}");
        }
    }

    // Изменения исходников могут менять состояние dirty.
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=Cargo.lock");
}

fn is_release_tag(tag: &str) -> bool {
    let Some(version) = tag.strip_prefix('v') else {
        return false;
    };

    let parts: Vec<&str> = version.split('.').collect();

    parts.len() == 3
        && parts.iter().all(|part| {
            !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit())
        })
}

fn format_version(raw: &str) -> Option<String> {
    let dirty = raw.ends_with("-dirty");
    let raw = raw.strip_suffix("-dirty").unwrap_or(raw);

    let (prefix, hash) = raw.rsplit_once("-g")?;
    let (tag, commits) = prefix.rsplit_once('-')?;

    if !is_release_tag(tag) {
        return None;
    }

    let version = tag.strip_prefix('v')?;

    if commits == "0" {
        return Some(if dirty {
            format!("{version}+dirty")
        } else {
            version.to_string()
        });
    }

    if !commits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }

    Some(if dirty {
        format!("{version}-dev.{commits}+{hash}.dirty")
    } else {
        format!("{version}-dev.{commits}+{hash}")
    })
}

fn main() {
    let manifest_dir =
        std::env::var("CARGO_MANIFEST_DIR").unwrap();

    println!("cargo:rerun-if-env-changed=PATH");

    watch_git(&manifest_dir);

    // Версия из Cargo.toml — запасной вариант.
    let cargo_version =
        std::env::var("CARGO_PKG_VERSION").unwrap();

    let version = git(
        &[
            "describe",
            "--tags",
            "--long",
            "--dirty",
            "--match",
            "v[0-9]*",
        ],
        &manifest_dir,
    )
    .and_then(|raw| format_version(&raw))
    .or_else(|| {
        // Если подходящего тега нет, используем hash коммита.
        git(
            &["rev-parse", "--short=7", "HEAD"],
            &manifest_dir,
        )
        .map(|hash| {
            let dirty = git(
                &["status", "--porcelain"],
                &manifest_dir,
            )
            .is_some_and(|status| !status.is_empty());

            if dirty {
                format!("{cargo_version}-dev+{hash}.dirty")
            } else {
                format!("{cargo_version}-dev+{hash}")
            }
        })
    })
    .unwrap_or(cargo_version);

    println!("cargo:rustc-env=ELITE_VERSION={version}");
}
