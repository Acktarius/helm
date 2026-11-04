## ADDED Requirements

### Requirement: Drive entries carry a cached removable-media classification
Each enumerated drive entry SHALL report media as `fixed`, `removable` or `unknown`. The value SHALL be determined inside the existing cached native probe, and reading it SHALL perform no filesystem or device I/O. The classification SHALL come from these sources:

- **Windows:** removable and optical drive types SHALL be `removable`. A fixed-type drive SHALL be `removable` when the storage property query reports a USB, SD or MMC bus, and otherwise `fixed`, including when that query fails.
- **Linux:** a mount SHALL be `removable` when its backing block device, or that device's parent disk, reports the kernel removable flag or sits on a USB bus, or when the mount point is under `/media/` or `/run/media/`. It SHALL be `fixed` when the flag reads 0 on a non-USB bus.
- **macOS:** a local mount under `/Volumes/` that is not the boot volume SHALL be `removable`, and other local mounts `fixed`.

Network-kind entries, and local entries that no source can classify, SHALL report `unknown`. A classification failure SHALL NOT drop the entry or fail enumeration. The pure classifiers SHALL be fixture-testable on every OS. `helm-cli drives` SHALL print the media value for each entry.

#### Scenario: Windows removable and USB drives are removable
- **WHEN** the Windows classifier is fed a removable-type drive, an optical drive, and a fixed drive whose bus is USB
- **THEN** all three report `removable`, and a fixed SATA drive reports `fixed`

#### Scenario: Linux fixture classifies media
- **WHEN** the Linux classifier is fed an ext4 root on a non-removable disk, a vfat mount under `/run/media/user/STICK` and an nfs mount
- **THEN** they report `fixed`, `removable` and `unknown` respectively

#### Scenario: Reading media does not probe
- **WHEN** the classification is read repeatedly from a cached snapshot
- **THEN** no additional native probe runs until an explicit refresh

#### Scenario: Classification failure keeps the drive
- **WHEN** the Windows bus query fails for a fixed-type drive, or the removable flag cannot be read for a Linux mount outside `/media/` and `/run/media/`
- **THEN** the drive is still enumerated with its kind and capacity, and reports `fixed` on Windows and `unknown` on Linux
