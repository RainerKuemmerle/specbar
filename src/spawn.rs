//! Commands started by clicks. They run on their own and are reaped when SIGCHLD arrives.

use std::io;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};

#[derive(Default)]
pub struct Children(Vec<Child>);

impl Children {
    /// Runs `command` with `sh -c` in a process group of its own, so that signals for the bar,
    /// such as Ctrl-C in its terminal, do not reach it.
    pub fn shell(&mut self, command: &str) {
        let mut shell = Command::new("sh");
        shell.arg("-c").arg(command);
        if let Err(e) = self.spawn(shell) {
            eprintln!("specbar: cannot run {command:?}: {e}");
        }
    }

    /// M2 starts applications through this.
    pub fn spawn(&mut self, mut command: Command) -> io::Result<()> {
        let child = command.stdin(Stdio::null()).process_group(0).spawn()?;
        self.0.push(child);
        Ok(())
    }

    /// Reaps `child`, which something else started, when it ends.
    pub fn adopt(&mut self, child: Child) {
        self.0.push(child);
    }

    /// Collects the children that have ended. One signal can stand for several.
    pub fn reap(&mut self) {
        self.0
            .retain_mut(|child| matches!(child.try_wait(), Ok(None)));
    }

    pub fn running(&self) -> usize {
        self.0.len()
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    #[test]
    fn an_ended_command_is_reaped_and_a_running_one_is_kept() {
        let mut children = Children::default();
        children.shell("exit 0");
        children.shell("/nonexistent-command 2>/dev/null");
        let mut sleep = Command::new("sleep");
        sleep.arg("30");
        children.spawn(sleep).unwrap();

        let deadline = Instant::now() + Duration::from_secs(5);
        while children.running() > 1 {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
            children.reap();
        }
        let mut sleep = children.0.pop().unwrap();
        // Its own group: the group id is its process id.
        let stat = std::fs::read_to_string(format!("/proc/{}/stat", sleep.id())).unwrap();
        let group = stat.rsplit(')').next().unwrap().split_whitespace().nth(2);
        assert_eq!(group, Some(sleep.id().to_string().as_str()));
        sleep.kill().unwrap();
        sleep.wait().unwrap();
    }
}
