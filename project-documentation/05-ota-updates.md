# Over-the-air updates

> **Status: DESIGN. Nothing here is implemented as of v64.** The owner chose the
> screen, the GitHub releases, the restart and the strict naming. The technical
> details are a proposal. Update this page as the code appears.

## Goal

The owner opens **Settings > About device > Updates**, downloads the new version
over Wi-Fi and restarts. No computer and no TWRP.

v65 must be installed with TWRP, because it brings the new boot step. Later, TWRP
is only needed if the boot program or the kernel itself has to change.

## Release format

The repository also has other kinds of releases, so the name is strict:

```
tag:     asteroid-ota-galaxy-m11-vNN        regex ^asteroid-ota-galaxy-m11-v([1-9][0-9]*)$
assets:  asteroid-ota-galaxy-m11-vNN.json       manifest
         asteroid-ota-galaxy-m11-vNN.json.sig   Ed25519 signature of its exact bytes
         <sha256>.gz                            one per file
```

```json
{
  "format": 1,
  "device": "galaxy-m11",
  "version": 66,
  "min_boot": 65,
  "notes": "What changes, in Spanish",
  "files": [
    { "path": "init", "sha256": "...", "size": 27951112, "download": 11800000 },
    { "path": "apps/z17-wifi.apk", "sha256": "...", "size": 33265, "download": 30000 }
  ]
}
```

`files` lists every file the update manages. The phone downloads only those whose
hash it does not already have.

## Accepting a release

List all releases and never trust GitHub's "latest". Skip drafts and
pre-releases, take the highest version, and require **all** of this:

1. The tag matches the expression exactly.
2. The manifest and signature exist with the same name.
3. The signature is valid for the public key built into the program.
4. `format` is known, `device` is `galaxy-m11`, `version` equals the tag number.
5. `version` is higher than the running one, and `min_boot` is not above the
   installed boot program.
6. Paths are `init` or `apps/<name>.apk` / `apps/<name>/<piece>.apk`. Anything
   with `..`, a leading `/` or other characters rejects the whole release.

A release that fails is ignored, with the reason in the log, and the next one is
tried. The name finds the update; the **signature** is what makes it trustworthy.

## Keys

- Ed25519. `ring` is already a dependency, through `rustls`.
- The private key stays on the owner's computer, outside the repository, with an
  offline backup. It must never be printed, committed or uploaded.
- If it is lost, a new public key has to be installed once with TWRP.

## Files on the phone

```
/data/android2rust/ota/
  vNN.new/     being downloaded; can be resumed
  vNN/         complete and checked: init, apps/, manifest and signature
  current      number of the active version
  previous     number to go back to
  attempts     unfinished boots of the active version
```

Files of an active version take priority over those with the same path in
`/data/android2rust`. The base system is never modified, which makes going back
simple.

## Downloading

1. Check free space: twice the size, plus a margin.
2. Fetch each file over HTTPS straight to disk, resuming with `Range`. `http.rs`
   currently keeps the whole body in memory, so it needs a streaming version.
3. Decompress with the size limit of the manifest; check size and SHA-256.
4. `fsync` files and folder, then rename `vNN.new` to `vNN`.
5. Write `current` and `previous` with a temporary file and a rename.

Send no identifier of the device or its owner. Use a generic `User-Agent`, which
GitHub requires. Its anonymous API has a request limit: check when the owner asks,
not in a loop. HTTPS needs a correct clock and the phone's may be wrong; set it
from the network first, and never disable certificate checks.

Nothing is downloaded, activated or restarted without a tap.

## Booting

The boot program becomes a small relay, as early as possible after mounting
`/data`, before opening the display, USB or hardware:

1. Read `current`. Continue as usual if there is none, or if it is not higher
   than the version of the boot program itself.
2. Verify the manifest signature and the hash of `init`.
3. If `attempts` is 2, go back to `previous`, or to the boot program.
4. Add 1 to `attempts`, `fsync`, and `execve` the new `init`, still PID 1. Set an
   environment variable so that it does not relay again.
5. After the home screen is drawn and one minute without failures, the new
   version deletes `attempts`.

Notes for the implementation:

- `execve` ends every thread. The firmware helper must not be busy then.
- Mounts survive: the new program must accept that they already exist.
- The boot program is always the last resort, so it must keep working on its own.
- The TWRP installer must delete `ota/`, or an older update could take over.
- If `/data` cannot be read, the rescue system in `/cache` starts without updates.

## Publishing

A script should do everything except the final confirmation:

1. Build and test the ROM as in [the ROM guide](02-m11-rom.md).
2. Collect files from an **allow list**: our program, our apps, and free apps
   whose licence was checked. Never a deny list: a forgotten app would leak.
3. Compress, hash, write the manifest and sign it.
4. Check the result with the same Rust code the phone uses.
5. Upload as a draft, download it again, check it, and publish it after telling
   the owner. Credits and licences go in the release.

Proprietary apps, stores and their services, benchmarks and vendor files are never
published. They stay on the phone and updates do not touch them.

## Settings screen

Settings is the original AOSP app. The label "About emulated device" in its
resources is changed to "About device" when it is read (`layout.rs`,
`resolve_value`). Its AOSP resources already include a system update entry
(`config_show_system_update_settings`), which is the natural place to connect.
Follow the Wi-Fi example: our own app without a launcher icon, opened from
Settings by a redirect like `wifi_page` in `wifi17.rs`.

The page shows the installed version, the motto, a check button, the notes and
size of the new version, progress, and "Restart now".

## Tests to write

- Accepts a good release among unrelated, draft and badly named ones.
- Rejects: wrong signature, changed manifest, other device, same or older version,
  number different from the tag, dangerous paths, wrong hash, oversized file.
- Continues an interrupted download; reports lack of space.
- Power cut at each step: the phone starts with the old or the new version, never
  with a mixture.
- Two failed boots go back; one interrupted boot does not.
- Final proof: publish a small v66 and update a real v65 phone from Settings.

## Order of work

1. Format, signature and acceptance, with tests.
2. Boot relay and going back, tested in the emulator.
3. Download and Settings screen.
4. ROM v65 through TWRP, then the real update to v66.
