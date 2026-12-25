use crate::{Error, Result};
use windows::Win32::{
    Media::Audio::{
        eConsole, eRender, Endpoints::IAudioMeterInformation, IMMDeviceEnumerator, MMDeviceEnumerator,
    },
    System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED},
};

const READS_PER_DEVICE_CHECK: u32 = 50;

pub struct Loudness {
    devices: IMMDeviceEnumerator,
    meter: Option<IAudioMeterInformation>,
    reads: u32,
}

impl Loudness {
    pub fn new() -> Result<Self> {
        let devices = unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
        };
        let devices = devices.map_err(|e| Error::Io(format!("could not read the sound level: {e}")))?;
        Ok(Loudness { devices, meter: None, reads: 0 })
    }

    pub fn peak(&mut self) -> f32 {
        if self.reads % READS_PER_DEVICE_CHECK == 0 {
            self.meter = self.default_meter().ok();
        }
        self.reads = self.reads.wrapping_add(1);
        let peak = self.meter.as_ref().map(|meter| unsafe { meter.GetPeakValue() });
        peak.and_then(|peak| peak.ok()).unwrap_or(0.0)
    }

    fn default_meter(&self) -> windows::core::Result<IAudioMeterInformation> {
        unsafe { self.devices.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "prints the level of whatever this PC is playing"]
    fn show_live_level() {
        let mut loudness = Loudness::new().unwrap();
        for _ in 0..50 {
            print!("{:.3} ", loudness.peak());
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
    }
}
