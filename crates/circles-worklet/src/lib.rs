//! Many circles as the module of a browser's audio thread, which `web/circles/worklet.js` calls. The script calls [`open`]
//! first. It writes a press into [`message`] and calls [`arrive`], and reads each [`block`] from [`samples`].

use std::cell::RefCell;

use circles::player::Player;
use circles::set::Pressed;
use circles::start::Start;
use clocked::Crosses;

/// The samples that a browser asks for at a time.
const BLOCK: usize = 128;

struct Module {
    player: Player,
    samples: [f32; BLOCK],
    message: [u8; Pressed::LEN],
}

thread_local! {
    static MODULE: RefCell<Option<Module>> = const { RefCell::new(None) };
}

fn with<T>(f: impl FnOnce(&mut Module) -> T) -> Option<T> {
    MODULE.with_borrow_mut(|module| module.as_mut().map(f))
}

/// Begins with the start of this number, and answers whether there is one.
#[unsafe(no_mangle)]
pub extern "C" fn open(start: usize) -> bool {
    let start = Start::ALL.get(start);
    MODULE.with_borrow_mut(|module| {
        *module = start.map(|start| Module {
            player: Player::new(start.circles_then()),
            samples: [0.0; BLOCK],
            message: [0; Pressed::LEN],
        });
        module.is_some()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn samples() -> *const f32 {
    with(|module| module.samples.as_ptr()).unwrap_or(std::ptr::null())
}

#[unsafe(no_mangle)]
pub extern "C" fn message() -> *mut u8 {
    with(|module| module.message.as_mut_ptr()).unwrap_or(std::ptr::null_mut())
}

#[unsafe(no_mangle)]
pub extern "C" fn message_length() -> usize {
    Pressed::LEN
}

/// Takes the press in the message before sample `at`, and answers whether it was one.
#[unsafe(no_mangle)]
pub extern "C" fn arrive(at: i64) -> bool {
    with(|module| match Pressed::arrive(&module.message) {
        Some(pressed) => {
            module.player.press(pressed, at);
            true
        }
        None => false,
    })
    .unwrap_or(false)
}

/// Makes the samples from `at` on.
#[unsafe(no_mangle)]
pub extern "C" fn block(at: i64) {
    with(|module| module.player.block(at, &mut module.samples));
}
