//! Where a backup is kept: a container of an online storage, or a folder of a
//! server.

use std::io::Read;
use std::sync::atomic::AtomicBool;

use crate::s3::{Access, Bucket, Reading, Upload};
use crate::{Error, Result};

/// How to reach a store.
pub trait Place {
    fn store(&self) -> Result<Box<dyn Store>>;
}

/// Holds files, each under its key: names with `/` between them.
pub trait Store {
    /// The keys of what a folder holds, in their order. `folder` ends with
    /// `/`.
    fn keys_in(&self, folder: &str) -> Result<Vec<String>>;

    /// Opens a file; `None` when there is none of that key.
    fn read(&self, key: &str) -> Result<Option<Box<dyn Stored + '_>>>;

    /// Puts a small file there, in place of the one of the same key.
    fn put(&self, key: &str, body: &[u8]) -> Result<()>;

    /// The same, unless there is one of that key.
    fn put_new(&self, key: &str, body: &[u8]) -> Result<()>;

    /// Begins to send a file in parts, kept as `class` where there are such.
    fn begin(&self, key: &str, class: &str) -> Result<Box<dyn Arriving + '_>>;

    /// Sends a file that is one part.
    fn send_whole(
        &self,
        key: &str,
        class: &str,
        body: &[u8],
        cancel: &AtomicBool,
    ) -> Result<Arrived>;
}

/// A file being read.
pub trait Stored: Read {
    /// Why it could no longer be read, once reading failed.
    fn failure(&mut self) -> Option<Error>;
}

/// A file being sent. It has its key only once it is finished.
pub trait Arriving {
    fn send(&mut self, part: &[u8]) -> Result<()>;
    fn finish(self: Box<Self>, cancel: &AtomicBool) -> Result<Arrived>;
    /// Leaves nothing of what was sent.
    fn drop_it(self: Box<Self>) -> Result<()>;
}

/// What came of sending a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrived {
    Whole,
    /// Read back, it was not what was sent: nothing of it is left.
    Damaged,
    /// Stopped before all of it was read back: nothing of it is left.
    Stopped,
}

impl Place for Access {
    fn store(&self) -> Result<Box<dyn Store>> {
        Ok(Box::new(Bucket::new(self)))
    }
}

/// An S3 storage checks by itself what it receives.
impl Store for Bucket {
    fn keys_in(&self, folder: &str) -> Result<Vec<String>> {
        let objects = self.list(folder)?;
        Ok(objects.into_iter().map(|object| object.key).collect())
    }

    fn read(&self, key: &str) -> Result<Option<Box<dyn Stored + '_>>> {
        let reading = Bucket::read(self, key)?;
        Ok(reading.map(|reading| Box::new(reading) as Box<dyn Stored>))
    }

    fn put(&self, key: &str, body: &[u8]) -> Result<()> {
        Bucket::put(self, key, body)
    }

    fn put_new(&self, key: &str, body: &[u8]) -> Result<()> {
        Bucket::put_new(self, key, body).map(|_| ())
    }

    fn begin(&self, key: &str, class: &str) -> Result<Box<dyn Arriving + '_>> {
        Ok(Box::new(ToBucket {
            upload: self.start_upload(key, class)?,
            bucket: self,
        }))
    }

    fn send_whole(&self, key: &str, class: &str, body: &[u8], _: &AtomicBool) -> Result<Arrived> {
        self.put_as(key, body, class).map(|()| Arrived::Whole)
    }
}

impl Stored for Reading<'_> {
    fn failure(&mut self) -> Option<Error> {
        Reading::failure(self)
    }
}

struct ToBucket<'a> {
    bucket: &'a Bucket,
    upload: Upload,
}

impl Arriving for ToBucket<'_> {
    fn send(&mut self, part: &[u8]) -> Result<()> {
        self.bucket.send_part(&mut self.upload, part)
    }

    fn finish(self: Box<Self>, _: &AtomicBool) -> Result<Arrived> {
        self.bucket
            .finish_upload(self.upload)
            .map(|()| Arrived::Whole)
    }

    fn drop_it(self: Box<Self>) -> Result<()> {
        self.bucket.drop_upload(self.upload)
    }
}
