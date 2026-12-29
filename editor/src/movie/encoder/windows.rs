//! Media Foundation, and in it the H.264 encoder of Microsoft that works on the processor: it is the same on every
//! Windows and needs no graphics card. The N editions lack all of it, so nothing here is linked: the editor has to start
//! there too.

use std::ffi::c_void;
use std::mem::ManuallyDrop;

use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::Win32::System::Variant::VARIANT;
use windows::core::{Error, HRESULT, Interface, PCSTR, s, w};

use super::super::mp4::{Coded, units};
use super::{APART, bits};

const NONE: &str = "This Windows has no encoder for films. It is an N edition, or its media features are switched off. Open Settings, Apps, Optional features, add the Media Feature Pack, which is free, and start Windows again.";

/// The clock of Media Foundation counts so many ticks in a second.
const SECOND: u64 = 10_000_000;

type Any = unsafe extern "system" fn() -> isize;
type Startup = unsafe extern "system" fn(u32, u32) -> HRESULT;
type Shutdown = unsafe extern "system" fn() -> HRESULT;
type Create = unsafe extern "system" fn(*mut *mut c_void) -> HRESULT;
type CreateBuffer = unsafe extern "system" fn(u32, *mut *mut c_void) -> HRESULT;

/// What is needed of `mfplat.dll`.
struct Library {
    startup: Startup,
    shutdown: Shutdown,
    media_type: Create,
    sample: Create,
    buffer: CreateBuffer,
}

impl Library {
    /// It stays loaded until the editor ends.
    fn load() -> Option<Library> {
        // SAFETY: these are the types that Microsoft names for these functions.
        unsafe {
            let library =
                LoadLibraryExW(w!("mfplat.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            let find = |name: PCSTR| GetProcAddress(library, name);
            Some(Library {
                startup: std::mem::transmute::<Any, Startup>(find(s!("MFStartup"))?),
                shutdown: std::mem::transmute::<Any, Shutdown>(find(s!("MFShutdown"))?),
                media_type: std::mem::transmute::<Any, Create>(find(s!("MFCreateMediaType"))?),
                sample: std::mem::transmute::<Any, Create>(find(s!("MFCreateSample"))?),
                buffer: std::mem::transmute::<Any, CreateBuffer>(find(s!("MFCreateMemoryBuffer"))?),
            })
        }
    }

    fn media_type(&self) -> windows::core::Result<IMFMediaType> {
        let mut made = std::ptr::null_mut();
        // SAFETY: after success it is ours.
        unsafe {
            (self.media_type)(&mut made).ok()?;
            Ok(IMFMediaType::from_raw(made))
        }
    }

    /// A sample with one buffer of this length.
    fn sample(&self, long: usize) -> windows::core::Result<(IMFSample, IMFMediaBuffer)> {
        let (mut sample, mut buffer) = (std::ptr::null_mut(), std::ptr::null_mut());
        // SAFETY: after success each is ours.
        unsafe {
            (self.sample)(&mut sample).ok()?;
            let sample = IMFSample::from_raw(sample);
            (self.buffer)(long as u32, &mut buffer).ok()?;
            let buffer = IMFMediaBuffer::from_raw(buffer);
            sample.AddBuffer(&buffer)?;
            Ok((sample, buffer))
        }
    }
}

/// The system's parts for as long as this thread needs them.
struct Session {
    library: Library,
    com: bool,
}

impl Session {
    fn start() -> Result<Session, String> {
        let library = Library::load().ok_or(NONE)?;
        // SAFETY: whatever succeeds here is ended in `drop`, on the same thread.
        unsafe {
            let com = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let begun = (library.startup)(MF_VERSION, MFSTARTUP_LITE);
            if begun.is_err() {
                if com {
                    CoUninitialize();
                }
                return Err(NONE.into());
            }
            Ok(Session { library, com })
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY: both were begun in `start`.
        unsafe {
            let _ = (self.library.shutdown)();
            if self.com {
                CoUninitialize();
            }
        }
    }
}

/// The fields are given back in this order, the session last.
pub struct Encoder {
    encoder: IMFTransform,
    /// Where it writes a picture.
    room: (IMFSample, IMFMediaBuffer),
    session: Session,
    rate: u32,
    at: u64,
}

fn failed(e: Error) -> String {
    format!(
        "Windows could not make the film (Media Foundation 0x{:08X}).",
        e.code().0
    )
}

fn two(high: u32, low: u32) -> u64 {
    u64::from(high) << 32 | u64::from(low)
}

impl Encoder {
    pub fn new(size: [u32; 2], rate: u32) -> Result<Encoder, String> {
        let session = Session::start()?;
        // SAFETY: COM runs on this thread.
        let encoder: IMFTransform =
            unsafe { CoCreateInstance(&CLSID_MSH264EncoderMFT, None, CLSCTX_INPROC_SERVER) }
                .map_err(|_| NONE)?;
        let room = Encoder::set(&encoder, &session.library, size, rate).map_err(failed)?;
        Ok(Encoder {
            encoder,
            room,
            session,
            rate,
            at: 0,
        })
    }

    fn set(
        encoder: &IMFTransform,
        library: &Library,
        [w, h]: [u32; 2],
        rate: u32,
    ) -> windows::core::Result<(IMFSample, IMFMediaBuffer)> {
        // SAFETY: calls to objects that live here, with values of the types that Microsoft names for these keys.
        unsafe {
            let codec: ICodecAPI = encoder.cast()?;
            codec.SetValue(&CODECAPI_AVEncMPVDefaultBPictureCount, &VARIANT::from(0u32))?;
            codec.SetValue(&CODECAPI_AVEncMPVGOPSize, &VARIANT::from(rate * APART))?;
            let format = |kind| {
                let format = library.media_type()?;
                format.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                format.SetGUID(&MF_MT_SUBTYPE, kind)?;
                format.SetUINT64(&MF_MT_FRAME_SIZE, two(w, h))?;
                format.SetUINT64(&MF_MT_FRAME_RATE, two(rate, 1))?;
                format.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, two(1, 1))?;
                for (key, value) in [
                    (&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0),
                    (&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0),
                    (&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0),
                    (&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0),
                    (&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0),
                ] {
                    format.SetUINT32(key, value as u32)?;
                }
                Ok::<_, Error>(format)
            };
            // The way out has to be known before the way in.
            let out = format(&MFVideoFormat_H264)?;
            out.SetUINT32(&MF_MT_AVG_BITRATE, bits([w, h], rate))?;
            out.SetUINT32(&MF_MT_VIDEO_PROFILE, eAVEncH264VProfile_High.0 as u32)?;
            encoder.SetOutputType(0, &out, 0)?;
            encoder.SetInputType(0, &format(&MFVideoFormat_NV12)?, 0)?;
            let long = encoder.GetOutputStreamInfo(0)?.cbSize;
            // A picture never needs more than its points do, whatever the encoder says.
            let room = library.sample(long.max(w * h * 3 / 2) as usize)?;
            encoder.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
            encoder.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;
            Ok(room)
        }
    }

    /// The pictures that are done, in their order.
    fn done(&mut self) -> windows::core::Result<Vec<Coded>> {
        let mut all = vec![];
        loop {
            let mut out = [MFT_OUTPUT_DATA_BUFFER {
                pSample: ManuallyDrop::new(Some(self.room.0.clone())),
                ..Default::default()
            }];
            let mut status = 0;
            // SAFETY: what is read lies within the length that the buffer names, while it is locked.
            unsafe {
                self.room.1.SetCurrentLength(0)?;
                let got = self.encoder.ProcessOutput(0, &mut out, &mut status);
                let [out] = &mut out;
                ManuallyDrop::drop(&mut out.pSample);
                ManuallyDrop::drop(&mut out.pEvents);
                match got {
                    Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(all),
                    got => got?,
                }
                let (mut bytes, mut long) = (std::ptr::null_mut(), 0);
                self.room.1.Lock(&mut bytes, None, Some(&mut long))?;
                all.push(units(std::slice::from_raw_parts(bytes, long as usize)));
                self.room.1.Unlock()?;
            }
        }
    }

    fn give(&mut self, nv12: &[u8]) -> windows::core::Result<()> {
        // The encoder may keep it for a while, so every picture has its own.
        let (sample, buffer) = self.session.library.sample(nv12.len())?;
        let time = |n: u64| (n * SECOND / u64::from(self.rate)) as i64;
        // SAFETY: the buffer is as long as the picture.
        unsafe {
            let mut to = std::ptr::null_mut();
            buffer.Lock(&mut to, None, None)?;
            to.copy_from_nonoverlapping(nv12.as_ptr(), nv12.len());
            buffer.Unlock()?;
            buffer.SetCurrentLength(nv12.len() as u32)?;
            sample.SetSampleTime(time(self.at))?;
            sample.SetSampleDuration(time(self.at + 1) - time(self.at))?;
            self.encoder.ProcessInput(0, &sample, 0)?;
        }
        self.at += 1;
        Ok(())
    }

    pub fn put(&mut self, nv12: &[u8]) -> Result<Vec<Coded>, String> {
        self.give(nv12).and_then(|()| self.done()).map_err(failed)
    }

    pub fn finish(&mut self) -> Result<Vec<Coded>, String> {
        // SAFETY: a call to an object that lives here.
        unsafe { self.encoder.ProcessMessage(MFT_MESSAGE_COMMAND_DRAIN, 0) }
            .and_then(|()| self.done())
            .map_err(failed)
    }
}
