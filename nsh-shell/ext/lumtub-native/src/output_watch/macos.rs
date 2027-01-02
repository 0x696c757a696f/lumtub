//! The output macOS plays on, by CoreAudio's notices.

use std::ffi::c_void;

use lumtub_player::sound_held::SoundOutput;

use super::Wake;

/// `AudioObjectPropertyAddress`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Address {
    selector: u32,
    scope: u32,
    element: u32,
}

const fn code(name: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*name)
}

const fn address(selector: &[u8; 4], scope: &[u8; 4]) -> Address {
    Address {
        selector: code(selector),
        scope: code(scope),
        element: 0,
    }
}

/// `kAudioObjectSystemObject`.
const SYSTEM: u32 = 1;
/// Of the system: the output new sound goes to.
const DEFAULT_OUTPUT: Address = address(b"dOut", b"glob");
/// Of an output: whether it is there, what of it plays (the speakers or the
/// plug), and whether something is plugged in.
const ALIVE: Address = address(b"livn", b"glob");
const SOURCE: Address = address(b"ssrc", b"outp");
const JACK: Address = address(b"jack", b"outp");
/// A [SOURCE]: the plug.
const HEADPHONES: u32 = code(b"hdpn");

type Listener = unsafe extern "C" fn(u32, u32, *const Address, *mut c_void) -> i32;

#[link(name = "CoreAudio", kind = "framework")]
unsafe extern "C" {
    fn AudioObjectGetPropertyData(
        object: u32,
        address: *const Address,
        qualifier_size: u32,
        qualifier: *const c_void,
        size: *mut u32,
        data: *mut c_void,
    ) -> i32;
    fn AudioObjectAddPropertyListener(
        object: u32,
        address: *const Address,
        listener: Listener,
        data: *mut c_void,
    ) -> i32;
    fn AudioObjectRemovePropertyListener(
        object: u32,
        address: *const Address,
        listener: Listener,
        data: *mut c_void,
    ) -> i32;
}

unsafe extern "C" fn changed(_: u32, _: u32, _: *const Address, data: *mut c_void) -> i32 {
    // SAFETY: the `Wake` of `System::new`, which is never freed.
    unsafe { &*data.cast::<Wake>() }.changed();
    0
}

/// The number [address] of [object], if it has one.
fn number(object: u32, address: Address) -> Option<u32> {
    let mut value = 0u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: CoreAudio's documented API; `value` has the size told.
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            &address,
            0,
            std::ptr::null(),
            &mut size,
            (&raw mut value).cast(),
        )
    };
    (status == 0 && size as usize == size_of::<u32>()).then_some(value)
}

pub(super) struct System {
    wake: &'static Wake,
    heard: Vec<(u32, Address)>,
}

impl System {
    pub(super) fn new(wake: Wake) -> Option<System> {
        // CoreAudio may still be in a notice as its listener is taken off:
        // these few bytes of a player stay.
        let mut system = System {
            wake: Box::leak(Box::new(wake)),
            heard: Vec::new(),
        };
        system.hear(SYSTEM, DEFAULT_OUTPUT);
        (!system.heard.is_empty()).then_some(system)
    }

    fn hear(&mut self, object: u32, address: Address) {
        // SAFETY: CoreAudio's documented API; `wake` is never freed.
        let status =
            unsafe { AudioObjectAddPropertyListener(object, &address, changed, self.data()) };
        if status == 0 {
            self.heard.push((object, address));
        }
    }

    fn data(&self) -> *mut c_void {
        std::ptr::from_ref(self.wake).cast_mut().cast()
    }

    /// Stops hearing of all but the first [keep].
    fn leave(&mut self, keep: usize) {
        for (object, address) in self.heard.split_off(keep.min(self.heard.len())) {
            // SAFETY: as registered in `hear`; an output that is gone is
            // refused, which does no harm.
            unsafe {
                AudioObjectRemovePropertyListener(object, &address, changed, self.data());
            }
        }
    }

    /// The output new sound goes to; its own changes are heard from now on.
    pub(super) fn output(&mut self) -> Option<SoundOutput> {
        let id = number(SYSTEM, DEFAULT_OUTPUT).filter(|id| *id != 0)?;
        if self.heard.get(1).is_none_or(|(heard, _)| *heard != id) {
            self.leave(1);
            for address in [ALIVE, SOURCE, JACK] {
                self.hear(id, address);
            }
        }
        Some(SoundOutput {
            id: id.to_string(),
            headphones: number(id, SOURCE) == Some(HEADPHONES) || number(id, JACK) == Some(1),
        })
    }

    /// Whether output [id] can still play.
    pub(super) fn there(&mut self, id: &str) -> bool {
        id.parse().ok().and_then(|id| number(id, ALIVE)) == Some(1)
    }
}

impl Drop for System {
    fn drop(&mut self) {
        self.leave(0);
    }
}
