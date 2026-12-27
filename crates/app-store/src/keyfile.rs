//! The key as a file, because Xcode takes it no other way. It is the person's alone, and goes away with us, however
//! we end.

use std::fs::{self, DirBuilder, File};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::{env, process};

const NAME: &str = "app-store-key-";

pub(crate) struct KeyFile {
    folder: PathBuf,
    /// Deletes the folder as soon as the pipe to it closes: also when we are killed.
    guard: Child,
}

impl KeyFile {
    /// `system`: with the system's own programs only, wherever the shell would look.
    pub(crate) fn write(key: &str, system: bool) -> std::io::Result<KeyFile> {
        sweep(system);
        let folder = env::temp_dir().join(format!("{NAME}{}", process::id()));
        let mut new = DirBuilder::new();
        new.recursive(false);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut new, 0o700);
        // Fails when it is there already, so nobody can have put a folder of theirs in its place.
        new.create(&folder)?;
        let guard = guard(&folder, system).inspect_err(|_| drop(fs::remove_dir(&folder)))?;
        let file = KeyFile { folder, guard };
        let mut options = File::options();
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut out = options.write(true).create_new(true).open(file.path())?;
        out.write_all(key.replace("\\n", "\n").as_bytes())?;
        Ok(file)
    }

    pub(crate) fn path(&self) -> PathBuf {
        self.folder.join("key.p8")
    }
}

impl Drop for KeyFile {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
        drop(self.guard.stdin.take());
        let _ = self.guard.wait();
    }
}

/// A program that gets none of our variables: the key is in one of them.
fn bare(program: &str, system: bool) -> Command {
    let mut command = Command::new(if system { format!("/bin/{program}") } else { program.to_owned() });
    command.env_clear().envs(env::var_os("PATH").map(|p| ("PATH", p)));
    command
}

fn guard(folder: &Path, system: bool) -> std::io::Result<Child> {
    let mut sh = bare("sh", system);
    sh.args(["-c", "trap '' INT TERM HUP; cat > /dev/null; rm -rf \"$1\"", "sh"]).arg(folder);
    // In a group of its own, so that what stops us doesn't stop it.
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut sh, 0);
    sh.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()
}

/// Deletes what a run left whose guard was killed too, for instance when the Mac went off.
fn sweep(system: bool) {
    for entry in fs::read_dir(env::temp_dir()).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(pid) = name.strip_prefix(NAME).and_then(|p| p.parse::<u32>().ok()) else { continue };
        let mut ps = bare("ps", system);
        let alive = ps.args(["-p", &pid.to_string()]).stdout(Stdio::null()).stderr(Stdio::null()).status();
        if alive.is_ok_and(|s| !s.success()) || pid == process::id() {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}
