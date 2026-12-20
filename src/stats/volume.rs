//! Selection of the Volumes worth showing.

use super::Volume;

/// Keeps user-meaningful volumes: drops APFS system sub-volumes (they duplicate `/`),
/// zero-size volumes and repeated mount points, and labels unnamed volumes by mount point.
pub fn select_volumes(volumes: Vec<Volume>) -> Vec<Volume> {
    let mut selected: Vec<Volume> = Vec::new();
    for mut volume in volumes {
        if is_hidden(&volume) || has_mount_point(&selected, &volume.mount_point) {
            continue;
        }
        if volume.name.is_empty() {
            volume.name = volume.mount_point.clone();
        }
        selected.push(volume);
    }
    selected
}

/// APFS exposes system sub-volumes under this prefix that duplicate `/`.
const SYSTEM_VOLUMES_PREFIX: &str = "/System/Volumes/";

fn is_hidden(volume: &Volume) -> bool {
    volume.total_bytes == 0 || volume.mount_point.starts_with(SYSTEM_VOLUMES_PREFIX)
}

fn has_mount_point(volumes: &[Volume], mount_point: &str) -> bool {
    volumes
        .iter()
        .any(|volume| volume.mount_point == mount_point)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn volume(name: &str, mount_point: &str, total_bytes: u64) -> Volume {
        Volume {
            name: name.into(),
            mount_point: mount_point.into(),
            used_bytes: total_bytes / 2,
            total_bytes,
        }
    }

    #[test]
    fn select_volumes_applies_filter_rules() {
        struct Case {
            name: &'static str,
            input: Vec<Volume>,
            expected_mounts: Vec<&'static str>,
        }
        let cases = [
            Case {
                name: "system sub-volume dropped",
                input: vec![
                    volume("Macintosh HD", "/", 100),
                    volume("Data", "/System/Volumes/Data", 100),
                ],
                expected_mounts: vec!["/"],
            },
            Case {
                name: "zero total dropped",
                input: vec![
                    volume("Empty", "/Volumes/Empty", 0),
                    volume("Backup", "/Volumes/Backup", 10),
                ],
                expected_mounts: vec!["/Volumes/Backup"],
            },
            Case {
                name: "duplicate mount point dropped",
                input: vec![
                    volume("A", "/Volumes/A", 10),
                    volume("A again", "/Volumes/A", 10),
                ],
                expected_mounts: vec!["/Volumes/A"],
            },
            Case {
                name: "empty input",
                input: vec![],
                expected_mounts: vec![],
            },
        ];
        for case in cases {
            // Act
            let mounts: Vec<String> = select_volumes(case.input)
                .into_iter()
                .map(|volume| volume.mount_point)
                .collect();
            // Assert
            assert_eq!(mounts, case.expected_mounts, "{}", case.name);
        }
    }

    #[test]
    fn select_volumes_labels_unnamed_volume_by_mount_point() {
        // Arrange
        let input = vec![volume("", "/Volumes/Untitled", 10)];
        // Act
        let selected = select_volumes(input);
        // Assert
        assert_eq!(selected[0].name, "/Volumes/Untitled");
    }

    #[test]
    fn select_volumes_keeps_named_volume_label() {
        let selected = select_volumes(vec![volume("Backup", "/Volumes/Backup", 10)]);
        assert_eq!(selected[0].name, "Backup");
    }
}
