//! Run the kernel adapter against controlled local/remote session and storage boundaries.
#[path = "../console.rs"]
mod command;
#[path = "../../kernel/runtime/ai/image_service.rs"]
#[allow(dead_code)]
mod service;
use runtime::console_execution::Diagnostic;
use std::cell::Cell;

#[derive(Clone, Copy, PartialEq)]
struct Id([u8; 16]);
const USER: Id = Id([1; 16]);
const SESSION: Id = Id([2; 16]);
#[derive(Clone, Copy)]
struct Session {
    id: Id,
    user: Id,
    origin: runtime::identity::SessionOrigin,
    capabilities: u64,
}
struct Runtime {
    identity: Session,
}
impl Session {
    // ------------------------=
    // FUNC: console_session_authorized
    // DESC: Model one valid user/session binding.
    // ------------------=
    fn console_session_authorized(&self, id: Id, user: Id) -> bool {
        id == SESSION && user == USER
    }
    // ------------------------=
    // FUNC: session_nth
    // DESC: Return the active session.
    // ------------------=
    fn session_nth(&self, i: usize) -> Option<Self> {
        (i == 0).then_some(*self)
    }
}
thread_local! {
    static CURRENT:Cell<Session>=const{Cell::new(Session{id:SESSION,user:USER,origin:runtime::identity::SessionOrigin::Local,capabilities:64})};
    static SAVED:Cell<Option<service::Actor>>=const{Cell::new(None)};
}
mod runtime {
    pub mod identity {
        pub const MAX_SESSIONS: usize = 1;
        pub const SESSION_AI_USE: u64 = 64;
        #[derive(Clone, Copy, PartialEq)]
        pub enum SessionOrigin {
            Local,
            Ssh,
        }
    }
    pub mod console_execution {
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub enum Diagnostic {
            Syntax,
            Denied,
            Capacity,
            Unavailable,
        }
    }
    // ------------------------=
    // FUNC: with_runtime
    // DESC: Supply the test's session without touching any live profile.
    // ------------------=
    pub fn with_runtime<T>(f: impl FnOnce(&super::Runtime) -> T) -> Option<T> {
        Some(f(&super::Runtime {
            identity: super::CURRENT.get(),
        }))
    }
    pub mod ai {
        pub mod image_service {
            pub use crate::service::{Actor, Artifact, Error, Format, Image, PATH_BYTES};
            // ------------------------=
            // FUNC: save_rgb
            // DESC: Exercise the real PNG encoder and record the authorized owner instead of persisting data.
            // ------------------=
            pub fn save_rgb(
                actor: Actor,
                _id: u64,
                format: Format,
                image: Image<'_>,
                out: &mut [u8],
            ) -> Result<Artifact, Error> {
                let (width, height) = (image.width, image.height);
                assert_eq!((width, height), (48, 48));
                assert_eq!(format.encode(image, out)?, out.len());
                crate::SAVED.set(Some(actor));
                Ok(Artifact {
                    path: [0; PATH_BYTES],
                    path_len: 0,
                    object: [4; 16],
                    version: 1,
                    width,
                    height,
                })
            }
        }
    }
}
#[derive(Default)]
struct Output {
    failure: Option<Diagnostic>,
    lines: usize,
}
impl Output {
    // ------------------------=
    // FUNC: fail
    // DESC: Capture a typed command failure.
    // ------------------=
    fn fail(&mut self, d: Diagnostic) {
        self.failure = Some(d);
    }
    // ------------------------=
    // FUNC: write_line
    // DESC: Count delivery events without matching prose.
    // ------------------=
    fn write_line(&mut self, _: &[u8]) {
        self.lines += 1;
    }
}
struct Terminal {
    active: bool,
}
struct ConsoleRuntime {
    current_session: Id,
    current_user: Id,
    output: Output,
    ssh_terminal: Terminal,
    chat: bool,
    write: bool,
}
impl ConsoleRuntime {
    // ------------------------=
    // FUNC: command_terminal_visible
    // DESC: Simulate foreground Command Window.
    // ------------------=
    fn command_terminal_visible(&self) -> bool {
        true
    }
    // ------------------------=
    // FUNC: workplace_authorized
    // DESC: Model loss of personal write authority.
    // ------------------=
    fn workplace_authorized(&self, write: bool) -> bool {
        !write || self.write
    }
    // ------------------------=
    // FUNC: ai_chat_allowed
    // DESC: Model a revocable AI profile grant.
    // ------------------=
    fn ai_chat_allowed(&self) -> bool {
        self.chat
    }
    // ------------------------=
    // FUNC: denied
    // DESC: Check rejection before output or persistence.
    // ------------------=
    fn denied(&mut self) {
        self.output = Output::default();
        assert!(self.ariaes_command(b"ai ariaes draw a purple circle"));
        assert_eq!(self.output.failure, Some(Diagnostic::Denied));
        assert_eq!(self.output.lines, 0);
        assert!(SAVED.get().is_none());
    }
}
#[test]
// ------------------------=
// FUNC: authorization_and_delivery
// DESC: Exercise local text and PNG requests, stale identities, SSH and user permission transitions.
// ------------------=
fn authorization_and_delivery() {
    let mut c = ConsoleRuntime {
        current_session: SESSION,
        current_user: USER,
        output: Output::default(),
        ssh_terminal: Terminal { active: false },
        chat: true,
        write: false,
    };
    assert!(!c.ariaes_command(b"ai ask hello"));
    assert!(!c.ariaes_command(b"llm ariaescope"));
    assert!(c.ariaes_command(b"llm ariaes hello"));
    assert!(c.output.lines > 0 && c.output.failure.is_none());
    c.denied();
    c.write = true;
    c.chat = false;
    c.denied();
    c.chat = true;
    c.ssh_terminal.active = true;
    c.denied();
    c.ssh_terminal.active = false;
    c.current_session = USER;
    c.denied();
    c.current_session = SESSION;
    let orig = CURRENT.get();
    CURRENT.set(Session {
        origin: runtime::identity::SessionOrigin::Ssh,
        ..orig
    });
    c.denied();
    CURRENT.set(Session {
        capabilities: 0,
        ..orig
    });
    c.denied();
    CURRENT.set(orig);
    c.output = Output::default();
    assert!(c.ariaes_command(b"ai ariaes draw a purple circle"));
    assert!(c.output.failure.is_none());
    assert_eq!(
        SAVED.get().unwrap(),
        service::Actor {
            owner: USER.0,
            session: SESSION.0
        }
    );
}
