use std::path::PathBuf;
use std::process::{Command, Stdio};

use crate::UpdateError;

const WAIT_FOR_EXIT: &str = r#"
waiting_for="$1"
shift
tries=0
while kill -0 "$waiting_for" 2>/dev/null && [ "$tries" -lt 100 ]; do
  sleep 0.1
  tries=$((tries + 1))
done
exec "$@"
"#;
const RUN_MSI: &str = "\
    Wait-Process -Id $env:KITTEN_PROCESS -Timeout 30 -ErrorAction SilentlyContinue; \
    $options = '/i \"' + $env:KITTEN_INSTALLER + '\" /passive /norestart'; \
    Start-Process -FilePath msiexec.exe -ArgumentList $options -Wait; \
    Start-Process -FilePath $env:KITTEN_PROGRAM";
const RUN_PORTABLE: &str = "\
    Wait-Process -Id $env:KITTEN_PROCESS -Timeout 30 -ErrorAction SilentlyContinue; \
    Start-Process -FilePath $env:KITTEN_PROGRAM";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Finish {
    Restart(PathBuf),
    RunSetup(PathBuf),
    RunMsi { installer: PathBuf, program: PathBuf },
}

impl Finish {
    pub fn is_installed(&self) -> bool {
        matches!(self, Self::Restart(_))
    }

    pub fn start(&self) -> Result<(), UpdateError> {
        let mut command = self.command(std::process::id());
        command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        detach(&mut command);
        command.spawn().map(|_| ()).map_err(|source| UpdateError::Start {
            program: command.get_program().to_string_lossy().into_owned(),
            source,
        })
    }

    fn command(&self, process: u32) -> Command {
        match self {
            Self::Restart(program) if cfg!(windows) => {
                let mut command = powershell(RUN_PORTABLE, process);
                command.env("KITTEN_PROGRAM", program);
                command
            }
            Self::Restart(program) => {
                let mut command = Command::new("/bin/sh");
                command.args(["-c", WAIT_FOR_EXIT, "sh", &process.to_string()]);
                if cfg!(target_os = "macos") {
                    command.args(["/usr/bin/open", "-n"]);
                }
                command.arg(program);
                command
            }
            Self::RunSetup(installer) => {
                let mut command = Command::new(installer);
                command.arg("/UPDATE");
                command
            }
            Self::RunMsi { installer, program } => {
                let mut command = powershell(RUN_MSI, process);
                command
                    .env("KITTEN_INSTALLER", installer)
                    .env("KITTEN_PROGRAM", program);
                command
            }
        }
    }
}

fn powershell(script: &str, process: u32) -> Command {
    let mut command = Command::new("powershell.exe");
    command
        .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command", script])
        .env("KITTEN_PROCESS", process.to_string());
    command
}

#[cfg(unix)]
fn detach(command: &mut Command) {
    use std::os::unix::process::CommandExt;

    command.process_group(0);
}

#[cfg(windows)]
fn detach(command: &mut Command) {
    use std::os::windows::process::CommandExt;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(test)]
#[path = "../../tests/install/finish.rs"]
mod tests;
