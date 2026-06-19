use std::io::{self, Read, Seek, SeekFrom};
use std::sync::Arc;

use rodio::{OutputStream, OutputStreamHandle, PlayError, Sink};
use rodio::{source::Source, Decoder};

/// Manages audio
pub struct AudioManager {
    // using a pool implemented as a Vec of shared sound data
    sounds: Vec<Arc<Vec<u8>>>,
    stream_handle: OutputStreamHandle,
    #[allow(dead_code)]
    stream: OutputStream,
}

impl AudioManager {
    /// make a new audio manager
    /// 
    /// to play a sound you must first register it (like how the rendering system works (yes we do live in a police state))
    pub fn new() -> AudioManager { 
        let sounds = Vec::with_capacity(10);

        // Get an output stream handle to the default physical sound device.
        // Note that no sound will be played if _stream is dropped
        let (stream, stream_handle) = OutputStream::try_default().unwrap();

        AudioManager {
            sounds,
            stream,
            stream_handle,
        }
    }
    /// Registers sound data and returns a sound id
    pub fn register_sound(&mut self, data: Vec<u8>) -> u32 {
        self.sounds.push(Arc::new(data));
        (self.sounds.len() - 1).try_into().unwrap()
    }
    /// Plays registered sound (via id)
    pub fn play_sound(&mut self, sound_id: u32) -> Result<Sink, PlayError> {
        let sound_data = Arc::clone(
            self.sounds
                .get(sound_id as usize)
                .expect("This sound ID is ass. Session terminated.")
        );

        // Instead of borrowing a slice, wrap the Arc in an ArcCursor that owns the data.
        let arc_cursor = ArcCursor::new(sound_data);
        let source = Decoder::new(arc_cursor).unwrap();

        let sink = Sink::try_new(&self.stream_handle)?;
        sink.append(source.convert_samples::<f32>());

        Ok(sink)
    }
}

/// A custom reader that holds an Arc<Vec<u8>> so that the data fulfils the 'static lifetime requirement.
pub struct ArcCursor {
    data: Arc<Vec<u8>>,
    pos: u64,
}

impl ArcCursor {
    pub fn new(data: Arc<Vec<u8>>) -> Self {
        ArcCursor { data, pos: 0 }
    }
}

impl Read for ArcCursor {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let bytes = self.data.as_slice();
        if self.pos as usize >= bytes.len() {
            return Ok(0);
        }
        let available = &bytes[self.pos as usize..];
        let read_len = available.len().min(buf.len());
        buf[..read_len].copy_from_slice(&available[..read_len]);
        self.pos += read_len as u64;
        Ok(read_len)
    }
}

impl Seek for ArcCursor {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        let len = self.data.len() as i64;
        let current = self.pos as i64;
        let new_pos = match pos {
            SeekFrom::Start(offset) => offset as i64,
            SeekFrom::End(offset) => len + offset,
            SeekFrom::Current(offset) => current + offset,
        };
        if new_pos < 0 {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "Invalid seek to a negative position"));
        }
        self.pos = new_pos as u64;
        Ok(self.pos)
    }
}