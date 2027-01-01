<h1 align="center">Part Vault</h1>

<p align="center"><b>Versions, a parts list and self-updating 3D labels for <a href="https://github.com/tangency-labs/solidcraft">SolidCraft</a>, in panels inside the program.</b></p>

<p align="center">
  <img src="https://img.shields.io/badge/SolidCraft-0.79%2B-2f6fed" alt="SolidCraft 0.79+">
  <img src="https://img.shields.io/badge/plugin-WebAssembly-654ff0?logo=webassembly&logoColor=white" alt="WebAssembly plugin">
  <a href="LICENSE.md"><img src="https://img.shields.io/badge/license-PolyForm%20Noncommercial-blue" alt="PolyForm Noncommercial"></a>
</p>

<p align="center"><img src="docs/images/hero.png" alt="Cover with the engraved label BR-100_v003" width="100%"></p>

The label on the part is a real feature of the model. Check in the next version and it changes from `BR-100_v003` to `BR-100_v004` by itself, so a printed part always says which version it is.

<p align="center"><img src="docs/images/versions.png" alt="The same part as v001, v002 and v003" width="100%"></p>

## Features

- **Versions**: check in the open design with a comment and bring an old version back. Each version is an ordinary `.sc` file.
- **Parts**: all checked-in parts of the workspace as a folder tree, with part number and newest version.
- **Labels**: engraved or raised text on any flat face, with size, depth, angle and font, from a template you choose.
- **Shared folders**: the workspace can be on an SMB share used by several computers. No server program needed. See [docs/shared-folder.md](docs/shared-folder.md).

![Parts library, Parts panel and Versions panel in SolidCraft](docs/images/panels.png)

The preview pictures on the left are SolidCraft's own **Parts library**. Point it at the same folder to browse and open designs, and use the Part Vault panels beside it for the versions.

## Installing

1. Download `part-vault-<version>.zip` from the [releases](https://github.com/marvinramm/Part-Vault/releases), or [build it](#building).
2. In SolidCraft open **Preferences › Plugins › Install plugin…** and choose the zip.
3. Choose your workspace folder, the folder with your designs, and confirm with **Install**.
4. Open the panels with **Part Vault › Parts and versions** in the Model tab.

## Using it

1. Save the design in the workspace folder.
2. **Add label**: click the place on a flat face, set the part number and the template, tick **Preview** to see it, then **Apply**.
3. **Check in**: type what changed. The label and the lists show the new version.
4. Save with Ctrl+S, so that the working file has the new number too.

To go back, pick a version and choose **Restore**. It replaces the design in the open tab, and your next check in makes it the newest version. Save or check in your changes first.

![The Add label form with its preview](docs/images/add-label.png)

### Label template

The default is `{part_number}_v{version:3}`, which gives `BR-100_v001`.

| Token | Is replaced by |
|---|---|
| `{part_number}` | The design's part number, or the file's name when it has none |
| `{version}`, `{version:3}` | The version, as `1` or with at least three digits as `001` |
| `{name}` | The design's name |
| `{revision}` `{project}` `{author}` | The design's properties |
| `{date}` | The date of the last check in |

The label is also the text parameter `PV_Label`. Any other sketch text can use it.

## Limits

- SolidCraft does not let a plugin show pictures in a panel or open a file in a new tab. Both are done by the Parts library.
- In a newly opened tab the Parts panel is empty until you choose **Refresh**.
- Designs show up under Parts after their first check in.
- A design that was moved to another folder is listed there after you open it and choose **Refresh**.
- Dates are in Central European Time.

## Building

Needs Rust with the `wasm32-unknown-unknown` target, [`wasm-tools`](https://github.com/bytecodealliance/wasm-tools), and `solidcraft-cli` 0.79 or newer (or its path in `SOLIDCRAFT_CLI`).

```sh
./build.sh
```

This runs the unit tests, builds the component, runs the cases in `part-vault/tests` on a real SolidCraft and writes the zip to `dist/`.

```
src/            the plugin (Rust)
part-vault/     manifest and test cases
wit/            SolidCraft's plugin interface
docs/           shared folders, pictures
tools/render/   Blender scene of the pictures above
```

## License

[PolyForm Noncommercial 1.0.0](LICENSE.md): free for private and other noncommercial use. For commercial use see [COMMERCIAL.md](COMMERCIAL.md). The interface in `wit/` is SolidCraft's, under Apache 2.0. The software compiled into the plugin is listed in [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).

Part Vault is an independent project and not affiliated with the makers of SolidCraft.
