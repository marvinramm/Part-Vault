# Changelog

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project uses [Semantic Versioning](https://semver.org/).

## [0.1.2] - 2027-01-01

### Fixed
- **Shares opened in GNOME Files** (`smb://` in the sidebar): every check in failed with `Operation not supported (os error 95)`.
- Two computers that checked in the same part within a fraction of a second could get the same version number, and one version replaced the other.

## [0.1.1] - 2027-01-01

### Added
- The zip contains the licence and the notices of the software compiled into the plugin.

## [0.1.0] - 2027-01-01

### Added
- **Versions** panel: check in the open design with a comment, see its versions, and bring an old one back.
- **Parts** panel: the workspace's checked-in parts as a folder tree, with part number and newest version.
- **Add label**: an engraved or raised text on a flat face that follows part number and version, from a template of your own.
- Workspaces on a network share, used by several computers.
