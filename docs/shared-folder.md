# A workspace on a network share

The workspace is an ordinary folder. It can be an SMB share of a NAS or a Windows PC that each computer mounts or maps to a drive. Part Vault needs no server program, no database and no container.

## Setting it up

1. Mount the share on each computer, so that it is a folder or a drive there.
2. Install the plugin on each computer and choose that folder as the workspace.
3. Under **Settings** give each computer a name. It is written beside the versions checked in there.

## When two computers work at once

| What happens | What Part Vault does |
|---|---|
| Both check in different parts | Both go through. Each computer writes a parts list of its own, and the panel shows them as one. |
| Both check in the same part at the same moment | One gets the number. The other is refused and nothing is overwritten. |
| The other computer checked in a version you do not have | Your check in is refused and names the version and the computer. Tick **Check in anyway** to put yours on top. |
| Both have the same design open | SolidCraft itself warns about this when you open the file, with a lock file beside it. |

Two designs are never merged. If both computers changed the same part, both states are kept as versions and you choose which one to go on with.

Rarely, a check in ends with `File exists (os error 17)`: two computers made the same folder at the same moment. Nothing was checked in. Check in again.

Other computers' check ins show after **Refresh**.

## What is in the folder

```
Enclosure/
  Cover.sc                    the working file
  versions/
    Cover_v001.sc             each version, an ordinary design file
    Cover_v002.sc
    Cover.json                numbers, dates, comments
_part-vault/
  c1/ c2/ ...                 one folder per computer: its parts list and a work file
  numbers/                    which version numbers are taken
```

The versions open without the plugin. Keep a `versions` folder beside its designs when you move them.

## Tested

With a Samba server and two separate SMB 3.1.1 mounts on Linux: simultaneous check ins of the same part and of different parts. Windows, macOS and sync services such as Nextcloud or OneDrive are not tested. A sync service does not take numbers at once on all computers, so use a mounted share when several people check in.
