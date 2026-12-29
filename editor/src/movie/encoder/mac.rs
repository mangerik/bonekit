//! VideoToolbox, the encoder of macOS. It uses the one in the graphics card, or the processor where there is none.

use std::ffi::c_void;
use std::ptr::{NonNull, null, null_mut};
use std::sync::mpsc::{Receiver, Sender, channel};

use objc2_core_foundation::{CFBoolean, CFDictionary, CFNumber, CFString, CFType, kCFBooleanFalse};

use super::super::mp4::Coded;
use super::{APART, bits};

type Raw = *mut c_void;
type Status = i32;

#[repr(C)]
#[derive(Clone, Copy)]
struct Time {
    value: i64,
    scale: i32,
    flags: u32,
    epoch: i64,
}

type Done = extern "C" fn(Raw, Raw, Status, u32, Raw);

// These names are Apple's.
#[link(name = "VideoToolbox", kind = "framework")]
unsafe extern "C" {
    static kVTCompressionPropertyKey_AllowFrameReordering: &'static CFString;
    static kVTCompressionPropertyKey_AverageBitRate: &'static CFString;
    static kVTCompressionPropertyKey_ColorPrimaries: &'static CFString;
    static kVTCompressionPropertyKey_ExpectedFrameRate: &'static CFString;
    static kVTCompressionPropertyKey_MaxKeyFrameInterval: &'static CFString;
    static kVTCompressionPropertyKey_ProfileLevel: &'static CFString;
    static kVTCompressionPropertyKey_RealTime: &'static CFString;
    static kVTCompressionPropertyKey_TransferFunction: &'static CFString;
    static kVTCompressionPropertyKey_YCbCrMatrix: &'static CFString;
    static kVTProfileLevel_H264_High_AutoLevel: &'static CFString;
    fn VTCompressionSessionCreate(
        allocator: *const c_void,
        width: i32,
        height: i32,
        codec: u32,
        encoder: *const CFDictionary,
        pictures: *const CFDictionary,
        memory: *const c_void,
        done: Done,
        own: Raw,
        session: *mut Raw,
    ) -> Status;
    fn VTSessionSetProperty(session: Raw, key: &CFString, value: &CFType) -> Status;
    fn VTCompressionSessionEncodeFrame(
        session: Raw,
        picture: Raw,
        at: Time,
        long: Time,
        properties: *const c_void,
        own: Raw,
        flags: *mut u32,
    ) -> Status;
    fn VTCompressionSessionCompleteFrames(session: Raw, until: Time) -> Status;
    fn VTCompressionSessionInvalidate(session: Raw);
}

#[link(name = "CoreMedia", kind = "framework")]
unsafe extern "C" {
    fn CMSampleBufferGetDataBuffer(sample: Raw) -> Raw;
    fn CMSampleBufferGetFormatDescription(sample: Raw) -> Raw;
    fn CMBlockBufferGetDataLength(data: Raw) -> usize;
    fn CMBlockBufferCopyDataBytes(data: Raw, from: usize, long: usize, to: Raw) -> Status;
    fn CMVideoFormatDescriptionGetH264ParameterSetAtIndex(
        format: Raw,
        index: usize,
        set: *mut *const u8,
        long: *mut usize,
        count: *mut usize,
        head: *mut i32,
    ) -> Status;
}

#[link(name = "CoreVideo", kind = "framework")]
unsafe extern "C" {
    static kCVImageBufferColorPrimaries_ITU_R_709_2: &'static CFString;
    static kCVImageBufferTransferFunction_ITU_R_709_2: &'static CFString;
    static kCVImageBufferYCbCrMatrix_ITU_R_709_2: &'static CFString;
    fn CVPixelBufferCreate(
        allocator: *const c_void,
        width: usize,
        height: usize,
        format: u32,
        attributes: *const c_void,
        picture: *mut Raw,
    ) -> Status;
    fn CVPixelBufferLockBaseAddress(picture: Raw, flags: u64) -> Status;
    fn CVPixelBufferUnlockBaseAddress(picture: Raw, flags: u64) -> Status;
    fn CVPixelBufferGetBaseAddressOfPlane(picture: Raw, plane: usize) -> *mut u8;
    fn CVPixelBufferGetBytesPerRowOfPlane(picture: Raw, plane: usize) -> usize;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(object: Raw);
}

/// Something that Apple gave and wants back.
struct Own(Raw);

impl Drop for Own {
    fn drop(&mut self) {
        // SAFETY: it was created for us, and is given back once.
        unsafe { CFRelease(self.0) }
    }
}

const H264: u32 = u32::from_be_bytes(*b"avc1");
/// NV12 in the narrow range.
const NV12: u32 = u32::from_be_bytes(*b"420v");
/// So many pictures may wait to be encoded. More would fill the memory.
const WAITING: usize = 12;

type Answer = Result<Coded, Status>;

pub struct Encoder {
    session: Own,
    answers: Receiver<Answer>,
    /// The other end of it, which VideoToolbox has until the session is over.
    sender: NonNull<Sender<Answer>>,
    size: [usize; 2],
    rate: i32,
    at: i64,
    waiting: usize,
}

fn failed(status: Status) -> String {
    format!("macOS could not make the film (VideoToolbox {status}).")
}

fn check(status: Status) -> Result<(), String> {
    (status == 0).then_some(()).ok_or_else(|| failed(status))
}

extern "C" fn done(own: Raw, _: Raw, status: Status, _: u32, sample: Raw) {
    // SAFETY: `own` is the sender that lives as long as the session, and only VideoToolbox uses it now, one picture
    // after the other. `sample` is valid during this call.
    let (sender, coded) = unsafe {
        let coded = match status {
            0 if !sample.is_null() => coded(sample),
            0 => Err(-1),
            _ => Err(status),
        };
        (&*own.cast::<Sender<Answer>>(), coded)
    };
    // Nobody may want it any more.
    let _ = sender.send(coded);
}

unsafe fn coded(sample: Raw) -> Answer {
    unsafe {
        let data = CMSampleBufferGetDataBuffer(sample);
        let mut bytes = vec![0; CMBlockBufferGetDataLength(data)];
        let status = CMBlockBufferCopyDataBytes(data, 0, bytes.len(), bytes.as_mut_ptr().cast());
        if status != 0 {
            return Err(status);
        }
        // Every unit comes with its length in front.
        let mut all = vec![];
        let mut rest = &bytes[..];
        while let Some((head, more)) = rest.split_first_chunk::<4>() {
            let long = (u32::from_be_bytes(*head) as usize).min(more.len());
            all.push(more[..long].to_vec());
            rest = &more[long..];
        }
        // The settings stand beside it. They are needed once, with the pictures that stand by themselves.
        if all.iter().any(|u| u.first().is_some_and(|b| b & 31 == 5)) {
            let format = CMSampleBufferGetFormatDescription(sample);
            for index in 0..2 {
                let (mut set, mut long) = (null(), 0);
                let status = CMVideoFormatDescriptionGetH264ParameterSetAtIndex(
                    format,
                    index,
                    &mut set,
                    &mut long,
                    null_mut(),
                    null_mut(),
                );
                if status != 0 {
                    return Err(status);
                }
                all.insert(index, std::slice::from_raw_parts(set, long).to_vec());
            }
        }
        Ok(all)
    }
}

impl Encoder {
    pub fn new(size: [u32; 2], rate: u32) -> Result<Encoder, String> {
        let (sender, answers) = channel();
        let sender = NonNull::from(Box::leak(Box::new(sender)));
        let mut session = null_mut();
        // SAFETY: the sender lives until the session has ended, see `drop`.
        let status = unsafe {
            VTCompressionSessionCreate(
                null(),
                size[0] as i32,
                size[1] as i32,
                H264,
                null(),
                null(),
                null(),
                done,
                sender.as_ptr().cast(),
                &mut session,
            )
        };
        if status != 0 {
            // SAFETY: there is no session that could use it.
            drop(unsafe { Box::from_raw(sender.as_ptr()) });
            return Err(failed(status));
        }
        let encoder = Encoder {
            session: Own(session),
            answers,
            sender,
            size: size.map(|n| n as usize),
            rate: rate as i32,
            at: 0,
            waiting: 0,
        };
        let number = |n: u32| CFNumber::new_i32(n as i32);
        let no: &CFBoolean = unsafe { kCFBooleanFalse }.expect("CoreFoundation has it");
        // SAFETY: the values are of the types that Apple names for these keys.
        unsafe {
            let set = |key, value: &CFType| check(VTSessionSetProperty(session, key, value));
            set(kVTCompressionPropertyKey_AllowFrameReordering, no)?;
            set(
                kVTCompressionPropertyKey_ProfileLevel,
                kVTProfileLevel_H264_High_AutoLevel,
            )?;
            set(
                kVTCompressionPropertyKey_AverageBitRate,
                &number(bits(size, rate)),
            )?;
            set(
                kVTCompressionPropertyKey_ColorPrimaries,
                kCVImageBufferColorPrimaries_ITU_R_709_2,
            )?;
            set(
                kVTCompressionPropertyKey_TransferFunction,
                kCVImageBufferTransferFunction_ITU_R_709_2,
            )?;
            set(
                kVTCompressionPropertyKey_YCbCrMatrix,
                kCVImageBufferYCbCrMatrix_ITU_R_709_2,
            )?;
            // These only help, and not every encoder knows them.
            let _ = set(kVTCompressionPropertyKey_RealTime, no);
            let _ = set(kVTCompressionPropertyKey_ExpectedFrameRate, &number(rate));
            let _ = set(
                kVTCompressionPropertyKey_MaxKeyFrameInterval,
                &number(rate * APART),
            );
        }
        Ok(encoder)
    }

    fn time(&self, value: i64) -> Time {
        Time {
            value,
            scale: self.rate,
            flags: 1,
            epoch: 0,
        }
    }

    fn picture(&self, nv12: &[u8]) -> Result<Own, String> {
        let [w, h] = self.size;
        let mut picture = null_mut();
        // SAFETY: every plane is written within the rows that CoreVideo names, while it is locked.
        unsafe {
            check(CVPixelBufferCreate(
                null(),
                w,
                h,
                NV12,
                null(),
                &mut picture,
            ))?;
            let picture = Own(picture);
            check(CVPixelBufferLockBaseAddress(picture.0, 0))?;
            let (light, colour) = nv12.split_at(w * h);
            for (plane, from) in [light, colour].into_iter().enumerate() {
                let to = CVPixelBufferGetBaseAddressOfPlane(picture.0, plane);
                let each = CVPixelBufferGetBytesPerRowOfPlane(picture.0, plane);
                for (i, row) in from.chunks_exact(w).enumerate() {
                    to.add(i * each).copy_from_nonoverlapping(row.as_ptr(), w);
                }
            }
            check(CVPixelBufferUnlockBaseAddress(picture.0, 0))?;
            Ok(picture)
        }
    }

    /// The pictures that are done, in their order.
    fn done(&mut self) -> Result<Vec<Coded>, String> {
        let all: Vec<_> = self.answers.try_iter().collect();
        self.waiting -= all.len();
        all.into_iter().map(|a| a.map_err(failed)).collect()
    }

    pub fn put(&mut self, nv12: &[u8]) -> Result<Vec<Coded>, String> {
        let picture = self.picture(nv12)?;
        // SAFETY: the session keeps the picture for as long as it needs it.
        check(unsafe {
            VTCompressionSessionEncodeFrame(
                self.session.0,
                picture.0,
                self.time(self.at),
                self.time(1),
                null(),
                null_mut(),
                null_mut(),
            )
        })?;
        self.at += 1;
        self.waiting += 1;
        if self.waiting > WAITING {
            let half = self.time(self.at - WAITING as i64 / 2);
            check(unsafe { VTCompressionSessionCompleteFrames(self.session.0, half) })?;
        }
        self.done()
    }

    pub fn finish(&mut self) -> Result<Vec<Coded>, String> {
        check(unsafe { VTCompressionSessionCompleteFrames(self.session.0, self.time(self.at)) })?;
        let all = self.done()?;
        match self.waiting {
            0 => Ok(all),
            _ => Err(failed(-1)),
        }
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        // SAFETY: after this no picture comes any more, so the sender is ours again.
        unsafe {
            VTCompressionSessionInvalidate(self.session.0);
            drop(Box::from_raw(self.sender.as_ptr()));
        }
    }
}
