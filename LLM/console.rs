//! Local, explicit Ariaes commands. A request finishes inside one bounded command,
//! without enrolling in desktop chat, recording personal memory or starting workers.
use super::ConsoleRuntime;
use crate::runtime::{
    ai::image_service as service,
    console_execution::Diagnostic,
    identity::{SessionOrigin, MAX_SESSIONS, SESSION_AI_USE},
};
use core::sync::atomic::{AtomicBool, Ordering};
#[path = "src/ariaes.rs"]
mod ariaes;

static BUSY: AtomicBool = AtomicBool::new(false);
static mut WORKSPACE: ariaes::State = ariaes::State::new();

impl ConsoleRuntime {
    // ------------------------=
    // FUNC: ariaes_authorized
    // DESC: Require the active local operator, their AI grant and appropriate personal-space rights.
    // ------------------=
    fn ariaes_authorized(&self, draw: bool) -> bool {
        self.command_terminal_visible()
            && !self.ssh_terminal.active
            && self.workplace_authorized(draw)
            && self.ai_chat_allowed()
            && crate::runtime::with_runtime(|r| {
                r.identity
                    .console_session_authorized(self.current_session, self.current_user)
                    && (0..MAX_SESSIONS)
                        .filter_map(|i| r.identity.session_nth(i))
                        .any(|s| {
                            s.id == self.current_session
                                && s.user == self.current_user
                                && s.origin == SessionOrigin::Local
                                && s.capabilities & SESSION_AI_USE != 0
                        })
            })
            .unwrap_or(false)
    }

    // ------------------------=
    // FUNC: ariaes_command
    // DESC: Reserve the fixed CPU scratch area only for opt-in local Ariaes requests.
    // ------------------=
    pub(super) fn ariaes_command(&mut self, input: &[u8]) -> bool {
        let input = input.trim_ascii();
        let Some(tail) = input
            .strip_prefix(b"ai ariaes")
            .or_else(|| input.strip_prefix(b"llm ariaes"))
        else {
            return false;
        };
        if tail.first().is_some_and(|c| !c.is_ascii_whitespace()) {
            return false;
        }
        let tail = tail.trim_ascii();
        let drawing = tail.strip_prefix(b"draw ");
        if tail.is_empty() || tail == b"help" || tail == b"draw" {
            self.output.write_line(
                b"Ariaes is an experimental CPU model for short examples. Check its answers.",
            );
            self.output.write_line(
                b"ai ariaes how do I open the terminal? | ai ariaes draw a purple circle",
            );
            return true;
        }
        if !self.ariaes_authorized(drawing.is_some()) {
            self.output.fail(Diagnostic::Denied);
            return true;
        }
        if BUSY
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            self.output.fail(Diagnostic::Capacity);
            return true;
        }
        // SAFETY: Only the successful BUSY claimant can access WORKSPACE.
        // No reference or generated data escapes the critical section.
        let state = unsafe { &mut *(&raw mut WORKSPACE) };
        if let Err(error) = self.run_ariaes(state, drawing.unwrap_or(tail), drawing.is_some()) {
            self.output.fail(error);
            self.output
                .write_line(b"Ariaes could not complete this request. Try a short English example.");
        }
        state.reset();
        BUSY.store(false, Ordering::Release);
        true
    }

    // ------------------------=
    // FUNC: run_ariaes
    // DESC: Bound work to one context, display complete text as data or save a generated PNG through native storage.
    // ------------------=
    fn run_ariaes(
        &mut self,
        state: &mut ariaes::State,
        input: &[u8],
        draw: bool,
    ) -> Result<(), Diagnostic> {
        let model = ariaes::Model::load(ariaes::MODEL).map_err(|_| Diagnostic::Unavailable)?;
        model
            .start(state, input, draw)
            .map_err(|_| Diagnostic::Syntax)?;
        loop {
            match model.step(state).map_err(|_| Diagnostic::Unavailable)? {
                ariaes::Progress::Working => continue,
                ariaes::Progress::Text => {
                    for line in state.text().split(|&c| c == b'\n') {
                        self.output.write_line(line);
                    }
                }
                ariaes::Progress::Image => {
                    let actor = service::Actor {
                        owner: self.current_user.0,
                        session: self.current_session.0,
                    };
                    let image = service::Image {
                        width: ariaes::SIDE as u32,
                        height: ariaes::SIDE as u32,
                        bytes: state.pixels(),
                    };
                    let mut png = [0; 63 + ariaes::SIDE * (3 * ariaes::SIDE + 6)];
                    let saved = service::save_rgb(actor, 0, service::Format::Png, image, &mut png)
                        .map_err(|e| {
                            if e == service::Error::Denied {
                                Diagnostic::Denied
                            } else {
                                Diagnostic::Unavailable
                            }
                        })?;
                    self.output.write_line(saved.path());
                }
            }
            return Ok(());
        }
    }
}
