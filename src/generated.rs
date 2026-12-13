//! Generated public SDK inputs. The public SDK bindings are build output, not
//! committed: a projection that reads one generates it inside its snapshot
//! with `scripts/contracts/generate-public-sdk.py`, from the snapshot's own
//! committed sources at the source revision.

use std::path::Path;
use std::process::Command;

use crate::{Error, Result};

const GENERATOR: &str = "scripts/contracts/generate-public-sdk.py";

/// The committed sources the generator reads (its `--list` `source` lines).
// hand-list: Capobara plans projections without running Python; the
// `matches_generator_list` test keeps this equal to the generator's --list.
pub const SOURCES: &[&str] = &[
    "proto/deixicpublic/v1/sdk.proto",
    "sdk/deixic/typescript/protocol-aliases.ts.in",
];

/// Each generated output and the generator target that writes it.
// hand-list: same reason as SOURCES.
pub const OUTPUTS: &[(&str, &str)] = &[
    ("go", "gen/go/deixicpublic/v1/sdk.pb.go"),
    (
        "go",
        "gen/go/deixicpublic/v1/deixicpublicv1connect/sdk.connect.go",
    ),
    ("openapi", "gen/openapi/deixicpublic/v1/sdk.openapi.yaml"),
    ("python", "sdk/deixic/python/src/deixicpublic/v1/sdk_pb2.py"),
    (
        "terraform",
        "sdk/terraform-provider-deixic/internal/publicproto/sdk.pb.go",
    ),
    ("typescript", "sdk/deixic/typescript/src/protocol.ts"),
];

fn covers(root: &str, path: &str) -> bool {
    path == root || path.starts_with(&format!("{}/", root.trim_end_matches('/')))
}

/// The generator targets whose outputs fall under `roots`, sorted and unique.
pub fn targets(roots: &[String]) -> Vec<&'static str> {
    let mut targets: Vec<&'static str> = OUTPUTS
        .iter()
        .filter(|(_, path)| roots.iter().any(|root| covers(root, path)))
        .map(|(target, _)| *target)
        .collect();
    targets.sort_unstable();
    targets.dedup();
    targets
}

/// `roots` plus the generator's committed sources when any root reads a
/// generated output, so a source change re-runs the projection and the
/// snapshot carries what generation reads.
pub fn with_sources(mut roots: Vec<String>) -> Vec<String> {
    if !targets(&roots).is_empty() {
        for source in SOURCES {
            if !roots.iter().any(|root| root == source) {
                roots.push((*source).to_string());
            }
        }
    }
    roots
}

/// Generates the outputs under `roots` into `snapshot` from the snapshot's
/// own sources, with the generator, templates and pinned tools of the
/// checkout at `source_root`.
pub fn generate(source_root: &Path, snapshot: &Path, roots: &[String]) -> Result<()> {
    // A revision from before the bindings left git still carries them.
    let mut targets = targets(roots);
    targets.retain(|target| {
        OUTPUTS
            .iter()
            .any(|(owner, path)| owner == target && !snapshot.join(path).exists())
    });
    if targets.is_empty() {
        return Ok(());
    }
    #[allow(
        clippy::disallowed_methods,
        reason = "the public SDK generator is a reviewed process boundary"
    )]
    let mut command = Command::new("python3");
    command
        .arg(source_root.join(GENERATOR))
        .arg("--source-root")
        .arg(snapshot)
        .arg("--out")
        .arg(snapshot);
    for target in &targets {
        command.args(["--target", target]);
    }
    let output = command.output()?;
    if !output.status.success() {
        return Err(Error::Invalid(format!(
            "public SDK generation failed: {}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg_attr(
        not(feature = "mono-fixtures"),
        ignore = "requires --features mono-fixtures: reads scripts/contracts/generate-public-sdk.py from Mono"
    )]
    fn matches_generator_list() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        #[allow(clippy::disallowed_methods, reason = "test reads the generator's list")]
        let output = Command::new("python3")
            .arg(root.join(GENERATOR))
            .arg("--list")
            .output()
            .expect("python3 runs the generator");
        assert!(
            output.status.success(),
            "SDK generator --list failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let listed = String::from_utf8(output.stdout).expect("utf-8 list");
        let mut expected: Vec<String> = SOURCES
            .iter()
            .map(|path| format!("source {path}"))
            .collect();
        expected.extend(
            OUTPUTS
                .iter()
                .map(|(target, path)| format!("{target} {path}")),
        );
        assert_eq!(
            listed.lines().map(str::to_owned).collect::<Vec<_>>(),
            expected
        );
    }

    #[test]
    fn roots_select_targets_and_sources() {
        let go = vec![
            "gen/go/deixicpublic/v1/sdk.pb.go".to_string(),
            "sdk/deixic/go/go.mod".to_string(),
        ];
        assert_eq!(targets(&go), ["go"]);
        assert!(with_sources(go).iter().any(|root| root == SOURCES[0]));
        let terraform = vec!["sdk/terraform-provider-deixic/internal".to_string()];
        assert_eq!(targets(&terraform), ["terraform"]);
        let unrelated = vec!["products/corpus".to_string()];
        assert!(targets(&unrelated).is_empty());
        assert_eq!(with_sources(unrelated.clone()), unrelated);
    }
}
