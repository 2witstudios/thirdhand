//! Archives and exports with Xcode, and reads from the archive what was really built.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::Value;

use crate::keyfile::KeyFile;
use crate::programs::Programs;
use crate::project::{Place, Project, Wanted};
use crate::signing;
use crate::trouble::Trouble;

/// The key that lets Xcode sign with the certificate Apple keeps. It can't be printed.
#[derive(Clone, Copy)]
pub struct Key<'a> {
    /// The contents of the `.p8` file.
    pub text: &'a str,
    /// Which key it is.
    pub id: &'a str,
    /// Whose it is.
    pub issuer: &'a str,
}

/// Builds what is wanted. `key` is for cloud signing only.
pub fn build(
    wanted: &Wanted<'_>,
    project: &Project,
    dir: &Path,
    (key, programs): (Option<Key<'_>>, &Programs),
    say: &mut dyn FnMut(&str),
) -> Result<(), Trouble> {
    let place = Place::of(wanted, dir);
    let xcode = Xcode { programs: programs.clone(), logs: place.0.clone() };
    not_running(&xcode, wanted.bundle_id)?;
    place.clear().map_err(|e| Trouble::Failed(format!("{}: {e}", place.0.display())))?;
    let file = key.map(|k| KeyFile::write(k.text, programs)).transpose();
    let file = file.map_err(|e| Trouble::Failed(format!("the key for Xcode couldn't be written: {e}")))?;
    let sign = key.zip(file.as_ref()).map(|(k, f)| cloud(k, f)).unwrap_or_default();

    say(&format!("archiving. Xcode's own words: {}", xcode.log("archive").display()));
    let (path, to) = (dir.join(&project.path), place.archive());
    let kind =
        if project.path.trim_end_matches('/').ends_with(".xcworkspace") { "-workspace" } else { "-project" };
    let on = if wanted.platform == "MAC_OS" { "generic/platform=macOS" } else { "generic/platform=iOS" };
    let mut archive: Vec<String> = ["archive", kind].map(str::to_owned).to_vec();
    archive.push(path.display().to_string());
    archive.extend(["-scheme", &project.scheme, "-destination", on, "-archivePath"].map(str::to_owned));
    archive.push(to.display().to_string());
    if let Some(configuration) = &project.configuration {
        archive.extend(["-configuration".to_owned(), configuration.clone()]);
    }
    archive.extend(sign.clone());
    // For this build only: the project's files stay as they are.
    let Wanted { bundle_id, version, build, .. } = wanted;
    archive.push(format!("MARKETING_VERSION={version}"));
    archive.push(format!("CURRENT_PROJECT_VERSION={build}"));
    archive.extend(project.team_id.as_ref().map(|t| format!("DEVELOPMENT_TEAM={t}")));
    if project.signing == "none" {
        archive.push("CODE_SIGNING_ALLOWED=NO".to_owned());
    }
    xcode.run(&archive, "archive")?;
    right(&xcode, wanted, &to)?;
    say(&format!("archived {bundle_id} {version} ({build})"));
    if project.signing == "none" {
        say(
            "It builds. Unsigned, it can't be exported for the store or uploaded: say cloud or local for that",
        );
        return Ok(());
    }

    let options = place.0.join("ExportOptions.plist");
    fs::write(&options, export_options(project))
        .map_err(|e| Trouble::Failed(format!("{}: {e}", options.display())))?;
    let mut export = vec!["-exportArchive".to_owned()];
    for (name, path) in
        [("-archivePath", &to), ("-exportPath", &place.export()), ("-exportOptionsPlist", &options)]
    {
        export.extend([name.to_owned(), path.display().to_string()]);
    }
    export.extend(sign);
    say("exporting, signed for the store");
    xcode.run(&export, "export")?;
    let package = place.keep(wanted).map_err(Trouble::Failed)?;
    say(&format!("built {} ({} bytes). Nothing was uploaded", package.path.display(), package.size));
    Ok(())
}

/// What lets Xcode sign with the certificate Apple keeps, and make the profiles it needs.
fn cloud(key: Key<'_>, file: &KeyFile) -> Vec<String> {
    let path = file.path().display().to_string();
    let words = ["-allowProvisioningUpdates", "-authenticationKeyPath", &path, "-authenticationKeyID"];
    let mut all = words.map(str::to_owned).to_vec();
    all.extend([key.id, "-authenticationKeyIssuerID", key.issuer].map(str::to_owned));
    all
}

fn export_options(project: &Project) -> String {
    let text = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let mut inside = String::from(
        "<key>method</key><string>app-store-connect</string>\n<key>destination</key><string>export</string>\n\
         <key>manageAppVersionAndBuildNumber</key><false/>\n",
    );
    if let Some(team) = &project.team_id {
        inside += &format!("<key>teamID</key><string>{}</string>\n", text(team));
    }
    if project.signing == "cloud" {
        inside += "<key>signingStyle</key><string>automatic</string>\n";
    }
    if let Some(profiles) = &project.profiles {
        inside += "<key>signingStyle</key><string>manual</string>\n<key>provisioningProfiles</key><dict>\n";
        for (id, profile) in profiles {
            inside += &format!("<key>{}</key><string>{}</string>\n", text(id), text(profile));
        }
        inside += "</dict>\n";
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict>\n{inside}</dict></plist>\n"
    )
}

/// The archive has to hold the brief's app, version and build, whatever the project's settings made of them.
fn right(xcode: &Xcode, wanted: &Wanted<'_>, archive: &Path) -> Result<(), Trouble> {
    let about = xcode.plist(&archive.join("Info.plist"), "ApplicationProperties", "json");
    let about: Value = about.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
    let wants = [
        ("CFBundleIdentifier", wanted.bundle_id, "Is it the right scheme?"),
        (
            "CFBundleShortVersionString",
            wanted.version,
            "In the project's Info.plist, write $(MARKETING_VERSION) there",
        ),
        (
            "CFBundleVersion",
            wanted.build,
            "In the project's Info.plist, write $(CURRENT_PROJECT_VERSION) there",
        ),
    ];
    for (name, want, mend) in wants {
        if about[name] != want {
            return Err(Trouble::Failed(format!(
                "the archive's {name} is {}, and the brief says \"{want}\". {mend}",
                about[name]
            )));
        }
    }
    Ok(())
}

/// Building an app where it runs can replace it under way: PurePoint's daemon would take every chat with it.
fn not_running(xcode: &Xcode, bundle_id: &str) -> Result<(), Trouble> {
    let running = xcode.quiet("ps", &["-axo", "comm="]);
    let running = running
        .ok_or_else(|| Trouble::Failed("ps doesn't say what is running, so the app might be".to_owned()))?;
    let mut apps: Vec<&str> =
        running.lines().filter_map(|l| l.split_once(".app/Contents/")).map(|(app, _)| app).collect();
    apps.sort_unstable();
    apps.dedup();
    for app in apps {
        let info = PathBuf::from(format!("{app}.app/Contents/Info.plist"));
        if xcode.plist(&info, "CFBundleIdentifier", "raw").is_some_and(|id| id.trim() == bundle_id) {
            return Err(Trouble::OutOfBounds(format!(
                "{bundle_id} is running on this Mac ({app}.app), and a build could replace it. Build it in CI or \
                 on another Mac, and bring the folder it makes here"
            )));
        }
    }
    Ok(())
}

/// Xcode's programs. A project's build scripts get their variables too, so there is no secret among them.
struct Xcode {
    programs: Programs,
    logs: PathBuf,
}

impl Xcode {
    fn log(&self, what: &str) -> PathBuf {
        self.logs.join(format!("xcodebuild.{what}.log"))
    }

    fn command(&self, program: &str) -> Command {
        let mut command = self.programs.command(program);
        command.stdin(Stdio::null());
        command
    }

    /// Runs `xcodebuild`, and names what stopped it.
    fn run(&self, args: &[String], what: &str) -> Result<(), Trouble> {
        let failed = |e: std::io::Error| Trouble::Failed(format!("{what}: {e}. Is Xcode installed here?"));
        let part = self.log(what);
        let out = File::create(&part).map_err(failed)?;
        let both = out.try_clone().map_err(failed)?;
        let status = self.command("xcodebuild").args(args).stdout(out).stderr(both).status();
        let log = String::from_utf8_lossy(&fs::read(&part).map_err(failed)?).into_owned();
        if status.map_err(failed)?.success() {
            return Ok(());
        }
        let (named, errors) = (signing::name(&log), signing::errors(&log));
        let mut said = vec![format!("the {what} failed. All of Xcode's words: {}", part.display())];
        said.extend(named.iter().map(|n| format!("problem {n}")));
        said.extend(errors.iter().map(|e| format!("xcode   {e}")));
        Err(Trouble::Failed(said.join("\n")))
    }

    fn quiet(&self, program: &str, args: &[&str]) -> Option<String> {
        let out = self.command(program).args(args).stderr(Stdio::null()).output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    }

    fn plist(&self, file: &Path, key: &str, form: &str) -> Option<String> {
        self.quiet("plutil", &["-extract", key, form, "-o", "-", &file.display().to_string()])
    }
}
