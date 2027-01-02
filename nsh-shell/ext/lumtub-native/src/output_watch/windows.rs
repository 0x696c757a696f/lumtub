//! The output Windows plays on, by the audio service's notices. A plug that
//! shares one output with the speakers says nothing of itself there.

use lumtub_player::sound_held::SoundOutput;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::{
    DEVICE_STATE, DEVICE_STATE_ACTIVE, EDataFlow, ERole, IMMDeviceEnumerator,
    IMMNotificationClient, IMMNotificationClient_Impl, MMDeviceEnumerator, eMultimedia, eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize,
};
use windows::core::{HSTRING, PCWSTR, implement};

use super::Wake;

/// Hands every notice on: none of them may ask the system itself.
#[implement(IMMNotificationClient)]
struct Notices(Wake);

impl IMMNotificationClient_Impl for Notices_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> windows::core::Result<()> {
        self.0.changed();
        Ok(())
    }

    fn OnDeviceAdded(&self, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }

    fn OnDeviceRemoved(&self, _: &PCWSTR) -> windows::core::Result<()> {
        self.0.changed();
        Ok(())
    }

    fn OnDefaultDeviceChanged(
        &self,
        flow: EDataFlow,
        role: ERole,
        _: &PCWSTR,
    ) -> windows::core::Result<()> {
        if flow == eRender && role == eMultimedia {
            self.0.changed();
        }
        Ok(())
    }

    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> windows::core::Result<()> {
        Ok(())
    }
}

/// COM on the watching thread, for as long as it lives.
struct Apartment;

impl Apartment {
    fn enter() -> Option<Apartment> {
        // SAFETY: undone on the same thread as it is dropped.
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
            .is_ok()
            .then_some(Apartment)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: entered on this thread.
        unsafe { CoUninitialize() };
    }
}

pub(super) struct System {
    devices: IMMDeviceEnumerator,
    client: IMMNotificationClient,
    /// Dropped last, after everything of COM's.
    _apartment: Apartment,
}

impl System {
    pub(super) fn new(wake: Wake) -> Option<System> {
        let apartment = Apartment::enter()?;
        let client: IMMNotificationClient = Notices(wake).into();
        // SAFETY: COM runs on this thread; the client is taken off as the
        // system is dropped.
        let devices: IMMDeviceEnumerator = unsafe {
            let devices: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER).ok()?;
            devices.RegisterEndpointNotificationCallback(&client).ok()?;
            devices
        };
        Some(System {
            devices,
            client,
            _apartment: apartment,
        })
    }

    /// The output new sound goes to.
    pub(super) fn output(&mut self) -> Option<SoundOutput> {
        // SAFETY: documented getters; the id is the caller's to free.
        let id = unsafe {
            let device = self
                .devices
                .GetDefaultAudioEndpoint(eRender, eMultimedia)
                .ok()?;
            let raw = device.GetId().ok()?;
            let id = raw.to_string();
            CoTaskMemFree(Some(raw.0.cast()));
            id.ok()?
        };
        Some(SoundOutput {
            id,
            headphones: false,
        })
    }

    /// Whether output [id] can still play.
    pub(super) fn there(&mut self, id: &str) -> bool {
        // SAFETY: documented getters.
        unsafe {
            self.devices
                .GetDevice(&HSTRING::from(id))
                .and_then(|device| device.GetState())
        }
        .is_ok_and(|state| state == DEVICE_STATE_ACTIVE)
    }
}

impl Drop for System {
    fn drop(&mut self) {
        // SAFETY: the client registered in `new`.
        let _ = unsafe {
            self.devices
                .UnregisterEndpointNotificationCallback(&self.client)
        };
    }
}
