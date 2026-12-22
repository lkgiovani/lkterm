//! Tabs that run a shell, and a Claude that is only its hooks.

use super::*;

/// A shell that shows how it started, and then runs `sh`. A tab that wakes
/// up starts it in the place of Claude, so no test starts Claude. Each test
/// gives its own name: a shell that one test writes cannot start in
/// another test at the same time.
pub(super) fn fake_shell(name: &str) -> String {
    use std::os::unix::fs::PermissionsExt;

    let path = std::env::temp_dir().join(format!("lkterm-test-{name}-{}.sh", std::process::id()));
    std::fs::write(
        &path,
        "#!/bin/sh\nprintf 'started:%s\\n' \"$*\"\nexec /bin/sh\n",
    )
    .unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();

    path.to_string_lossy().into_owned()
}

/// A window whose profile is a fake shell, with tab "um" on screen.
pub(super) fn with_fake_shell(name: &str) -> Window {
    let mut window = Window::with_tabs(&["um"]);
    window.app.profiles = vec![Profile::native("sh", &fake_shell(name))];

    window
}

impl Window {
    /// Opens a tab with the shell of the profile, in the background, and
    /// waits until the shell runs.
    pub(super) fn open_shell(&mut self, title: &str) -> NodeId {
        let launch = self.app.profiles[0].launch(&[], None);
        let id = self
            .app
            .open(None, 0, launch, Some(title.to_string()), false)
            .unwrap();
        self.settle();
        self.wait_for(id, "started:");

        id
    }

    /// What a hook of the Claude in tab `id` reports.
    pub(super) fn claude(
        &mut self,
        id: NodeId,
        event: lkterm_ipc::AgentEvent,
        session: &str,
    ) -> Response {
        let report = lkterm_ipc::AgentReport {
            event,
            session: session.to_string(),
            cwd: Some("/tmp".to_string()),
            env: std::collections::BTreeMap::from([(
                "CLAUDE_CONFIG_DIR".to_string(),
                "/home/me/.claude-work".to_string(),
            )]),
        };
        self.lk(Request::Agent { id, report })
    }

    /// Sends a request of the `lk` command.
    pub(super) fn lk(&mut self, request: Request) -> Response {
        let (response, task) = self.app.answer(request);
        self.run(task);
        self.settle();

        response
    }

    /// Waits until the text of tab `id` has `wanted`.
    pub(super) fn wait_for(&self, id: NodeId, wanted: &str) {
        let started = Instant::now();
        while started.elapsed() < std::time::Duration::from_secs(5) {
            if self.app.tabs[&id].term.text(None).contains(wanted) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }

        panic!(
            "tab {id} does not show '{wanted}'. It shows:\n{}",
            self.app.tabs[&id].term.text(None)
        );
    }

    pub(super) fn state(&self, id: NodeId) -> NodeState {
        self.app.tabs[&id].state
    }
}
