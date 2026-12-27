//! Housekeeping of the image store: which images a VM still uses, what a
//! refresh would cost on the disk budget, and the removal of what nothing needs.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::config::Limits;
use crate::error::{LabError, Result};
use crate::image::{self, ImageInfo};
use crate::limits;
use crate::paths::Paths;
use crate::vm::meta::Meta;

/// Size assumed for the download of a base image when none exists yet.
const BASE_ESTIMATE: u64 = 600 << 20;
/// Size assumed for a ready image when none exists yet.
const READY_ESTIMATE: u64 = 1536 << 20;

/// Ready images some VM is backed by, read from every `meta.json`.
fn used_ready(paths: &Paths) -> Result<HashSet<PathBuf>> {
    let mut used = HashSet::new();
    let Ok(entries) = fs::read_dir(paths.vms_dir()) else {
        return Ok(used);
    };
    for entry in entries.filter_map(std::result::Result::ok) {
        let meta = entry.path().join("meta.json");
        if meta.is_file() {
            used.insert(Meta::read(&meta)?.ready_image);
        }
    }
    Ok(used)
}

/// Images nothing needs: ready images no VM is backed by (but `keep`), and
/// every base image except the newest. Base images are not needed once a
/// ready image has been built from them.
pub fn removable(paths: &Paths, keep: Option<&Path>) -> Result<Vec<ImageInfo>> {
    let used = used_ready(paths)?;
    let images = image::list_in(paths)?;
    let newest_base = images.iter().rfind(|i| i.kind == "base").map(|i| &i.path);
    Ok(images
        .iter()
        .filter(|i| match i.kind.as_str() {
            "ready" => !used.contains(&i.path) && keep != Some(i.path.as_path()),
            _ => Some(&i.path) != newest_base,
        })
        .cloned()
        .collect())
}

/// Delete the [`removable`] images (with their side files).
pub fn purge(paths: &Paths, keep: &Path) -> Result<Vec<PathBuf>> {
    let mut gone = Vec::new();
    for info in removable(paths, Some(keep))? {
        for file in [
            info.path.clone(),
            image::side(&info.path, "sha256"),
            image::side(&info.path, "sig"),
            // Legacy side file of images built before the version was in the name.
            image::side(&info.path, "seed"),
        ] {
            match fs::remove_file(&file) {
                Ok(()) => {}
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                Err(err) => {
                    return Err(LabError::Env(format!(
                        "cannot remove {}: {err}",
                        file.display()
                    )));
                }
            }
        }
        gone.push(info.path);
    }
    Ok(gone)
}

/// Bytes a refresh needs at most: a base and a ready image, each as big as
/// the newest one of its kind (or a typical size when there is none).
fn refresh_estimate(paths: &Paths) -> Result<u64> {
    let images = image::list_in(paths)?;
    let size = |kind: &str, default: u64| {
        images
            .iter()
            .rfind(|i| i.kind == kind)
            .map_or(default, |i| limits::allocated_bytes(&i.path))
    };
    Ok(size("base", BASE_ESTIMATE) + size("ready", READY_ESTIMATE))
}

/// Refuse a refresh that would exceed `disk_gb`; the error names the limit
/// and the images that can be deleted to make room.
pub fn check_refresh(paths: &Paths, limits: &Limits) -> Result<()> {
    let _lock = limits::lock(paths)?;
    let newest = image::list_in(paths)?
        .into_iter()
        .rfind(|i| i.kind == "ready")
        .map(|i| i.path);
    let names: Vec<String> = removable(paths, newest.as_deref())?
        .iter()
        .map(|i| i.path.display().to_string())
        .collect();
    let advice = if names.is_empty() {
        "remove VMs (`kailos-lab rm`): no unused image to delete".to_string()
    } else {
        format!("delete unused images: {}", names.join(", "))
    };
    limits::check_disk(limits, paths, refresh_estimate(paths)?, &advice)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::testing::TempDir;

    fn touch(path: &Path) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"image").unwrap();
    }

    /// Two base images, three ready images, and a VM backed by the oldest ready one.
    fn store(dir: &TempDir) -> Paths {
        let paths = Paths::new(dir.path().join("data"), dir.path().join("out"));
        for base in ["2026-12-01", "2026-12-15"] {
            let image = paths.base_image(base);
            touch(&image);
            touch(&image::side(&image, "sha256"));
            touch(&image::side(&image, "sig"));
        }
        for ready in ["2026-12-01", "2026-12-08", "2026-12-15"] {
            touch(&paths.ready_image(ready));
            touch(&image::side(&paths.ready_image(ready), "seed"));
        }
        fs::create_dir_all(paths.vm_dir("a").unwrap()).unwrap();
        Meta {
            name: "a".into(),
            memory_mb: 512,
            cpus: 1,
            ssh_port: 2200,
            ready_image: paths.ready_image("2026-12-01"),
        }
        .write(&paths.meta("a").unwrap())
        .unwrap();
        paths
    }

    // verifies: SPEC-0006/AC-5
    #[test]
    fn purge_removes_the_seed_file_with_its_image() {
        let dir = TempDir::new("prune-seed");
        let paths = store(&dir);
        purge(&paths, &paths.ready_image("2026-12-15")).unwrap();
        let seed = |date: &str| image::side(&paths.ready_image(date), "seed");
        assert!(!seed("2026-12-08").exists());
        assert!(seed("2026-12-01").is_file(), "a VM uses its image");
        assert!(seed("2026-12-15").is_file());
    }

    // verifies: SPEC-0005/AC-15
    #[test]
    fn purge_keeps_the_new_image_the_used_ones_and_the_newest_base() {
        let dir = TempDir::new("prune");
        let paths = store(&dir);
        let keep = paths.ready_image("2026-12-15");
        let gone = purge(&paths, &keep).unwrap();
        assert_eq!(
            gone,
            [
                paths.base_image("2026-12-01"),
                paths.ready_image("2026-12-08")
            ]
        );
        assert!(paths.ready_image("2026-12-01").is_file(), "a VM uses it");
        assert!(keep.is_file());
        assert!(paths.base_image("2026-12-15").is_file());
        let old = paths.base_image("2026-12-01");
        assert!(!image::side(&old, "sha256").exists());
        assert!(!image::side(&old, "sig").exists());
        assert!(
            image::side(&paths.base_image("2026-12-15"), "sig").is_file(),
            "the newest base keeps its side files"
        );
    }

    // verifies: SPEC-0005/AC-17
    #[test]
    fn a_refresh_over_the_disk_limit_is_refused_naming_the_limit_and_the_images() {
        let dir = TempDir::new("prune-limit");
        let paths = store(&dir);
        let tight = Limits {
            disk_gb: 0,
            ..Limits::default()
        };
        let err = check_refresh(&paths, &tight).unwrap_err();
        let LabError::Limit { name, detail } = &err else {
            panic!("expected a limit error, got {err}");
        };
        assert_eq!(name, "disk_gb");
        assert_eq!(err.exit_code(), 125);
        assert!(detail.contains(&paths.ready_image("2026-12-08").display().to_string()));
        assert!(!detail.contains("2026-12-15.qcow2"), "the newest is kept");
        check_refresh(&paths, &Limits::default()).unwrap();
    }

    // verifies: SPEC-0005/AC-17
    #[test]
    fn a_refused_refresh_without_unused_images_points_at_the_vms() {
        let dir = TempDir::new("prune-vms");
        let paths = Paths::new(dir.path().join("data"), dir.path().join("out"));
        let tight = Limits {
            disk_gb: 0,
            ..Limits::default()
        };
        let err = check_refresh(&paths, &tight).unwrap_err();
        assert!(err.to_string().contains("kailos-lab rm"), "{err}");
    }
}
