# mac-file-sync

A small macOS user-level file sync daemon written in Rust.

**MVP behavior:** watch one local directory, persist changed-file tasks in SQLite, copy stable files into an iCloud Drive directory, and periodically scan the source tree to repair missed filesystem events.

This is a one-way copy tool, not a bidirectional sync engine.

## Important limitations

- It does not delete files from iCloud when source files are deleted. This is intentional to avoid accidental data loss.
- A successful local copy does not prove that iCloud has uploaded the file to Apple's servers.
- File events are hints, not the source of truth. Startup and periodic reconciliation provide recovery.
- The MVP uses one worker and a simple retry policy. Test it on disposable folders before pointing it at important data.
- Symlinks are skipped. Ignore names are configured in `config/config.toml`.
- Keep the SQLite database outside iCloud Drive.

## Requirements

- macOS
- Rust toolchain (`rustup`, `cargo`)
- iCloud Drive enabled and signed in
- Permission for the process to read the source and write the target directories

## Configure

Edit `config/config.toml`.

Example:
```toml
source_dir = "/Users/alice/Code"
icloud_dir = "/Users/alice/Library/Mobile Documents/com~apple~CloudDocs/CodeBackup"
```

The target must not be inside the source directory.

## Build and run

```bash
cargo build --release
./target/release/mac-file-sync config/config.toml
```

Set logs:
```bash
RUST_LOG=mac_file_sync=debug ./target/release/mac-file-sync config/config.toml
```

The SQLite database is stored at:
`~/Library/Application Support/MacFileSync/mac-sync.db`

Stop with Ctrl-C. On shutdown the process stops accepting work; pending tasks remain in SQLite for the next launch.

## launchd (current user)

1. Build the release binary.
2. Edit `launchd/com.local.filesync.plist` and replace `YOUR_USER` with your macOS short username.
3. Copy it to `~/Library/LaunchAgents/`.
4. Load it:

```bash
mkdir -p ~/Library/LaunchAgents
cp launchd/com.local.filesync.plist ~/Library/LaunchAgents/
launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/com.local.filesync.plist
launchctl kickstart -k gui/$(id -u)/com.local.filesync
```

Unload:
```bash
launchctl bootout gui/$(id -u) ~/Library/LaunchAgents/com.local.filesync.plist
```

Check:
```bash
launchctl print gui/$(id -u)/com.local.filesync
tail -f ~/Library/Logs/mac-file-sync.log
```

LaunchAgents run after the user logs in. They do not run before login, and shutdown-time syncing is best-effort only.

## Suggested first test

Use temporary folders:
```bash
mkdir -p ~/tmp/sync-source ~/tmp/sync-target
```
Temporarily point config to those paths, run the program, then:
```bash
echo hello > ~/tmp/sync-source/hello.txt
```
Check that `hello.txt` appears in the target. Also test editing a larger file and restarting the process.

## Before relying on it

Add tests for rename/move behavior, large files, permission errors, disk-full conditions, and repeated modifications. Consider adding content hashing and a more robust task generation/lease model before treating this as a backup system.
